// SPDX-License-Identifier: GPL-3.0-only
//! Terminal-only rendering. No desktop, microphone, network, or listener calls.
use super::{App, Page, has_issues};
use anyhow::Result;
use ratatui::{
    DefaultTerminal, Frame,
    layout::{Constraint, Layout, Margin, Rect},
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{
        Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph, Sparkline, Wrap,
    },
};

const ORANGE: Color = Color::Rgb(224, 122, 63);
const MUTED: Color = Color::Gray;
const EDGE: Color = Color::DarkGray;
const WAVE: &[u64] = &[
    0, 1, 0, 2, 4, 2, 1, 5, 8, 4, 2, 7, 10, 6, 2, 4, 7, 3, 1, 0, 2, 1, 0,
];

fn card(title: &str) -> Block<'_> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(EDGE))
        .title(Line::from(title).fg(ORANGE).bold())
}

fn heading(text: &str) -> Line<'_> {
    Line::from(text).fg(ORANGE).bold()
}

pub(super) fn draw(terminal: &mut DefaultTerminal, app: &mut App) -> Result<()> {
    terminal.draw(|frame| {
        let area = frame.area();
        if area.width < 80 || area.height < 24 {
            let text = format!(
                "\nBlab needs a little elbow room.\n\nResize your terminal to at least 80 columns × 24 rows.\nCurrent size: {} × {}\n\nYour place is saved. q or Ctrl+C exits.",
                area.width, area.height
            );
            frame.render_widget(
                Paragraph::new(text).centered().wrap(Wrap { trim: false }).block(card(" Resize terminal ")),
                area,
            );
            return;
        }
        let areas = Layout::vertical([
            Constraint::Length(3), Constraint::Min(8), Constraint::Length(4),
        ]).split(area);
        let title = Line::from(vec![
            Span::styled("  Blab ", Style::default().fg(ORANGE).bold()),
            Span::styled(" / ", Style::default().fg(EDGE)),
            Span::styled("Your mouth just got a keybinding.", Style::default().fg(MUTED)),
        ]);
        frame.render_widget(
            Paragraph::new(title).block(Block::default().borders(Borders::BOTTOM).border_style(Style::default().fg(EDGE))),
            areas[0],
        );
        match app.page {
            Page::Onboarding => onboarding(frame, areas[1], app),
            Page::Home => home(frame, areas[1], app),
            Page::Privacy => privacy(frame, areas[1]),
            _ => entries(frame, areas[1], app),
        }
        footer(frame, areas[2], app);
        if app.input.is_some() {
            input(frame, area, app);
        }
    })?;
    Ok(())
}

fn home(frame: &mut Frame, area: Rect, app: &App) {
    let panes = if area.width >= 100 {
        Layout::horizontal([Constraint::Min(60), Constraint::Length(32)]).split(area)
    } else {
        Layout::horizontal([Constraint::Percentage(100)]).split(area)
    };
    let labels = [
        ("API keys", "Add, import, or check a key"),
        ("Settings", "Your shortcut, mic, and limits"),
        ("Recordings", "Retry saved audio or grab your words"),
        ("Check setup", "Ask this desktop if it's ready"),
        ("Start / restart Blab", "Put your voice on standby"),
        ("Stop Blab", "Give the listener a break"),
        (
            "Privacy & permissions",
            "See exactly what leaves this laptop",
        ),
    ];
    let items: Vec<_> = labels
        .into_iter()
        .map(|(name, detail)| {
            ListItem::new(vec![Line::from(name).bold(), Line::from(detail).fg(MUTED)])
        })
        .collect();
    let list = List::new(items)
        .block(card(" Control center "))
        .highlight_style(Style::default().fg(ORANGE).bg(Color::Rgb(45, 30, 22)))
        .highlight_symbol(" › ");
    frame.render_stateful_widget(
        list,
        panes[0],
        &mut ListState::default().with_selected(Some(app.selected)),
    );
    if let Some(side) = panes.get(1) {
        let block = card(" Voice, minus the circus ");
        let inner = block.inner(*side).inner(Margin {
            horizontal: 1,
            vertical: 0,
        });
        frame.render_widget(block, *side);
        let parts = Layout::vertical([
            Constraint::Length(3),
            Constraint::Length(2),
            Constraint::Min(8),
        ])
        .split(inner);
        frame.render_widget(
            Sparkline::default()
                .data(WAVE)
                .max(10)
                .style(Style::default().fg(ORANGE)),
            parts[0],
        );
        frame.render_widget(
            Paragraph::new("Hold. Yap. Release.").centered().bold(),
            parts[1],
        );
        frame.render_widget(
            Paragraph::new(vec![
                heading(&app.cfg.shortcut),
                Line::from("your hold shortcut").fg(MUTED),
                Line::from(""),
                heading("Clipboard first."),
                Line::from("Then a best-effort paste.").fg(MUTED),
                Line::from(""),
                heading("No telemetry. No Blab cloud."),
                Line::from("p  privacy & source").fg(MUTED),
            ])
            .wrap(Wrap { trim: false }),
            parts[2],
        );
    }
}

