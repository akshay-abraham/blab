// SPDX-License-Identifier: GPL-3.0-only
mod audio;
mod config;
mod desktop;
mod feedback;
mod lock;
mod paste;
mod pause;
mod platform;
mod provider;
mod setup;
mod shortcuts;
mod store;
mod transcribe;
mod tray;
mod worker;

fn main() {
    // Owner-only files for recordings, credentials, logs, and IPC.
    // SAFETY: called before creating any threads.
    unsafe {
        libc::umask(0o077);
    }
    if let Err(error) = run() {
        eprintln!("Blab: {error:#}");
        store::log("command failed; diagnostic printed to invoking terminal");
        std::process::exit(1);
    }
}
fn run() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str).unwrap_or("dashboard") {
        "daemon" | "server" => desktop::daemon(),
        "worker" => {
            feedback::enable_worker();
            worker::record()
        }
        "start" | "stop" | "status" | "paste-status" => {
            println!("{}", desktop::control(&args[0])?);
            Ok(())
        }
        "setup" => setup::run(&args[1..], true),
        "dashboard" | "tui" => setup::run(args.get(1..).unwrap_or_default(), false),
        "keys" => {
            let cfg = config::Config::load()?;
            for status in transcribe::Pool::new(&cfg)?.health(&cfg.model) {
                println!("{status}");
            }
            Ok(())
        }
        "retry" => match args.get(1) {
            Some(path) => worker::retry(&std::path::PathBuf::from(path)),
            None => setup::run(&["--recordings".into()], false),
        },
        "copy" => {
            let text = std::fs::read_to_string(config::state_dir().join("latest.txt"))?;
            desktop::clipboard(&text)
        }
        "doctor" => setup::doctor(),
        "version" | "--version" => {
            println!("Blab {} · GPLv3", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "help" | "--help" | "-h" => {
            println!(
                "Blab · Hold to speak. Release to copy.\n\n  blab                Control center: keys, settings, checks, recovery\n  blab setup          Guided onboarding: checks, shortcut, API key\n  blab doctor         Check this desktop's prerequisites\n  blab daemon         Listen for the configured hold shortcut\n  blab status         Show idle / recording / processing\n  blab paste-status   Check native keyboard-paste permission\n  blab start          Start recording through the running listener\n  blab stop           Stop recording and finish transcription\n  blab keys           Check each key (never prints full keys)\n  blab retry          Open saved audio and retry actions\n  blab retry DIR      Resume a particular saved recording\n  blab copy           Copy the latest transcript again\n\nDefault shortcut: Meta+Space. Clipboard first; best-effort automatic paste.\nConfig: ~/.config/blab/  Data/logs: ~/.local/state/blab/\nLicense: GPL-3.0-only"
            );
            Ok(())
        }
        _ => anyhow::bail!("Unknown command; run blab help"),
    }
}
