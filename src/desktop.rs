// SPDX-License-Identifier: GPL-3.0-only
use crate::{
    config::{self, Config},
    paste, store,
};
use anyhow::{Context, Result, bail};
use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use futures_util::StreamExt;
use std::{
    hash::{Hash, Hasher},
    io::{Read, Write},
    os::unix::{fs::PermissionsExt, net::UnixStream},
    process::Stdio,
    sync::Arc,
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
/// Clipboard delivery already succeeded. The listener owns keyboard permission.
pub fn try_paste() {
    match control("paste").as_deref() {
        Ok("sent") => {}
        Ok("permission-pending") => {
            store::log("automatic paste awaiting desktop keyboard permission; text is copied")
        }
        _ => store::log("automatic paste unavailable or blocked; text is copied"),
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
    let gate = Arc::new(paste::Gate::default());
    if !screen_locked {
        gate.allow();
    }
    let mut paste_setup = Box::pin(paste::Keyboard::connect());
    let mut paste_pending = true;
    let mut paste_problem =
        "permission-unavailable: restart Blab to request keyboard access".to_string();
    let mut keyboard: Option<Arc<paste::Keyboard>> = None;
    let mut paste_task: Option<tokio::task::JoinHandle<()>> = None;
    loop {
        tokio::select! {
            result=&mut paste_setup, if paste_pending=>{
                paste_pending=false;
                match result {
                    Ok(device)=>{
                        let device=Arc::new(device);let monitor=device.clone();
                        tokio::spawn(async move {monitor.monitor_close().await;});
                        keyboard=Some(device);store::log("native paste keyboard session ready");
                    }
                    Err(error)=>{paste_problem=format!("permission-unavailable: {error}");store::log(&paste_problem);notify("Blab · clipboard still wins","Keyboard permission wasn't granted. Your words will still be saved and copied. Restart Blab to ask again.",false);}
                }
            }
            _=async {match paste_task.as_mut(){Some(task)=>{let _=task.await;},None=>std::future::pending().await}}=>{paste_task=None;}

            event=pressed.next()=>{
                let Some(event)=event else {break;};
                if event.session_handle().as_str()!=session_path || event.shortcut_id()!=shortcut_id || held || screen_locked {continue;}
                held=true;gate.block();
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
                if !screen_locked && !held {gate.allow();}
            }
            event=locked.next()=>{
                let Some(event)=event else {store::log("screen lock subscription closed");break;};
                screen_locked=event.body().deserialize::<bool>().unwrap_or(true);
                if screen_locked {held=false;release_deadline=None;gate.block();stop(&mut active);}
                else if !held && !active.as_ref().is_some_and(|(_,input)|input.is_some()) {gate.allow();}
            }
            _=closed.next()=>{store::log("shortcut session closed");break;}
            _=term.recv()=>{break;}
            _=tokio::signal::ctrl_c()=>{break;}
            finished=async {match active.as_mut(){Some((child,_))=>child.wait().await,None=>std::future::pending().await}}=>{
                if finished.is_err(){store::log("worker wait failed");}
                active=None;release_deadline=None;if !screen_locked && !held {gate.allow();}
            }
            incoming=socket.accept()=>{
                let (mut client,_)=incoming?;
                let mut request=[0u8;64];
                // A stalled local client must not block shortcut releases.
                if let Ok(Ok(n))=tokio::time::timeout(std::time::Duration::from_millis(50),client.read(&mut request)).await {
                    let request=std::str::from_utf8(&request[..n]).unwrap_or("").trim();
                    if request=="paste" && let Some(device)=keyboard.as_ref().filter(|device|device.usable())
                        && let Some(ticket)=gate.ticket() && paste_task.is_none() {
                        let device=device.clone();let gate=gate.clone();
                        paste_task=Some(tokio::spawn(async move {
                            let reply=if device.paste(&gate,ticket).await {"sent"}else{"blocked"};
                            let _=tokio::time::timeout(std::time::Duration::from_millis(100),client.write_all(reply.as_bytes())).await;
                        }));
                        continue;
                    }
                    let reply=match request {
                        "start"=>if screen_locked {"locked"} else {gate.block();start(&mut active)?},
                        "paste-status"=>if paste_pending {"permission-pending"}else if keyboard.as_ref().is_some_and(|device|device.usable()) {"ready"}else{paste_problem.as_str()},
                        "paste"=>if paste_pending {"permission-pending"}else{"blocked"},
                        "can-paste"=>if gate.ticket().is_some() {"yes"}else{"no"},
                        "stop"=>{release_deadline=None;let result=stop(&mut active);if !screen_locked && !held {gate.allow();}result},
                        "status"=>match &active {Some((_,Some(_)))=>"recording",Some(_)=>"processing",None=>"idle"},
                        _=>"unknown command",
                    };
                    let _=client.write_all(reply.as_bytes()).await;
                }
            }
        }
    }
    gate.block();
    if let Some(task) = paste_task {
        let _ = tokio::time::timeout(std::time::Duration::from_secs(1), task).await;
    }
    if let Some(device) = keyboard {
        let _ = tokio::time::timeout(std::time::Duration::from_secs(1), device.close()).await;
    }
    stop(&mut active);
    if let Some((mut child, _)) = active {
        let _ = tokio::time::timeout(std::time::Duration::from_secs(8), child.wait()).await;
    }
    let _ = std::fs::remove_file(path);
    store::log("listener stopped");
    Ok(())
}
