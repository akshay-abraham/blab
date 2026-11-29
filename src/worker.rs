// SPDX-License-Identifier: GPL-3.0-only
use crate::{
    audio,
    config::{self, Config},
    desktop, store,
    transcribe::{self, Pool},
};
use anyhow::{Context, Result, bail};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Stdio},
    sync::{Arc, Mutex, mpsc},
    thread,
};

struct Recorder {
    child: Child,
    stop_requested: bool,
}
impl Drop for Recorder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
fn interrupt(child: &Arc<Mutex<Recorder>>) {
    if let Ok(mut guard) = child.lock()
        && guard.child.try_wait().ok().flatten().is_none()
    {
        // SAFETY: this child is owned and has not been reaped while the lock is held.
        guard.stop_requested = true;
        unsafe {
            libc::kill(guard.child.id() as i32, libc::SIGINT);
        }
    }
}
pub fn record() -> Result<()> {
    let cfg = Config::load()?;
    if cfg.provider.needs_key() && cfg.keys().is_err() {
        desktop::notify(
            "Blab · bring a key to the yap party",
            "No API key configured. Open blab, choose your provider, then add a key. Your microphone stayed off.",
            true,
        );
        bail!("No API key configured");
    }
    let runtime = config::runtime_dir()?;
    store::private_dir(&runtime)?;
    let _exclusive = store::Lock::acquire(&runtime.join("record.lock"))?;
    let path = store::session()?;
    let _session_lock = store::Lock::acquire(&path.join(".lock"))?;
    let result = record_inner(&path, &cfg);
    let _ = store::cleanup(&cfg);
    match result {
        Ok(()) => Ok(()),
        Err(error) => {
            failed_recording(&path);
            Err(error)
        }
    }
}
fn failed_recording(path: &Path) {
    let chunks = store::chunks(path).unwrap_or_default();
    let seconds = chunks
        .last()
        .map(|c| c.start_seconds + c.duration_seconds)
        .unwrap_or_default();
    let _ = store::state(path, "needs-retry", seconds, chunks.len());
    if store::has_audio(path) {
        store::log("transcription incomplete; saved audio protected for retention period");
        desktop::notify(
            "Blab · don't worry, yaar",
            &format!(
                "Your saved audio isn't going to ashes. Run blab retry, pick this take, then Retry transcription. Kept for at least 15 days here: {}",
                path.display()
            ),
            true,
        );
    } else {
        desktop::notify(
            "Blab · couldn't save a take",
            "No usable audio reached disk. Open blab for microphone and storage checks. Any existing transcripts are kept.",
            true,
        );
    }
}
fn record_inner(path: &Path, cfg: &Config) -> Result<()> {
    if store::tree_bytes(&config::state_dir().join("sessions")) >= cfg.max_storage_mb * 1024 * 1024
    {
        bail!(
            "Recording storage is full. Saved audio is protected; raise the storage limit in blab Settings."
        );
    }
    let mut native = audio::recording_command(cfg)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("Cannot start PipeWire recorder")?;
    let stdout = native.stdout.take().context("No recorder output")?;
    let native = Arc::new(Mutex::new(Recorder {
        child: native,
        stop_requested: false,
    }));
    // A stalled source may stop delivering samples; bound wall time as well.
    let (timer_cancel, timer_done) = mpsc::channel::<()>();
    let deadline_child = native.clone();
    let maximum = cfg.max_record_seconds;
    thread::spawn(move || {
        if matches!(
            timer_done.recv_timeout(std::time::Duration::from_secs(u64::from(maximum))),
            Err(mpsc::RecvTimeoutError::Timeout)
        ) {
            interrupt(&deadline_child);
        }
    });
    let stop = native.clone();
    // Closing the private stdin pipe is the release event; it cannot be lost in a startup race.
    thread::spawn(move || {
        let mut byte = [0];
        let _ = std::io::stdin().read(&mut byte);
        interrupt(&stop);
    });
    let (tx, rx) = mpsc::channel();
    let dir = path.to_path_buf();
    let config = cfg.clone();
    let stopper = native.clone();
    let reader = thread::spawn(move || {
        let result = audio::capture(stdout, &dir, &config, tx);
        // Closing stdout also stops capture when the storage ceiling or time limit is reached.
        interrupt(&stopper);
        if result.as_ref().is_ok_and(|(seconds, _)| *seconds >= 0.15) {
            desktop::notify(
                "Blab · putting a bow on that…",
                "Recording stopped. Finishing the last bit.",
                false,
            );
        }
        result
    });
    // Capture is already running before notifications, credentials, or TLS client setup.
    store::state(path, "recording", 0.0, 0)?;
    crate::provider::RecordingProvider::save(path, cfg)?;
    desktop::notify("Blab · you're on", "Keep holding. Say the thing.", false);
    store::log("recording started");
    let (mut pool, mut failed) = match Pool::new(cfg) {
        Ok(pool) => (Some(pool), None),
        Err(error) => {
            interrupt(&native);
            (None, Some(error))
        }
    };
    let mut journal = transcribe::Journal::new(path)?;
    for chunk in rx {
        // Keep recording to disk after an API failure; retry can resume the journal later.
        if failed.is_some() {
            continue;
        }
        match pool
            .as_mut()
            .expect("API client exists when no error is recorded")
            .transcribe(path, &chunk, cfg)
            .and_then(|pieces| journal.save(path, &chunk, &pieces))
        {
            Ok(()) => {}
            Err(error) => {
                failed = Some(error);
            }
        }
    }
    let (seconds, count) = reader
        .join()
        .map_err(|_| anyhow::anyhow!("Audio worker panicked"))??;
    drop(timer_cancel);
    let mut guard = native
        .lock()
        .map_err(|_| anyhow::anyhow!("Recorder lock failed"))?;
    let status = guard.child.wait()?;
    let stopped = guard.stop_requested;
    drop(guard);
    if !status.success() && !stopped {
        bail!("PipeWire recording failed; check microphone availability");
    }
    if let Some(error) = failed {
        return Err(error);
    }
    if seconds < 0.15 || count == 0 {
        store::state(path, "empty", seconds, count)?;
        desktop::notify(
            "Blab · blink and you missed it",
            "Hold the shortcut while speaking. The clipboard was kept.",
            false,
        );
        return Ok(());
    }
    store::state(path, "processing", seconds, count)?;
    finish(path, seconds, count, true, &journal.into_text())
}
pub fn retry(path: &Path) -> Result<()> {
    let mut cfg = Config::load()?;
    let root = config::state_dir().join("sessions").canonicalize()?;
    let path = path.canonicalize()?;
    if path.parent() != Some(root.as_path()) {
        bail!("Choose a recording from Blab's sessions directory");
    }
    crate::provider::RecordingProvider::restore(&path, &mut cfg)?;
    let runtime = config::runtime_dir()?;
    store::private_dir(&runtime)?;
    let _exclusive = store::Lock::acquire(&runtime.join("record.lock"))?;
    let _lock = store::Lock::acquire(&path.join(".lock"))?;
    let result = (|| -> Result<()> {
        let mut pool = Pool::new(&cfg)?;
        audio::recover_live(&path, &cfg)?;
        let chunks = store::chunks(&path)?;
        let mut journal = transcribe::Journal::new(&path)?;
        for chunk in &chunks {
            if !journal.restore(&path, chunk)? {
                let pieces = pool.transcribe(&path, chunk, &cfg)?;
                journal.save(&path, chunk, &pieces)?;
            }
        }
        let seconds = chunks
            .last()
            .map(|c| c.start_seconds + c.duration_seconds)
            .unwrap_or(0.0);
        finish(&path, seconds, chunks.len(), false, &journal.into_text())
    })();
    if result.is_err() {
        failed_recording(&path);
    }
    result
}
fn finish(path: &Path, seconds: f64, count: usize, paste: bool, text: &str) -> Result<()> {
    if text.trim().is_empty() {
        store::state(path, "silent", seconds, count)?;
        desktop::notify("Blab · nothing to paste", "The clipboard was kept.", false);
        return Ok(());
    }
    store::atomic(&path.join("transcript.txt"), text.as_bytes())?;
    store::atomic(&config::state_dir().join("latest.txt"), text.as_bytes())?;
    desktop::clipboard(text)?;
    if paste && Config::load()?.auto_paste {
        desktop::try_paste();
    }
    store::state(path, "complete", seconds, count)?;
    let _ = fs::remove_file(path.join("transcript.partial.txt"));
    store::log(&format!(
        "recording complete: {:.1}s; {count} chunks",
        seconds
    ));
    desktop::notify(
        "Blab · your yapping is ready",
        "On your clipboard. Ctrl+V and let it rip.",
        false,
    );
    Ok(())
}
pub fn sessions() -> Result<Vec<PathBuf>> {
    let root = config::state_dir().join("sessions");
    store::private_dir(&root)?;
    let mut entries: Vec<_> = fs::read_dir(root)?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    entries.sort();
    entries.reverse();
    Ok(entries)
}
