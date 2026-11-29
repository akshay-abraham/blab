// SPDX-License-Identifier: GPL-3.0-only
//! Real Linux PTY checks. No microphone, network requests, or real API keys.
#![cfg(target_os = "linux")]
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::fd::{AsRawFd, FromRawFd},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

struct Terminal {
    master: File,
    child: Child,
    output: Vec<u8>,
    parser: vt100::Parser,
}
impl Terminal {
    fn spawn(root: &Path, args: &[&str], rows: u16, columns: u16) -> Self {
        let mut master = -1;
        let mut slave = -1;
        let size = libc::winsize {
            ws_row: rows,
            ws_col: columns,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        // SAFETY: openpty initializes these descriptors; size points to a valid winsize.
        assert_eq!(
            unsafe {
                libc::openpty(
                    &mut master,
                    &mut slave,
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    &size,
                )
            },
            0
        );
        // SAFETY: successful openpty returned newly owned file descriptors.
        let (master, slave) = unsafe { (File::from_raw_fd(master), File::from_raw_fd(slave)) };
        // SAFETY: both descriptors are owned; prevent inheriting the PTY master.
        unsafe {
            libc::fcntl(master.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC);
            libc::fcntl(slave.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC);
        }
        let mut command = Command::new(env!("CARGO_BIN_EXE_blab"));
        command
            .args(args)
            .env("TERM", "xterm-256color")
            .env("HOME", root.join("home"))
            .env("XDG_RUNTIME_DIR", root.join("runtime"))
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}", root.join("no-desktop-bus").display()),
            )
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("XDG_STATE_HOME", root.join("state"))
            .stdin(Stdio::from(slave.try_clone().unwrap()))
            .stdout(Stdio::from(slave.try_clone().unwrap()))
            .stderr(Stdio::from(slave));
        for (key, _) in std::env::vars_os() {
            if key.to_string_lossy().starts_with("GROQ_API_KEY") {
                command.env_remove(key);
            }
        }
        Self {
            master,
            child: command.spawn().unwrap(),
            output: Vec::new(),
            parser: vt100::Parser::new(rows, columns, 0),
        }
    }
    fn read_for(&mut self, duration: Duration) {
        let deadline = Instant::now() + duration;
        while Instant::now() < deadline {
            let mut descriptor = libc::pollfd {
                fd: self.master.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: descriptor is valid for one pollfd; the file stays open here.
            if unsafe { libc::poll(&mut descriptor, 1, 30) } > 0 {
                let mut bytes = [0; 65536];
                match self.master.read(&mut bytes) {
                    Ok(0) | Err(_) => return,
                    Ok(n) => {
                        self.output.extend_from_slice(&bytes[..n]);
                        self.parser.process(&bytes[..n]);
                    }
                }
            }
        }
    }
    fn screen(&self) -> String {
        self.parser
            .screen()
            .contents()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect()
    }
    fn wait_for(&mut self, text: &str) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !self.screen().contains(text) {
            assert!(
                Instant::now() < deadline,
                "TUI did not display {text:?}: {}",
                self.screen()
            );
            assert!(
                self.child.try_wait().unwrap().is_none(),
                "TUI exited unexpectedly: {}",
                self.screen()
            );
            self.read_for(Duration::from_millis(50));
        }
    }
    fn send(&mut self, bytes: &[u8]) {
        self.master.write_all(bytes).unwrap();
        self.read_for(Duration::from_millis(100));
    }
    fn resize(&mut self, rows: u16, columns: u16) {
        self.parser.set_size(rows, columns);
        let size = libc::winsize {
            ws_row: rows,
            ws_col: columns,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        // SAFETY: valid PTY descriptor, winsize pointer and child process ID.
        unsafe {
            assert_eq!(
                libc::ioctl(self.master.as_raw_fd(), libc::TIOCSWINSZ, &size),
                0
            );
            libc::kill(self.child.id() as i32, libc::SIGWINCH);
        }
    }
    fn finish(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            assert!(Instant::now() < deadline, "TUI did not exit");
            thread::sleep(Duration::from_millis(20));
        }
        self.read_for(Duration::from_millis(50));
        assert!(
            self.output.windows(8).any(|bytes| bytes == b"\x1b[?1049l"),
            "Alternate screen not restored"
        );
    }
}
impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn onboarding_navigation_hidden_input_and_retry_access() {
    let root = Scratch(std::env::temp_dir().join(format!("blab-terminal-{}", std::process::id())));
    fs::create_dir_all(root.0.join("config/blab")).unwrap();
    let config = root.0.join("config/blab/config.toml");
    let keyfile = root.0.join("config/blab/keys.env");
    fs::write(&keyfile, "GROQ_API_KEY=not-a-real-key\n").unwrap();
    fs::write(
        &config,
        format!("key_file = {:?}\n", keyfile.to_str().unwrap()),
    )
    .unwrap();
    let legacy = fs::read(&config).unwrap();
    let legacy_path = config;
    let config = root.0.join("config/blab/config-v3.toml");
    {
        let mut terminal = Terminal::spawn(&root.0, &["setup"], 15, 60);
        terminal.wait_for("Resizeterminal");
        terminal.resize(30, 110);
        terminal.wait_for("Step1of6");
        terminal.send(b"\x1b[C");
        terminal.wait_for("CHECKGlobalShortcutsportal");
        terminal.wait_for("sskipchecks");
        terminal.send(b"s");
        terminal.wait_for("Step2of6");
        terminal.send(b"\x1b[D");
        terminal.send(b"\x1b[D");
        terminal.wait_for("Controlcenter");
        terminal.send(b"\x1b[C");
        terminal.wait_for("aadd·iimport");
        terminal.send(b"\x1b[D\x1b[B\x1b[C");
        terminal.wait_for("Holdshortcut");
        terminal.send(b"\x1b[C");
        terminal.wait_for("Holdshortcut(forexampleMeta+Space)");
        terminal.send(b"\x1b[H\x15Ctrl+Alt+Space\r");
        let deadline = Instant::now() + Duration::from_secs(5);
        while !fs::read_to_string(&config)
            .unwrap()
            .contains("shortcut = \"Ctrl+Alt+Space\"")
        {
            assert!(
                Instant::now() < deadline,
                "Shortcut save did not complete: {}",
                terminal.screen()
            );
            terminal.read_for(Duration::from_millis(50));
        }
        let saved = fs::read_to_string(&config).unwrap();
        assert!(saved.contains("shortcut = \"Ctrl+Alt+Space\""));
        assert!(saved.contains("setup_complete = false"));
        assert_eq!(
            fs::read(&legacy_path).unwrap(),
            legacy,
            "The running 0.2 listener's config must stay readable"
        );
        terminal.send(b"\x1b[D\x1b[A\x1b[C");
        terminal.send(b"a");
        terminal.wait_for("AddGroqAPIkey(hidden)");
        terminal.send(b"DO_NOT_ECHO_THIS_TEST_INPUT");
        assert!(!terminal.screen().contains("DO_NOT_ECHO_THIS_TEST_INPUT"));
        terminal.send(b"\x1b");
        terminal.send(b"\x03");
        terminal.finish();
    }
    fs::write(
        &config,
        fs::read_to_string(&config)
            .unwrap()
            .replace("setup_complete = false", "setup_complete = true"),
    )
    .unwrap();
    {
        let mut terminal = Terminal::spawn(&root.0, &[], 30, 110);
        terminal.wait_for("Controlcenter");
        assert!(!terminal.screen().contains("Step1of6"));
        // Opening the control center must work without a desktop bus or listener.
        assert!(!terminal.screen().contains("GlobalShortcutsportal"));
        terminal.send(b"p");
        terminal.wait_for("Privacy&permissions");
        terminal.wait_for("https://github.com/akshay-abraham/blab");
        terminal.wait_for("unencrypted");
        terminal.resize(24, 80);
        terminal.read_for(Duration::from_millis(100));
        terminal.send(b"\x1b[D");
        terminal.send(b"q");
        terminal.finish();
    }
    let take = root.0.join("state/blab/sessions/123456-test");
    fs::create_dir_all(&take).unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    fs::write(
        take.join("session.json"),
        format!(r#"{{"status":"needs-retry","created":{now},"seconds":1.0,"chunks":1}}"#),
    )
    .unwrap();
    fs::write(take.join("chunk-0000.wav"), [0; 46]).unwrap();
    {
        let mut terminal = Terminal::spawn(&root.0, &["retry"], 30, 110);
        terminal.wait_for("Savedrecordings:chooseatake");
        terminal.wait_for("audiosaved");
        terminal.send(b"\x1b[C");
        terminal.wait_for("Retrytranscription");
        terminal.wait_for("Openaudiofolder");
        terminal.send(b"\x1b[D");
        terminal.send(b"q");
        terminal.finish();
    }
}

#[test]
fn provider_choice_key_skip_and_paste_consent_are_persisted() {
    let root =
        Scratch(std::env::temp_dir().join(format!("blab-onboarding-{}", std::process::id())));
    fs::create_dir_all(root.0.join("config/blab")).unwrap();
    let mut terminal = Terminal::spawn(&root.0, &["setup"], 24, 80);
    terminal.wait_for("Step1of6");
    terminal.send(b"s\r");
    terminal.wait_for("ChooseyourHOLDshortcut");
    terminal.send(b"\r");
    terminal.wait_for("Step3of6");
    terminal.send(b"\r");
    terminal.wait_for("Ollama");
    terminal.wait_for("Sarvam");
    terminal.wait_for("OpenAI");
    terminal.send(b"\x1b[B\x1b[B\r");
    terminal.wait_for("Step4of6");
    terminal.send(b"s");
    terminal.wait_for("Step5of6");
    terminal.wait_for("Copyonly");
    let config = root.0.join("config/blab/config-v3.toml");
    let saved = fs::read_to_string(&config).unwrap();
    assert!(saved.contains("provider = \"sarvam\""));
    assert!(saved.contains("auto_paste = false"));
    terminal.send(b"\x1b[B\r");
    terminal.wait_for("Step6of6");
    assert!(
        fs::read_to_string(config)
            .unwrap()
            .contains("auto_paste = true")
    );
    terminal.send(b"\x03");
    terminal.finish();
}

#[test]
fn skipped_cloud_key_leaves_the_microphone_pipeline_off() {
    let root = Scratch(std::env::temp_dir().join(format!("blab-no-key-{}", std::process::id())));
    fs::create_dir_all(root.0.join("config/blab")).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_blab"));
    command
        .arg("worker")
        .env("HOME", root.0.join("home"))
        .env("XDG_CONFIG_HOME", root.0.join("config"))
        .env("XDG_STATE_HOME", root.0.join("state"))
        .env("XDG_RUNTIME_DIR", root.0.join("runtime"))
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}", root.0.join("no-bus").display()),
        );
    for (key, _) in std::env::vars_os() {
        if [
            "GROQ_API_KEY",
            "OPENAI_API_KEY",
            "SARVAM_API_KEY",
            "OLLAMA_API_KEY",
        ]
        .iter()
        .any(|prefix| key.to_string_lossy().starts_with(prefix))
        {
            command.env_remove(key);
        }
    }
    let output = command.output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("No API key configured"));
    assert!(!root.0.join("state/blab/sessions").exists());
    assert!(!root.0.join("runtime/blab/record.lock").exists());
}
