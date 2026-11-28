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
    widgets::{
        Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap,
        canvas::{Canvas, Line as Stroke},
    },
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
    Home,
    Pool,
    Settings,
    Recovery,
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
}
struct App {
    logo: Option<ratatui_image::protocol::StatefulProtocol>,
    cfg: Config,
    page: Page,
    selected: usize,
    input: Option<Input>,
    status: String,
    report: Vec<String>,
    health: Vec<String>,
    sessions: Vec<PathBuf>,
    busy: bool,
}
enum Task {
    Report(Vec<String>),
}
impl App {
    fn input(&mut self, field: Field, label: &str, value: String, hidden: bool) {
        self.input = Some(Input {
            field,
            label: label.into(),
            value,
            hidden,
        });
    }
    fn rows(&self) -> Vec<String> {
        match self.page {
            Page::Home => vec![
                "API keys                  Add / remove / import / health".into(),
                "Settings                  Shortcut / microphone / limits".into(),
                "Recordings                Recover pending audio / copy text".into(),
                "Check setup               Desktop and microphone checks".into(),
                "Start / restart Balb       Enable listener at desktop login".into(),
                "Stop Balb                  Disable background listener".into(),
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
                .map(|p| {
                    let state: Option<store::SessionState> = fs::read(p.join("session.json"))
                        .ok()
                        .and_then(|b| serde_json::from_slice(&b).ok());
                    format!(
                        "{}   {}",
                        p.file_name().unwrap_or_default().to_string_lossy(),
                        state
                            .map(|s| s.status)
                            .unwrap_or_else(|| "interrupted".into())
                    )
                })
                .collect(),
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
                cfg.setup_complete = true;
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
            || !(1..=365).contains(&cfg.retention_days)
            || !(32..=4096).contains(&cfg.max_storage_mb)
        {
            bail!(
                "Outside allowed range: chunks 10–120s; recording 10–7200s; retention 1–365 days; storage 32–4096 MiB"
            );
        }
        save(&cfg)?;
        self.cfg = cfg;
        self.status = "Saved. Restart Balb to apply shortcut/microphone changes.".into();
        Ok(())
    }
}
fn tui(cfg: Config) -> Result<()> {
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
    let initial_issue = initial_checks.iter().any(|l| !l.starts_with("OK"));
    let mut app = App {
        logo: crate::brand::logo(),
        cfg,
        page: Page::Home,
        selected: 0,
        input: None,
        status: "Hold Meta+Space to speak. Release to copy. No automatic typing.".into(),
        report: initial_checks,
        health: vec![],
        sessions: vec![],
        busy: false,
    };
    if !app.cfg.setup_complete {
        app.input(
            Field::Shortcut,
            "Choose your HOLD shortcut (for example Meta+Space)",
            app.cfg.shortcut.clone(),
            false,
        );
        app.status = "First run: choose the shortcut you want to hold while speaking.".into();
    }
    if initial_issue {
        app.status =
            "Some prerequisites need attention. Open Check setup before starting Balb.".into();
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
                    app.report = lines;
                    app.page = Page::Report;
                    app.selected = 0;
                    app.status = "Finished. Esc returns to the main menu.".into();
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
                    input.value.push(ch);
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
                    if let Err(error) = app.submit(input) {
                        app.status = error.to_string();
                    }
                    continue;
                }
                KeyCode::Backspace => {
                    input.value.pop();
                    app.input = Some(input);
                }
                KeyCode::Char(ch) if !ch.is_control() && input.value.len() < 4096 => {
                    input.value.push(ch);
                    app.input = Some(input);
                }
                _ => {
                    app.input = Some(input);
                }
            }
            continue;
        }
        match key.code {
            KeyCode::Char('q') if !app.busy => break,
            KeyCode::Esc => {
                app.page = Page::Home;
                app.selected = 0;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                app.selected = (app.selected + 1).min(app.rows().len().saturating_sub(1))
            }
            KeyCode::Up | KeyCode::Char('k') => app.selected = app.selected.saturating_sub(1),
            _ => {
                if let Err(error) = action(&mut app, key.code, &tx) {
                    app.status = error.to_string();
                }
            }
        }
    }
    save(&app.cfg)?;
    Ok(())
}
fn action(app: &mut App, key: KeyCode, tx: &mpsc::Sender<Task>) -> Result<()> {
    if app.busy {
        app.status = "Task is still running. You can navigate while it finishes.".into();
        return Ok(());
    }
    match app.page {
        Page::Home if key == KeyCode::Enter => {
            match app.selected {
                0 => app.page = Page::Pool,
                1 => app.page = Page::Settings,
                2 => {
                    app.sessions = worker::sessions()?;
                    app.page = Page::Recovery;
                }
                3 => {
                    app.report = doctor_lines();
                    app.page = Page::Report;
                }
                4 | 5 => {
                    let start = app.selected == 4;
                    if start {
                        app.cfg.keys()?;
                        save(&app.cfg)?;
                    }
                    let tx = tx.clone();
                    app.busy = true;
                    app.status = if start {
                        "Starting listener. Confirm KDE's shortcut dialog if shown."
                    } else {
                        "Stopping listener…"
                    }
                    .into();
                    std::thread::spawn(move || {
                        if start {
                            let checks = doctor_lines();
                            if checks.iter().any(|l| !l.starts_with("OK")) {
                                let _ = tx.send(Task::Report(checks));
                                return;
                            }
                        }
                        if start && let Err(error) = crate::desktop::install() {
                            let _ = tx.send(Task::Report(vec![format!("Setup failed: {error:#}")]));
                            return;
                        }
                        let args = if start {
                            vec!["--user", "enable", "balb.service"]
                        } else {
                            vec!["--user", "disable", "--now", "balb.service"]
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
                                .args(["--user", "restart", "balb.service"])
                                .output()
                            {
                                Ok(r) if r.status.success() => lines
                                    .push("Listener started. Hold Meta+Space to record.".into()),
                                Ok(r) => {
                                    lines.push(String::from_utf8_lossy(&r.stderr).into_owned())
                                }
                                Err(e) => lines.push(e.to_string()),
                            }
                        }
                        let _ = tx.send(Task::Report(lines));
                    });
                }
                _ => {}
            }
            app.selected = 0;
        }
        Page::Pool => match key {
            KeyCode::Char('a') => app.input(
                Field::AddKey,
                "Add Groq API key (hidden)",
                String::new(),
                true,
            ),
            KeyCode::Char('i') => app.input(
                Field::Import,
                "Import env file — replaces the saved keys; source kept",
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
                    "Recording/transcript retention days · 1–365",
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
            let Some(path) = app.sessions.get(app.selected).cloned() else {
                return Ok(());
            };
            let tx = tx.clone();
            app.busy = true;
            app.status = "Recovering recording / copying saved transcript…".into();
            std::thread::spawn(move || {
                let result = (|| -> Result<()> {
                    if path.join("transcript.txt").exists() {
                        crate::desktop::clipboard(&fs::read_to_string(path.join("transcript.txt"))?)
                    } else {
                        worker::retry(&path)
                    }
                })();
                let lines = vec![match result {
                    Ok(()) => "Transcript copied to clipboard.".into(),
                    Err(e) => format!("Recovery: {e:#}"),
                }];
                let _ = tx.send(Task::Report(lines));
            });
        }
        _ => {}
    }
    Ok(())
}
fn draw(terminal: &mut DefaultTerminal, app: &mut App) -> Result<()> {
    terminal.draw(|frame| {
        let area=frame.area();
        if area.width<80||area.height<24 {
            let text=format!("\nBalb needs a little elbow room.\n\nResize your terminal to at least 80 columns × 24 rows.\nCurrent size: {} × {}\n\nSetup resumes automatically. q or Ctrl+C exits.",area.width,area.height);
            frame.render_widget(Paragraph::new(text).centered().wrap(Wrap{trim:false}).block(Block::default().borders(Borders::ALL).title("Resize terminal")),area);return;
        }
        let areas = Layout::vertical([
            Constraint::Length(4),
            Constraint::Min(4),
            Constraint::Length(4),
        ])
        .split(frame.area());
        let header = Paragraph::new(vec![
            Line::from(vec![
                Span::styled(
                    " Balb ",
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Rgb(224, 122, 63))
                        .bold(),
                ),
                Span::raw("  Hold to speak. Release to copy."),
            ]),
            Line::from("GPLv3 · AI-assisted / vibe coded with Codex · Linux / Wayland"),
        ])
        .block(Block::default().borders(Borders::BOTTOM));
        let heading =
            Layout::horizontal([Constraint::Length(11), Constraint::Min(1)]).split(areas[0]);
        let accent = Color::Rgb(224, 122, 63);
        let mark = Canvas::default()
            .x_bounds([32., 224.])
            .y_bounds([32., 224.])
            .paint(|ctx| {
                let mut line = |a: (f64, f64), b: (f64, f64)| {
                    ctx.draw(&Stroke {
                        x1: a.0,
                        y1: 256. - a.1,
                        x2: b.0,
                        y2: 256. - b.1,
                        color: accent,
                    })
                };
                line((79., 182.), (65., 205.));
                line((65., 205.), (110., 188.));
                let curves = [
                    [(110., 188.), (150., 196.), (187., 174.), (197., 141.)],
                    [(197., 141.), (209., 102.), (185., 67.), (148., 59.)],
                    [(148., 59.), (112., 51.), (76., 63.), (61., 90.)],
                    [(61., 90.), (46., 116.), (51., 148.), (73., 152.)],
                    [(73., 152.), (96., 156.), (101., 94.), (119., 94.)],
                    [(119., 94.), (136., 94.), (123., 151.), (140., 151.)],
                    [(140., 151.), (154., 151.), (152., 112.), (164., 112.)],
                    [(164., 112.), (174., 112.), (175., 132.), (168., 143.)],
                ];
                for p in curves {
                    let mut last = p[0];
                    for i in 1..=24 {
                        let t = i as f64 / 24.;
                        let u = 1. - t;
                        let point = (
                            u * u * u * p[0].0
                                + 3. * u * u * t * p[1].0
                                + 3. * u * t * t * p[2].0
                                + t * t * t * p[3].0,
                            u * u * u * p[0].1
                                + 3. * u * u * t * p[1].1
                                + 3. * u * t * t * p[2].1
                                + t * t * t * p[3].1,
                        );
                        line(last, point);
                        last = point;
                    }
                }
            });
        if let Some(logo)=app.logo.as_mut(){frame.render_stateful_widget(ratatui_image::StatefulImage::default(),heading[0],logo);}
        else{frame.render_widget(mark, heading[0]);}
        frame.render_widget(header, heading[1]);
        let title = match app.page {
            Page::Home => "Setup",
            Page::Pool => "API keys · a add · i import · d remove · h health · r reset cooldowns",
            Page::Settings => "Settings · Enter to edit",
            Page::Recovery => "Recordings · Enter to retry or copy",
            Page::Report => "Results",
        };
        let rows = app.rows();
        let empty = rows.is_empty();
        let items: Vec<_> = rows.into_iter().map(ListItem::new).collect();
        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(title))
            .highlight_style(
                Style::default()
                    .bg(Color::DarkGray)
                    .fg(Color::Rgb(224, 122, 63))
                    .bold(),
            )
            .highlight_symbol("› ");
        let mut state = ListState::default().with_selected((!empty).then_some(app.selected));
        frame.render_stateful_widget(list, areas[1], &mut state);
        if empty {
            frame.render_widget(
                Paragraph::new("No entries yet.").style(Style::default().fg(Color::DarkGray)),
                Rect {
                    x: areas[1].x + 3,
                    y: areas[1].y + 2,
                    width: areas[1].width.saturating_sub(6),
                    height: 1,
                },
            );
        }
        let footer = Paragraph::new(vec![
            Line::from(app.status.as_str()),
            Line::from("↑/↓ navigate · Enter select · Esc back · q quit · Ctrl+C exit"),
        ])
        .wrap(Wrap { trim: false })
        .block(Block::default().borders(Borders::TOP));
        frame.render_widget(footer, areas[2]);
        if let Some(input) = &app.input {
            let width = frame.area().width.saturating_sub(4).min(90);
            let height = 7.min(frame.area().height);
            let popup = Rect {
                x: frame.area().width.saturating_sub(width) / 2,
                y: frame.area().height.saturating_sub(height) / 2,
                width,
                height,
            };
            frame.render_widget(Clear, popup);
            let value = if input.hidden {
                "•".repeat(input.value.chars().count().min(60))
            } else {
                input.value.clone()
            };
            frame.render_widget(
                Paragraph::new(vec![
                    Line::from(input.label.as_str()).fg(Color::Rgb(224, 122, 63)),
                    Line::from(""),
                    Line::from(value),
                    Line::from("Enter saves · Esc cancels"),
                ])
                .wrap(Wrap { trim: false })
                .block(Block::default().borders(Borders::ALL).title("Edit")),
                popup,
            );
        }
    })?;
    Ok(())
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
    let portal = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()
        .is_some_and(|runtime| {
            runtime.block_on(async {
                matches!(
                    tokio::time::timeout(
                        Duration::from_secs(3),
                        ashpd::desktop::global_shortcuts::GlobalShortcuts::new()
                    )
                    .await,
                    Ok(Ok(_))
                )
            })
        });
    lines.push(format!(
        "{}  Global Shortcuts portal",
        if portal { "OK" } else { "MISSING" }
    ));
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
pub fn run(args: &[String]) -> Result<()> {
    let cfg = Config::load()?;
    store::private_dir(&config::state_dir())?;
    store::private_dir(&config::config_dir())?;
    if args.first().is_some_and(|s| s == "--install") {
        doctor()?;
        crate::desktop::install()?;
        println!("Installed Balb desktop launcher, icon, and user service.");
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "--import-keys") {
        let path = PathBuf::from(
            args.get(1)
                .context("Usage: balb setup --import-keys FILE")?,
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
        bail!("Run balb setup in a terminal");
    }
    save(&cfg)?;
    tui(cfg)
}

pub fn doctor() -> Result<()> {
    let checks = doctor_lines();
    for line in &checks {
        println!("{line}");
    }
    if checks.iter().any(|l| !l.starts_with("OK")) {
        bail!(
            "Missing desktop prerequisites. Install your desktop portal and PipeWire tools. Fedora KDE packages: pipewire-utils wireplumber wl-clipboard libnotify xdg-desktop-portal-kde"
        );
    }
    Ok(())
}
