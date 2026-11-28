// SPDX-License-Identifier: GPL-3.0-only
use crate::{
    config::{self, Config},
    store,
};
use anyhow::{Context, Result, bail};
use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use futures_util::StreamExt;
use std::{
    hash::{Hash, Hasher},
    io::{Read, Write},
    os::unix::{fs::PermissionsExt, net::UnixStream},
    process::Stdio,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixListener,
    process::{Child, ChildStdin, Command},
};

/// Install per-user integration after Cargo has installed the binary.
pub fn install() -> Result<()> {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").context("HOME is required")?);
    let exe = std::env::current_exe()?.to_string_lossy().into_owned();
    if exe.contains(['\n', '\r']) {
        bail!("Executable path contains a newline");
    }
    let quoted = exe
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%");
    let applications = home.join(".local/share/applications");
    let icons = home.join(".local/share/icons/hicolor/scalable/apps");
    let units = home.join(".config/systemd/user");
    for dir in [&applications, &icons, &units] {
        std::fs::create_dir_all(dir)?;
    }
    store::atomic(
        &icons.join("io.github.blab.Dictation.svg"),
        include_bytes!("../assets/blab.svg"),
    )?;
    let desktop = format!(
        "[Desktop Entry]\nType=Application\nName=Blab\nComment=Hold to speak. Release to copy.\nExec=\"{}\"\nIcon=io.github.blab.Dictation\nTerminal=true\nCategories=AudioVideo;Audio;\nStartupNotify=false\n",
        quoted.replace('$', "\\$").replace('`', "\\`")
    );
    store::atomic(
        &applications.join("io.github.blab.Dictation.desktop"),
        desktop.as_bytes(),
    )?;
    let unit = format!(
        "[Unit]\nDescription=Blab hold-to-record dictation\nPartOf=graphical-session.target\nAfter=graphical-session.target\nStartLimitIntervalSec=120\nStartLimitBurst=3\n\n[Service]\nType=simple\nExecStart=\"{}\" daemon\nRestart=on-failure\nRestartSec=5\nTimeoutStopSec=12\nKillMode=mixed\nUMask=0077\nNoNewPrivileges=true\nRestrictSUIDSGID=true\nLockPersonality=true\n\n[Install]\nWantedBy=graphical-session.target\n",
        quoted.replace('$', "$$")
    );
    store::atomic(&units.join("blab.service"), unit.as_bytes())?;
    if !std::process::Command::new("systemctl")
        .args(["--user", "daemon-reload"])
        .status()?
        .success()
    {
        bail!("Could not reload user services");
    }
    Ok(())
}

