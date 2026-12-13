// SPDX-License-Identifier: GPL-3.0-only
//! Plasma renders the icon. Blab publishes state changes without a GUI toolkit.
use crate::{
    feedback::{Snapshot, State},
    store,
};
use futures_util::StreamExt;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::sync::{mpsc, watch};
use zbus::{Connection, object_server::SignalEmitter};

const PATH: &str = "/StatusNotifierItem";
const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const ICONS: [(&str, &[u8]); 4] = [
    ("blab-idle", include_bytes!("../assets/tray/blab-idle.svg")),
    (
        "blab-recording",
        include_bytes!("../assets/tray/blab-recording.svg"),
    ),
    (
        "blab-processing",
        include_bytes!("../assets/tray/blab-processing.svg"),
    ),
    (
        "blab-error",
        include_bytes!("../assets/tray/blab-error.svg"),
    ),
];
type Pixmaps = Vec<(i32, i32, Vec<u8>)>;
type Tooltip = (String, Pixmaps, String, String);

struct Item {
    state: State,
    icons: PathBuf,
    activate: mpsc::Sender<()>,
}
#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }
    #[zbus(property)]
    fn id(&self) -> &str {
        "io.github.blab.Dictation"
    }
    #[zbus(property)]
    fn title(&self) -> &str {
        "Blab"
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        if self.state == State::Error {
            "NeedsAttention"
        } else {
            "Active"
        }
    }
    #[zbus(property)]
    fn window_id(&self) -> u32 {
        0
    }
    #[zbus(property)]
    fn icon_name(&self) -> String {
        self.icons
            .join(format!("{}.svg", self.state.icon()))
            .to_string_lossy()
            .into_owned()
    }
    #[zbus(property)]
    fn icon_theme_path(&self) -> String {
        self.icons.to_string_lossy().into_owned()
    }
    #[zbus(property)]
    fn icon_pixmap(&self) -> Pixmaps {
        Vec::new()
    }
    #[zbus(property)]
    fn attention_icon_name(&self) -> String {
        self.icon_name()
    }
    #[zbus(property)]
    fn attention_icon_pixmap(&self) -> Pixmaps {
        Vec::new()
    }
    #[zbus(property)]
    fn attention_movie_name(&self) -> &str {
        ""
    }
    #[zbus(property)]
    fn overlay_icon_name(&self) -> &str {
        ""
    }
    #[zbus(property)]
    fn overlay_icon_pixmap(&self) -> Pixmaps {
        Vec::new()
    }
    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn tool_tip(&self) -> Tooltip {
        (
            self.icon_name(),
            Vec::new(),
            "Blab".into(),
            self.state.label().into(),
        )
    }
    fn activate(&self, _x: i32, _y: i32) {
        let _ = self.activate.try_send(());
    }
    fn secondary_activate(&self, x: i32, y: i32) {
        self.activate(x, y);
    }
    fn context_menu(&self, x: i32, y: i32) {
        self.activate(x, y);
    }
    fn scroll(&self, _delta: i32, _orientation: &str) {}
    #[zbus(signal)]
    async fn new_icon(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn new_attention_icon(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn new_tool_tip(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn new_status(emitter: &SignalEmitter<'_>, status: &str) -> zbus::Result<()>;
}

fn prepare(root: &Path) -> anyhow::Result<()> {
    store::private_dir(root)?;
    for (name, bytes) in ICONS {
        store::atomic(&root.join(format!("{name}.svg")), bytes)?;
    }
    Ok(())
}
async fn register(connection: &Connection) {
    let request = connection.call_method(
        Some(WATCHER),
        "/StatusNotifierWatcher",
        Some(WATCHER),
        "RegisterStatusNotifierItem",
        &(PATH,),
    );
    if !matches!(
        tokio::time::timeout(Duration::from_secs(1), request).await,
        Ok(Ok(_))
    ) {
        store::log("tray host unavailable; sound feedback remains available");
    }
}
async fn serve(
    mut updates: watch::Receiver<Snapshot>,
    root: PathBuf,
    activate: mpsc::Sender<()>,
) -> anyhow::Result<()> {
    prepare(&root)?;
    let connection = tokio::time::timeout(Duration::from_secs(2), Connection::session()).await??;
    let item = Item {
        state: updates.borrow_and_update().state,
        icons: root,
        activate,
    };
    connection.object_server().at(PATH, item).await?;
    let dbus = zbus::fdo::DBusProxy::new(&connection).await?;
    let mut owners = dbus
        .receive_name_owner_changed_with_args(&[(0, WATCHER)])
        .await?;
    register(&connection).await;
    loop {
        tokio::select! {
            changed = updates.changed() => {
                if changed.is_err() { break; }
                let state = updates.borrow_and_update().state;
                let interface = connection.object_server().interface::<_, Item>(PATH).await?;
                let mut item = interface.get_mut().await;
                if item.state == state { continue; }
                item.state = state;
                let status = item.status().to_owned();
                let emitter = interface.signal_emitter();
                tokio::time::timeout(Duration::from_millis(500), async {
                    // Keep ordinary D-Bus property caches consistent as well as
                    // hosts that consume the StatusNotifierItem signals.
                    item.icon_name_changed(emitter).await?;
                    item.attention_icon_name_changed(emitter).await?;
                    item.tool_tip_changed(emitter).await?;
                    item.status_changed(emitter).await?;
                    Item::new_icon(emitter).await?;
                    Item::new_attention_icon(emitter).await?;
                    Item::new_tool_tip(emitter).await?;
                    Item::new_status(emitter, &status).await
                }).await??;
            }
            owner = owners.next() => {
                let Some(owner) = owner else { break; };
                let args = owner.args()?;
                if args.name().as_str() == WATCHER && args.new_owner().is_some() { register(&connection).await; }
            }
        }
    }
    Ok(())
}
pub async fn run(updates: watch::Receiver<Snapshot>, root: PathBuf, activate: mpsc::Sender<()>) {
    if let Err(error) = serve(updates, root, activate).await {
        store::log(&format!("tray unavailable: {error}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "requires BLAB_TEST_PRIVATE_BUS=1 inside dbus-run-session"]
    async fn tray_exports_state_over_a_private_bus_and_recovers_after_host_restart() {
        assert!(
            std::env::var_os("BLAB_TEST_PRIVATE_BUS").is_some(),
            "use a private bus"
        );
        struct Watcher(mpsc::Sender<String>);
        #[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
        impl Watcher {
            fn register_status_notifier_item(&self, service: &str) {
                let _ = self.0.try_send(service.to_owned());
            }
        }
        let (registered, mut registrations) = mpsc::channel(4);
        let host = Connection::session().await.unwrap();
        host.object_server()
            .at("/StatusNotifierWatcher", Watcher(registered))
            .await
            .unwrap();
        host.request_name(WATCHER).await.unwrap();
        let (mut controller, updates) = crate::feedback::Controller::new();
        let root = std::env::temp_dir().join(format!("blab-tray-test-{}", std::process::id()));
        let (activate, _) = mpsc::channel(1);
        let task = tokio::spawn(serve(updates, root.clone(), activate));
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(3), registrations.recv())
                .await
                .unwrap()
                .unwrap(),
            PATH
        );
        // Use the bus daemon's name listing to locate the exported item without a public name.
        let dbus = zbus::fdo::DBusProxy::new(&host).await.unwrap();
        let mut found = None;
        for name in dbus.list_names().await.unwrap() {
            if !name.as_str().starts_with(':') {
                continue;
            }
            let proxy =
                zbus::Proxy::new(&host, name.to_owned(), PATH, "org.kde.StatusNotifierItem")
                    .await
                    .unwrap();
            if proxy.get_property::<String>("Id").await.ok().as_deref()
                == Some("io.github.blab.Dictation")
            {
                found = Some(proxy);
                break;
            }
        }
        let proxy = found.expect("tray registered its exported object");
        assert!(
            proxy
                .get_property::<String>("IconName")
                .await
                .unwrap()
                .ends_with("blab-idle.svg")
        );
        let mut changes = proxy.receive_signal("NewStatus").await.unwrap();
        controller.begin();
        controller.event(crate::feedback::Event::Recording);
        let _ = tokio::time::timeout(Duration::from_secs(2), changes.next())
            .await
            .unwrap();
        assert!(
            proxy
                .get_property::<String>("IconName")
                .await
                .unwrap()
                .ends_with("blab-recording.svg")
        );
        host.release_name(WATCHER).await.unwrap();
        host.request_name(WATCHER).await.unwrap();
        assert!(
            tokio::time::timeout(Duration::from_secs(3), registrations.recv())
                .await
                .unwrap()
                .is_some()
        );
        drop(controller);
        task.await.unwrap().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
}
