// SPDX-License-Identifier: GPL-3.0-only
use crate::config::{self, Config};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    os::{
        fd::AsRawFd,
        unix::fs::{OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn private_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}
pub fn atomic(path: &Path, data: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    let mut f = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    fs::rename(tmp, path)?;
    File::open(path.parent().context("No parent directory")?)?.sync_all()?;
    Ok(())
}
pub fn json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    atomic(path, &serde_json::to_vec_pretty(value)?)
}
#[cfg(test)]
pub fn log(_message: &str) {}
#[cfg(not(test))]
pub fn log(message: &str) {
    // Only callers' fixed diagnostics and status codes; never audio, text, keys, or HTTP bodies.
    let _ = (|| -> Result<()> {
        let dir = config::state_dir().join("logs");
        private_dir(&dir)?;
        let _guard = Lock::acquire(&dir.join(".lock"))?;
        let path = dir.join("blab.log");
        if fs::metadata(&path).is_ok_and(|m| m.len() >= 1024 * 1024) {
            let _ = fs::remove_file(dir.join("blab.log.4"));
            for i in (1..4).rev() {
                let _ = fs::rename(
                    dir.join(format!("blab.log.{i}")),
                    dir.join(format!("blab.log.{}", i + 1)),
                );
            }
            let _ = fs::rename(&path, dir.join("blab.log.1"));
        }
        for entry in fs::read_dir(&dir)?.flatten() {
            if entry.file_name().to_string_lossy().starts_with("blab.log.")
                && entry
                    .metadata()?
                    .modified()?
                    .elapsed()
                    .unwrap_or_default()
                    .as_secs()
                    > 7 * 86400
            {
                let _ = fs::remove_file(entry.path());
            }
        }
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(path)?;
        writeln!(f, "{} {message}", now())?;
        Ok(())
    })();
}
pub struct Lock(File);
impl Lock {
    pub fn acquire(path: &Path) -> Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(path)?;
        // SAFETY: valid open file descriptor; the lock lives as long as this File.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            bail!("Blab is already running or this recording is busy");
        }
        Ok(Self(file))
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = self.0.as_raw_fd();
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chunk {
    pub index: usize,
    pub file: String,
    pub start_seconds: f64,
    pub trim_seconds: f64,
    pub duration_seconds: f64,
    pub silent: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct SessionState {
    pub status: String,
    pub created: u64,
    pub seconds: f64,
    pub chunks: usize,
}
pub fn session() -> Result<PathBuf> {
    let root = config::state_dir().join("sessions");
    private_dir(&root)?;
    let path = root.join(format!("{}-{}", now(), std::process::id()));
    fs::create_dir(&path)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
    Ok(path)
}
pub fn saved_state(path: &Path) -> Option<SessionState> {
    serde_json::from_slice(&fs::read(path.join("session.json")).ok()?).ok()
}
pub fn has_audio(path: &Path) -> bool {
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| {
            let p = entry.path();
            let minimum = match p.extension().and_then(|e| e.to_str()) {
                Some("wav") => 44,
                Some("pcm") => 0,
                _ => return false,
            };
            entry.file_type().is_ok_and(|t| t.is_file())
                && entry.metadata().is_ok_and(|m| m.len() > minimum)
        })
}
pub fn state(path: &Path, status: &str, seconds: f64, chunks: usize) -> Result<()> {
    let created = saved_state(path).map(|s| s.created).unwrap_or_else(now);
    json(
        &path.join("session.json"),
        &SessionState {
            status: status.into(),
            created,
            seconds,
            chunks,
        },
    )
}
pub fn chunks(path: &Path) -> Result<Vec<Chunk>> {
    let mut chunks = Vec::new();
    for entry in fs::read_dir(path)? {
        let path = entry?.path();
        if path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("chunk-"))
            && path.extension().is_some_and(|e| e == "json")
        {
            chunks.push(serde_json::from_slice::<Chunk>(&fs::read(path)?)?);
        }
    }
    chunks.sort_by_key(|c| c.index);
    Ok(chunks)
}
pub fn tree_bytes(path: &Path) -> u64 {
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                tree_bytes(&e.path())
            } else {
                e.metadata().map(|m| m.len()).unwrap_or(0)
            }
        })
        .sum()
}
pub fn cleanup(cfg: &Config) -> Result<()> {
    cleanup_sessions(&config::state_dir().join("sessions"), cfg, now())
}
fn cleanup_sessions(root: &Path, cfg: &Config, at: u64) -> Result<()> {
    private_dir(root)?;
    for entry in fs::read_dir(root)?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
    {
        let path = entry.path();
        let Ok(_lock) = Lock::acquire(&path.join(".lock")) else {
            continue;
        };
        let mut saved = saved_state(&path);
        // Directory mtime changes during retries; use the original recording time.
        let created = saved
            .as_ref()
            .map(|s| s.created)
            .filter(|t| *t > 0)
            .or_else(|| {
                entry
                    .file_name()
                    .to_str()?
                    .split('-')
                    .next()?
                    .parse::<u64>()
                    .ok()
                    .filter(|t| *t > 0)
            })
            .unwrap_or(
                entry
                    .metadata()?
                    .modified()?
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            );
        if at.saturating_sub(created) >= u64::from(cfg.retention_days.max(15)) * 86400 {
            fs::remove_dir_all(path)?;
            continue;
        }
        if let Some(saved) = saved.as_mut()
            && ["recording", "processing"].contains(&saved.status.as_str())
        {
            saved.status = "needs-retry".into();
            json(&path.join("session.json"), saved)?;
        }
        // Storage pressure stops new capture. It never evicts protected recordings.
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atomic_files_and_session_lock() {
        let dir = std::env::temp_dir().join(format!("blab-test-{}", std::process::id()));
        private_dir(&dir).unwrap();
        let lock = Lock::acquire(&dir.join("lock")).unwrap();
        assert!(Lock::acquire(&dir.join("lock")).is_err());
        atomic(&dir.join("text"), b"recover me").unwrap();
        assert_eq!(fs::read(dir.join("text")).unwrap(), b"recover me");
        assert_eq!(
            fs::metadata(dir.join("text")).unwrap().permissions().mode() & 0o777,
            0o600
        );
        drop(lock);
        assert!(Lock::acquire(&dir.join("lock")).is_ok());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn retention_protects_failed_audio_under_storage_pressure_and_preserves_creation_time() {
        let root = std::env::temp_dir().join(format!("blab-retention-test-{}", std::process::id()));
        private_dir(&root).unwrap();
        let at = now();
        let make = |name: &str, age: u64| {
            let path = root.join(name);
            private_dir(&path).unwrap();
            json(
                &path.join("session.json"),
                &SessionState {
                    status: "needs-retry".into(),
                    created: at - age * 86400,
                    seconds: 1.0,
                    chunks: 1,
                },
            )
            .unwrap();
            atomic(&path.join("chunk-0000.wav"), &[0; 100]).unwrap();
            path
        };
        let young = make("young", 14);
        let old = make("old", 16);
        let busy = make("busy", 16);
        let lock = Lock::acquire(&busy.join(".lock")).unwrap();
        let cfg = Config {
            retention_days: 15,
            max_storage_mb: 0,
            ..Default::default()
        };
        cleanup_sessions(&root, &cfg, at).unwrap();
        assert!(
            has_audio(&young),
            "Storage pressure must never delete protected failed audio"
        );
        assert!(!old.exists(), "Expired sessions are cleaned up");
        assert!(busy.exists(), "An active session must not be removed");
        let created = saved_state(&young).unwrap().created;
        state(&young, "complete", 1.0, 1).unwrap();
        assert_eq!(
            saved_state(&young).unwrap().created,
            created,
            "Retrying must not reset the retention clock"
        );
        cleanup_sessions(&root, &cfg, created + 15 * 86400 - 1).unwrap();
        assert!(young.exists());
        cleanup_sessions(&root, &cfg, created + 15 * 86400).unwrap();
        assert!(!young.exists());
        drop(lock);
        fs::remove_dir_all(root).unwrap();
    }
}
