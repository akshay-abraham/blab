// SPDX-License-Identifier: GPL-3.0-only
use anyhow::Result;
use ashpd::zbus::{Connection, Proxy};
use futures_util::StreamExt;
use tokio::{
    sync::watch,
    time::{Duration, timeout},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Unknown,
    Unlocked,
    Locked,
}
fn state(locked: bool) -> State {
    if locked {
        State::Locked
    } else {
        State::Unlocked
    }
}

pub fn monitor(connection: Option<Connection>) -> watch::Receiver<State> {
    let (tx, rx) = watch::channel(State::Unknown);
    tokio::spawn(async move {
        let connection = match connection {
            Some(connection) => Some(connection),
            None => Connection::session().await.ok(),
        };
        if let Some(connection) = connection {
            for (name, path) in [
                ("org.freedesktop.ScreenSaver", "/ScreenSaver"),
                ("org.gnome.ScreenSaver", "/org/gnome/ScreenSaver"),
            ] {
                if screensaver(&tx, &connection, name, path).await.is_ok() {
                    tx.send_replace(State::Locked);
                    return;
                }
            }
        }
        if logind(&tx).await.is_ok() {
            tx.send_replace(State::Locked);
            return;
        }
        crate::store::log(
            "No desktop lock monitor available; automatic paste stays blocked. Configure a blab stop lock hook for this session.",
        );
        // Unknown does not prevent an intentional hold. It never authorizes paste.
        // Keep the watch channel alive without a timer or polling task.
        std::future::pending::<()>().await;
        drop(tx);
    });
    rx
}
async fn screensaver(
    tx: &watch::Sender<State>,
    connection: &Connection,
    name: &str,
    path: &str,
) -> Result<()> {
    let proxy = Proxy::new(connection, name, path, name).await?;
    let mut changes = timeout(
        Duration::from_secs(2),
        proxy.receive_signal("ActiveChanged"),
    )
    .await??;
    let active = timeout(
        Duration::from_secs(1),
        proxy.call::<_, _, bool>("GetActive", &()),
    )
    .await??;
    tx.send_replace(state(active));
    while let Some(message) = changes.next().await {
        tx.send_replace(state(message.body().deserialize::<bool>().unwrap_or(true)));
    }
    Ok(())
}
async fn logind(tx: &watch::Sender<State>) -> Result<()> {
    let connection = timeout(Duration::from_secs(2), Connection::system()).await??;
    let manager = Proxy::new(
        &connection,
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )
    .await?;
    let path: ashpd::zbus::OwnedObjectPath = timeout(
        Duration::from_secs(1),
        manager.call("GetSessionByPID", &(std::process::id(),)),
    )
    .await??;
    let session = Proxy::new(
        &connection,
        "org.freedesktop.login1",
        path,
        "org.freedesktop.login1.Session",
    )
    .await?;
    let mut changes = session.receive_property_changed::<bool>("LockedHint").await;
    let locked = timeout(
        Duration::from_secs(1),
        session.get_property::<bool>("LockedHint"),
    )
    .await??;
    tx.send_replace(state(locked));
    while let Some(change) = changes.next().await {
        tx.send_replace(state(change.get().await.unwrap_or(true)));
    }
    Ok(())
}
