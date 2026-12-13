// SPDX-License-Identifier: GPL-3.0-only
use crate::{
    config::{self, Config},
    feedback::{self, Event},
    paste, store, tray,
};
use anyhow::{Context, Result, bail};
use std::{
    io::{Read, Write},
    os::unix::{fs::PermissionsExt, net::UnixStream},
    process::Stdio,
    sync::Arc,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixListener,
    process::{Child, ChildStdin, Command},
    time::Instant,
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
    if Config::load()?.plan().startup != crate::platform::Startup::Systemd {
        return Ok(());
    }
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

pub fn service(start: bool, cfg: &Config) -> Result<Vec<String>> {
    if start {
        install()?;
    }
    if cfg.plan().startup == crate::platform::Startup::Systemd {
        let args: &[&str] = if start {
            &["--user", "enable", "blab.service"]
        } else {
            &["--user", "disable", "--now", "blab.service"]
        };
        let output = std::process::Command::new("systemctl")
            .args(args)
            .output()?;
        if !output.status.success() {
            bail!("{}", String::from_utf8_lossy(&output.stderr).trim());
        }
        if start {
            let output = std::process::Command::new("systemctl")
                .args(["--user", "restart", "blab.service"])
                .output()?;
            if !output.status.success() {
                bail!("{}", String::from_utf8_lossy(&output.stderr).trim());
            }
        }
    } else {
        let autostart = config::config_dir()
            .parent()
            .context("Config root missing")?
            .join("autostart");
        let entry = autostart.join("io.github.blab.Dictation.desktop");
        let _ = control("shutdown");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
        while config::runtime_dir()?.join("control.sock").exists()
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        if start {
            store::private_dir(&autostart)?;
            let exe = std::env::current_exe()?;
            let exe = exe.to_str().context("Use a UTF-8 installation path")?;
            if exe.contains(['\n', '\r']) {
                bail!("Invalid executable path");
            }
            let escaped = exe
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('%', "%%")
                .replace('$', "\\$")
                .replace('`', "\\`");
            store::atomic(&entry, format!("[Desktop Entry]\nType=Application\nName=Blab\nExec=\"{escaped}\" daemon\nTerminal=false\nIcon=io.github.blab.Dictation\nX-GNOME-Autostart-enabled=true\n").as_bytes())?;
            use std::os::unix::process::CommandExt;
            let mut command = std::process::Command::new(exe);
            command
                .arg("daemon")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            // SAFETY: setsid is async-signal-safe and touches no Rust-managed state.
            unsafe {
                command.pre_exec(|| {
                    if libc::setsid() < 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
            let mut child = command.spawn()?;
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        } else if let Err(error) = std::fs::remove_file(entry)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(error.into());
        }
    }
    Ok(vec![if start {
        format!("Listener started. Hold {} to record.", cfg.shortcut)
    } else {
        "Listener stopped. Login startup disabled.".into()
    }])
}

// Process tests exercise the real implementation with a private Rust helper;
// unit tests must never open the user's desktop notification service.
#[cfg(test)]
pub fn notify(_title: &str, _body: &str, error: bool) {
    if error {
        feedback::error();
    }
}

#[cfg(not(test))]
pub fn notify(title: &str, body: &str, error: bool) {
    if error {
        feedback::error();
    }
    // Fixed strings only. Transcript content never goes into desktop notifications.
    let mut command = std::process::Command::new("notify-send");
    command
        .args([
            "--app-name=Blab",
            "--icon=io.github.blab.Dictation",
            "--hint=string:x-canonical-private-synchronous:blab",
            "--hint=boolean:suppress-sound:true",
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
        .stderr(Stdio::null());
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        runtime.spawn(async move {
            let mut command = tokio::process::Command::from(command);
            command.kill_on_drop(true);
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), command.status()).await;
        });
    } else if let Ok(mut child) = command.spawn() {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            match child.try_wait() {
                Ok(Some(_)) | Err(_) => break,
                Ok(None) => {}
            }
            if std::time::Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
pub fn clipboard(text: &str) -> Result<()> {
    // Pipe bytes through stdin; never interpolate speech into a shell command.
    let cfg = Config::load()?;
    let plan = cfg.plan();
    let args: &[&str] = match plan.clipboard {
        crate::platform::Clipboard::Wayland => &["--type", "text/plain;charset=utf-8"],
        crate::platform::Clipboard::Xclip => &["-selection", "clipboard", "-in"],
        crate::platform::Clipboard::Xsel => &["--clipboard", "--input"],
    };
    let mut child = std::process::Command::new(plan.clipboard_tool())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("Cannot start the configured clipboard tool")?;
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
            store::log("automatic paste awaiting desktop keyboard permission; text is copied");
            notify(
                "Blab · text copied",
                "Automatic paste is waiting for keyboard permission. You can paste the text yourself.",
                true,
            );
        }
        _ => {
            store::log("automatic paste unavailable or blocked; text is copied");
            notify(
                "Blab · text copied",
                "Automatic paste was unavailable or blocked. You can paste the text yourself.",
                true,
            );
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
const RELEASE_GRACE: std::time::Duration = std::time::Duration::from_millis(5);

#[derive(Default)]
struct ReleaseGrace {
    deadline: Option<Instant>,
}
impl ReleaseGrace {
    fn defer(&mut self, active: &Option<Active>) -> bool {
        if !active.as_ref().is_some_and(|(_, input)| input.is_some()) {
            return false;
        }
        // Duplicate releases must not keep extending a recording.
        self.deadline.get_or_insert(Instant::now() + RELEASE_GRACE);
        true
    }

    fn cancel(&mut self) -> bool {
        self.deadline.take().is_some()
    }

    async fn wait(&self) {
        match self.deadline {
            Some(deadline) => tokio::time::sleep_until(deadline).await,
            None => std::future::pending().await,
        }
    }
}

fn start(active: &mut Option<Active>, release: &mut ReleaseGrace) -> Result<&'static str> {
    if release.cancel() && active.as_ref().is_some_and(|(_, input)| input.is_some()) {
        return Ok("recording");
    }
    if active.is_some() {
        return Ok("busy");
    }
    // Linux keeps this inode available even if Cargo replaces the installed binary.
    let mut child = Command::new("/proc/self/exe")
        .arg("worker")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let stdin = child.stdin.take();
    *active = Some((child, stdin));
    Ok("recording")
}
fn stop(active: &mut Option<Active>, release: &mut ReleaseGrace) -> &'static str {
    release.cancel();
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
    let mut cfg = Config::load()?;
    if cfg.platform.is_none() {
        cfg.platform = Some(crate::platform::detect());
        cfg.save()?;
    }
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
    let mut shortcuts = crate::shortcuts::listen(&cfg).await?;
    let binding = &shortcuts.binding;
    store::log(&format!("listener ready; binding {binding}"));
    println!("Blab ready: hold {binding}. Release to transcribe and copy.");
    let root = config::runtime_dir()?.join("feedback");
    if cfg.feedback == feedback::Mode::Sounds
        && let Err(error) = feedback::prepare(&root.join("sounds"))
    {
        store::log(&format!("could not prepare feedback sounds: {error}"));
    }
    if cfg.feedback == feedback::Mode::Sounds
        && !crate::platform::available(feedback::playback_tool(cfg.plan().audio))
    {
        notify(
            "Blab · sound feedback unavailable",
            "Open Blab's Check setup for the playback helper, or choose notifications in Settings. Recording still works.",
            false,
        );
    }
    let (mut feedback, updates) = feedback::Controller::new();
    let feedback_task = tokio::spawn(feedback::run(
        updates.clone(),
        cfg.clone(),
        root.join("sounds"),
    ));
    let (activate, mut activations) = tokio::sync::mpsc::channel(1);
    let tray_task = cfg
        .tray_icon
        .then(|| tokio::spawn(tray::run(updates, root.join("icons"), activate)));
    let mut errors = feedback::errors();
    let mut worker_output: Option<tokio::process::ChildStdout> = None;
    let mut lock = crate::lock::monitor(shortcuts.connection.clone());
    let mut screen_lock = *lock.borrow();
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let mut active: Option<Active> = None;
    let mut held = false;
    let mut release = ReleaseGrace::default();
    let gate = Arc::new(paste::Gate::default());
    if screen_lock == crate::lock::State::Unlocked {
        gate.allow();
    }
    let mut paste_setup = cfg.auto_paste.then(|| Box::pin(paste::Keyboard::connect()));
    let mut paste_pending = cfg.auto_paste;
    let mut paste_problem = if cfg.auto_paste {
        "permission-unavailable: restart Blab to request keyboard access"
    } else {
        "disabled"
    }
    .to_string();
    let mut keyboard: Option<Arc<paste::Keyboard>> = None;
    let mut paste_task: Option<tokio::task::JoinHandle<()>> = None;
    loop {
        // Each take owns a fresh stdout pipe, so events from an old worker cannot
        // change the next take. No sockets, polling, or capture-side task is needed.
        if let Some((child, _)) = active.as_mut()
            && let Some(output) = child.stdout.take()
        {
            worker_output = Some(output);
            feedback.begin();
        }
        tokio::select! {
            // Handle safety events first and queued presses before release expiry.
            biased;
            state=lock.changed()=>{
                if state.is_err() { break; }
                screen_lock = *lock.borrow_and_update();
                if screen_lock == crate::lock::State::Locked { held=false; gate.block(); stop(&mut active, &mut release); feedback.release(); }
                else if screen_lock == crate::lock::State::Unlocked && !held && !active.as_ref().is_some_and(|(_, input)| input.is_some()) { gate.allow(); }
                else { gate.block(); }
            }
            _=term.recv()=>{break;}
            _=tokio::signal::ctrl_c()=>{break;}
            byte=async { match worker_output.as_mut() {Some(output)=>output.read_u8().await,None=>std::future::pending().await} }=>{
                match byte {
                    Ok(byte)=>if let Some(event)=Event::decode(byte) {feedback.event(event);},
                    Err(_)=>{worker_output=None;}
                }
            }
            Some(())=errors.recv()=>{feedback.event(Event::Error);}
            Some(())=activations.recv()=>{notify("Blab", feedback.state.label(), false);}
            result=async { match paste_setup.as_mut() { Some(setup) => setup.await, None => std::future::pending().await } }, if paste_pending=>{
                paste_pending=false;
                paste_setup=None;
                match result {
                    Ok(device)=>{
                        let device=Arc::new(device);let monitor=device.clone();
                        tokio::spawn(async move {monitor.monitor_close().await;});
                        keyboard=Some(device);store::log("native paste keyboard session ready");
                    }
                    Err(error)=>{paste_problem=format!("permission-unavailable: {error}");store::log(&paste_problem);notify("Blab · clipboard still wins","Keyboard permission wasn't granted. Your words will still be saved and copied. Restart Blab to ask again.",true);}
                }
            }
            _=async {match paste_task.as_mut(){Some(task)=>{let _=task.await;},None=>std::future::pending().await}}=>{paste_task=None;}

            event=shortcuts.events.recv()=>{
                match event {
                    Some(crate::shortcuts::Event::Pressed) if !held && screen_lock != crate::lock::State::Locked => {
                        held = true; gate.block();
                        if start(&mut active, &mut release)? == "busy" { notify("Blab · one thought at a time", "Finishing your last take. Try the shortcut again in a moment.", false); }
                    }
                    Some(crate::shortcuts::Event::Released) if held => {
                        held = false;
                        if !release.defer(&active) && screen_lock == crate::lock::State::Unlocked { gate.allow(); }
                    }
                    Some(crate::shortcuts::Event::Closed) | None => { store::log("shortcut session closed"); break; }
                    _ => {}
                }
            }
            _=release.wait()=>{
                stop(&mut active, &mut release);
                feedback.release();
                if screen_lock == crate::lock::State::Unlocked && !held { gate.allow(); }
            }
            finished=async {match active.as_mut(){Some((child,_))=>child.wait().await,None=>std::future::pending().await}}=>{
                if finished.is_err(){store::log("worker wait failed");}
                let success=finished.is_ok_and(|status|status.success());
                if !success && feedback.state != feedback::State::Error {notify("Blab · take interrupted", "Recording or transcription failed. Open Blab to check saved audio and retry.", false);}
                feedback.finished(success);
                worker_output=None;
                release.cancel();
                active=None;if screen_lock == crate::lock::State::Unlocked && !held {gate.allow();}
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
                        "start"=>if screen_lock == crate::lock::State::Locked {"locked"} else {gate.block();start(&mut active, &mut release)?},
                        "paste-status"=>if paste_pending {"permission-pending"}else if keyboard.as_ref().is_some_and(|device|device.usable()) {"ready"}else{paste_problem.as_str()},
                        "paste"=>if paste_pending {"permission-pending"}else{"blocked"},
                        "can-paste"=>if gate.ticket().is_some() {"yes"}else{"no"},
                        "shutdown"=>{let _=client.write_all(b"stopping").await;break;},
                        "stop"=>{let result=stop(&mut active, &mut release);feedback.release();if screen_lock == crate::lock::State::Unlocked && !held {gate.allow();}result},
                        "status"=>match &active {Some((_,Some(_)))=>"recording",Some(_)=>"processing",None=>"idle"},
                        _=>"unknown command",
                    };
                    let _=client.write_all(reply.as_bytes()).await;
                }
            }
        }
    }
    gate.block();
    stop(&mut active, &mut release);
    if let Some(task) = paste_task {
        let _ = tokio::time::timeout(std::time::Duration::from_secs(1), task).await;
    }
    if let Some(device) = keyboard {
        let _ = tokio::time::timeout(std::time::Duration::from_secs(1), device.close()).await;
    }
    if let Some((mut child, _)) = active {
        let _ = tokio::time::timeout(std::time::Duration::from_secs(8), child.wait()).await;
    }
    drop(feedback);
    let _ = feedback_task.await;
    if let Some(task) = tray_task {
        task.abort();
        let _ = task.await;
    }
    let _ = std::fs::remove_file(path);
    store::log("listener stopped");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::FutureExt;

    fn recording() -> Active {
        // A pipe reader stands in for the worker; no microphone or desktop access.
        let mut child = Command::new("cat")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        (child, input)
    }

    async fn reap(active: Option<Active>) {
        if let Some((mut child, input)) = active {
            assert!(input.is_none(), "capture must stop before waiting for exit");
            assert!(
                tokio::time::timeout(std::time::Duration::from_secs(3), child.wait())
                    .await
                    .unwrap()
                    .unwrap()
                    .success()
            );
        }
    }

    #[tokio::test(flavor = "current_thread")]
    async fn release_grace_does_not_arm_a_timer_when_idle() {
        let mut release = ReleaseGrace::default();
        assert!(!release.defer(&None));
        assert!(release.deadline.is_none());
        assert!(release.wait().now_or_never().is_none());
        assert!(!release.cancel());
    }

    #[tokio::test(flavor = "current_thread")]
    async fn release_grace_expires_after_five_ms_and_finishes_capture() {
        let mut active = Some(recording());
        let mut release = ReleaseGrace::default();
        let before = Instant::now();
        assert!(release.defer(&active));
        let deadline = release.deadline.unwrap();
        assert!(deadline >= before + std::time::Duration::from_millis(5));
        assert!(deadline <= Instant::now() + std::time::Duration::from_millis(5));
        assert!(active.as_ref().unwrap().1.is_some());

        release.wait().await;
        assert!(Instant::now() >= deadline);
        assert_eq!(stop(&mut active, &mut release), "processing");
        assert!(release.deadline.is_none());
        reap(active).await;
    }

    #[tokio::test(flavor = "current_thread")]
    async fn release_grace_repress_keeps_the_same_recording() {
        let mut active = Some(recording());
        let pid = active.as_ref().unwrap().0.id();
        let mut release = ReleaseGrace::default();
        assert!(release.defer(&active));

        assert_eq!(start(&mut active, &mut release).unwrap(), "recording");
        assert_eq!(active.as_ref().unwrap().0.id(), pid);
        assert!(active.as_ref().unwrap().1.is_some());
        assert!(release.deadline.is_none());
        assert!(release.wait().now_or_never().is_none());

        // A second release after resuming must still finish the take.
        assert!(release.defer(&active));
        release.wait().await;
        stop(&mut active, &mut release);
        reap(active).await;
    }

    #[tokio::test(flavor = "current_thread")]
    async fn release_grace_duplicate_releases_do_not_extend_the_deadline() {
        let mut active = Some(recording());
        let mut release = ReleaseGrace::default();
        assert!(release.defer(&active));
        let deadline = release.deadline;
        assert!(release.defer(&active));
        assert_eq!(release.deadline, deadline);
        stop(&mut active, &mut release);
        reap(active).await;
    }

    #[tokio::test(flavor = "current_thread")]
    async fn release_grace_forced_stop_cancels_delay_and_cannot_be_resumed() {
        let mut active = Some(recording());
        let mut release = ReleaseGrace::default();
        assert!(release.defer(&active));

        // Lock, explicit stop and shutdown all use this immediate stop path.
        assert_eq!(stop(&mut active, &mut release), "processing");
        assert!(release.deadline.is_none());
        assert!(active.as_ref().unwrap().1.is_none());
        assert_eq!(start(&mut active, &mut release).unwrap(), "busy");
        assert!(!release.defer(&active));
        assert!(release.wait().now_or_never().is_none());
        reap(active).await;
    }
}
