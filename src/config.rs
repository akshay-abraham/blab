// SPDX-License-Identifier: GPL-3.0-only
use crate::provider::Provider;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub platform: Option<crate::platform::Plan>,
    pub setup_complete: bool,
    pub provider: Provider,
    pub auto_paste: bool,
    pub feedback: crate::feedback::Mode,
    pub tray_icon: bool,
    pub local_url: String,
    pub shortcut: String,
    pub model: String,
    pub language: String,
    pub chunk_seconds: u32,
    pub max_record_seconds: u32,
    pub retention_days: u32,
    pub max_storage_mb: u64,
    pub key_file: PathBuf,
    pub microphone: Option<String>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            platform: None,
            setup_complete: false,
            provider: Provider::Groq,
            auto_paste: false,
            feedback: crate::feedback::Mode::Sounds,
            tray_icon: true,
            local_url: "http://localhost:11434/v1".into(),
            shortcut: "Meta+Space".into(),
            model: "whisper-large-v3-turbo".into(),
            language: String::new(),
            chunk_seconds: 25,
            max_record_seconds: 1800,
            retention_days: 15,
            max_storage_mb: 256,
            key_file: config_dir().join("keys.env"),
            microphone: None,
        }
    }
}
impl Config {
    pub fn plan(&self) -> crate::platform::Plan {
        self.platform.unwrap_or_default()
    }
    pub fn save(&self) -> Result<()> {
        self.validate()?;
        crate::store::private_dir(&config_dir())?;
        crate::store::atomic(
            &config_dir().join("config-v3.toml"),
            toml::to_string_pretty(self)?.as_bytes(),
        )
    }
    pub fn load() -> Result<Self> {
        // The 0.2 listener rejects unknown fields. Keep its file intact while
        // the new control center is open and the old listener is still running.
        let current = config_dir().join("config-v3.toml");
        let path = if current.exists() {
            current
        } else {
            config_dir().join("config.toml")
        };
        let mut cfg: Self = if path.exists() {
            let text = fs::read_to_string(path)?;
            let mut parsed: Self = toml::from_str(&text).context("Invalid Blab config.toml")?;
            // Preserve the already-approved paste behavior of pre-preference installs.
            let values: toml::Value = toml::from_str(&text)?;
            if parsed.setup_complete && values.get("auto_paste").is_none() {
                parsed.auto_paste = true;
            }
            parsed
        } else {
            Self::default()
        };
        cfg.validate()?;
        cfg.retention_days = cfg.retention_days.max(15);
        Ok(cfg)
    }
    pub fn validate(&self) -> Result<()> {
        let cfg = self;
        if !(10..=120).contains(&cfg.chunk_seconds) {
            bail!("chunk_seconds must be 10–120");
        }
        if !(10..=7200).contains(&cfg.max_record_seconds) {
            bail!("max_record_seconds must be 10–7200");
        }
        if !(1..=365).contains(&cfg.retention_days) || !(32..=4096).contains(&cfg.max_storage_mb) {
            bail!("retention_days must be 1–365 and max_storage_mb 32–4096");
        }
        // Upgrade pre-0.1.2 retention settings without shortening saved audio protection.
        if cfg.provider == Provider::Groq
            && !["whisper-large-v3", "whisper-large-v3-turbo"].contains(&cfg.model.as_str())
        {
            bail!("Unsupported Whisper model");
        }
        if cfg.model.is_empty()
            || cfg.model.len() > 128
            || !cfg
                .model
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_./:".contains(&b))
        {
            bail!("Choose a valid transcription model identifier");
        }
        cfg.provider.endpoint(&cfg.local_url)?;
        if cfg.provider == Provider::Sarvam && cfg.chunk_seconds > 25 {
            bail!("Sarvam REST needs chunks no longer than 25 seconds plus overlap");
        }
        portal_trigger(&cfg.shortcut)?;
        Ok(())
    }
    pub fn keys(&self) -> Result<Vec<String>> {
        let mut entries: Vec<(String, String)> = std::env::vars_os()
            .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)))
            .filter(|(k, v)| self.provider.matches_key(k) && !v.trim().is_empty())
            .collect();
        if self.key_file.exists() {
            entries.extend(parse_keys(
                &fs::read_to_string(&self.key_file).context("Cannot read key_file")?,
            ));
        }
        entries.retain(|(name, _)| self.provider.matches_key(name));
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        let mut seen = HashSet::new();
        let keys: Vec<_> = entries
            .into_iter()
            .map(|(_, v)| v)
            .filter(|v| seen.insert(v.clone()))
            .collect();
        if keys.is_empty() {
            bail!(
                "No {} API key. Open blab to add {}.",
                self.provider.name(),
                self.provider.key_name()
            );
        }
        Ok(keys)
    }
}
/// Normalize friendly terminal input to the XDG shortcut specification, once at registration.
pub fn portal_trigger(shortcut: &str) -> Result<String> {
    let mut parts: Vec<_> = shortcut.split('+').map(str::trim).collect();
    let key = parts.pop().context("Choose a shortcut key")?;
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        bail!("Use a key name such as Space, F8, Return, or a letter");
    }
    let mut result = Vec::new();
    for modifier in parts {
        let normalized = match modifier.to_ascii_lowercase().as_str() {
            "meta" | "super" | "logo" | "mod4" => "LOGO",
            "ctrl" | "control" | "control_l" | "control_r" => "CTRL",
            "alt" | "alt_l" | "alt_r" => "ALT",
            "shift" | "shift_l" | "shift_r" => "SHIFT",
            "num" => "NUM",
            _ => bail!("Use Meta, Ctrl, Alt, or Shift as shortcut modifiers"),
        };
        if !result.contains(&normalized.to_string()) {
            result.push(normalized.to_string());
        }
    }
    let key = match key.to_ascii_lowercase().as_str() {
        "space" => "space".into(),
        "enter" | "return" => "Return".into(),
        "esc" | "escape" => "Escape".into(),
        "tab" => "Tab".into(),
        _ if key.len() == 1 => key.to_ascii_lowercase(),
        _ if key.to_ascii_lowercase().starts_with('f')
            && key[1..].bytes().all(|b| b.is_ascii_digit()) =>
        {
            key.to_ascii_uppercase()
        }
        _ => key.into(),
    };
    result.push(key);
    Ok(result.join("+"))
}
fn is_key_name(s: &str) -> bool {
    Provider::ALL
        .into_iter()
        .any(|provider| provider.matches_key(s))
}
pub fn parse_keys(input: &str) -> Vec<(String, String)> {
    input
        .lines()
        .filter_map(|line| {
            let line = line.trim().strip_prefix("export ").unwrap_or(line.trim());
            let (name, value) = line.split_once('=')?;
            let name = name.trim();
            let value = value.trim().trim_matches(['\'', '"']);
            (is_key_name(name) && !value.is_empty()).then(|| (name.into(), value.into()))
        })
        .collect()
}
fn xdg(name: &str, fallback: &str) -> PathBuf {
    std::env::var_os(name)
        .filter(|v| Path::new(v).is_absolute())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").expect("HOME is required")).join(fallback)
        })
}
pub fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("blab")
}
pub fn state_dir() -> PathBuf {
    xdg("XDG_STATE_HOME", ".local/state").join("blab")
}
pub fn runtime_dir() -> Result<PathBuf> {
    if let Some(root) = std::env::var_os("XDG_RUNTIME_DIR") {
        let root = PathBuf::from(root);
        if !root.is_absolute() {
            bail!("XDG_RUNTIME_DIR must be an absolute path");
        }
        return Ok(root.join("blab"));
    }
    // Non-systemd sessions may not set XDG_RUNTIME_DIR. Never trust a pre-made
    // public /tmp path or follow a symlink when choosing a fallback IPC directory.
    // SAFETY: geteuid has no memory or pointer preconditions.
    let uid = unsafe { libc::geteuid() };
    let path = PathBuf::from(format!("/tmp/blab-{uid}"));
    private_runtime(&path, uid)?;
    Ok(path)
}
fn private_runtime(path: &Path, uid: u32) -> Result<()> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    match fs::DirBuilder::new().mode(0o700).create(path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error.into()),
    }
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir() || metadata.uid() != uid || metadata.permissions().mode() & 0o077 != 0 {
        bail!(
            "Runtime directory must be an owner-only directory, not a symlink: {}",
            path.display()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runtime_fallback_rejects_symlinks_and_shared_directories() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let path = std::env::temp_dir().join(format!("blab-runtime-check-{}", std::process::id()));
        // SAFETY: geteuid has no pointer or memory preconditions.
        let uid = unsafe { libc::geteuid() };
        private_runtime(&path, uid).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(private_runtime(&path, uid).is_err());
        fs::remove_dir(&path).unwrap();
        symlink("/tmp", &path).unwrap();
        assert!(private_runtime(&path, uid).is_err());
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn shortcut_aliases_follow_xdg_syntax() {
        assert_eq!(portal_trigger("Meta+Space").unwrap(), "LOGO+space");
        assert_eq!(portal_trigger("Super+space").unwrap(), "LOGO+space");
        assert_eq!(portal_trigger("Ctrl+Alt+K").unwrap(), "CTRL+ALT+k");
        assert_eq!(portal_trigger("F8").unwrap(), "F8");
        assert!(portal_trigger("Wrong+Space").is_err());
        assert!(portal_trigger("Meta+\n").is_err());
    }
    #[test]
    fn key_pool_is_explicit_and_does_not_confuse_grok() {
        let keys = parse_keys(
            "# comment\nexport GROQ_API_KEY_2='two'\nGROQ_API_KEY=one\nGROK_API_KEY=wrong\nGROQ_API_KEY_=wrong\nGROQ_API_KEY_EXTRA=wrong\nGROQ_API_KEY_3=\n",
        );
        assert_eq!(
            keys,
            vec![
                ("GROQ_API_KEY_2".into(), "two".into()),
                ("GROQ_API_KEY".into(), "one".into())
            ]
        );
    }
}
