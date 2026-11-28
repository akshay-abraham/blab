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
        let path = dir.join("balb.log");
        if fs::metadata(&path).is_ok_and(|m| m.len() >= 1024 * 1024) {
            let _ = fs::remove_file(dir.join("balb.log.4"));
            for i in (1..4).rev() {
                let _ = fs::rename(
                    dir.join(format!("balb.log.{i}")),
                    dir.join(format!("balb.log.{}", i + 1)),
                );
            }
            let _ = fs::rename(&path, dir.join("balb.log.1"));
        }
        for entry in fs::read_dir(&dir)?.flatten() {
            if entry.file_name().to_string_lossy().starts_with("balb.log.")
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
            bail!("Balb is already running or this recording is busy");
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
#[derive(Serialize, Deserialize)]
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
    state(&path, "recording", 0.0, 0)?;
    Ok(path)
}
pub fn state(path: &Path, status: &str, seconds: f64, chunks: usize) -> Result<()> {
    json(
        &path.join("session.json"),
        &SessionState {
            status: status.into(),
            created: now(),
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
    let root = config::state_dir().join("sessions");
    private_dir(&root)?;
    let mut entries: Vec<_> = fs::read_dir(&root)?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .collect();
    entries.sort_by_key(|e| e.file_name());
    let mut used = tree_bytes(&root);
    for entry in entries {
        let path = entry.path();
        let Ok(_lock) = Lock::acquire(&path.join(".lock")) else {
            continue;
        };
        let old = entry
            .metadata()?
            .modified()?
            .elapsed()
            .unwrap_or_default()
            .as_secs()
            > u64::from(cfg.retention_days) * 86400;
        if let Ok(bytes) = fs::read(path.join("session.json"))
            && let Ok(mut saved) = serde_json::from_slice::<SessionState>(&bytes)
            && ["recording", "processing"].contains(&saved.status.as_str())
        {
            saved.status = "needs-retry".into();
            json(&path.join("session.json"), &saved)?;
        }
        if old || used > cfg.max_storage_mb * 1024 * 1024 {
            let size = tree_bytes(&path);
            fs::remove_dir_all(path)?;
            used = used.saturating_sub(size);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atomic_files_and_session_lock() {
        let dir = std::env::temp_dir().join(format!("balb-test-{}", std::process::id()));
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
}
