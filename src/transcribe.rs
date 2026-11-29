// SPDX-License-Identifier: GPL-3.0-only
use crate::{
    config::Config,
    provider::Provider,
    store::{self, Chunk},
};
use anyhow::{Context, Result, bail};
use reqwest::blocking::{Client, multipart};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    hash::{Hash, Hasher},
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Piece {
    pub text: String,
    pub start: f64,
    pub end: f64,
}
#[derive(Debug, Default, Deserialize)]
struct Response {
    #[serde(default, alias = "transcript")]
    text: String,
    #[serde(default, deserialize_with = "null_vec")]
    words: Vec<Word>,
    #[serde(default, deserialize_with = "null_vec")]
    segments: Vec<Segment>,
}
fn null_vec<'de, D, T>(deserializer: D) -> std::result::Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Option::<Vec<T>>::deserialize(deserializer)?.unwrap_or_default())
}
#[derive(Debug, Deserialize)]
struct Word {
    #[serde(alias = "text")]
    word: String,
    start: f64,
    end: f64,
}
#[derive(Debug, Deserialize)]
struct Segment {
    text: String,
    start: f64,
    end: f64,
    #[serde(default)]
    no_speech_prob: f64,
    #[serde(default)]
    avg_logprob: f64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct KeyState {
    id: u64,
    until: u64,
    disabled: bool,
}
pub struct Pool {
    client: Client,
    keys: Vec<String>,
    states: Vec<KeyState>,
    current: usize,
    next: Instant,
    endpoint: String,
    provider: Provider,
}
impl Pool {
    pub fn new(cfg: &Config) -> Result<Self> {
        let keys = if cfg.provider.needs_key() {
            cfg.keys()?
        } else {
            cfg.keys().unwrap_or_else(|_| vec![String::new()])
        };
        let saved: Vec<KeyState> =
            fs::read(crate::config::state_dir().join(cfg.provider.state_file()))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
        let states = keys
            .iter()
            .map(|key| {
                let mut hash = std::hash::DefaultHasher::new();
                key.hash(&mut hash);
                let id = hash.finish();
                saved
                    .iter()
                    .find(|s| s.id == id)
                    .cloned()
                    .unwrap_or(KeyState {
                        id,
                        ..Default::default()
                    })
            })
            .collect();
        let builder = Client::builder();
        let builder = if cfg.provider == Provider::Ollama {
            builder.no_proxy()
        } else {
            builder
        };
        Ok(Self {
            client: builder
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(90))
                .redirect(reqwest::redirect::Policy::none())
                .user_agent(concat!("blab/", env!("CARGO_PKG_VERSION")))
                .build()?,
            states,
            keys,
            current: 0,
            next: Instant::now(),
            endpoint: cfg.provider.endpoint(&cfg.local_url)?,
            provider: cfg.provider,
        })
    }
    pub fn health(&self, model: &str) -> Vec<String> {
        if self.provider == Provider::Sarvam {
            return vec![
                "Saved. Sarvam key validation needs a transcription; no audio was sent.".into(),
            ];
        }

        self.keys
            .iter()
            .enumerate()
            .map(|(i, key)| {
                let mut url = reqwest::Url::parse(&format!("{}/models/", self.endpoint))
                    .expect("validated endpoint");
                url.path_segments_mut()
                    .expect("HTTP URL")
                    .pop_if_empty()
                    .push(model);
                let result = self.authorize(self.client.get(url), key).send();
                let status = match result {
                    Ok(r) if r.status().is_success() => {
                        "OK — credentials accepted; model visible (audio quota untested)".into()
                    }
                    Ok(r) if r.status().as_u16() == 429 => {
                        "THROTTLED — wait for provider cooldown".into()
                    }
                    Ok(r) => format!("HTTP {} — check key/model access", r.status().as_u16()),
                    Err(_) => "UNREACHABLE — connection or TLS error".into(),
                };
                format!(
                    "Key {} (…{}): {status}",
                    i + 1,
                    key.chars()
                        .rev()
                        .take(4)
                        .collect::<String>()
                        .chars()
                        .rev()
                        .collect::<String>()
                )
            })
            .collect()
    }
    pub fn transcribe(&mut self, path: &Path, chunk: &Chunk, cfg: &Config) -> Result<Vec<Piece>> {
        if chunk.silent {
            return Ok(vec![]);
        }
        let mut tries = 0u32;
        loop {
            let eligible: Vec<_> = self
                .states
                .iter()
                .enumerate()
                .filter(|(_, s)| !s.disabled && s.until <= store::now())
                .map(|(i, _)| i)
                .collect();
            if eligible.is_empty() {
                let Some(until) = self
                    .states
                    .iter()
                    .filter(|s| !s.disabled)
                    .map(|s| s.until)
                    .min()
                else {
                    bail!("No usable provider keys; open blab to check your API keys");
                };
                let wait = until.saturating_sub(store::now());
                if wait > 120 {
                    bail!("All keys are cooling down; audio saved for blab retry");
                }
                thread::sleep(Duration::from_secs(wait.max(1)));
                continue;
            }
            self.current = eligible[random_index(eligible.len())?];
            thread::sleep(self.next.saturating_duration_since(Instant::now()));
            let form = self.form(path, chunk, cfg)?;
            self.next = Instant::now()
                + if self.provider == Provider::Groq {
                    Duration::from_millis(3100)
                } else {
                    Duration::ZERO
                };
            let route = if self.provider == Provider::Sarvam {
                "/speech-to-text"
            } else {
                "/audio/transcriptions"
            };
            let response = self
                .authorize(
                    self.client.post(format!("{}{route}", self.endpoint())),
                    &self.keys[self.current],
                )
                .multipart(form)
                .send();
            match response {
                Ok(r) if r.status().is_success() => {
                    let mut body = Vec::new();
                    r.take(4 * 1024 * 1024 + 1)
                        .read_to_end(&mut body)
                        .context("Could not read provider response")?;
                    if body.len() > 4 * 1024 * 1024 {
                        bail!("Provider response exceeded safety limit");
                    }
                    let result: Response = serde_json::from_slice(&body)
                        .context("Unexpected transcription response format")?;
                    self.states[self.current].until = 0;
                    self.persist();
                    store::log(&format!(
                        "chunk {} transcribed with pool key {}",
                        chunk.index,
                        self.current + 1
                    ));
                    return extract(result, chunk);
                }
                Ok(r) if [401, 403].contains(&r.status().as_u16()) => {
                    store::log(&format!(
                        "pool key {} rejected HTTP {}",
                        self.current + 1,
                        r.status().as_u16()
                    ));
                    self.states[self.current].disabled = true;
                    self.persist();
                    continue;
                }
                Ok(r) if r.status().as_u16() == 429 || r.status().is_server_error() => {
                    let code = r.status().as_u16();
                    let delay = retry_delay(
                        r.headers().get("retry-after").and_then(|v| v.to_str().ok()),
                        tries,
                    );
                    store::log(&format!(
                        "HTTP {code}; attempt {}; cooldown {}s",
                        tries + 1,
                        delay.as_secs()
                    ));
                    if tries == 0 {
                        crate::desktop::notify(
                            "Blab · tiny pit stop",
                            "Audio is safe. Retrying after a temporary API limit or service error.",
                            false,
                        );
                    }
                    tries += 1;
                    self.states[self.current].until = store::now() + delay.as_secs() + 1;
                    self.persist();
                    if tries >= (self.keys.len() as u32 * 2 + 4).min(64) {
                        bail!(
                            "Provider is unavailable or its quota is exhausted; audio saved for blab retry"
                        );
                    }
                    // Only this key cools down. Other eligible keys remain available.
                }
                Ok(r) => bail!(
                    "Provider returned HTTP {}; audio saved for retry",
                    r.status().as_u16()
                ),
                Err(_) => {
                    tries += 1;
                    if tries >= (self.keys.len() as u32 * 2 + 4).min(64) {
                        bail!("Provider connection failed after retries; audio saved");
                    }
                    store::log(&format!("network error; retry {tries}"));
                    self.states[self.current].until =
                        store::now() + retry_delay(None, tries).as_secs() + 1;
                    self.persist();
                }
            }
        }
    }
    fn authorize(
        &self,
        request: reqwest::blocking::RequestBuilder,
        key: &str,
    ) -> reqwest::blocking::RequestBuilder {
        if self.provider == Provider::Sarvam {
            request.header("api-subscription-key", key)
        } else if key.is_empty() {
            request
        } else {
            request.bearer_auth(key)
        }
    }
    fn form(&self, path: &Path, chunk: &Chunk, cfg: &Config) -> Result<multipart::Form> {
        let part = multipart::Part::file(path.join(&chunk.file))?.mime_str("audio/wav")?;
        let mut form = multipart::Form::new()
            .text("model", cfg.model.clone())
            .part("file", part);
        match self.provider {
            Provider::Sarvam => {
                let language = if cfg.language.is_empty() {
                    "unknown".into()
                } else if cfg.language.contains('-') {
                    cfg.language.clone()
                } else {
                    format!("{}-IN", cfg.language)
                };
                form = form
                    .text("mode", "transcribe")
                    .text("timestamp_granularity", "word")
                    .text("language_code", language);
            }
            Provider::OpenAi => {
                form = form.text("response_format", "json");
                if !cfg.language.is_empty() {
                    form = form.text(
                        if cfg.model.starts_with("gpt-transcribe") {
                            "languages[]"
                        } else {
                            "language"
                        },
                        cfg.language.clone(),
                    );
                }
            }
            Provider::Groq | Provider::Ollama => {
                form = form
                    .text("response_format", "verbose_json")
                    .text("temperature", "0");
                if self.provider == Provider::Groq {
                    form = form.text("timestamp_granularities[]", "word");
                }
                if !cfg.language.is_empty() {
                    form = form.text("language", cfg.language.clone());
                }
            }
        }
        Ok(form)
    }
    fn persist(&self) {
        #[cfg(test)]
        if self.endpoint.starts_with("http://127.0.0.1:") {
            return;
        }
        let _ = store::json(
            &crate::config::state_dir().join(self.provider.state_file()),
            &self.states,
        );
    }
    fn endpoint(&self) -> &str {
        &self.endpoint
    }
}
fn random_index(len: usize) -> Result<usize> {
    if len == 1 {
        return Ok(0);
    }
    let mut bytes = [0; 8];
    fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok((u64::from_ne_bytes(bytes) % len as u64) as usize)
}
pub fn retry_delay(header: Option<&str>, attempt: u32) -> Duration {
    let jitter = u64::from(std::process::id() % 700);
    header
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0 && *v < 86400.0)
        .map(|v| Duration::from_secs_f64(v) + Duration::from_millis(250))
        .unwrap_or_else(|| {
            Duration::from_secs(2u64.saturating_pow(attempt.min(6) + 1))
                + Duration::from_millis(jitter)
        })
}
fn extract(result: Response, chunk: &Chunk) -> Result<Vec<Piece>> {
    let offset = chunk.start_seconds;
    if !result.words.is_empty() {
        return Ok(result
            .words
            .into_iter()
            .filter(|w| {
                w.start.is_finite()
                    && w.end.is_finite()
                    && w.end >= w.start
                    && (w.start + w.end) / 2.0 >= chunk.trim_seconds
            })
            .filter_map(|w| {
                let text = w.word.trim().to_string();
                (!text.is_empty()).then_some(Piece {
                    text,
                    start: offset + w.start,
                    end: offset + w.end,
                })
            })
            .collect());
    }
    if !result.segments.is_empty() {
        return Ok(result
            .segments
            .into_iter()
            .filter(|s| {
                s.start.is_finite()
                    && s.end.is_finite()
                    && s.end >= s.start
                    && s.start >= 0.0
                    && s.end >= chunk.trim_seconds
                    && !(s.no_speech_prob > 0.85 && s.avg_logprob < -1.0)
            })
            .map(|s| Piece {
                text: s.text.trim().into(),
                start: offset + s.start.max(chunk.trim_seconds),
                end: offset + s.end,
            })
            .collect());
    }
    // First chunks may legitimately have no timing metadata; overlap requires it.
    if chunk.trim_seconds == 0.0 && !result.text.trim().is_empty() {
        Ok(vec![Piece {
            text: result.text.trim().into(),
            start: offset,
            end: offset + chunk.duration_seconds,
        }])
    } else if !result.text.trim().is_empty() {
        bail!(
            "Provider omitted word/segment timestamps; preserving audio rather than dropping overlapped speech"
        )
    } else {
        Ok(vec![])
    }
}

