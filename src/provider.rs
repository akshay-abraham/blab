// SPDX-License-Identifier: GPL-3.0-only
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Provider {
    #[default]
    Groq,
    Ollama,
    Sarvam,
    OpenAi,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecordingProvider {
    provider: Provider,
    model: String,
    language: String,
    local_url: String,
}
impl RecordingProvider {
    pub fn save(path: &std::path::Path, cfg: &crate::config::Config) -> Result<()> {
        crate::store::json(
            &path.join("provider.json"),
            &Self {
                provider: cfg.provider,
                model: cfg.model.clone(),
                language: cfg.language.clone(),
                local_url: if cfg.provider == Provider::Ollama {
                    cfg.local_url.clone()
                } else {
                    String::new()
                },
            },
        )
    }
    pub fn restore(path: &std::path::Path, cfg: &mut crate::config::Config) -> Result<()> {
        match std::fs::read(path.join("provider.json")) {
            Ok(bytes) => {
                let saved: Self = serde_json::from_slice(&bytes)?;
                cfg.provider = saved.provider;
                cfg.model = saved.model;
                cfg.language = saved.language;
                if cfg.provider == Provider::Ollama {
                    cfg.local_url = saved.local_url;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                // Recordings before 0.3 were always sent to Groq.
                cfg.provider = Provider::Groq;
                if !["whisper-large-v3", "whisper-large-v3-turbo"].contains(&cfg.model.as_str()) {
                    cfg.model = cfg.provider.default_model().into();
                }
            }
            Err(error) => return Err(error.into()),
        }
        if cfg.provider == Provider::Sarvam {
            cfg.chunk_seconds = cfg.chunk_seconds.min(25);
        }
        cfg.validate()
    }
}
impl Provider {
    pub const ALL: [Self; 4] = [Self::Groq, Self::Ollama, Self::Sarvam, Self::OpenAi];
    pub fn name(self) -> &'static str {
        match self {
            Self::Groq => "Groq",
            Self::Ollama => "Ollama",
            Self::Sarvam => "Sarvam",
            Self::OpenAi => "OpenAI",
        }
    }
    pub fn key_name(self) -> &'static str {
        match self {
            Self::Groq => "GROQ_API_KEY",
            Self::Ollama => "OLLAMA_API_KEY",
            Self::Sarvam => "SARVAM_API_KEY",
            Self::OpenAi => "OPENAI_API_KEY",
        }
    }
    pub fn matches_key(self, name: &str) -> bool {
        name == self.key_name()
            || name
                .strip_prefix(self.key_name())
                .and_then(|s| s.strip_prefix('_'))
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    }
    pub fn default_model(self) -> &'static str {
        match self {
            Self::Groq => "whisper-large-v3-turbo",
            Self::Ollama => "whisper",
            Self::Sarvam => "saaras:v4",
            Self::OpenAi => "gpt-transcribe",
        }
    }
    pub fn key_url(self) -> &'static str {
        match self {
            Self::Groq => "https://console.groq.com/keys",
            Self::Ollama => "https://docs.ollama.com/api/openai-compatibility",
            Self::Sarvam => "https://dashboard.sarvam.ai",
            Self::OpenAi => "https://platform.openai.com/api-keys",
        }
    }
    pub fn needs_key(self) -> bool {
        self != Self::Ollama
    }
    pub fn word_timestamps(self) -> bool {
        matches!(self, Self::Groq | Self::Sarvam)
    }
    pub fn state_file(self) -> String {
        if self == Self::Groq {
            "pool.json".into()
        } else {
            format!("{}-keys.json", self.key_name().to_ascii_lowercase())
        }
    }
    pub fn endpoint(self, local_url: &str) -> Result<String> {
        Ok(match self {
            Self::Groq => "https://api.groq.com/openai/v1".into(),
            Self::Sarvam => "https://api.sarvam.ai".into(),
            Self::OpenAi => "https://api.openai.com/v1".into(),
            Self::Ollama => {
                let url = reqwest::Url::parse(local_url)?;
                let local = matches!(
                    url.host_str(),
                    Some("localhost" | "127.0.0.1" | "[::1]" | "::1")
                );
                if !url.username().is_empty()
                    || url.password().is_some()
                    || url.query().is_some()
                    || url.fragment().is_some()
                    || url.host_str().is_none()
                    || !(url.scheme() == "https" || (url.scheme() == "http" && local))
                {
                    bail!(
                        "Use HTTPS for a remote server, or HTTP on localhost. Keep credentials in API keys, not the URL."
                    );
                }
                url.as_str().trim_end_matches('/').into()
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retry_keeps_the_recorded_provider_without_saving_credentials() {
        let path =
            std::env::temp_dir().join(format!("blab-provider-snapshot-{}", std::process::id()));
        crate::store::private_dir(&path).unwrap();
        let original = crate::config::Config::default();
        RecordingProvider::save(&path, &original).unwrap();
        let json = std::fs::read_to_string(path.join("provider.json")).unwrap();
        assert!(!json.contains("API_KEY"));
        assert!(!json.contains("key_file"));
        let mut cfg = crate::config::Config {
            provider: Provider::OpenAi,
            model: "gpt-transcribe".into(),
            ..crate::config::Config::default()
        };
        RecordingProvider::restore(&path, &mut cfg).unwrap();
        assert_eq!(cfg.provider, Provider::Groq);
        std::fs::remove_file(path.join("provider.json")).unwrap();
        cfg.provider = Provider::Sarvam;
        cfg.model = "saaras:v4".into();
        RecordingProvider::restore(&path, &mut cfg).unwrap();
        assert_eq!(
            cfg.provider,
            Provider::Groq,
            "Old recordings must not silently move to another provider"
        );
        std::fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn provider_credentials_and_custom_endpoints_are_isolated() {
        assert!(Provider::Sarvam.matches_key("SARVAM_API_KEY_2"));
        assert!(!Provider::Groq.matches_key("GROK_API_KEY"));
        assert!(!Provider::Groq.matches_key("OPENAI_API_KEY"));
        assert!(
            Provider::Ollama
                .endpoint("http://127.0.0.1:11434/v1")
                .is_ok()
        );
        for value in [
            "http://example.com/v1",
            "https://key@example.com/v1",
            "https://example.com/v1?key=secret",
            "file:///tmp/keys",
        ] {
            assert!(Provider::Ollama.endpoint(value).is_err());
        }
    }
}
