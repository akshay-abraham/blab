// SPDX-License-Identifier: GPL-3.0-only
//! Event-only feedback. The capture worker writes compact status bytes, never audio or transcript data.
use crate::{config::Config, desktop, platform::Capture, store};
use serde::{Deserialize, Serialize};
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    process::{Child, Command},
    sync::{mpsc, watch},
    time::Instant,
};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    #[default]
    Sounds,
    Notifications,
    Silent,
}
impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Sounds => "sounds",
            Self::Notifications => "notifications",
            Self::Silent => "silent",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Sounds => Self::Notifications,
            Self::Notifications => Self::Silent,
            Self::Silent => Self::Sounds,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Recording,
    Processing,
    Ready,
    Error,
    Empty,
}
impl Event {
    pub fn decode(byte: u8) -> Option<Self> {
        match byte {
            b'R' => Some(Self::Recording),
            b'P' => Some(Self::Processing),
            b'D' => Some(Self::Ready),
            b'E' => Some(Self::Error),
            b'I' => Some(Self::Empty),
            _ => None,
        }
    }
    fn byte(self) -> u8 {
        match self {
            Self::Recording => b'R',
            Self::Processing => b'P',
            Self::Ready => b'D',
            Self::Error => b'E',
            Self::Empty => b'I',
        }
    }
}
static WORKER: AtomicBool = AtomicBool::new(false);
static ERRORS: OnceLock<mpsc::Sender<()>> = OnceLock::new();
pub fn enable_worker() {
    WORKER.store(true, Ordering::Relaxed);
}
pub fn emit(event: Event) {
    if WORKER.load(Ordering::Relaxed) {
        // Dedicated stdout pipe, never transcript data. Bounded event count cannot fill it.
        let mut output = std::io::stdout().lock();
        let _ = output.write_all(&[event.byte()]);
        let _ = output.flush();
    }
}
pub fn error() {
    if WORKER.load(Ordering::Relaxed) {
        emit(Event::Error);
    } else if let Some(tx) = ERRORS.get() {
        let _ = tx.try_send(());
    }
}
pub fn errors() -> mpsc::Receiver<()> {
    let (tx, rx) = mpsc::channel(1);
    let _ = ERRORS.set(tx);
    rx
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Idle,
    Starting,
    Recording,
    Processing,
    Ready,
    Error,
}
impl State {
    pub fn icon(self) -> &'static str {
        match self {
            Self::Idle | Self::Starting | Self::Ready => "blab-idle",
            Self::Recording => "blab-recording",
            Self::Processing => "blab-processing",
            Self::Error => "blab-error",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Ready to record",
            Self::Starting => "Starting recording",
            Self::Recording => "Recording",
            Self::Processing => "Finishing transcription",
            Self::Ready => "Transcript copied",
            Self::Error => "Needs attention",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Start,
    Ready,
    Error,
}
impl Cue {
    fn filename(self) -> &'static str {
        match self {
            Self::Start => "enter_voice_mode.wav",
            Self::Ready => "exit_voice_mode.wav",
            Self::Error => "disconnected.wav",
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Snapshot {
    pub state: State,
    pub cue: Option<Cue>,
}

pub struct Controller {
    tx: watch::Sender<Snapshot>,
    pub state: State,
    released: bool,
    failed: bool,
    ready: bool,
}
impl Controller {
    pub fn new() -> (Self, watch::Receiver<Snapshot>) {
        let (tx, rx) = watch::channel(Snapshot::default());
        (
            Self {
                tx,
                state: State::Idle,
                released: true,
                failed: false,
                ready: false,
            },
            rx,
        )
    }
    fn publish(&mut self, state: State, cue: Option<Cue>) {
        self.state = state;
        self.tx.send_replace(Snapshot { state, cue });
    }
    pub fn begin(&mut self) {
        self.released = false;
        self.failed = false;
        self.ready = false;
        self.publish(State::Starting, None);
    }
    pub fn release(&mut self) {
        self.released = true;
        if matches!(self.state, State::Starting | State::Recording) {
            self.publish(State::Processing, None);
        }
    }
    pub fn event(&mut self, event: Event) {
        match event {
            Event::Recording if !self.released && self.state == State::Starting => {
                self.publish(State::Recording, Some(Cue::Start))
            }
            Event::Processing => self.release(),
            Event::Ready if !self.ready => {
                self.ready = true;
                self.failed = false;
                self.publish(State::Ready, Some(Cue::Ready));
            }
            Event::Error if !self.failed => {
                self.failed = true;
                self.publish(State::Error, Some(Cue::Error));
            }
            Event::Empty if !self.failed => self.publish(State::Idle, None),
            _ => {}
        }
    }
    pub fn finished(&mut self, success: bool) {
        if !success {
            self.event(Event::Error);
        } else if !self.failed && !self.ready {
            self.publish(State::Idle, None);
        }
    }
}

pub fn playback_tool(capture: Capture) -> &'static str {
    match capture {
        Capture::PipeWire => "pw-play",
        Capture::PulseAudio => "paplay",
        Capture::Alsa => "aplay",
    }
}
pub fn prepare(root: &Path) -> anyhow::Result<()> {
    store::private_dir(root)?;
    for (cue, bytes) in [
        (
            Cue::Start,
            include_bytes!("../assets/sounds/enter_voice_mode.wav").as_slice(),
        ),
        (
            Cue::Ready,
            include_bytes!("../assets/sounds/exit_voice_mode.wav").as_slice(),
        ),
        (
            Cue::Error,
            include_bytes!("../assets/sounds/disconnected.wav").as_slice(),
        ),
    ] {
        store::atomic(&root.join(cue.filename()), bytes)?;
    }
    Ok(())
}
fn player(capture: Capture, root: &Path, cue: Cue) -> Command {
    let mut cmd = Command::new(playback_tool(capture));
    match capture {
        Capture::PipeWire => {
            cmd.args(["--latency=20ms", "--media-role=Notification"]);
        }
        Capture::PulseAudio => {
            cmd.args(["--latency-msec=20", "--property=media.role=event"]);
        }
        Capture::Alsa => {
            cmd.arg("--quiet");
        }
    }
    cmd.arg(root.join(cue.filename()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    cmd
}
async fn cancel(child: &mut Option<Child>) {
    if let Some(mut child) = child.take() {
        let _ = child.start_kill();
        let _ = tokio::time::timeout(Duration::from_millis(200), child.wait()).await;
    }
}
pub async fn run(mut updates: watch::Receiver<Snapshot>, cfg: Config, root: PathBuf) {
    run_with_player(&mut updates, cfg.feedback, |cue| {
        player(cfg.plan().audio, &root, cue)
    })
    .await;
}
async fn run_with_player(
    updates: &mut watch::Receiver<Snapshot>,
    mode: Mode,
    mut player: impl FnMut(Cue) -> Command,
) {
    let mut child: Option<Child> = None;
    let mut deadline = Instant::now();
    loop {
        tokio::select! {
            biased;
            changed = updates.changed() => {
                if changed.is_err() { break; }
                let snapshot = *updates.borrow_and_update();
                cancel(&mut child).await;
                match (mode, snapshot.cue) {
                    (Mode::Sounds, Some(cue)) => match player(cue).spawn() {
                        Ok(playing) => { child = Some(playing); deadline = Instant::now() + Duration::from_secs(2); }
                        Err(_) => store::log("feedback sound unavailable; recording and clipboard are unaffected"),
                    },
                    (Mode::Notifications, Some(Cue::Start)) => desktop::notify("Blab · you're on", "Keep holding. Say the thing.", false),
                    (Mode::Notifications, Some(Cue::Ready)) => desktop::notify("Blab · your yapping is ready", "On your clipboard. Ctrl+V and let it rip.", false),
                    _ => {}
                }
            }
            result = async { match child.as_mut() { Some(child) => child.wait().await, None => std::future::pending().await } } => {
                if !result.is_ok_and(|status| status.success()) { store::log("feedback playback failed; recording and clipboard are unaffected"); }
                child = None;
            }
            _ = tokio::time::sleep_until(deadline), if child.is_some() => { cancel(&mut child).await; store::log("feedback playback timed out"); }
        }
    }
    cancel(&mut child).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_start_and_duplicate_errors_do_not_produce_stale_cues() {
        let (mut state, mut updates) = Controller::new();
        state.begin();
        state.release();
        updates.borrow_and_update();
        state.event(Event::Recording);
        assert!(!updates.has_changed().unwrap());
        assert_eq!(state.state, State::Processing);
        state.event(Event::Error);
        assert_eq!(updates.borrow_and_update().cue, Some(Cue::Error));
        state.event(Event::Error);
        state.finished(false);
        assert!(!updates.has_changed().unwrap());
        state.begin();
        state.event(Event::Recording);
        assert_eq!(updates.borrow().cue, Some(Cue::Start));
    }
    #[test]
    fn ready_survives_worker_exit_and_empty_takes_are_quiet() {
        let (mut state, mut updates) = Controller::new();
        state.begin();
        state.event(Event::Recording);
        state.release();
        state.event(Event::Ready);
        updates.borrow_and_update();
        state.finished(true);
        assert!(!updates.has_changed().unwrap());
        assert_eq!(updates.borrow().cue, Some(Cue::Ready));
        state.begin();
        state.release();
        state.event(Event::Empty);
        state.finished(true);
        assert_eq!(state.state, State::Idle);
        assert_eq!(updates.borrow().cue, None);
    }
    #[test]
    fn sound_assets_are_small_uncompressed_wav_files() {
        for bytes in [
            include_bytes!("../assets/sounds/enter_voice_mode.wav").as_slice(),
            include_bytes!("../assets/sounds/exit_voice_mode.wav").as_slice(),
            include_bytes!("../assets/sounds/disconnected.wav").as_slice(),
        ] {
            assert_eq!(&bytes[..4], b"RIFF");
            assert_eq!(&bytes[8..12], b"WAVE");
            assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), 48000);
            assert!(bytes.len() < 100_000);
        }
    }
    #[test]
    #[ignore = "subprocess fixture for playback lifecycle test"]
    fn sleeping_player_fixture() {
        let path =
            std::env::var_os("BLAB_TEST_PLAYER_PID").expect("fixture requires private pid file");
        std::fs::write(path, std::process::id().to_string()).unwrap();
        std::thread::sleep(Duration::from_secs(30));
    }
    #[tokio::test]
    async fn obsolete_and_stalled_players_are_killed_and_reaped() {
        let root = std::env::temp_dir().join(format!("blab-player-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let pid_file = root.join("pid");
        let (mut state, mut updates) = Controller::new();
        let player_pid = pid_file.clone();
        let task = tokio::spawn(async move {
            run_with_player(&mut updates, Mode::Sounds, |_| {
                let mut cmd = Command::new(std::env::current_exe().unwrap());
                cmd.args([
                    "--exact",
                    "feedback::tests::sleeping_player_fixture",
                    "--ignored",
                    "--nocapture",
                ])
                .env("BLAB_TEST_PLAYER_PID", &player_pid)
                .kill_on_drop(true);
                cmd
            })
            .await;
        });
        for cancel_by_release in [true, false] {
            state.begin();
            state.event(Event::Recording);
            tokio::time::timeout(Duration::from_secs(5), async {
                while !pid_file.exists() {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .unwrap();
            let pid = std::fs::read_to_string(&pid_file).unwrap();
            let proc = PathBuf::from(format!("/proc/{}", pid.trim()));
            assert!(proc.exists());
            if cancel_by_release {
                state.release();
            }
            tokio::time::timeout(Duration::from_secs(5), async {
                while proc.exists() {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .expect("obsolete/timed-out child was reaped");
            std::fs::remove_file(&pid_file).unwrap();
        }
        drop(state);
        task.await.unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
}
