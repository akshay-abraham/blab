// SPDX-License-Identifier: GPL-3.0-only
use crate::{
    config::{self, Config},
    store,
};
use anyhow::{Context, Result, bail};
use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use futures_util::StreamExt;
use std::{
    io::{Read, Write},
    os::unix::{fs::PermissionsExt, net::UnixStream},
    process::Stdio,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixListener,
    process::{Child, ChildStdin, Command},
};

pub fn notify(title: &str, body: &str, error: bool) {
    // Fixed strings only. Transcript content never goes into desktop notifications.
    let _ = std::process::Command::new("notify-send")
        .args([
            "--app-name=Vox",
            "--icon=io.github.vox.Dictation",
            "--hint=string:x-canonical-private-synchronous:vox",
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
pub fn control(action: &str) -> Result<String> {
    let mut socket = UnixStream::connect(config::runtime_dir()?.join("control.sock"))
        .context("Vox is not running. Start it with: systemctl --user start vox")?;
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
    let mut child = Command::new(std::env::current_exe()?)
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
        "io.github.vox.Dictation".parse()?,
    )
    .await
    .context("Desktop portal could not register Vox")?;
    let portal = GlobalShortcuts::with_connection(connection.clone()).await?;
    let session = portal.create_session(Default::default()).await?;
    let session_path = serde_json::to_value(&session)?
        .as_str()
        .context("Portal returned an invalid session path")?
        .to_owned();
    let mut pressed = portal.receive_activated().await?;
    let mut released = portal.receive_deactivated().await?;
    let mut closed = session.receive_closed().await?;
    let shortcuts = [
        NewShortcut::new("dictate", "Hold to record · release to copy")
            .preferred_trigger(cfg.shortcut.as_str()),
    ];
    let response = portal
        .bind_shortcuts(&session, &shortcuts, None, Default::default())
        .await?
        .response()?;
    if response.shortcuts().is_empty() {
        bail!("No shortcut granted. Run vox setup, then restart Vox");
    }
    let binding = response.shortcuts()[0].trigger_description();
    store::log(&format!("listener ready; binding {binding}"));
    println!("Vox ready: hold {binding}. Release to transcribe and copy.");
    notify(
        "Vox · ready",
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
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let mut active: Option<Active> = None;
    let mut held = false;
    loop {
        tokio::select! {
            event=pressed.next()=>{
                let Some(event)=event else {break;};
                if event.session_handle().as_str()!=session_path || event.shortcut_id()!="dictate" || held {continue;}
                held=true;
                if start(&mut active)?=="busy" {notify("Vox · finishing previous recording","Wait for the ready notification before recording again.",false);}
            }
            event=released.next()=>{
                let Some(event)=event else {break;};
                if event.session_handle().as_str()==session_path && event.shortcut_id()=="dictate" {
                    held=false;stop(&mut active);
                }
            }
            event=locked.next()=>{
                if let Some(event)=event {
                    if event.body().deserialize::<bool>().unwrap_or(false) {held=false;stop(&mut active);}
                }
            }
            _=closed.next()=>{store::log("shortcut session closed");break;}
            _=term.recv()=>{break;}
            _=tokio::signal::ctrl_c()=>{break;}
            finished=async {match active.as_mut(){Some((child,_))=>child.wait().await,None=>std::future::pending().await}}=>{
                if finished.is_err(){store::log("worker wait failed");}
                active=None;
            }
            incoming=socket.accept()=>{
                let (mut client,_)=incoming?;
                let mut request=[0u8;64];
                // A stalled local client must not block shortcut releases.
                if let Ok(Ok(n))=tokio::time::timeout(std::time::Duration::from_millis(50),client.read(&mut request)).await {
                    let reply=match std::str::from_utf8(&request[..n]).unwrap_or("").trim() {
                        "start"=>start(&mut active)?,
                        "stop"=>stop(&mut active),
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
