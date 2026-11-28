// SPDX-License-Identifier: GPL-3.0-only
//! Keyboard-only portal access. Clipboard delivery always precedes a paste request.
use crate::{config, store};
use anyhow::{Context, Result, bail};
use ashpd::desktop::{
    PersistMode, Session,
    remote_desktop::{DeviceType, KeyState, RemoteDesktop, SelectDevicesOptions},
};
use futures_util::StreamExt;
use std::{
    future::Future,
    io::Read,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::Duration,
};

// The dedicated Paste key works with Foot without guessing a terminal's Ctrl+Shift+V binding.
const PASTE_KEYSYM: i32 = 0x1008_ff6d;

#[derive(Default)]
pub struct Gate {
    allowed: AtomicBool,
    generation: AtomicU64,
}
impl Gate {
    pub fn block(&self) {
        self.allowed.store(false, Ordering::SeqCst);
        self.generation.fetch_add(1, Ordering::SeqCst);
    }
    pub fn allow(&self) {
        self.allowed.store(true, Ordering::SeqCst);
    }
    pub fn ticket(&self) -> Option<u64> {
        let generation = self.generation.load(Ordering::SeqCst);
        self.valid(generation).then_some(generation)
    }
    pub fn valid(&self, generation: u64) -> bool {
        self.allowed.load(Ordering::SeqCst) && self.generation.load(Ordering::SeqCst) == generation
    }
}

pub struct Keyboard {
    connection: ashpd::zbus::Connection,
    portal: RemoteDesktop,
    session: Session<RemoteDesktop>,
    usable: AtomicBool,
}
impl Keyboard {
    pub async fn connect() -> Result<Self> {
        // A separate connection lets a failed paste session be closed without
        // affecting the shortcut listener or leaving a synthetic key held.
        let connection = ashpd::zbus::Connection::session()
            .await
            .context("Could not connect to the desktop session")?;
        ashpd::register_host_app_with_connection(
            connection.clone(),
            "io.github.blab.Dictation".parse()?,
        )
        .await
        .context("Could not register Blab with the desktop")?;
        let portal = RemoteDesktop::with_connection(connection.clone())
            .await
            .context("The desktop keyboard portal is unavailable")?;
        let session = portal
            .create_session(Default::default())
            .await
            .context("Could not create a desktop keyboard session")?;
        let token_path = config::config_dir().join("paste-session.json");
        let token = std::fs::File::open(&token_path).ok().and_then(|file| {
            let mut bytes = Vec::new();
            file.take(4097).read_to_end(&mut bytes).ok()?;
            if bytes.len() > 4096 {
                return None;
            }
            serde_json::from_slice::<String>(&bytes).ok()
        });
        let options = SelectDevicesOptions::default()
            .set_devices(DeviceType::KEYBOARD)
            .set_persist_mode(PersistMode::ExplicitlyRevoked)
            .set_restore_token(token.as_deref());
        let started = async {
            portal
                .select_devices(&session, options)
                .await
                .context("Could not request keyboard access")?
                .response()
                .context("Keyboard device selection was refused")?;
            // This may show KDE's permission dialog. The shortcut listener keeps running.
            let response = portal
                .start(&session, None, Default::default())
                .await
                .context("Could not open the keyboard permission request")?
                .response()
                .context("Keyboard permission was not granted")?;
            if response.devices() != DeviceType::KEYBOARD || !response.streams().is_empty() {
                bail!("The desktop did not grant the requested keyboard-only session");
            }
            if let Some(token) = response.restore_token() {
                let saved = store::private_dir(&config::config_dir())
                    .and_then(|()| store::json(&token_path, &token));
                if saved.is_err() {
                    store::log("keyboard permission granted; restore token could not be saved");
                }
            }
            Ok(())
        }
        .await;
        if let Err(error) = started {
            let _ = tokio::time::timeout(Duration::from_millis(200), session.close()).await;
            let _ = connection.close().await;
            return Err(error);
        }
        Ok(Self {
            connection,
            portal,
            session,
            usable: AtomicBool::new(true),
        })
    }
    pub fn usable(&self) -> bool {
        self.usable.load(Ordering::Relaxed)
    }
    pub async fn paste(&self, gate: &Gate, ticket: u64) -> bool {
        if !self.usable() || !gate.valid(ticket) {
            return false;
        }
        let result = send_paste_key(
            |state| async move {
                self.portal
                    .notify_keyboard_keysym(&self.session, PASTE_KEYSYM, state, Default::default())
                    .await
                    .context("Desktop rejected the paste key")
            },
            Duration::from_millis(300),
        )
        .await;
        if result.is_err() {
            self.usable.store(false, Ordering::Relaxed);
            self.close().await;
            store::log("native paste session unavailable; text remains on the clipboard");
        }
        result.is_ok()
    }
    pub async fn monitor_close(&self) {
        if let Ok(mut closed) = self.session.receive_closed().await {
            closed.next().await;
        }
        self.usable.store(false, Ordering::Relaxed);
        store::log("native keyboard session ended; clipboard delivery remains available");
    }
    pub async fn close(&self) {
        let _ = tokio::time::timeout(Duration::from_millis(200), self.session.close()).await;
        let _ = self.connection.clone().close().await;
    }
}

async fn send_paste_key<F, Fut>(mut send: F, deadline: Duration) -> Result<()>
where
    F: FnMut(KeyState) -> Fut,
    Fut: Future<Output = Result<()>>,
{
    let pressed = tokio::time::timeout(deadline, send(KeyState::Pressed)).await;
    // Always release, including when a press timed out after reaching the compositor.
    let released = tokio::time::timeout(deadline, send(KeyState::Released)).await;
    pressed.context("Paste key press timed out")??;
    released.context("Paste key release timed out")??;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    #[test]
    fn locking_or_a_new_hold_invalidates_pending_paste_even_after_unlock() {
        let gate = Gate::default();
        assert!(gate.ticket().is_none());
        gate.allow();
        let old = gate.ticket().unwrap();
        assert!(gate.valid(old));
        gate.block();
        gate.allow();
        assert!(!gate.valid(old));
        assert!(gate.ticket().is_some());
    }
    #[tokio::test(flavor = "current_thread")]
    async fn release_is_attempted_when_key_press_fails() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let captured = events.clone();
        let result = send_paste_key(
            move |state| {
                let captured = captured.clone();
                async move {
                    captured.lock().unwrap().push(state);
                    if state == KeyState::Pressed {
                        bail!("test rejection");
                    }
                    Ok(())
                }
            },
            Duration::from_millis(10),
        )
        .await;
        assert!(result.is_err());
        assert_eq!(
            *events.lock().unwrap(),
            vec![KeyState::Pressed, KeyState::Released]
        );
    }
    #[tokio::test(flavor = "current_thread")]
    async fn release_is_attempted_when_key_press_times_out() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let captured = events.clone();
        let result = send_paste_key(
            move |state| {
                let captured = captured.clone();
                async move {
                    captured.lock().unwrap().push(state);
                    if state == KeyState::Pressed {
                        std::future::pending::<()>().await;
                    }
                    Ok(())
                }
            },
            Duration::from_millis(10),
        )
        .await;
        assert!(result.is_err());
        assert_eq!(
            *events.lock().unwrap(),
            vec![KeyState::Pressed, KeyState::Released]
        );
    }
}
