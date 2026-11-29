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