pub fn notify(title: &str, body: &str, error: bool) {
    // Fixed strings only. Transcript content never goes into desktop notifications.
    let _ = std::process::Command::new("notify-send")
        .args([
            "--app-name=Blab",
            "--icon=io.github.blab.Dictation",
            "--hint=string:x-canonical-private-synchronous:blab",
            "--expire-time=4000",
            if error {
                "--urgency=critical"
            } else {
                "--urgency=normal"
            },
            "--",
            title,
            body,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}
pub fn clipboard(text: &str) -> Result<()> {
    // Pipe bytes through stdin; never interpolate speech into a shell command.
    let mut child = std::process::Command::new("wl-copy")
        .args(["--type", "text/plain;charset=utf-8"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("Cannot start wl-copy")?;
    child
        .stdin
        .take()
        .context("No clipboard input")?
        .write_all(text.as_bytes())?;
    if !child.wait()?.success() {
        bail!("Clipboard unavailable; transcript saved on disk");
    }
    Ok(())
}
/// Clipboard delivery already succeeded. Never make paste a condition of success.
/// Uses an existing ydotool installation; never grants input-device access.
pub fn try_paste() {
    // The listener knows whether the screen is locked or the shortcut still held.
    // If it is unavailable, fail closed and keep clipboard delivery as the result.
    if !control("can-paste").is_ok_and(|reply| reply == "yes") {
        return;
    }
    let Ok(mut child) = std::process::Command::new("ydotool")
        .args(["key", "--key-delay=12", "29:1", "47:1", "47:0", "29:0"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(400);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    store::log("automatic paste unavailable; transcript remains on clipboard");
                }
                return;
            }
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(10))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                store::log("automatic paste timed out; transcript remains on clipboard");
                return;
            }
        }
    }
}
pub fn control(action: &str) -> Result<String> {
    let mut socket = UnixStream::connect(config::runtime_dir()?.join("control.sock"))
        .context("Blab is not running. Start it with: systemctl --user start blab")?;
    socket.set_read_timeout(Some(std::time::Duration::from_secs(3)))?;
    socket.write_all(action.as_bytes())?;
    socket.shutdown(std::net::Shutdown::Write)?;
    let mut response = String::new();
    Read::take(&mut socket, 1024).read_to_string(&mut response)?;
    Ok(response)
}
type Active = (Child, Option<ChildStdin>);
fn start(active: &mut Option<Active>) -> Result<&'static str> {
    if active.is_some() {
        return Ok("busy");
    }
    // Linux keeps this inode available even if Cargo replaces the installed binary.
    let mut child = Command::new("/proc/self/exe")
        .arg("worker")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let stdin = child.stdin.take();
    *active = Some((child, stdin));
    Ok("recording")
}
fn stop(active: &mut Option<Active>) -> &'static str {
    if let Some((_, stdin)) = active {
        if stdin.take().is_some() {
            return "processing";
        }
        "processing"
    } else {
        "idle"
    }
}
pub fn daemon() -> Result<()> {
    let cfg = Config::load()?;
    cfg.keys()?; // Fail at startup, rather than silently missing the first recording.
    store::private_dir(&config::state_dir())?;
    store::cleanup(&cfg)?;
    let runtime = config::runtime_dir()?;
    store::private_dir(&runtime)?;
    let _lock = store::Lock::acquire(&runtime.join("daemon.lock"))?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(run(cfg))
}
async fn run(cfg: Config) -> Result<()> {
    let path = config::runtime_dir()?.join("control.sock");
    let _ = std::fs::remove_file(&path);
    let socket = UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    let connection = ashpd::zbus::Connection::session().await?;
    // An explicit ID lets KDE persist the binding across restarts.
    ashpd::register_host_app_with_connection(
        connection.clone(),
        "io.github.blab.Dictation".parse()?,
    )
    .await
    .context("Desktop portal could not register Blab")?;
    let portal = GlobalShortcuts::with_connection(connection.clone()).await?;
    let session = portal.create_session(Default::default()).await?;
    let session_path = serde_json::to_value(&session)?
        .as_str()
        .context("Portal returned an invalid session path")?
        .to_owned();
    let mut pressed = portal.receive_activated().await?;
    let mut released = portal.receive_deactivated().await?;
    let mut closed = session.receive_closed().await?;
    let trigger = crate::config::portal_trigger(&cfg.shortcut)?;
    let mut hash = std::hash::DefaultHasher::new();
    trigger.hash(&mut hash);
    let shortcut_id = format!("dictate_{:x}", hash.finish());
    let shortcuts = [
        NewShortcut::new(&shortcut_id, "Hold to record · release to copy")
            .preferred_trigger(trigger.as_str()),
    ];
    let response = portal
        .bind_shortcuts(&session, &shortcuts, None, Default::default())
        .await?
        .response()?;
    if response.shortcuts().is_empty() {
        bail!("No shortcut granted. Run blab setup, then restart Blab");
    }
    let binding = response.shortcuts()[0].trigger_description();
    store::log(&format!("listener ready; binding {binding}"));
    println!("Blab ready: hold {binding}. Release to transcribe and copy.");
    notify(
        "Blab · all ears",
        &format!("Hold {binding} to speak. Release to copy the transcript."),
        false,
    );
    // Stop recording on screen lock, even if the compositor eats the release event.
    let screensaver = ashpd::zbus::Proxy::new(
        &connection,
        "org.freedesktop.ScreenSaver",
        "/ScreenSaver",
        "org.freedesktop.ScreenSaver",
    )
    .await?;
    let mut locked = screensaver.receive_signal("ActiveChanged").await?;
    let mut screen_locked = tokio::time::timeout(
        std::time::Duration::from_secs(1),
        screensaver.call::<_, _, bool>("GetActive", &()),
    )
    .await
    .ok()
    .and_then(Result::ok)
    .unwrap_or(true);
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let mut active: Option<Active> = None;
    let mut held = false;
    let mut release_deadline = None;
    loop {
        tokio::select! {
            event=pressed.next()=>{
                let Some(event)=event else {break;};
                if event.session_handle().as_str()!=session_path || event.shortcut_id()!=shortcut_id || held || screen_locked {continue;}
                held=true;
                if release_deadline.take().is_some() && active.as_ref().is_some_and(|(_,input)|input.is_some()) {continue;}
                if start(&mut active)?=="busy" {notify("Blab · one thought at a time","Finishing your last take. Watch for the ready notification.",false);}
            }
            event=released.next()=>{
                let Some(event)=event else {break;};
                if event.session_handle().as_str()==session_path && event.shortcut_id()==shortcut_id {
                    held=false;release_deadline=Some(tokio::time::Instant::now()+std::time::Duration::from_millis(150));
                }
            }
            _=async {match release_deadline {Some(deadline)=>tokio::time::sleep_until(deadline).await,None=>std::future::pending().await}}=>{
                release_deadline=None;
                stop(&mut active);
            }
            event=locked.next()=>{
                let Some(event)=event else {store::log("screen lock subscription closed");break;};
                screen_locked=event.body().deserialize::<bool>().unwrap_or(true);
                if screen_locked {held=false;release_deadline=None;stop(&mut active);}
            }
            _=closed.next()=>{store::log("shortcut session closed");break;}
            _=term.recv()=>{break;}
            _=tokio::signal::ctrl_c()=>{break;}
            finished=async {match active.as_mut(){Some((child,_))=>child.wait().await,None=>std::future::pending().await}}=>{
                if finished.is_err(){store::log("worker wait failed");}
                active=None;release_deadline=None;
            }
            incoming=socket.accept()=>{
                let (mut client,_)=incoming?;
                let mut request=[0u8;64];
                // A stalled local client must not block shortcut releases.
                if let Ok(Ok(n))=tokio::time::timeout(std::time::Duration::from_millis(50),client.read(&mut request)).await {
                    let reply=match std::str::from_utf8(&request[..n]).unwrap_or("").trim() {
                        "start"=>if screen_locked {"locked"} else {start(&mut active)?},
                        "can-paste"=>if !screen_locked && !held {"yes"}else{"no"},
                        "stop"=>{release_deadline=None;stop(&mut active)},
                        "status"=>match &active {Some((_,Some(_)))=>"recording",Some(_)=>"processing",None=>"idle"},
                        _=>"unknown command",
                    };
                    let _=client.write_all(reply.as_bytes()).await;
                }
            }
        }
    }
    stop(&mut active);
    if let Some((mut child, _)) = active {
        let _ = tokio::time::timeout(std::time::Duration::from_secs(8), child.wait()).await;
    }
    let _ = std::fs::remove_file(path);
    store::log("listener stopped");
    Ok(())
}
