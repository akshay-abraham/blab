// SPDX-License-Identifier: GPL-3.0-only
mod audio;
mod config;
mod desktop;
mod groq;
mod setup;
mod store;
mod worker;

fn main() {
    // Owner-only files for recordings, credentials, logs, and IPC.
    // SAFETY: called before creating any threads.
    unsafe {
        libc::umask(0o077);
    }
    if let Err(error) = run() {
        eprintln!("Vox: {error:#}");
        store::log("command failed; diagnostic printed to invoking terminal");
        std::process::exit(1);
    }
}
fn run() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str).unwrap_or("help") {
        "daemon" => desktop::daemon(),
        "worker" => worker::record(),
        "start" | "stop" | "status" => {
            println!("{}", desktop::control(&args[0])?);
            Ok(())
        }
        "setup" => setup::run(&args[1..]),
        "keys" => {
            let cfg = config::Config::load()?;
            for status in groq::Pool::new(&cfg)?.health(&cfg.model) {
                println!("{status}");
            }
            Ok(())
        }
        "retry" => {
            worker::retry(&std::path::PathBuf::from(args.get(1).ok_or_else(|| {
                anyhow::anyhow!("Usage: vox retry SESSION_DIRECTORY")
            })?))
        }
        "copy" => {
            let text = std::fs::read_to_string(config::state_dir().join("latest.txt"))?;
            desktop::clipboard(&text)
        }
        "doctor" => setup::doctor(),
        "version" | "--version" => {
            println!("Vox {} · GPLv3", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "help" | "--help" | "-h" => {
            println!(
                "Vox · Hold to speak. Release to copy.\n\n  vox setup          Terminal setup, key pool, health checks, recovery\n  vox doctor         Check this desktop's prerequisites\n  vox daemon         Listen for the configured hold shortcut\n  vox status         Show idle / recording / processing\n  vox start          Start recording through the running listener\n  vox stop           Stop recording and finish transcription\n  vox keys           Check each key (never prints full keys)\n  vox retry DIR      Resume a saved recording\n  vox copy           Copy the latest transcript again\n\nDefault shortcut: Meta+Space. No automatic typing.\nConfig: ~/.config/vox/  Data/logs: ~/.local/state/vox/\nLicense: GPL-3.0-only"
            );
            Ok(())
        }
        _ => anyhow::bail!("Unknown command; run vox help"),
    }
}
