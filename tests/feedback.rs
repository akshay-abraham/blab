// SPDX-License-Identifier: GPL-3.0-only
//! Full listener/worker flow with synthetic audio and private helpers. No real
//! microphone, speakers, clipboard, keyboard injection, or provider credentials.
#![cfg(target_os = "linux")]
use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    os::unix::{fs::PermissionsExt, net::UnixStream},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::OnceLock,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

struct Desktop {
    root: PathBuf,
    child: Child,
}
impl Desktop {
    fn new(recorder: &str, player: &str, endpoint: &str, mode: &str) -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("blab-feedback-{}-{nonce}", std::process::id()));
        for dir in ["bin", "config/blab", "state", "runtime"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let helper = root.join("bin/feedback-helper");
        fs::write(&helper, helper_binary()).unwrap();
        fs::set_permissions(&helper, fs::Permissions::from_mode(0o700)).unwrap();
        for name in ["arecord", "aplay", "wl-copy", "notify-send"] {
            std::os::unix::fs::symlink("feedback-helper", root.join("bin").join(name)).unwrap();
        }
        let pcm: Vec<_> = (0..16000).flat_map(|_| 1000_i16.to_le_bytes()).collect();
        fs::write(root.join("audio.pcm"), pcm).unwrap();
        fs::write(root.join("config/blab/config-v3.toml"), format!(
            "provider = 'ollama'\nmodel = 'whisper'\nlocal_url = '{endpoint}'\nauto_paste = false\nfeedback = '{mode}'\ntray_icon = false\n[platform]\naudio = 'alsa'\nclipboard = 'wayland'\nshortcut = 'external'\nstartup = 'autostart'\n"
        )).unwrap();
        let child = Command::new(env!("CARGO_BIN_EXE_blab"))
            .arg("daemon")
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("XDG_STATE_HOME", root.join("state"))
            .env("XDG_RUNTIME_DIR", root.join("runtime"))
            .env("BLAB_TEST_ROOT", &root)
            .env("BLAB_TEST_RECORDER", recorder)
            .env("BLAB_TEST_PLAYER", player)
            .env(
                "PATH",
                std::env::join_paths(
                    std::iter::once(root.join("bin"))
                        .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
                )
                .unwrap(),
            )
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                "unix:path=/nonexistent-blab-test-bus",
            )
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let desktop = Self { root, child };
        desktop.wait_for(|| desktop.control("status").is_some());
        desktop
    }
    fn control(&self, request: &str) -> Option<String> {
        let mut stream = UnixStream::connect(self.root.join("runtime/blab/control.sock")).ok()?;
        stream.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
        stream.write_all(request.as_bytes()).ok()?;
        stream.shutdown(std::net::Shutdown::Write).ok()?;
        let mut reply = String::new();
        stream.read_to_string(&mut reply).ok()?;
        Some(reply)
    }
    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.root.join(name)).unwrap_or_default()
    }
    fn wait_for_audio(&self) {
        self.wait_for(|| {
            self.root
                .join("state/blab/sessions")
                .read_dir()
                .is_ok_and(|entries| {
                    entries.flatten().any(|entry| {
                        entry
                            .path()
                            .join("live-0000.pcm")
                            .metadata()
                            .is_ok_and(|metadata| metadata.len() >= 32000)
                    })
                })
        });
    }
    fn wait_for(&self, condition: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(15);
        while !condition() {
            assert!(
                Instant::now() < deadline,
                "timed out; log: {}",
                self.read("state/blab/logs/blab.log")
            );
            thread::sleep(Duration::from_millis(10));
        }
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        let _ = self.control("shutdown");
        let deadline = Instant::now() + Duration::from_secs(3);
        while matches!(self.child.try_wait(), Ok(None)) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.root);
    }
}

const RECORD: &str = "record";
const PLAYER: &str = "success";

fn helper_binary() -> &'static [u8] {
    static HELPER: OnceLock<Vec<u8>> = OnceLock::new();
    HELPER.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("blab-helper-build-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let binary = root.join("feedback-helper");
        let compiler = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        let status = Command::new(compiler)
            .args(["--edition=2024", "--crate-name", "feedback_helper"])
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/support/feedback_helper.rs"
            ))
            .arg("-o")
            .arg(&binary)
            .status()
            .unwrap();
        assert!(status.success(), "Rust fixture helper must compile");
        let bytes = fs::read(binary).unwrap();
        fs::remove_dir_all(root).unwrap();
        bytes
    })
}

fn provider() -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}/v1", listener.local_addr().unwrap());
    let task = thread::spawn(move || {
        listener.set_nonblocking(true).unwrap();
        let deadline = Instant::now() + Duration::from_secs(60);
        let mut stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(Instant::now() < deadline, "provider was never called");
                    thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("{error}"),
            }
        };
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut request = Vec::new();
        let mut bytes = [0; 4096];
        loop {
            let count = stream.read(&mut bytes).unwrap();
            assert!(count > 0);
            request.extend_from_slice(&bytes[..count]);
            if let Some(end) = request.windows(4).position(|w| w == b"\r\n\r\n") {
                let header = String::from_utf8_lossy(&request[..end]).to_ascii_lowercase();
                let length: usize = header
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length:"))
                    .unwrap()
                    .trim()
                    .parse()
                    .unwrap();
                if request.len() >= end + 4 + length {
                    break;
                }
            }
        }
        let body = r#"{"text":"Hello from the private feedback test."}"#;
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    });
    (endpoint, task)
}

