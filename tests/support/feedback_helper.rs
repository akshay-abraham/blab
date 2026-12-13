// SPDX-License-Identifier: GPL-3.0-only
//! Compiled by the integration test into its private temporary directory.
//! These Rust stand-ins never access real desktop or audio resources.
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::PathBuf,
};
fn main() {
    let root = PathBuf::from(std::env::var_os("BLAB_TEST_ROOT").expect("private test root"));
    let invoked = std::env::args_os().next().unwrap();
    let invoked = std::path::Path::new(&invoked)
        .file_name()
        .unwrap()
        .to_str()
        .unwrap();
    match invoked {
        "arecord" => {
            let mode = std::env::var("BLAB_TEST_RECORDER").unwrap();
            if matches!(mode.as_str(), "record" | "eof") {
                std::io::stdout()
                    .write_all(&fs::read(root.join("audio.pcm")).unwrap())
                    .unwrap();
                std::io::stdout().flush().unwrap();
            }
            if mode == "eof" {
                return;
            }
            // The worker keeps stdin open and sends SIGINT to finish capture.
            let _ = std::io::stdin().read(&mut [0]);
        }
        "aplay" => {
            if std::env::var("BLAB_TEST_PLAYER").as_deref() == Ok("fail") {
                std::process::exit(1);
            }
            for arg in std::env::args_os().skip(1) {
                let path = PathBuf::from(arg);
                if path.extension().is_some_and(|ext| ext == "wav") {
                    let mut log = OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(root.join("cues"))
                        .unwrap();
                    writeln!(log, "{}", path.file_name().unwrap().to_string_lossy()).unwrap();
                }
            }
        }
        "wl-copy" => {
            let mut text = Vec::new();
            std::io::stdin().read_to_end(&mut text).unwrap();
            fs::write(root.join("clipboard"), text).unwrap();
        }
        "notify-send" => {
            let mut log = OpenOptions::new()
                .create(true)
                .append(true)
                .open(root.join("notices"))
                .unwrap();
            writeln!(log, "notice").unwrap();
        }
        _ => panic!("unexpected fixture invocation"),
    }
}
