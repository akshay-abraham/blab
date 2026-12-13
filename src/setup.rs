// SPDX-License-Identifier: GPL-3.0-only
use crate::provider::Provider;
use crate::{
    config::{self, Config},
    store,
    transcribe::Pool,
    worker,
};
use anyhow::{Context, Result, bail};
use crossterm::{
    event::{
        self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEventKind,
        KeyModifiers,
    },
    execute,
};
use std::{
    fs,
    io::{self, IsTerminal},
    path::{Path, PathBuf},
    process::Command,
};
use std::{sync::mpsc, time::Duration};

mod ui;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Onboarding,
    Home,
    Pool,
    Settings,
    Recovery,
    Recording,
    Report,
    Privacy,
    Providers,
    Adapters,
}
#[derive(Clone, Copy)]
enum Field {
    AddKey,
    Import,
    Shortcut,
    Microphone,
    Chunk,
    Maximum,
    Retention,
    Storage,
    Language,
    RemoveKey(usize),
    Model,
    LocalUrl,
}
struct Input {
    field: Field,
    label: String,
    value: String,
    hidden: bool,
    cursor: usize,
}
struct App {
    cfg: Config,
    page: Page,
    selected: usize,
    input: Option<Input>,
    status: String,
    report: Vec<String>,
    health: Vec<String>,
    sessions: Vec<PathBuf>,
    busy: bool,
    history: Vec<(Page, usize)>,
    onboarding_step: usize,
    install_command: Option<String>,
    recording: Option<PathBuf>,
    checks_skipped: bool,
}
enum Task {
    Report(Vec<String>),
    Checks(Vec<String>),
}
impl App {
    fn go(&mut self, page: Page) {
        if self.page != page {
            self.history.push((self.page, self.selected));
            self.page = page;
            self.selected = 0;
        }
    }
    fn back(&mut self) {
        if self.page == Page::Onboarding && self.onboarding_step > 0 {
            self.onboarding_step -= 1;
            return;
        }
        let (page, selected) = self.history.pop().unwrap_or((Page::Home, 0));
        self.page = page;
        self.selected = selected;
    }
    fn skip_checks(&mut self) {
        self.checks_skipped = true;
        self.install_command = None;
        if self.page == Page::Report {
            self.back();
        }
        if self.page == Page::Onboarding && self.onboarding_step == 0 {
            self.onboarding_step = 1;
        }
        self.status =
            "Checks skipped for this setup session. Required tools are still needed to record."
                .into();
    }
    fn input(&mut self, field: Field, label: &str, value: String, hidden: bool) {
        let cursor = value.len();
        self.input = Some(Input {
            field,
            label: label.into(),
            value,
            hidden,
            cursor,
        });
    }
    fn rows(&self) -> Vec<String> {
        match self.page {
            Page::Onboarding if self.onboarding_step == 4 => {
                vec!["Copy only".into(), "Copy + paste".into()]
            }
            Page::Onboarding => vec![],
            Page::Adapters => {
                let plan = self.cfg.plan();
                vec![
                    format!("Audio          {:?}", plan.audio),
                    format!("Clipboard      {:?}", plan.clipboard),
                    format!("Shortcut       {:?}", plan.shortcut),
                    format!("Login startup  {:?}", plan.startup),
                    "Detect this session again".into(),
                ]
            }
            Page::Providers => Provider::ALL
                .iter()
                .map(|provider| {
                    format!(
                        "{}{}",
                        provider.name(),
                        if *provider == Provider::Groq {
                            " · recommended"
                        } else {
                            " · experimental"
                        }
                    )
                })
                .collect(),
            Page::Home => vec![
                "API keys                  Add / remove / import / health".into(),
                "Settings                  Shortcut / microphone / limits".into(),
                "Recordings                Recover pending audio / copy text".into(),
                "Check setup               Desktop and microphone checks".into(),
                "Start / restart Blab       Enable listener at desktop login".into(),
                "Stop Blab                  Disable background listener".into(),
                "Privacy & permissions     What leaves your laptop, and why".into(),
            ],
            Page::Pool => self
                .cfg
                .keys()
                .unwrap_or_default()
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    let tail: String = k
                        .chars()
                        .rev()
                        .take(4)
                        .collect::<String>()
                        .chars()
                        .rev()
                        .collect();
                    format!(
                        "{:>2}  …{}   {}",
                        i + 1,
                        tail,
                        self.health
                            .get(i)
                            .map(String::as_str)
                            .unwrap_or("not checked")
                    )
                })
                .collect(),
            Page::Settings => vec![
                format!("Hold shortcut       {}", self.cfg.shortcut),
                format!(
                    "Microphone          {}",
                    self.cfg.microphone.as_deref().unwrap_or("system default")
                ),
                format!("Chunk size          {} seconds", self.cfg.chunk_seconds),
                format!(
                    "Recording limit     {} seconds",
                    self.cfg.max_record_seconds
                ),
                format!("Retention           {} days", self.cfg.retention_days),
                format!("Storage limit       {} MiB", self.cfg.max_storage_mb),
                format!(
                    "Language            {}",
                    if self.cfg.language.is_empty() {
                        "auto"
                    } else {
                        &self.cfg.language
                    }
                ),
                format!("Provider            {}", self.cfg.provider.name()),
                format!("Model               {}", self.cfg.model),
                format!(
                    "Automatic paste     {}",
                    if self.cfg.auto_paste {
                        "on · keyboard permission"
                    } else {
                        "off · Ctrl+V"
                    }
                ),
                format!("Local server        {}", self.cfg.local_url),
                "Desktop adapters    Audio / clipboard / shortcut / startup".into(),
                format!("Feedback            {}", self.cfg.feedback.label()),
                format!(
                    "Tray icon           {}",
                    if self.cfg.tray_icon { "on" } else { "off" }
                ),
            ],
            Page::Recovery => self
                .sessions
                .iter()
                .map(|path| {
                    let saved = store::saved_state(path);
                    let age = saved
                        .as_ref()
                        .map(|s| recording_age(s.created))
                        .unwrap_or_else(|| "interrupted".into());
                    let status = saved
                        .map(|s| s.status)
                        .unwrap_or_else(|| "needs-retry".into());
                    format!(
                        "{age:<14} {status:<14} {}",
                        if store::has_audio(path) {
                            "audio saved"
                        } else {
                            "no audio retained"
                        }
                    )
                })
                .collect(),
            Page::Recording => vec![
                "Retry transcription     Resume saved audio; completed chunks reused".into(),
                "Copy transcript         Copy saved text without sending audio again".into(),
                "Open audio folder       Browse this take's saved WAV chunks".into(),
            ],
            Page::Report => self.report.clone(),
            Page::Privacy => vec![],
        }
    }
    fn submit(&mut self, input: Input) -> Result<()> {
        let value = input.value.trim().to_string();
        let mut cfg = self.cfg.clone();
        match input.field {
            Field::AddKey => {
                let mut keys = cfg.keys().unwrap_or_default();
                if !keys.contains(&value) {
                    keys.push(value);
                }
                write_keys(&cfg, &keys)?;
                self.health.clear();
            }
            Field::Import => {
                let n = import_keys(Path::new(&value), &cfg)?;
                self.health.clear();
                self.status = format!("Imported {n} keys. Source file kept.");
                return Ok(());
            }
            Field::RemoveKey(index) => {
                if value != "DELETE" {
                    bail!("Removal cancelled");
                }
                let mut keys = cfg.keys()?;
                if index >= keys.len() {
                    bail!("Keys changed; choose the key again");
                }
                keys.remove(index);
                write_keys(&cfg, &keys)?;
                self.health.clear();
                self.selected = 0;
            }
            Field::Shortcut => {
                if value.is_empty() {
                    bail!("Shortcut cannot be empty");
                }
                cfg.shortcut = value;
                config::portal_trigger(&cfg.shortcut)?;
            }
            Field::Microphone => cfg.microphone = (!value.is_empty()).then_some(value),
            Field::Chunk => {
                cfg.chunk_seconds = value.parse().context("Enter seconds as a number")?
            }
            Field::Maximum => {
                cfg.max_record_seconds = value.parse().context("Enter seconds as a number")?
            }
            Field::Retention => {
                cfg.retention_days = value.parse().context("Enter days as a number")?
            }
            Field::Storage => {
                cfg.max_storage_mb = value.parse().context("Enter MiB as a number")?
            }
            Field::Model => cfg.model = value,
            Field::LocalUrl => {
                Provider::Ollama.endpoint(&value)?;
                cfg.local_url = value;
            }
            Field::Language => {
                if value.len() > 8 || !value.chars().all(|c| c.is_ascii_alphabetic() || c == '-') {
                    bail!("Use an ISO language code, such as en or hi, or leave empty");
                }
                cfg.language = value;
            }
        }
        if !(10..=120).contains(&cfg.chunk_seconds)
            || !(10..=7200).contains(&cfg.max_record_seconds)
            || !(15..=365).contains(&cfg.retention_days)
            || !(32..=4096).contains(&cfg.max_storage_mb)
        {
            bail!(
                "Outside allowed range: chunks 10–120s; recording 10–7200s; retention 15–365 days; storage 32–4096 MiB"
            );
        }
        cfg.validate()?;
        save(&cfg)?;
        self.cfg = cfg;
        self.status = "Saved. Restart Blab to apply shortcut/microphone changes.".into();
        Ok(())
    }
}
fn tui(cfg: Config, onboarding: bool, recordings: bool) -> Result<()> {
    let mut terminal = ratatui::init();
    execute!(io::stdout(), EnableBracketedPaste)?;
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = execute!(io::stdout(), DisableBracketedPaste);
            ratatui::restore();
        }
    }
    let _restore = Restore;
    let mut app = App {
        cfg,
        page: Page::Home,
        selected: 0,
        input: None,
        status: "Clipboard first. Automatic paste when available. Your text stays saved.".into(),
        report: vec![],
        health: vec![],
        sessions: vec![],
        busy: false,
        history: vec![],
        onboarding_step: 0,
        install_command: None,
        recording: None,
        checks_skipped: false,
    };
    if onboarding || !app.cfg.setup_complete {
        app.page = Page::Onboarding;
        app.status = "Welcome. A shortcut, a key, and you're ready to speak.".into();
    }
    if recordings {
        app.page = Page::Recovery;
        app.sessions = worker::sessions()?;
        app.status =
            "Your thoughts have a safety net. Choose a take, then Retry transcription.".into();
    }
    let (tx, rx) = mpsc::channel();
    let mut redraw = true;
    let mut last_size = terminal.size()?;
    loop {
        let size = terminal.size()?;
        if size != last_size {
            last_size = size;
            redraw = true;
        }
        while let Ok(task) = rx.try_recv() {
            redraw = true;
            match task {
                Task::Report(lines) => {
                    app.busy = false;
                    app.install_command = suggested_install(&lines);
                    app.report = lines;
                    app.go(Page::Report);
                    app.status = "Finished. Left arrow or Esc goes back.".into();
                }
                Task::Checks(lines) => {
                    app.busy = false;
                    if app.page == Page::Onboarding && !has_issues(&lines) {
                        app.onboarding_step = 1;
                        app.status = "Desktop checked. Time to claim your shortcut.".into();
                    } else {
                        app.install_command = suggested_install(&lines);
                        app.report = lines;
                        app.go(Page::Report);
                        app.status =
                            "Check complete. Installed does not always mean reachable.".into();
                    }
                }
            }
        }
        if redraw {
            ui::draw(&mut terminal, &mut app)?;
            redraw = false;
        }
        // Idle TUI blocks on terminal events. Only an explicit task needs result polling.
        if app.busy && !event::poll(Duration::from_millis(100))? {
            continue;
        }
        let event = event::read()?;
        redraw = true;
        if let Event::Paste(text) = &event {
            if let Some(input) = app.input.as_mut() {
                for ch in text
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(4096 - input.value.len().min(4096))
                {
                    input.value.insert(input.cursor, ch);
                    input.cursor += ch.len_utf8();
                }
            }
            continue;
        }
        let Event::Key(key) = event else {
            continue;
        };
        if key.kind == KeyEventKind::Release {
            continue;
        }
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            break;
        }
        let size = terminal.size()?;
        if size.width < 80 || size.height < 24 {
            if key.code == KeyCode::Char('q') {
                break;
            }
            continue;
        }
        if let Some(mut input) = app.input.take() {
            match key.code {
                KeyCode::Esc => {}
                KeyCode::Enter => {
                    match app.submit(input) {
                        Err(error) => app.status = error.to_string(),
                        Ok(()) => {
                            if app.page == Page::Onboarding {
                                app.onboarding_step += 1;
                                if app.onboarding_step == 4 {
                                    app.selected = usize::from(app.cfg.auto_paste);
                                }
                            }
                        }
                    }
                    continue;
                }
                KeyCode::Left => {
                    input.cursor = input.value[..input.cursor]
                        .char_indices()
                        .next_back()
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                    app.input = Some(input);
                }
                KeyCode::Right => {
                    if let Some(ch) = input.value[input.cursor..].chars().next() {
                        input.cursor += ch.len_utf8();
                    }
                    app.input = Some(input);
                }
                KeyCode::Home => {
                    input.cursor = 0;
                    app.input = Some(input);
                }
                KeyCode::End => {
                    input.cursor = input.value.len();
                    app.input = Some(input);
                }
                KeyCode::Backspace => {
                    let previous = input.value[..input.cursor]
                        .char_indices()
                        .next_back()
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                    input.value.replace_range(previous..input.cursor, "");
                    input.cursor = previous;
                    app.input = Some(input);
                }
                KeyCode::Delete => {
                    if let Some(ch) = input.value[input.cursor..].chars().next() {
                        input
                            .value
                            .replace_range(input.cursor..input.cursor + ch.len_utf8(), "");
                    }
                    app.input = Some(input);
                }
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    input.value.clear();
                    input.cursor = 0;
                    app.input = Some(input);
                }
                KeyCode::Char(ch) if !ch.is_control() && input.value.len() < 4096 => {
                    input.value.insert(input.cursor, ch);
                    input.cursor += ch.len_utf8();
                    app.input = Some(input);
                }
                _ => {
                    app.input = Some(input);
                }
            }
            continue;
        }
        if key.code == KeyCode::Char('s')
            && !app.busy
            && ((app.page == Page::Onboarding && app.onboarding_step == 3)
                || (app.page == Page::Report && has_issues(&app.report))
                || (app.page == Page::Onboarding && app.onboarding_step == 0))
        {
            if app.page == Page::Onboarding && app.onboarding_step == 3 {
                app.onboarding_step = 4;
                app.selected = usize::from(app.cfg.auto_paste);
                app.status =
                    "Key skipped. No key, no transcription. Add one whenever you're ready.".into();
            } else {
                app.skip_checks();
            }
            continue;
        }
        if key.code == KeyCode::Char('c') && app.page == Page::Report {
            if let Some(command) = &app.install_command {
                match crate::desktop::clipboard(command) {
                    Ok(()) => break,
                    Err(_) => app.status =
                        "Clipboard unavailable. q exits and prints the command for manual copying."
                            .into(),
                }
            }
            continue;
        }
        match key.code {
            KeyCode::Char('q') if !app.busy => break,
            KeyCode::Esc | KeyCode::Left => app.back(),
            KeyCode::Down | KeyCode::Char('j') => {
                app.selected = (app.selected + 1).min(app.rows().len().saturating_sub(1))
            }
            KeyCode::Up | KeyCode::Char('k') => app.selected = app.selected.saturating_sub(1),
            _ => {
                let code = if key.code == KeyCode::Right {
                    KeyCode::Enter
                } else {
                    key.code
                };
                if let Err(error) = action(&mut app, code, &tx) {
                    app.status = error.to_string();
                }
            }
        }
    }
    save(&app.cfg)?;
    drop(_restore);
    if let Some(command) = &app.install_command {
        println!(
            "Suggested install command: review it for your distribution and version.\n\n{command}\n\nAfter installing, run: blab setup"
        );
    }
    Ok(())
}
fn action(app: &mut App, key: KeyCode, tx: &mpsc::Sender<Task>) -> Result<()> {
    if app.busy {
        app.status = "Task is still running. You can navigate while it finishes.".into();
        return Ok(());
    }
    if key == KeyCode::Char('p') && app.page != Page::Privacy {
        app.go(Page::Privacy);
        return Ok(());
    }
    match app.page {
        Page::Onboarding if key == KeyCode::Enter => match app.onboarding_step {
            0 => {
                check_desktop(app, tx);
            }
            1 => app.input(
                Field::Shortcut,
                "Choose your HOLD shortcut (for example Meta+Space)",
                app.cfg.shortcut.clone(),
                false,
            ),
            2 => {
                app.go(Page::Providers);
                app.selected = Provider::ALL
                    .iter()
                    .position(|provider| *provider == app.cfg.provider)
                    .unwrap_or(0);
            }
            3 => {
                if !app.cfg.provider.needs_key() {
                    app.input(
                        Field::Model,
                        "Audio model installed on your Ollama server",
                        app.cfg.model.clone(),
                        false,
                    );
                } else if app.cfg.keys().is_ok() {
                    app.onboarding_step = 4;
                    app.selected = usize::from(app.cfg.auto_paste);
                } else {
                    app.input(
                        Field::AddKey,
                        &format!("Add {} API key (hidden)", app.cfg.provider.name()),
                        String::new(),
                        true,
                    );
                }
            }
            4 => {
                app.cfg.auto_paste = app.selected == 1;
                save(&app.cfg)?;
                app.onboarding_step = 5;
                app.selected = 0;
            }
            _ => {
                app.cfg.setup_complete = true;
                save(&app.cfg)?;
                app.history.clear();
                app.page = Page::Home;
                app.selected = 4;
                action(app, KeyCode::Enter, tx)?;
            }
        },
        Page::Home if key == KeyCode::Enter => match app.selected {
            0 => app.go(Page::Pool),
            1 => app.go(Page::Settings),
            2 => {
                app.sessions = worker::sessions()?;
                app.go(Page::Recovery);
            }
            3 => {
                check_desktop(app, tx);
            }
            4 | 5 => {
                let start = app.selected == 4;
                if start {
                    save(&app.cfg)?;
                }
                let tx = tx.clone();
                let skip_checks = app.checks_skipped;
                let cfg = app.cfg.clone();
                app.busy = true;
                app.status = if start {
                    "Starting listener. Your desktop may ask to approve the shortcut."
                } else {
                    "Stopping listener…"
                }
                .into();
                std::thread::spawn(move || {
                    if start && !skip_checks {
                        let checks = doctor_lines();
                        if has_issues(&checks) {
                            let _ = tx.send(Task::Report(checks));
                            return;
                        }
                    }
                    let lines = match crate::desktop::service(start, &cfg) {
                        Ok(lines) => lines,
                        Err(error) => vec![format!("Service action failed: {error:#}")],
                    };
                    let _ = tx.send(Task::Report(lines));
                });
            }
            6 => app.go(Page::Privacy),
            _ => {}
        },
        Page::Pool => match key {
            KeyCode::Char('a') => app.input(
                Field::AddKey,
                &format!("Add {} API key (hidden)", app.cfg.provider.name()),
                String::new(),
                true,
            ),
            KeyCode::Char('i') => app.input(
                Field::Import,
                "Import env file: replaces the saved keys; source kept",
                String::new(),
                false,
            ),
            KeyCode::Char('d') if app.cfg.keys().is_ok_and(|v| app.selected < v.len()) => app
                .input(
                    Field::RemoveKey(app.selected),
                    "Type DELETE to remove selected key",
                    String::new(),
                    false,
                ),
            KeyCode::Char('r') => {
                let _ = fs::remove_file(config::state_dir().join(app.cfg.provider.state_file()));
                app.status = "Cleared saved cooldown/rejection state.".into();
            }
            KeyCode::Char('h') => {
                let cfg = app.cfg.clone();
                let tx = tx.clone();
                app.busy = true;
                app.status = "Checking every key. Full keys are never displayed.".into();
                std::thread::spawn(move || {
                    let lines = match Pool::new(&cfg) {
                        Ok(pool) => pool.health(&cfg.model),
                        Err(e) => vec![e.to_string()],
                    };
                    let _ = tx.send(Task::Report(lines));
                });
            }
            _ => {}
        },
        Page::Providers if key == KeyCode::Enter => {
            app.cfg.provider = Provider::ALL[app.selected.min(3)];
            app.cfg.model = app.cfg.provider.default_model().into();
            if app.cfg.provider == Provider::Sarvam {
                app.cfg.chunk_seconds = app.cfg.chunk_seconds.min(25);
            }
            save(&app.cfg)?;
            app.health.clear();
            app.back();
            if app.page == Page::Onboarding {
                app.onboarding_step = 3;
            }
            app.status = format!(
                "{} selected. Restart the listener after changing providers.",
                app.cfg.provider.name()
            );
        }
        Page::Adapters if key == KeyCode::Enter => {
            use crate::platform::{Capture, Clipboard, Shortcut, Startup};
            let mut plan = app.cfg.plan();
            match app.selected {
                0 => {
                    plan.audio = match plan.audio {
                        Capture::PipeWire => Capture::PulseAudio,
                        Capture::PulseAudio => Capture::Alsa,
                        Capture::Alsa => Capture::PipeWire,
                    }
                }
                1 => {
                    plan.clipboard = match plan.clipboard {
                        Clipboard::Wayland => Clipboard::Xclip,
                        Clipboard::Xclip => Clipboard::Xsel,
                        Clipboard::Xsel => Clipboard::Wayland,
                    }
                }
                2 => {
                    plan.shortcut = match plan.shortcut {
                        Shortcut::Portal => Shortcut::X11,
                        Shortcut::X11 => Shortcut::External,
                        Shortcut::External => Shortcut::Portal,
                    }
                }
                3 => {
                    plan.startup = if plan.startup == Startup::Systemd {
                        Startup::Autostart
                    } else {
                        Startup::Systemd
                    }
                }
                _ => plan = crate::platform::detect(),
            }
            app.cfg.platform = Some(plan);
            save(&app.cfg)?;
            app.status = "Adapter saved. Restart Blab to apply. Enter cycles a choice.".into();
        }
        Page::Settings if key == KeyCode::Enter => {
            if app.selected == 12 || app.selected == 13 {
                if app.selected == 12 {
                    app.cfg.feedback = app.cfg.feedback.next();
                } else {
                    app.cfg.tray_icon = !app.cfg.tray_icon;
                }
                save(&app.cfg)?;
                app.status = "Saved. Restart the listener to apply feedback settings.".into();
                return Ok(());
            }
            if app.selected == 11 {
                app.go(Page::Adapters);
                return Ok(());
            }
            if app.selected == 7 {
                app.go(Page::Providers);
                app.selected = Provider::ALL
                    .iter()
                    .position(|provider| *provider == app.cfg.provider)
                    .unwrap_or(0);
                return Ok(());
            }
            if app.selected == 9 {
                app.cfg.auto_paste = !app.cfg.auto_paste;
                save(&app.cfg)?;
                app.status = "Saved. Restart the listener to apply paste permissions.".into();
                return Ok(());
            }
            let c = &app.cfg;
            let (field, label, value) = match app.selected {
                0 => (
                    Field::Shortcut,
                    "Hold shortcut (for example Meta+Space)",
                    c.shortcut.clone(),
                ),
                1 => (
                    Field::Microphone,
                    "Capture device / source (empty = system default)",
                    c.microphone.clone().unwrap_or_default(),
                ),
                2 => (
                    Field::Chunk,
                    "Chunk seconds · 10–120",
                    c.chunk_seconds.to_string(),
                ),
                3 => (
                    Field::Maximum,
                    "Maximum recording seconds · 10–7200",
                    c.max_record_seconds.to_string(),
                ),
                4 => (
                    Field::Retention,
                    "Audio/transcript retention days · 15–365",
                    c.retention_days.to_string(),
                ),
                5 => (
                    Field::Storage,
                    "Recording storage cap in MiB · 32–4096",
                    c.max_storage_mb.to_string(),
                ),
                8 => (Field::Model, "Transcription model", c.model.clone()),
                10 => (
                    Field::LocalUrl,
                    "Ollama endpoint (local HTTP or remote HTTPS)",
                    c.local_url.clone(),
                ),
                _ => (
                    Field::Language,
                    "ISO language code (empty = automatic)",
                    c.language.clone(),
                ),
            };
            app.input(field, label, value, false);
        }
        Page::Recovery if key == KeyCode::Enter => {
            if let Some(path) = app.sessions.get(app.selected).cloned() {
                app.recording = Some(path);
                app.go(Page::Recording);
                app.status =
                    "Audio stays saved for the retention period, even after a successful retry."
                        .into();
            }
        }
        Page::Recording if key == KeyCode::Enter => {
            let path = app.recording.clone().context("Choose a recording first")?;
            if app.selected == 2 {
                if !Command::new("xdg-open").arg(&path).status()?.success() {
                    bail!("Could not open {}", path.display());
                }
                return Ok(());
            }
            let retry = app.selected == 0;
            if retry && !store::has_audio(&path) {
                bail!(
                    "No audio retained for this take. You can still copy an existing transcript."
                );
            }
            let tx = tx.clone();
            app.busy = true;
            app.status = if retry {
                "Retrying your saved audio. Hang tight, yaar."
            } else {
                "Copying saved text…"
            }
            .into();
            std::thread::spawn(move || {
                let result = if retry {
                    worker::retry(&path)
                } else {
                    fs::read_to_string(path.join("transcript.txt"))
                        .context("No completed transcript yet; choose Retry transcription")
                        .and_then(|text| crate::desktop::clipboard(&text))
                };
                let lines = vec![match result {
                    Ok(()) if retry && !path.join("transcript.txt").exists() => {
                        "No speech found. The clipboard was kept, and your audio is still saved."
                            .into()
                    }
                    Ok(()) => "Transcript ready and copied. Your saved audio is still here.".into(),
                    Err(error) => format!(
                        "Couldn't finish: {error:#}. Saved files are kept. You can retry again."
                    ),
                }];
                let _ = tx.send(Task::Report(lines));
            });
        }
        _ => {}
    }
    Ok(())
}
fn check_desktop(app: &mut App, tx: &mpsc::Sender<Task>) {
    let tx = tx.clone();
    app.busy = true;
    app.status = "Checking this desktop. No microphone recording is started.".into();
    std::thread::spawn(move || {
        let _ = tx.send(Task::Checks(doctor_lines()));
    });
}
fn recording_age(created: u64) -> String {
    let seconds = store::now().saturating_sub(created);
    match seconds {
        0..60 => "just now".into(),
        60..3600 => format!("{}m ago", seconds / 60),
        3600..86400 => format!("{}h ago", seconds / 3600),
        _ => format!("{}d ago", seconds / 86400),
    }
}
fn has_issues(lines: &[String]) -> bool {
    lines.iter().any(|line| {
        line.starts_with("MISSING") || line.starts_with("CHECK") || line.starts_with("ACTION")
    })
}
/// Setup only: package hints never run a shell or install anything.
fn suggested_install(lines: &[String]) -> Option<String> {
    let release = fs::read_to_string("/etc/os-release").ok()?;
    install_for(&release, lines)
}
fn install_for(release: &str, lines: &[String]) -> Option<String> {
    let tools: Vec<_> = [
        "pw-record",
        "parec",
        "arecord",
        "wl-copy",
        "xclip",
        "xsel",
        "notify-send",
        "wpctl",
        "KDE portal backend",
    ]
    .into_iter()
    .filter(|tool| {
        lines
            .iter()
            .any(|line| line.starts_with("MISSING") && line.contains(tool))
    })
    .collect();
    crate::platform::install_hint(release, &tools)
}
fn check_shortcuts_portal() -> std::result::Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    runtime.block_on(async {
        tokio::time::timeout(Duration::from_secs(3), async {
            // ashpd::new() caches its connection globally. This short-lived runtime
            // must own a fresh connection, including on the second setup check.
            let connection = ashpd::zbus::Connection::session()
                .await
                .map_err(|e| e.to_string())?;
            let result = ashpd::desktop::global_shortcuts::GlobalShortcuts::with_connection(
                connection.clone(),
            )
            .await
            .map(|_| ())
            .map_err(|e| e.to_string());
            let _ = connection.close().await;
            result
        })
        .await
        .map_err(|_| "The portal check timed out".to_string())?
    })
}
fn kde_backend_installed() -> bool {
    let mut dirs: Vec<_> = std::env::var_os("XDG_DATA_DIRS")
        .map(|value| std::env::split_paths(&value).collect())
        .unwrap_or_default();
    dirs.extend([
        PathBuf::from("/usr/local/share"),
        PathBuf::from("/usr/share"),
    ]);
    dirs.into_iter()
        .any(|path| path.join("xdg-desktop-portal/portals/kde.portal").is_file())
}
fn portal_lines(
    result: std::result::Result<(), String>,
    installed: bool,
    kde: bool,
) -> Vec<String> {
    match result {
        Ok(()) => vec!["OK  Global Shortcuts portal".into()],
        Err(error) => {
            let mut lines = vec![format!("CHECK  Global Shortcuts portal: {error}")];
            if installed {
                lines.push(
                    "INFO  KDE portal backend is installed; reinstalling is not required.".into(),
                );
                lines.push("INFO  Run this check again. If it persists, check the desktop session or log out and back in.".into());
            } else if kde {
                lines.push("MISSING  KDE portal backend".into());
                lines.push("INFO  After installing a portal backend, log out and back in.".into());
            } else {
                lines.push(
                    "INFO  Check the Global Shortcuts portal backend for your desktop session."
                        .into(),
                );
            }
            lines
        }
    }
}
fn doctor_lines() -> Vec<String> {
    let cfg = match Config::load() {
        Ok(cfg) => cfg,
        Err(error) => return vec![format!("CHECK  Configuration: {error:#}")],
    };
    let plan = cfg.platform.unwrap_or_else(crate::platform::detect);
    let mut lines = vec![];
    for tool in [plan.audio_tool(), plan.clipboard_tool(), "notify-send"] {
        lines.push(format!(
            "{}  {tool}",
            if crate::platform::available(tool) {
                "OK"
            } else {
                "MISSING"
            }
        ));
    }
    match plan.shortcut {
        crate::platform::Shortcut::Portal => {
            lines.extend(portal_lines(check_shortcuts_portal(), kde_backend_installed(), std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|desktop| desktop.split(':').any(|name| name.eq_ignore_ascii_case("KDE")))));
        }
        crate::platform::Shortcut::X11 => lines.push(if std::env::var_os("DISPLAY").is_some() { "OK  X11 shortcut adapter" } else { "CHECK  X11 display unavailable; rerun setup in your desktop session" }.into()),
        crate::platform::Shortcut::External => lines.push("ACTION  Bind press to blab start, release to blab stop. See docs/PLATFORMS.md; s continues after you add the bindings.".into()),
    }
    if plan.audio == crate::platform::Capture::PipeWire
        && crate::platform::available("wpctl")
        && let Ok(result) = Command::new("wpctl")
            .args(["get-volume", "@DEFAULT_AUDIO_SOURCE@"])
            .output()
    {
        lines.push(if result.status.success() {
            format!(
                "OK  microphone · {}",
                String::from_utf8_lossy(&result.stdout).trim()
            )
        } else {
            "CHECK  default microphone unavailable; select a capture target in Settings".into()
        });
    }
    lines.push(format!("INFO  Startup: {:?}", plan.startup));
    if cfg.feedback == crate::feedback::Mode::Sounds {
        let tool = crate::feedback::playback_tool(plan.audio);
        lines.push(format!(
            "{}  {tool}",
            if crate::platform::available(tool) {
                "OK"
            } else {
                "MISSING"
            }
        ));
    }
    lines.push(format!(
        "INFO  Feedback: {}; tray {}",
        cfg.feedback.label(),
        if cfg.tray_icon {
            "on (requires a tray host)"
        } else {
            "off"
        }
    ));
    lines.push(
        if cfg.auto_paste {
            "INFO  Automatic paste enabled; desktop keyboard permission may be requested"
        } else {
            "INFO  Copy only; no keyboard-control session"
        }
        .into(),
    );
    if let Some(command) = suggested_install(&lines) {
        lines.push("Suggested install command: review for your distribution and version.".into());
        lines.push(command);
    }
    lines
}