fn onboarding(frame: &mut Frame, area: Rect, app: &App) {
    let block = card(" Welcome to Blab ");
    let inner = block.inner(area).inner(Margin {
        horizontal: 2,
        vertical: 0,
    });
    frame.render_widget(block, area);
    let parts = Layout::vertical([Constraint::Length(2), Constraint::Min(10)]).split(inner);
    let names = ["Desktop", "Shortcut", "API key", "Go yap"];
    let mut steps = vec![Span::styled(
        format!("Step {} of 4   ", app.onboarding_step + 1),
        Style::default().fg(MUTED),
    )];
    for (i, name) in names.into_iter().enumerate() {
        let color = if i == app.onboarding_step {
            ORANGE
        } else if i < app.onboarding_step {
            Color::Green
        } else {
            EDGE
        };
        steps.push(Span::styled(
            format!(
                "{} {name}",
                if i < app.onboarding_step {
                    "●"
                } else {
                    "○"
                }
            ),
            Style::default().fg(color),
        ));
        if i < 3 {
            steps.push(Span::styled("  ›  ", Style::default().fg(EDGE)));
        }
    }
    frame.render_widget(Paragraph::new(Line::from(steps)), parts[0]);
    let (title, detail, action) = match app.onboarding_step {
        0 => (
            "A keyboard for your voice",
            "Hold a shortcut. Say the thing. Release.\nBlab saves your words, copies them, and tries to paste.\n\nFirst, check this desktop. Then choose your shortcut\nand add a Groq API key. Audio is sent to Groq for transcription.\n\nNo telemetry. Press p for privacy, permissions, and source.",
            "Check this desktop".to_string(),
        ),
        1 => (
            "Make it your shortcut",
            "Pick a combination you can comfortably hold while speaking.\nKDE asks you to approve it when the listener starts.\n\nRelease ends capture immediately. No extra wait.",
            format!("Choose shortcut: {}", app.cfg.shortcut),
        ),
        2 => (
            "Give your voice somewhere to go",
            "Blab uses Groq Whisper. Keys stay in a private local file.\nAdd, remove, or check them later in the control center.\n\nAudio chunks and key health checks go to Groq over HTTPS.",
            if app.cfg.keys().is_ok() {
                "Use saved API keys".into()
            } else {
                "Add a Groq API key".into()
            },
        ),
        _ => (
            "You're ready to yap",
            "The tiny shortcut listener can start at login.\nThe mic and transcription worker run only when needed.\n\nKDE may request keyboard control for automatic Paste.\nBlab requests no screen or pointer access.\n\nYour transcript is saved before clipboard delivery.\nIf paste misses, Ctrl+V is your next move.",
            format!("Start Blab with {}", app.cfg.shortcut),
        ),
    };
    let mut lines = vec![heading(title), Line::from("")];
    lines.extend(detail.lines().map(Line::from));
    lines.push(Line::from(""));
    lines.push(heading(&action));
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), parts[1]);
}

fn privacy(frame: &mut Frame, area: Rect) {
    let lines = vec![
        heading("OPEN SOURCE · GPLv3 · Inspect every line"),
        Line::from("https://github.com/akshay-abraham/blab").fg(Color::Cyan),
        Line::from(""),
        heading("NETWORK · Groq only from Blab itself"),
        Line::from("Audio chunks + model/language options go to Groq over HTTPS."),
        Line::from("Key health checks contact Groq too. No telemetry or Blab cloud."),
        Line::from(""),
        heading("DESKTOP · Keyboard control for Paste"),
        Line::from("KDE grants keyboard access. Blab sends only the Paste key."),
        Line::from("No screen or pointer access requested. No keystrokes recorded."),
        Line::from(""),
        heading("LOCAL · Your words have a safety net"),
        Line::from("Audio + text: private files, unencrypted, kept at least 15 days."),
        Line::from("Clipboard is shared with your desktop; history may retain text."),
        Line::from("Only explicit actions check Groq or ask the listener to do work.").fg(MUTED),
    ];
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(card(" Privacy & permissions ")),
        area,
    );
}

