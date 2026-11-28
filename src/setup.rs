// SPDX-License-Identifier: GPL-3.0-only
use crate::{
    config::{self, Config},
    groq::Pool,
    store, worker,
};
use anyhow::{Context, Result, bail};
use crossterm::{
    event::{
        self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEventKind,
        KeyModifiers,
    },
    execute,
};
use ratatui::{
    DefaultTerminal,
    layout::{Constraint, Layout, Rect},
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap},
};
use std::{
    fs,
    io::{self, IsTerminal},
    path::{Path, PathBuf},
    process::Command,
};
use std::{sync::mpsc, time::Duration};

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Onboarding,
    Home,
    Pool,
    Settings,
    Recovery,
    Recording,
    Report,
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
            Page::Onboarding => vec![],
            Page::Home => vec![
                "API keys                  Add / remove / import / health".into(),
                "Settings                  Shortcut / microphone / limits".into(),
                "Recordings                Recover pending audio / copy text".into(),
                "Check setup               Desktop and microphone checks".into(),
                "Start / restart Blab       Enable listener at desktop login".into(),
                "Stop Blab                  Disable background listener".into(),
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
    let initial_checks = doctor_lines();
    let initial_issue = has_issues(&initial_checks);
    let mut app = App {
        cfg,
        page: Page::Home,
        selected: 0,
        input: None,
        status: "Clipboard first. Automatic paste when available. Your text stays saved.".into(),
        report: initial_checks,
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
    if initial_issue {
        app.install_command = suggested_install(&app.report);
        app.status =
            "Some prerequisites need attention. Open Check setup before starting Blab.".into();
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
            }
        }
        if redraw {
            draw(&mut terminal, &mut app)?;
            redraw = false;
        }
        // This timer runs only while setup is open. The background listener has no polling loop.
        if !event::poll(Duration::from_millis(if app.busy { 100 } else { 1000 }))? {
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
            && ((app.page == Page::Report && has_issues(&app.report))
                || (app.page == Page::Onboarding && app.onboarding_step == 0))
        {
            app.skip_checks();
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
    match app.page {
        Page::Onboarding if key == KeyCode::Enter => match app.onboarding_step {
            0 => {
                let checks = doctor_lines();
                if has_issues(&checks) {
                    app.install_command = suggested_install(&checks);
                    app.report = checks;
                    app.go(Page::Report);
                } else {
                    app.onboarding_step = 1;
                }
            }
            1 => app.input(
                Field::Shortcut,
                "Choose your HOLD shortcut (for example Meta+Space)",
                app.cfg.shortcut.clone(),
                false,
            ),
            2 => {
                if app.cfg.keys().is_ok() {
                    app.onboarding_step = 3;
                } else {
                    app.input(
                        Field::AddKey,
                        "Add Groq API key (hidden)",
                        String::new(),
                        true,
                    );
                }
            }
            _ => {
                app.cfg.keys()?;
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
                app.report = doctor_lines();
                app.install_command = suggested_install(&app.report);
                app.go(Page::Report);
            }
            4 | 5 => {
                let start = app.selected == 4;
                if start {
                    app.cfg.keys()?;
                    save(&app.cfg)?;
                }
                let tx = tx.clone();
                let skip_checks = app.checks_skipped;
                app.busy = true;
                app.status = if start {
                    "Starting listener. Confirm KDE's shortcut dialog if shown."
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
                    if start && let Err(error) = crate::desktop::install() {
                        let _ = tx.send(Task::Report(vec![format!("Setup failed: {error:#}")]));
                        return;
                    }
                    let args = if start {
                        vec!["--user", "enable", "blab.service"]
                    } else {
                        vec!["--user", "disable", "--now", "blab.service"]
                    };
                    let result = Command::new("systemctl").args(args).output();
                    let mut lines = match result {
                        Ok(r) => vec![if r.status.success() {
                            "Service settings updated.".into()
                        } else {
                            String::from_utf8_lossy(&r.stderr).into_owned()
                        }],
                        Err(e) => vec![e.to_string()],
                    };
                    if start {
                        match Command::new("systemctl")
                            .args(["--user", "restart", "blab.service"])
                            .output()
                        {
                            Ok(r) if r.status.success() => {
                                lines.push("Listener started. Hold Meta+Space to record.".into())
                            }
                            Ok(r) => lines.push(String::from_utf8_lossy(&r.stderr).into_owned()),
                            Err(e) => lines.push(e.to_string()),
                        }
                    }
                    let _ = tx.send(Task::Report(lines));
                });
            }
            _ => {}
        },
        Page::Pool => match key {
            KeyCode::Char('a') => app.input(
                Field::AddKey,
                "Add Groq API key (hidden)",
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
                let _ = fs::remove_file(config::state_dir().join("pool.json"));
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
        Page::Settings if key == KeyCode::Enter => {
            let c = &app.cfg;
            let (field, label, value) = match app.selected {
                0 => (
                    Field::Shortcut,
                    "Hold shortcut (for example Meta+Space)",
                    c.shortcut.clone(),
                ),
                1 => (
                    Field::Microphone,
                    "PipeWire target node name (empty = default microphone)",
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
fn draw(terminal: &mut DefaultTerminal, app: &mut App) -> Result<()> {
    let accent = Color::Rgb(224, 122, 63);
    let muted = Color::Gray;
    terminal.draw(|frame| {
        let area = frame.area();
        if area.width < 80 || area.height < 24 {
            let text = format!("\nBlab needs a little elbow room.\n\nResize your terminal to at least 80 columns × 24 rows.\nCurrent size: {} × {}\n\nYour place is saved. q or Ctrl+C exits.", area.width, area.height);
            frame.render_widget(Paragraph::new(text).centered().wrap(Wrap {trim:false}).block(Block::bordered().title("Resize terminal")), area);
            return;
        }
        let areas = Layout::vertical([Constraint::Length(3), Constraint::Min(8), Constraint::Length(4)]).split(area);
        let header = Paragraph::new(Line::from(vec![
            Span::styled(" Blab ", Style::default().fg(accent).bold()),
            Span::styled("  Your mouth just got a keybinding.", Style::default().fg(muted)),
        ])).block(Block::default().borders(Borders::BOTTOM).border_style(Style::default().fg(Color::DarkGray)));
        frame.render_widget(header, areas[0]);
        if app.page == Page::Onboarding {
            let (title, detail, action) = match app.onboarding_step {
                0 => ("A keyboard for your voice", "Hold a shortcut. Say the thing. Release.\nBlab saves your words, copies them, and tries to paste.\n\nFirst, let's check this desktop. Then choose your shortcut\nand add a Groq API key. Audio is sent to Groq for transcription.", "Check this desktop".to_string()),
                1 => ("Make it your shortcut", "Choose a combination you can comfortably hold while speaking.\nKDE will ask you to approve it when the listener starts.", format!("Choose shortcut: {}", app.cfg.shortcut)),
                2 => ("Give your voice somewhere to go", "Blab uses Groq Whisper. Your API key stays in a private local file.\nYou can add, remove, or check keys later from the control center.", if app.cfg.keys().is_ok() {"Use saved API keys".into()} else {"Add a Groq API key".into()}),
                _ => ("You're ready to yap", "The tiny shortcut listener can start at login.\nThe microphone and transcription worker run only when needed.\n\nYour transcript is saved before clipboard delivery.\nIf automatic paste is unavailable, Ctrl+V is always your next move.", format!("Start Blab with {}", app.cfg.shortcut)),
            };
            let mut lines = vec![
                Line::from(format!("Step {} of 4", app.onboarding_step+1)).fg(muted),
                Line::from(""), Line::from(title).fg(accent).bold(), Line::from(""),
            ];
            lines.extend(detail.lines().map(Line::from));
            lines.push(Line::from(""));
            lines.push(Line::from(format!("→  {action}")).fg(accent));
            let block = Block::bordered().title(" Welcome to Blab ").border_style(Style::default().fg(Color::DarkGray));
            let inner = block.inner(areas[1]);
            frame.render_widget(block, areas[1]);
            frame.render_widget(Paragraph::new(lines).wrap(Wrap {trim:false}), Rect {x:inner.x+2, y:inner.y+1, width:inner.width.saturating_sub(4),height:inner.height.saturating_sub(2)});
        } else {
            let title = match app.page {
                Page::Home => " Control center ",
                Page::Pool => " API keys ",
                Page::Settings => " Settings ",
                Page::Recovery => " Saved recordings: choose a take ",
                Page::Recording => " Your saved take ",
                _ => " Results ",
            };
            let rows = app.rows();
            let empty = rows.is_empty();
            let items:Vec<_> = rows.into_iter().map(|row| {
                let color = if row.starts_with("OK") {Color::Green} else if row.starts_with("MISSING") || row.starts_with("CHECK") {Color::Yellow} else {Color::Reset};
                ListItem::new(row).style(Style::default().fg(color))
            }).collect();
            let list = List::new(items).block(Block::bordered().title(title).border_style(Style::default().fg(Color::DarkGray)))
                .highlight_style(Style::default().fg(accent).bold()).highlight_symbol(" › ");
            let mut state = ListState::default().with_selected((!empty).then_some(app.selected));
            frame.render_stateful_widget(list, areas[1], &mut state);
            if empty { frame.render_widget(Paragraph::new("No entries yet.").fg(muted), Rect {x:areas[1].x+3,y:areas[1].y+2,width:areas[1].width.saturating_sub(6),height:1}); }
        }
        let page_help = match app.page {
            Page::Pool => "a add · i import · d remove · h health · r reset cooldowns",
            Page::Settings => "→ or Enter edit · ← or Esc back",
            Page::Recovery => "↑ ↓ choose take · → or Enter open actions · ← or Esc back",
            Page::Recording => "↑ ↓ choose action · → or Enter run · ← or Esc back",
            Page::Report if app.install_command.is_some() => "s skip checks · c copy install command and exit · q exit",
            Page::Report if has_issues(&app.report) => "s skip checks · ← or Esc back",
            Page::Onboarding if app.onboarding_step==0 => "→ or Enter check desktop · s skip checks · ← or Esc back",
            Page::Onboarding => "→ or Enter continue · ← or Esc back",
            _ => "↑ ↓ choose · → or Enter open · ← or Esc back",
        };
        let footer = Paragraph::new(vec![
            Line::from(app.status.as_str()),
            Line::from(vec![Span::styled(page_help,Style::default().fg(muted)),Span::styled(" · q quit",Style::default().fg(Color::DarkGray))]),
        ]).wrap(Wrap{trim:false}).block(Block::default().borders(Borders::TOP).border_style(Style::default().fg(Color::DarkGray)));
        frame.render_widget(footer, areas[2]);
        if let Some(input) = &app.input {
            let width=area.width.saturating_sub(4).min(90);
            let popup=Rect{x:(area.width-width)/2,y:(area.height-8)/2,width,height:8};
            frame.render_widget(Clear,popup);
            let available=width.saturating_sub(5) as usize;
            let before = &input.value[..input.cursor];
            let skipped=before.chars().count().saturating_sub(available/2);
            let visible:String=input.value.chars().skip(skipped).take(available).map(|ch|if input.hidden {'•'}else{ch}).collect();
            let prefix:String=before.chars().skip(skipped).map(|ch|if input.hidden {'•'}else{ch}).collect();
            frame.render_widget(Paragraph::new(vec![Line::from(input.label.as_str()).fg(accent),Line::from(""),Line::from(visible),Line::from(""),Line::from("← → move cursor · Enter save · Esc cancel").fg(muted)])
                .block(Block::bordered().title(" Edit ").border_style(Style::default().fg(accent))),popup);
            let cursor=Line::from(prefix).width().min(available) as u16;
            frame.set_cursor_position((popup.x+1+cursor,popup.y+3));
        }
    })?;
    Ok(())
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
    lines
        .iter()
        .any(|line| line.starts_with("MISSING") || line.starts_with("CHECK"))
}
/// Setup only: package hints never run a shell or install anything.
fn suggested_install(lines: &[String]) -> Option<String> {
    let release = fs::read_to_string("/etc/os-release").ok()?;
    install_for(&release, lines)
}
fn install_for(release: &str, lines: &[String]) -> Option<String> {
    let ids: Vec<_> = release
        .lines()
        .filter_map(|l| l.split_once('='))
        .filter(|(k, _)| *k == "ID" || *k == "ID_LIKE")
        .flat_map(|(_, v)| v.trim_matches('"').split_whitespace())
        .collect();
    let missing = |tool: &str| {
        lines
            .iter()
            .any(|l| l.starts_with("MISSING") && l.contains(tool))
    };
    let fedora = ids.contains(&"fedora");
    let arch = ids.contains(&"arch");
    if !fedora && !arch {
        return None;
    }
    let mut packages = Vec::new();
    if missing("pw-record") {
        packages.push(if fedora {
            "pipewire-utils"
        } else {
            "pipewire-audio"
        });
    }
    if missing("wl-copy") {
        packages.push("wl-clipboard");
    }
    if missing("notify-send") {
        packages.push("libnotify");
    }
    if missing("wpctl") {
        packages.push("wireplumber");
    }
    if missing("KDE portal backend") {
        packages.push("xdg-desktop-portal-kde");
    }
    if packages.is_empty() {
        return None;
    }
    Some(format!(
        "{} {}",
        if fedora {
            "sudo dnf install"
        } else {
            "sudo pacman -S --needed"
        },
        packages.join(" ")
    ))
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
    let mut lines = vec![];
    for tool in ["pw-record", "wl-copy", "notify-send", "wpctl"] {
        let found = std::env::var_os("PATH")
            .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(tool).is_file()));
        lines.push(format!("{}  {tool}", if found { "OK" } else { "MISSING" }));
    }
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    lines.push(format!(
        "{}  Wayland session",
        if wayland { "OK" } else { "MISSING" }
    ));
    let mic = Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SOURCE@"])
        .output();
    lines.push(match mic {
        Ok(r) if r.status.success() => format!(
            "OK  microphone · {}",
            String::from_utf8_lossy(&r.stdout).trim()
        ),
        _ => "CHECK  microphone not available".into(),
    });
    let kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|desktop| {
        desktop
            .split(':')
            .any(|name| name.eq_ignore_ascii_case("KDE"))
    });
    lines.extend(portal_lines(
        check_shortcuts_portal(),
        kde_backend_installed(),
        kde,
    ));
    lines.push(match crate::desktop::control("paste-status").as_deref() {
        Ok("ready") => "OK  Automatic paste: desktop keyboard permission granted".into(),
        Ok("permission-pending") => {
            "INFO  Automatic paste is waiting for desktop keyboard permission".into()
        }
        Ok(reply) if reply.starts_with("permission-unavailable") => {
            format!("INFO  Automatic paste: {reply}. Clipboard delivery remains available")
        }
        _ => "INFO  Automatic paste permission is checked when the listener starts".into(),
    });
    if let Some(command) = suggested_install(&lines) {
        lines.push("Suggested install command: review for your distribution and version.".into());
        lines.push(command);
    }
    lines
}

fn save(cfg: &Config) -> Result<()> {
    store::private_dir(&config::config_dir())?;
    store::atomic(
        &config::config_dir().join("config.toml"),
        toml::to_string_pretty(cfg)?.as_bytes(),
    )
}
pub fn import_keys(path: &Path, cfg: &Config) -> Result<usize> {
    if fs::metadata(path)?.len() > 1024 * 1024 {
        bail!("Key import file exceeds 1 MiB; choose a small env file");
    }
    let content = fs::read_to_string(path).context("Cannot read key import file")?;
    let mut keys = config::parse_keys(&content);
    // The supplied Desktop/.env labels a Groq-format key GROK_API_KEY.
    // Accept that known spelling only when the value actually has Groq's prefix.
    if keys.is_empty() {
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
        bail!("No GROQ_API_KEY or numbered Groq keys found");
    }
    let mut values: Vec<String> = keys.into_iter().map(|(_, v)| v).collect();
    values.sort();
    values.dedup();
    write_keys(cfg, &values)?;
    Ok(values.len())
}
fn write_keys(cfg: &Config, values: &[String]) -> Result<()> {
    if values.iter().any(|v| {
        !v.starts_with("gsk_")
            || !(20..=512).contains(&v.len())
            || !v
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    }) {
        bail!("Use Groq API keys beginning with gsk_");
    }
    if values.is_empty() {
        bail!("Keep at least one saved key");
    }
    store::private_dir(cfg.key_file.parent().context("key_file has no parent")?)?;
    let text = values
        .iter()
        .enumerate()
        .map(|(i, v)| format!("GROQ_API_KEY_{}={}\n", i + 1, v))
        .collect::<String>();
    store::atomic(&cfg.key_file, text.as_bytes())?;
    // Explicit pool editing re-enables previously rejected keys for a fresh check.
    let _ = fs::remove_file(config::state_dir().join("pool.json"));
    Ok(())
}
pub fn run(args: &[String], onboarding: bool) -> Result<()> {
    let cfg = Config::load()?;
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