fn save(cfg: &Config) -> Result<()> {
    cfg.save()
}

pub fn import_keys(path: &Path, cfg: &Config) -> Result<usize> {
    if fs::metadata(path)?.len() > 1024 * 1024 {
        bail!("Key import file exceeds 1 MiB; choose a small env file");
    }
    let content = fs::read_to_string(path).context("Cannot read key import file")?;
    let mut keys: Vec<_> = config::parse_keys(&content)
        .into_iter()
        .filter(|(name, _)| cfg.provider.matches_key(name))
        .collect();
    // The supplied Desktop/.env labels a Groq-format key GROK_API_KEY.
    // Accept that known spelling only when the value actually has Groq's prefix.
    if keys.is_empty() && cfg.provider == Provider::Groq {
        for line in content.lines() {
            if let Some((name, value)) = line.split_once('=') {
                let value = value.trim().trim_matches(['\'', '"']);
                if name.trim() == "GROK_API_KEY" && value.starts_with("gsk_") {
                    keys.push(("GROQ_API_KEY".into(), value.into()));
                }
            }
        }
    }
    if keys.is_empty() {
        bail!("No {} entries found", cfg.provider.key_name());
    }
    let mut values: Vec<String> = keys.into_iter().map(|(_, v)| v).collect();
    values.sort();
    values.dedup();
    write_keys(cfg, &values)?;
    Ok(values.len())
}
fn merge_keys(cfg: &Config, existing: &str, values: &[String]) -> Result<String> {
    if values.iter().any(|value| {
        !(8..=1024).contains(&value.len())
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_graphic() && !b"\"'\\".contains(&byte))
            || (cfg.provider == Provider::Groq && !value.starts_with("gsk_"))
    }) {
        bail!(
            "Enter a valid {} API key, without spaces or quotes",
            cfg.provider.name()
        );
    }
    let mut text = existing
        .lines()
        .filter(|line| {
            !line
                .trim()
                .strip_prefix("export ")
                .unwrap_or(line.trim())
                .split_once('=')
                .is_some_and(|(name, _)| cfg.provider.matches_key(name.trim()))
        })
        .map(|line| format!("{line}\n"))
        .collect::<String>();
    for (index, value) in values.iter().enumerate() {
        text.push_str(&format!(
            "{}_{}={}\n",
            cfg.provider.key_name(),
            index + 1,
            value
        ));
    }
    Ok(text)
}
fn write_keys(cfg: &Config, values: &[String]) -> Result<()> {
    let existing = fs::read_to_string(&cfg.key_file).unwrap_or_default();
    let text = merge_keys(cfg, &existing, values)?;
    store::private_dir(cfg.key_file.parent().context("key_file has no parent")?)?;
    store::atomic(&cfg.key_file, text.as_bytes())?;
    let _ = fs::remove_file(config::state_dir().join(cfg.provider.state_file()));
    Ok(())
}
pub fn run(args: &[String], onboarding: bool) -> Result<()> {
    let mut cfg = Config::load()?;
    if cfg.platform.is_none() || onboarding || !cfg.setup_complete {
        cfg.platform = Some(crate::platform::detect());
        cfg.save()?;
    }
    store::private_dir(&config::state_dir())?;
    store::private_dir(&config::config_dir())?;
    if args.first().is_some_and(|s| s == "--install") {
        doctor()?;
        crate::desktop::install()?;
        println!("Installed Blab desktop launcher, icon, and user service.");
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "--import-keys") {
        let path = PathBuf::from(
            args.get(1)
                .context("Usage: blab setup --import-keys FILE")?,
        );
        let count = import_keys(&path, &cfg)?;
        save(&cfg)?;
        println!(
            "Imported {count} key(s) into {} (mode 0600). Source kept.",
            cfg.key_file.display()
        );
        return Ok(());
    }
    if !io::stdin().is_terminal() {
        bail!("Run blab setup in a terminal");
    }
    save(&cfg)?;
    tui(
        cfg,
        onboarding,
        args.first().is_some_and(|s| s == "--recordings"),
    )
}