#[test]
fn successful_take_has_only_start_and_clipboard_ready_cues() {
    let (endpoint, response) = provider();
    let desktop = Desktop::new(RECORD, PLAYER, &endpoint, "sounds");
    assert_eq!(desktop.control("start").as_deref(), Some("recording"));
    desktop.wait_for(|| desktop.read("cues").contains("enter_voice_mode.wav"));
    desktop.wait_for_audio();
    assert_eq!(desktop.control("stop").as_deref(), Some("processing"));
    desktop.wait_for(|| {
        desktop.control("status").as_deref() == Some("idle")
            && desktop.read("cues").contains("exit_voice_mode.wav")
    });
    response.join().unwrap();
    assert_eq!(
        desktop.read("cues"),
        "enter_voice_mode.wav\nexit_voice_mode.wav\n"
    );
    assert_eq!(
        desktop.read("clipboard"),
        "Hello from the private feedback test."
    );
    assert_eq!(desktop.read("notices"), "");
}

#[test]
fn stalled_microphone_gets_one_error_cue_and_a_bounded_startup() {
    let desktop = Desktop::new("stall", PLAYER, "http://127.0.0.1:9/v1", "sounds");
    let began = Instant::now();
    desktop.control("start").unwrap();
    desktop.wait_for(|| {
        desktop.read("cues").contains("disconnected.wav")
            && desktop.control("status").as_deref() == Some("idle")
    });
    assert!(began.elapsed() >= Duration::from_secs(5));
    assert_eq!(desktop.read("cues"), "disconnected.wav\n");
    assert_eq!(desktop.read("notices"), "notice\n");
}

#[test]
fn failed_playback_never_blocks_clipboard_delivery() {
    let (endpoint, response) = provider();
    let desktop = Desktop::new(RECORD, "fail", &endpoint, "sounds");
    desktop.control("start").unwrap();
    desktop.wait_for(|| {
        desktop
            .read("state/blab/logs/blab.log")
            .contains("feedback playback failed")
    });
    desktop.wait_for_audio();
    desktop.control("stop").unwrap();
    desktop.wait_for(|| desktop.control("status").as_deref() == Some("idle"));
    response.join().unwrap();
    assert_eq!(
        desktop.read("clipboard"),
        "Hello from the private feedback test."
    );
    assert_eq!(desktop.read("notices"), "");
}

#[test]
fn empty_tap_never_plays_a_success_or_stale_start_cue() {
    let desktop = Desktop::new("stall", PLAYER, "http://127.0.0.1:9/v1", "sounds");
    desktop.control("start").unwrap();
    desktop.control("stop").unwrap();
    desktop.wait_for(|| desktop.control("status").as_deref() == Some("idle"));
    assert_eq!(desktop.read("cues"), "");
    assert_eq!(desktop.read("notices"), "");
}

#[test]
fn silent_mode_and_tray_off_start_no_player() {
    let (endpoint, response) = provider();
    let desktop = Desktop::new(RECORD, PLAYER, &endpoint, "silent");
    desktop.control("start").unwrap();
    desktop.wait_for_audio();
    desktop.control("stop").unwrap();
    desktop.wait_for(|| desktop.control("status").as_deref() == Some("idle"));
    response.join().unwrap();
    assert_eq!(desktop.read("cues"), "");
    assert_eq!(desktop.read("notices"), "");
    assert!(!desktop.read("clipboard").is_empty());
}

#[test]
fn notification_mode_has_start_and_ready_but_no_stop_popup() {
    let (endpoint, response) = provider();
    let desktop = Desktop::new(RECORD, PLAYER, &endpoint, "notifications");
    desktop.control("start").unwrap();
    desktop.wait_for(|| desktop.read("notices") == "notice\n");
    desktop.wait_for_audio();
    desktop.control("stop").unwrap();
    desktop.wait_for(|| {
        desktop.control("status").as_deref() == Some("idle")
            && desktop.read("notices") == "notice\nnotice\n"
    });
    response.join().unwrap();
    assert_eq!(desktop.read("cues"), "");
    assert!(!desktop.read("clipboard").is_empty());
}

#[test]
fn worker_startup_failure_still_gets_an_explanation_and_error_cue() {
    let desktop = Desktop::new(RECORD, PLAYER, "http://127.0.0.1:9/v1", "sounds");
    fs::write(
        desktop.root.join("config/blab/config-v3.toml"),
        "invalid = [",
    )
    .unwrap();
    desktop.control("start").unwrap();
    desktop.wait_for(|| {
        desktop.control("status").as_deref() == Some("idle")
            && desktop.read("cues").contains("disconnected.wav")
            && !desktop.read("notices").is_empty()
    });
    assert_eq!(desktop.read("cues"), "disconnected.wav\n");
    assert_eq!(desktop.read("notices"), "notice\n");
}

#[test]
fn unexpectedly_ended_microphone_is_an_error_even_after_valid_audio() {
    let (endpoint, response) = provider();
    let desktop = Desktop::new("eof", PLAYER, &endpoint, "sounds");
    desktop.control("start").unwrap();
    desktop.wait_for(|| {
        desktop.control("status").as_deref() == Some("idle")
            && desktop.read("cues").contains("disconnected.wav")
    });
    response.join().unwrap();
    assert_eq!(desktop.read("cues").matches("disconnected.wav").count(), 1);
    assert!(!desktop.read("cues").contains("exit_voice_mode.wav"));
    assert!(desktop.read("clipboard").is_empty());
    assert_eq!(desktop.read("notices"), "notice\n");
}