#[derive(Default)]
struct Formatter {
    text: String,
    words: usize,
    previous_end: f64,
}
impl Formatter {
    fn push(&mut self, piece: &Piece) {
        let text = piece.text.trim();
        if text.is_empty() {
            return;
        }
        let ends_sentence = self.text.ends_with(['.', '!', '?', '।']);
        let paragraph = !self.text.is_empty()
            && ((piece.start - self.previous_end >= 1.5 && self.words >= 12)
                || (self.words >= 70 && ends_sentence)
                || self.words >= 120);
        if paragraph {
            self.text.push_str("\n\n");
            self.words = 0;
        } else if !self.text.is_empty() && !text.starts_with([',', '.', '!', '?', ':', ';']) {
            self.text.push(' ');
        }
        self.text.push_str(text);
        self.words += text.split_whitespace().count();
        self.previous_end = piece.end;
    }
}
#[cfg(test)]
pub fn render(pieces: &[Piece]) -> String {
    let mut formatter = Formatter::default();
    for piece in pieces {
        formatter.push(piece);
    }
    formatter.text
}
/// Chunk results are the recovery journal. The partial transcript only appends;
/// a retry rebuilds it once in order, never rescanning the entire take per chunk.
pub struct Journal {
    formatter: Formatter,
    partial: std::path::PathBuf,
}
impl Journal {
    pub fn new(path: &Path) -> Result<Self> {
        let partial = path.join("transcript.partial.txt");
        store::atomic(&partial, b"")?;
        Ok(Self {
            formatter: Formatter::default(),
            partial,
        })
    }
    fn append(&mut self, pieces: &[Piece]) -> Result<()> {
        let previous = self.formatter.text.len();
        let bytes = pieces
            .iter()
            .try_fold(previous, |bytes, piece| {
                bytes.checked_add(piece.text.len() + 2)
            })
            .context("Transcript size overflow")?;
        if bytes > 8 * 1024 * 1024 {
            bail!("Transcript exceeds 8 MiB; chunk results and audio remain saved");
        }
        for piece in pieces {
            self.formatter.push(piece);
        }
        let mut partial = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(&self.partial)?;
        partial.write_all(&self.formatter.text.as_bytes()[previous..])?;
        partial.sync_data()?;
        Ok(())
    }
    pub fn save(&mut self, path: &Path, chunk: &Chunk, pieces: &[Piece]) -> Result<()> {
        store::json(
            &path.join(format!("result-{:04}.json", chunk.index)),
            &pieces,
        )?;
        self.append(pieces)
    }
    pub fn restore(&mut self, path: &Path, chunk: &Chunk) -> Result<bool> {
        let file = match fs::File::open(path.join(format!("result-{:04}.json", chunk.index))) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error.into()),
        };
        let mut bytes = Vec::new();
        file.take(16 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > 16 * 1024 * 1024 {
            bail!("Saved chunk result exceeds recovery limit; audio is kept");
        }
        self.append(&serde_json::from_slice::<Vec<Piece>>(&bytes)?)?;
        Ok(true)
    }
    pub fn into_text(self) -> String {
        self.formatter.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incremental_transcript_rebuilds_after_an_interrupted_partial_write() {
        let path = std::env::temp_dir().join(format!("blab-journal-{}", std::process::id()));
        store::private_dir(&path).unwrap();
        let mut first = chunk();
        let mut journal = Journal::new(&path).unwrap();
        journal
            .save(
                &path,
                &first,
                &[Piece {
                    text: "Hello.".into(),
                    start: 0.0,
                    end: 1.0,
                }],
            )
            .unwrap();
        first.index = 1;
        journal
            .save(
                &path,
                &first,
                &[Piece {
                    text: "How are you?".into(),
                    start: 1.0,
                    end: 2.0,
                }],
            )
            .unwrap();
        assert_eq!(journal.into_text(), "Hello. How are you?");
        fs::write(path.join("transcript.partial.txt"), b"interrupted bytes").unwrap();
        let mut recovered = Journal::new(&path).unwrap();
        first.index = 0;
        assert!(recovered.restore(&path, &first).unwrap());
        first.index = 1;
        assert!(recovered.restore(&path, &first).unwrap());
        assert_eq!(recovered.into_text(), "Hello. How are you?");
        assert_eq!(
            fs::read_to_string(path.join("transcript.partial.txt")).unwrap(),
            "Hello. How are you?"
        );
        fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn provider_requests_route_credentials_and_normalize_transcripts() {
        use std::{io::Write, net::TcpListener};
        for provider in Provider::ALL {
            let server = TcpListener::bind("127.0.0.1:0").unwrap();
            let endpoint = format!("http://{}", server.local_addr().unwrap());
            let peer = thread::spawn(move || {
                let (mut socket, _) = server.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut bytes = Vec::new();
                let mut buffer = [0; 2048];
                loop {
                    let n = socket.read(&mut buffer).unwrap();
                    assert!(n > 0);
                    bytes.extend_from_slice(&buffer[..n]);
                    if let Some(pos) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&bytes[..pos]);
                        let length: usize = headers
                            .lines()
                            .find_map(|line| {
                                line.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|value| value.trim().parse().unwrap())
                            })
                            .unwrap();
                        if bytes.len() >= pos + 4 + length {
                            break;
                        }
                    }
                }
                let body = if provider == Provider::Sarvam {
                    r#"{"transcript":"works","words":[{"text":"works","start":0,"end":1}]}"#
                } else {
                    r#"{"text":"works"}"#
                };
                write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
                String::from_utf8_lossy(&bytes).into_owned()
            });
            let path = std::env::temp_dir().join(format!(
                "blab-provider-{}-{}",
                std::process::id(),
                provider.name()
            ));
            store::private_dir(&path).unwrap();
            store::atomic(&path.join("chunk.wav"), &crate::audio::wav(&[0; 160])).unwrap();
            let cfg = Config {
                provider,
                model: provider.default_model().into(),
                language: "ml".into(),
                ..Config::default()
            };
            let mut pool = Pool {
                client: Client::builder()
                    .no_proxy()
                    .timeout(Duration::from_secs(5))
                    .build()
                    .unwrap(),
                keys: vec![if provider.needs_key() {
                    "fake-provider-key".into()
                } else {
                    String::new()
                }],
                states: vec![KeyState::default()],
                current: 0,
                next: Instant::now(),
                endpoint,
                provider,
            };
            assert_eq!(
                render(&pool.transcribe(&path, &chunk(), &cfg).unwrap()),
                "works"
            );
            let request = peer.join().unwrap();
            let (headers, body) = request.split_once("\r\n\r\n").unwrap();
            if provider == Provider::Sarvam {
                assert!(headers.contains("POST /speech-to-text "));
                assert!(headers.contains("api-subscription-key: fake-provider-key"));
                assert!(!headers.contains("authorization:"));
                assert!(body.contains("ml-IN"));
                assert!(body.contains("timestamp_granularity"));
            } else {
                assert!(headers.contains("POST /audio/transcriptions "));
                assert_eq!(
                    headers.contains("authorization: Bearer fake-provider-key"),
                    provider.needs_key()
                );
            }
            if provider == Provider::OpenAi {
                assert!(body.contains("languages[]"));
                assert!(!body.contains("timestamp_granularities"));
            }
            fs::remove_dir_all(path).unwrap();
        }
    }
    #[test]
    fn provider_null_timing_lists_are_valid_optional_metadata() {
        let response: Response = serde_json::from_str(
            r#"{"text":"hello","words":[{"word":"hello","start":0,"end":1}],"segments":null}"#,
        )
        .unwrap();
        assert_eq!(render(&extract(response, &chunk()).unwrap()), "hello");
    }
    #[test]
    #[ignore = "requires a real Groq key and BLAB_TEST_AUDIO pointing to whisper.cpp's public jfk.wav sample"]
    fn live_groq_transcribes_public_sample() {
        let audio = std::path::PathBuf::from(
            std::env::var_os("BLAB_TEST_AUDIO").expect("set BLAB_TEST_AUDIO"),
        );
        let cfg = Config::load().unwrap();
        let mut pool = Pool::new(&cfg).unwrap();
        let c = Chunk {
            index: 0,
            file: audio.file_name().unwrap().to_string_lossy().into_owned(),
            start_seconds: 0.0,
            trim_seconds: 0.0,
            duration_seconds: 12.0,
            silent: false,
        };
        let pieces = pool.transcribe(audio.parent().unwrap(), &c, &cfg).unwrap();
        let text = render(&pieces).to_lowercase();
        assert!(
            text.contains("country") && text.contains("americans"),
            "public sample transcription did not match expected speech"
        );
        assert!(
            pieces.len() > 5,
            "Whisper word timestamps were not returned"
        );
    }
    fn chunk() -> Chunk {
        Chunk {
            index: 0,
            file: "chunk.wav".into(),
            start_seconds: 0.0,
            trim_seconds: 0.0,
            duration_seconds: 1.0,
            silent: false,
        }
    }
    #[test]
    fn missing_overlap_timestamps_are_recoverable_errors() {
        let mut c = chunk();
        c.trim_seconds = 1.0;
        let result = Response {
            text: "Do not silently drop this".into(),
            ..Default::default()
        };
        assert!(extract(result, &c).is_err());
    }
    #[test]
    fn http_auth_failure_disables_only_rejected_key_then_fails_over() {
        let (pool, _) = mock_http_failover(401);
        assert_eq!(pool.states.iter().filter(|s| s.disabled).count(), 1);
    }
    #[test]
    fn http_throttling_cools_only_the_throttled_key_and_uses_the_next_key() {
        let (pool, _) = mock_http_failover(429);
        assert!(pool.states.iter().all(|s| !s.disabled));
        assert_eq!(
            pool.states
                .iter()
                .filter(|s| s.until > store::now())
                .count(),
            1
        );
        assert_eq!(pool.states.iter().filter(|s| s.until == 0).count(), 1);
    }
    fn mock_http_failover(first_code: u16) -> (Pool, Vec<String>) {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}", server.local_addr().unwrap());
        let peer = thread::spawn(move || {
            let mut auths = Vec::new();
            for code in [first_code, 200] {
                let (mut socket, _) = server.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut request = Vec::new();
                let mut buf = [0; 2048];
                loop {
                    let n = socket.read(&mut buf).unwrap();
                    assert!(n > 0);
                    request.extend_from_slice(&buf[..n]);
                    if let Some(pos) = request.windows(4).position(|w| w == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&request[..pos]);
                        let length: usize = headers
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|v| v.trim().parse().unwrap())
                            })
                            .unwrap_or(0);
                        if request.len() >= pos + 4 + length {
                            auths.push(
                                headers
                                    .lines()
                                    .find(|l| l.to_ascii_lowercase().starts_with("authorization:"))
                                    .unwrap()
                                    .to_string(),
                            );
                            break;
                        }
                    }
                }
                let body = if code == 200 {
                    r#"{"text":"works","words":[{"word":"works","start":0,"end":1}]}"#
                } else {
                    r#"{"error":{"message":"test rejection"}}"#
                };
                let retry_after = if code == 429 {
                    "Retry-After: 90\r\n"
                } else {
                    ""
                };
                write!(socket,"HTTP/1.1 {code} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{retry_after}Connection: close\r\n\r\n{body}",body.len()).unwrap();
            }
            auths
        });
        let dir = std::env::temp_dir().join(format!(
            "blab-http-test-{}-{first_code}",
            std::process::id()
        ));
        store::private_dir(&dir).unwrap();
        store::atomic(&dir.join("chunk.wav"), &crate::audio::wav(&[0; 160])).unwrap();
        let mut pool = Pool {
            client: Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(5))
                .build()
                .unwrap(),
            keys: vec!["fake-a".into(), "fake-b".into()],
            states: vec![KeyState::default(); 2],
            current: 0,
            next: Instant::now(),
            endpoint,
            provider: Provider::Groq,
        };
        let pieces = pool.transcribe(&dir, &chunk(), &Config::default()).unwrap();
        assert_eq!(render(&pieces), "works");
        let auths = peer.join().unwrap();
        assert_ne!(auths[0], auths[1]);
        fs::remove_dir_all(dir).unwrap();
        (pool, auths)
    }
    #[test]
    fn overlap_uses_timestamps_not_repeated_word_deletion() {
        let response = Response {
            text: String::new(),
            segments: vec![],
            words: vec![
                Word {
                    word: "old".into(),
                    start: 0.0,
                    end: 0.5,
                },
                Word {
                    word: "very".into(),
                    start: 1.0,
                    end: 1.2,
                },
                Word {
                    word: "very".into(),
                    start: 1.3,
                    end: 1.5,
                },
                Word {
                    word: "good.".into(),
                    start: 1.6,
                    end: 2.0,
                },
            ],
        };
        let chunk = Chunk {
            index: 1,
            file: String::new(),
            start_seconds: 44.0,
            trim_seconds: 1.0,
            duration_seconds: 46.0,
            silent: false,
        };
        let pieces = extract(response, &chunk).unwrap();
        assert_eq!(render(&pieces), "very very good.");
        assert_eq!(pieces[0].start, 45.0);
    }
    #[test]
    fn cooldown_respects_retry_after_and_rejects_bad_values() {
        assert!(retry_delay(Some("90"), 0) >= Duration::from_secs(90));
        assert!(retry_delay(Some("NaN"), 0) < Duration::from_secs(4));
        assert!(retry_delay(Some("-1"), 0) < Duration::from_secs(4));
    }
    #[test]
    fn long_speech_gets_paragraphs_without_rewriting() {
        let pieces: Vec<_> = (0..150)
            .map(|i| Piece {
                text: if i % 10 == 9 {
                    "word.".into()
                } else {
                    "word".into()
                },
                start: i as f64,
                end: i as f64 + 0.5,
            })
            .collect();
        let text = render(&pieces);
        assert!(text.contains("\n\n"));
        assert_eq!(text.split_whitespace().count(), 150);
    }
}