fn entries(frame: &mut Frame, area: Rect, app: &App) {
    let title = match app.page {
        Page::Pool => " API keys ",
        Page::Settings => " Settings ",
        Page::Recovery => " Saved recordings: choose a take ",
        Page::Recording => " Your saved take ",
        _ => " Results ",
    };
    let rows = app.rows();
    let empty = rows.is_empty();
    let items: Vec<_> = rows
        .into_iter()
        .map(|row| {
            let color = if row.starts_with("OK") {
                Color::Green
            } else if row.starts_with("MISSING") || row.starts_with("CHECK") {
                Color::Yellow
            } else if row.starts_with("INFO") {
                MUTED
            } else {
                Color::Reset
            };
            ListItem::new(row).style(Style::default().fg(color))
        })
        .collect();
    let list = List::new(items)
        .block(card(title))
        .highlight_style(Style::default().fg(ORANGE).bold())
        .highlight_symbol(" › ");
    frame.render_stateful_widget(
        list,
        area,
        &mut ListState::default().with_selected((!empty).then_some(app.selected)),
    );
    if empty {
        let message = if app.page == Page::Recovery {
            "No saved takes yet. Go make some noise."
        } else {
            "Nothing here yet. Your next key goes right here."
        };
        frame.render_widget(
            Paragraph::new(message).fg(MUTED),
            area.inner(Margin {
                horizontal: 3,
                vertical: 2,
            }),
        );
    }
}

fn footer(frame: &mut Frame, area: Rect, app: &App) {
    let help = match app.page {
        Page::Pool => "a add · i import · d remove · h health · r reset cooldowns",
        Page::Settings => "→ or Enter edit · ← or Esc back",
        Page::Recovery => "↑ ↓ choose take · → or Enter open actions · ← or Esc back",
        Page::Recording => "↑ ↓ choose action · → or Enter run · ← or Esc back",
        Page::Report if app.install_command.is_some() => {
            "s skip checks · c copy install command and exit · q exit"
        }
        Page::Report if has_issues(&app.report) => "s skip checks · ← or Esc back",
        Page::Onboarding if app.onboarding_step == 0 => {
            "→ or Enter check desktop · s skip checks · ← or Esc back"
        }
        Page::Onboarding => "→ or Enter continue · ← or Esc back",
        Page::Privacy => "← or Esc back · source link above",
        _ => "↑ ↓ choose · → or Enter open · p privacy · ← or Esc back",
    };
    let mut hints = Vec::new();
    for (i, hint) in help.split(" · ").enumerate() {
        if i > 0 {
            hints.push(Span::styled(" · ", Style::default().fg(EDGE)));
        }
        let (key, label) = hint.split_once(' ').unwrap_or((hint, ""));
        hints.push(Span::styled(key, Style::default().fg(Color::White)));
        hints.push(Span::styled(
            format!(" {label}"),
            Style::default().fg(MUTED),
        ));
    }
    hints.push(Span::styled(" · q quit", Style::default().fg(MUTED)));
    let badge = if app.busy { " ◌ WORKING  " } else { " ● " };
    let status = Line::from(vec![
        Span::styled(badge, Style::default().fg(ORANGE)),
        Span::raw(&app.status),
    ]);
    let block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(EDGE));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let parts = Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).split(inner);
    frame.render_widget(Paragraph::new(status), parts[0]);
    frame.render_widget(
        Paragraph::new(Line::from(hints)).wrap(Wrap { trim: false }),
        parts[1],
    );
}

fn input(frame: &mut Frame, area: Rect, app: &App) {
    let Some(input) = &app.input else {
        return;
    };
    let width = area.width.saturating_sub(4).min(90);
    let popup = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - 8) / 2,
        width,
        height: 8,
    };
    frame.render_widget(Clear, popup);
    let available = width.saturating_sub(5) as usize;
    let before = &input.value[..input.cursor];
    let skipped = before.chars().count().saturating_sub(available / 2);
    let mask = |ch| if input.hidden { '•' } else { ch };
    let visible: String = input
        .value
        .chars()
        .skip(skipped)
        .take(available)
        .map(mask)
        .collect();
    let prefix: String = before.chars().skip(skipped).map(mask).collect();
    frame.render_widget(
        Paragraph::new(vec![
            heading(&input.label),
            Line::from(""),
            Line::from(visible),
            Line::from(""),
            Line::from("← → move cursor · Enter save · Esc cancel").fg(MUTED),
        ])
        .block(card(" Edit ").border_style(Style::default().fg(ORANGE))),
        popup,
    );
    let cursor = Line::from(prefix).width().min(available) as u16;
    frame.set_cursor_position((popup.x + 1 + cursor, popup.y + 3));
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn privacy_boundaries_fit_the_minimum_terminal() {
        let mut terminal = Terminal::new(TestBackend::new(80, 17)).unwrap();
        terminal.draw(|frame| privacy(frame, frame.area())).unwrap();
        let text: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        for required in [
            "https://github.com/akshay-abraham/blab",
            "No telemetry",
            "No screen or pointer",
            "unencrypted",
            "Clipboard is shared",
            "explicit actions",
        ] {
            assert!(
                text.contains(required),
                "Privacy boundary clipped: {required}"
            );
        }
    }
}
