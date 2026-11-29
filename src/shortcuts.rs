// SPDX-License-Identifier: GPL-3.0-only
use crate::{
    config::{Config, portal_trigger},
    platform::Shortcut,
    store,
};
use anyhow::{Context, Result, bail};
use futures_util::StreamExt;
use std::{
    hash::{Hash, Hasher},
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
};
use tokio::{io::unix::AsyncFd, sync::mpsc, task::JoinHandle};
use x11rb::{
    connection::Connection,
    protocol::{
        Event as XEvent,
        xkb::{self, ConnectionExt as _},
        xproto::{ConnectionExt as _, GrabMode, ModMask},
    },
    rust_connection::RustConnection,
};

#[derive(Debug, PartialEq)]
pub enum Event {
    Pressed,
    Released,
    Closed,
}
pub struct Listener {
    pub events: mpsc::UnboundedReceiver<Event>,
    pub binding: String,
    pub connection: Option<ashpd::zbus::Connection>,
    task: JoinHandle<()>,
}
impl Drop for Listener {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub async fn listen(cfg: &Config) -> Result<Listener> {
    let (tx, events) = mpsc::unbounded_channel();
    match cfg.plan().shortcut {
        Shortcut::External => {
            let task = tokio::spawn(async move {
                let keep = tx;
                std::future::pending::<()>().await;
                drop(keep);
            });
            Ok(Listener {
                events,
                binding: "compositor press/release bindings".into(),
                connection: None,
                task,
            })
        }
        Shortcut::X11 => {
            let keyboard = XKeyboard::connect(&cfg.shortcut)?;
            let binding = cfg.shortcut.clone();
            let task = tokio::spawn(async move {
                if let Err(error) = keyboard.listen(&tx).await {
                    store::log(&format!("X11 shortcut stopped: {error}"));
                }
                let _ = tx.send(Event::Closed);
            });
            Ok(Listener {
                events,
                binding,
                connection: None,
                task,
            })
        }
        Shortcut::Portal => {
            use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
            let connection = ashpd::zbus::Connection::session().await?;
            ashpd::register_host_app_with_connection(
                connection.clone(),
                "io.github.blab.Dictation".parse()?,
            )
            .await?;
            let portal = GlobalShortcuts::with_connection(connection.clone()).await?;
            let session = portal.create_session(Default::default()).await?;
            let session_path = serde_json::to_value(&session)?
                .as_str()
                .context("Invalid shortcut session")?
                .to_owned();
            let mut pressed = portal.receive_activated().await?;
            let mut released = portal.receive_deactivated().await?;
            let trigger = portal_trigger(&cfg.shortcut)?;
            let mut hash = std::hash::DefaultHasher::new();
            trigger.hash(&mut hash);
            let id = format!("dictate_{:x}", hash.finish());
            let shortcuts = [NewShortcut::new(&id, "Hold to record · release to copy")
                .preferred_trigger(trigger.as_str())];
            let response = portal
                .bind_shortcuts(&session, &shortcuts, None, Default::default())
                .await?
                .response()?;
            let binding = response
                .shortcuts()
                .first()
                .context("No shortcut granted; run blab setup")?
                .trigger_description()
                .to_owned();
            let task = tokio::spawn(async move {
                if let Ok(mut closed) = session.receive_closed().await {
                    loop {
                        tokio::select! {
                            value = pressed.next() => {
                                let Some(value) = value else { break; };
                                if value.session_handle().as_str() == session_path && value.shortcut_id() == id && tx.send(Event::Pressed).is_err() { break; }
                            }
                            value = released.next() => {
                                let Some(value) = value else { break; };
                                if value.session_handle().as_str() == session_path && value.shortcut_id() == id && tx.send(Event::Released).is_err() { break; }
                            }
                            _ = closed.next() => break,
                        }
                    }
                }
                let _ = session.close().await;
                let _ = tx.send(Event::Closed);
                drop(portal);
            });
            Ok(Listener {
                events,
                binding,
                connection: Some(connection),
                task,
            })
        }
    }
}

struct XKeyboard {
    connection: RustConnection,
    fd: AsyncFd<OwnedFd>,
    key: u8,
    modifier_keys: Vec<u8>,
}
impl XKeyboard {
    fn connect(shortcut: &str) -> Result<Self> {
        Self::connect_display(shortcut, None)
    }
    fn connect_display(shortcut: &str, display: Option<&str>) -> Result<Self> {
        let (connection, screen) = x11rb::connect(display).context("Cannot connect to X11")?;
        let root = connection.setup().roots[screen].root;
        if !connection.xkb_use_extension(1, 0)?.reply()?.supported {
            bail!("X11 server needs XKB for reliable hold events");
        }
        let repeat = xkb::PerClientFlag::DETECTABLE_AUTO_REPEAT;
        let flags = connection
            .xkb_per_client_flags(
                xkb::ID::USE_CORE_KBD.into(),
                repeat,
                repeat,
                0u32.into(),
                0u32.into(),
                0u32.into(),
            )?
            .reply()?;
        if !flags.value.contains(repeat) {
            bail!("X11 server lacks detectable autorepeat; use compositor press/release bindings");
        }
        let setup = connection.setup();
        let first = setup.min_keycode;
        let count = u16::from(setup.max_keycode)
            .checked_sub(u16::from(first))
            .and_then(|count| count.checked_add(1))
            .context("Invalid X11 keycode range")?;
        let mapping = connection
            .get_keyboard_mapping(
                first,
                u8::try_from(count).context("Unsupported X11 keycode range")?,
            )?
            .reply()?;
        let width = usize::from(mapping.keysyms_per_keycode);
        if width == 0 {
            bail!("X11 returned an empty keymap");
        }
        let keycodes = |symbol| {
            mapping
                .keysyms
                .chunks(width)
                .enumerate()
                .filter_map(move |(index, values)| {
                    if values.contains(&symbol) {
                        u8::try_from(index)
                            .ok()
                            .and_then(|index| first.checked_add(index))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        };
        let trigger = portal_trigger(shortcut)?;
        let mut parts: Vec<_> = trigger.split('+').collect();
        let symbol = keysym(parts.pop().context("Missing shortcut key")?)?;
        let key = *keycodes(symbol)
            .first()
            .context("Shortcut key is missing from the current X11 layout")?;
        let modifiers = connection.get_modifier_mapping()?.reply()?;
        let per_modifier = modifiers.keycodes.len() / 8;
        if per_modifier == 0 {
            bail!("X11 returned an empty modifier map");
        }
        let modifier_mask = |symbols: &[u32]| -> u16 {
            modifiers
                .keycodes
                .chunks(per_modifier)
                .enumerate()
                .filter(|(_, codes)| {
                    symbols
                        .iter()
                        .any(|symbol| keycodes(*symbol).iter().any(|code| codes.contains(code)))
                })
                .fold(0, |mask, (index, _)| mask | (1 << index))
        };
        let mut mask = 0u16;
        let mut variants = vec![0u16];
        for part in parts {
            let bits = match part {
                "LOGO" => modifier_mask(&[0xffeb, 0xffec]),
                "CTRL" => modifier_mask(&[0xffe3, 0xffe4]),
                "ALT" => modifier_mask(&[0xffe9, 0xffea]),
                "SHIFT" => modifier_mask(&[0xffe1, 0xffe2]),
                "NUM" => modifier_mask(&[0xff7f]),
                _ => 0,
            };
            if bits == 0 {
                bail!("Shortcut modifier {part} is unavailable in this layout");
            }
            mask |= bits;
            variants = variants
                .into_iter()
                .flat_map(|mask| {
                    (0..8)
                        .filter(move |bit| bits & (1 << bit) != 0)
                        .map(move |bit| mask | (1 << bit))
                })
                .collect();
            variants.sort_unstable();
            variants.dedup();
        }
        let ignored = modifier_mask(&[0xffe5, 0xff7f, 0xff14]) & !mask;
        let modifier_keys = modifiers
            .keycodes
            .chunks(per_modifier)
            .enumerate()
            .filter(|(index, _)| mask & (1 << index) != 0)
            .flat_map(|(_, codes)| codes.iter().copied().filter(|code| *code != 0))
            .collect();
        for mask in variants {
            for locks in 0..256u16 {
                if locks & !ignored == 0 {
                    connection
                        .grab_key(
                            false,
                            root,
                            ModMask::from(mask | locks),
                            key,
                            GrabMode::ASYNC,
                            GrabMode::ASYNC,
                        )?
                        .check()
                        .context("Shortcut is already taken; choose another in blab")?;
                }
            }
        }
        connection.flush()?;
        // Duplicate ownership, not the connection: AsyncFd only watches readiness.
        // SAFETY: the connection owns a valid descriptor; fcntl duplicates it without changing the source.
        let raw = unsafe { libc::fcntl(connection.stream().as_raw_fd(), libc::F_DUPFD_CLOEXEC, 0) };
        if raw < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        // SAFETY: fcntl returned a newly owned descriptor.
        let owned = unsafe { OwnedFd::from_raw_fd(raw) };
        // SAFETY: OwnedFd keeps this exact descriptor open until the registration is dropped.
        let fd = unsafe { AsyncFd::register_with_interest(owned, tokio::io::Interest::READABLE) }?;
        Ok(Self {
            connection,
            fd,
            key,
            modifier_keys,
        })
    }
    async fn listen(self, tx: &mpsc::UnboundedSender<Event>) -> Result<()> {
        let mut held = false;
        loop {
            while let Some(event) = self.connection.poll_for_event()? {
                let event = match event {
                    XEvent::KeyPress(event) if event.detail == self.key && !held => {
                        held = true;
                        Some(Event::Pressed)
                    }
                    XEvent::KeyRelease(event)
                        if held
                            && (event.detail == self.key
                                || self.modifier_keys.contains(&event.detail)) =>
                    {
                        held = false;
                        Some(Event::Released)
                    }
                    XEvent::MappingNotify(_) => {
                        bail!("Keyboard mapping changed; restart Blab");
                    }
                    _ => None,
                };
                if event.is_some_and(|event| tx.send(event).is_err()) {
                    return Ok(());
                }
            }
            let mut ready = self.fd.readable().await?;
            ready.clear_ready();
        }
    }
}
fn keysym(key: &str) -> Result<u32> {
    Ok(match key {
        "space" => 0x20,
        "Return" => 0xff0d,
        "Escape" => 0xff1b,
        "Tab" => 0xff09,
        "Home" => 0xff50,
        "End" => 0xff57,
        "Left" => 0xff51,
        "Up" => 0xff52,
        "Right" => 0xff53,
        "Down" => 0xff54,
        "Insert" => 0xff63,
        "Delete" => 0xffff,
        "BackSpace" => 0xff08,
        _ if key.len() == 1 => u32::from(key.as_bytes()[0]),
        _ if key.starts_with('F') => {
            let number: u32 = key[1..].parse()?;
            if !(1..=35).contains(&number) {
                bail!("Use F1 through F35");
            }
            0xffbd + number
        }
        _ => bail!("Use a letter, Space, Return, or function key on X11"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires Xvfb; uses its private display, never the user's keyboard"]
    fn x11_hold_release_autorepeat_and_lock_modifiers() {
        use std::{
            io::{BufRead, BufReader},
            process::{Child, Command, Stdio},
        };
        use x11rb::protocol::{
            xproto::{KEY_PRESS_EVENT, KEY_RELEASE_EVENT},
            xtest::ConnectionExt as _,
        };
        struct Server(Child);
        impl Drop for Server {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
        let mut server = Server(
            Command::new("Xvfb")
                .args([
                    "-displayfd",
                    "1",
                    "-screen",
                    "0",
                    "800x600x24",
                    "-nolisten",
                    "tcp",
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .expect("Install Xvfb to run this test"),
        );
        let mut number = String::new();
        BufReader::new(server.0.stdout.take().unwrap())
            .read_line(&mut number)
            .unwrap();
        let display = format!(
            ":{}",
            number
                .trim()
                .parse::<u16>()
                .expect("Xvfb did not announce a display")
        );
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let keyboard =
                    XKeyboard::connect_display("Ctrl+Alt+Space", Some(&display)).unwrap();
                let (tx, mut rx) = mpsc::unbounded_channel();
                let task = tokio::spawn(async move {
                    keyboard.listen(&tx).await.unwrap();
                });
                let (input, _) = x11rb::connect(Some(&display)).unwrap();
                let setup = input.setup();
                let map = input
                    .get_keyboard_mapping(
                        setup.min_keycode,
                        setup.max_keycode - setup.min_keycode + 1,
                    )
                    .unwrap()
                    .reply()
                    .unwrap();
                let code = |symbol| {
                    setup.min_keycode
                        + map
                            .keysyms
                            .chunks(usize::from(map.keysyms_per_keycode))
                            .position(|keys| keys.contains(&symbol))
                            .unwrap() as u8
                };
                let emit = |kind, key| {
                    input
                        .xtest_fake_input(kind, code(key), 0, 0, 0, 0, 0)
                        .unwrap()
                        .check()
                        .unwrap();
                    input.flush().unwrap();
                };
                for caps in [false, true] {
                    if caps {
                        emit(KEY_PRESS_EVENT, 0xffe5);
                        emit(KEY_RELEASE_EVENT, 0xffe5);
                    }
                    emit(KEY_PRESS_EVENT, 0xffe3);
                    emit(KEY_PRESS_EVENT, 0xffe9);
                    emit(KEY_PRESS_EVENT, 0x20);
                    assert_eq!(
                        tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv())
                            .await
                            .unwrap(),
                        Some(Event::Pressed)
                    );
                    emit(KEY_PRESS_EVENT, 0x20); // repeated press must not start a second take
                    assert!(
                        tokio::time::timeout(std::time::Duration::from_millis(80), rx.recv())
                            .await
                            .is_err()
                    );
                    emit(KEY_RELEASE_EVENT, 0xffe3); // release a modifier before Space
                    assert_eq!(
                        tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv())
                            .await
                            .unwrap(),
                        Some(Event::Released)
                    );
                    emit(KEY_RELEASE_EVENT, 0x20);
                    emit(KEY_RELEASE_EVENT, 0xffe9);
                    assert!(
                        tokio::time::timeout(std::time::Duration::from_millis(80), rx.recv())
                            .await
                            .is_err()
                    );
                }
                task.abort();
                let _ = task.await;
            });
    }
}