pub fn doctor() -> Result<()> {
    let checks = doctor_lines();
    for line in &checks {
        println!("{line}");
    }
    if has_issues(&checks) {
        bail!(
            "Desktop prerequisites need attention. Run blab setup for guidance; no packages were installed."
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_one_providers_keys_preserves_the_others_and_allows_removal() {
        let cfg = Config::default();
        let original = "OPENAI_API_KEY=sk-original\nSARVAM_API_KEY=sarvam-original\nGROQ_API_KEY=gsk_original\n";
        let saved = merge_keys(&cfg, original, &["gsk_replacement".into()]).unwrap();
        assert!(saved.contains("OPENAI_API_KEY=sk-original"));
        assert!(saved.contains("SARVAM_API_KEY=sarvam-original"));
        assert!(!saved.contains("gsk_original"));
        assert!(
            !merge_keys(&cfg, &saved, &[])
                .unwrap()
                .contains("GROQ_API_KEY")
        );
    }
    #[test]
    fn install_hints_only_name_missing_packages() {
        let missing = vec![
            "MISSING  wl-copy".into(),
            "OK  pw-record".into(),
            "MISSING  notify-send".into(),
        ];
        assert_eq!(
            install_for("ID=fedora\n", &missing).as_deref(),
            Some("sudo dnf install wl-clipboard libnotify")
        );
        assert_eq!(
            install_for("ID=endeavouros\nID_LIKE=\"arch\"\n", &missing).as_deref(),
            Some("sudo pacman -S --needed wl-clipboard libnotify")
        );
        assert!(install_for("ID=unknown\n", &missing).is_none());
        assert!(install_for("ID=fedora\n", &["CHECK microphone not available".into()]).is_none());
        assert!(!has_issues(&[
            "OK microphone".into(),
            "Suggested install command".into()
        ]));
    }
    #[test]
    #[ignore = "requires a working Global Shortcuts portal in the current desktop session"]
    fn repeated_portal_checks_keep_working_in_one_process() {
        for attempt in 1..=3 {
            assert_eq!(
                check_shortcuts_portal(),
                Ok(()),
                "Portal check {attempt} failed"
            );
        }
    }
    #[test]
    fn installed_portal_connection_failures_never_suggest_reinstalling_the_package() {
        let lines = portal_lines(Err("connection timed out".into()), true, true);
        assert!(has_issues(&lines));
        assert!(lines.iter().all(|line| !line.starts_with("MISSING")));
        assert!(install_for("ID=fedora\n", &lines).is_none());
        let missing = portal_lines(Err("interface unavailable".into()), false, true);
        assert_eq!(
            install_for("ID=fedora\n", &missing).as_deref(),
            Some("sudo dnf install xdg-desktop-portal-kde")
        );
        assert!(!has_issues(&portal_lines(Ok(()), true, true)));
    }
}
