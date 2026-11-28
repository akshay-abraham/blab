// SPDX-License-Identifier: GPL-3.0-only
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
    pub setup_complete: bool,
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
            setup_complete: false,
            shortcut: "Super+space".into(),
            model: "whisper-large-v3-turbo".into(),
            language: String::new(),
            chunk_seconds: 45,
            max_record_seconds: 1800,
            retention_days: 7,
            max_storage_mb: 256,
            key_file: config_dir().join("keys.env"),
            microphone: None,
        }
    }
}
impl Config {
    pub fn load() -> Result<Self> {
        let path = config_dir().join("config.toml");
        let cfg: Self = if path.exists() {
            toml::from_str(&fs::read_to_string(path)?).context("Invalid Balb config.toml")?
        } else {
            Self::default()
        };
        if !(15..=120).contains(&cfg.chunk_seconds) {
            bail!("chunk_seconds must be 15–120");
        }
        if !(10..=7200).contains(&cfg.max_record_seconds) {
            bail!("max_record_seconds must be 10–7200");
        }
        if !(1..=365).contains(&cfg.retention_days) || !(32..=4096).contains(&cfg.max_storage_mb) {
            bail!("retention_days must be 1–365 and max_storage_mb 32–4096");
        }
        if !["whisper-large-v3", "whisper-large-v3-turbo"].contains(&cfg.model.as_str()) {
            bail!("Unsupported Whisper model");
        }
        Ok(cfg)
    }
    pub fn keys(&self) -> Result<Vec<String>> {
        let mut entries: Vec<(String, String)> = std::env::vars_os()
            .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)))
            .filter(|(k, v)| is_key_name(k) && !v.trim().is_empty())
            .collect();
        if self.key_file.exists() {
            entries.extend(parse_keys(
                &fs::read_to_string(&self.key_file).context("Cannot read key_file")?,
            ));
        }
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        let mut seen = HashSet::new();
        let keys: Vec<_> = entries
            .into_iter()
            .map(|(_, v)| v)
            .filter(|v| seen.insert(v.clone()))
            .collect();
        if keys.is_empty() {
            bail!("No Groq keys. Add GROQ_API_KEY to ~/.config/balb/keys.env");
        }
        Ok(keys)
    }
}
fn is_key_name(s: &str) -> bool {
    s == "GROQ_API_KEY"
        || s.strip_prefix("GROQ_API_KEY_")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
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
    xdg("XDG_CONFIG_HOME", ".config").join("balb")
}
pub fn state_dir() -> PathBuf {
    xdg("XDG_STATE_HOME", ".local/state").join("balb")
}
pub fn runtime_dir() -> Result<PathBuf> {
    Ok(PathBuf::from(
        std::env::var_os("XDG_RUNTIME_DIR")
            .context("XDG_RUNTIME_DIR is missing; run in your desktop session")?,
    )
    .join("balb"))
}

#[cfg(test)]
mod tests {
    use super::*;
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
