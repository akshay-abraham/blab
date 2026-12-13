// SPDX-License-Identifier: GPL-3.0-only
use crate::{
    config::Config,
    store::{self, Chunk},
};
use anyhow::{Context, Result, bail};
use std::{
    fs,
    io::{Read, Write},
    os::unix::{fs::OpenOptionsExt, process::CommandExt},
    path::Path,
    sync::mpsc::Sender,
};

pub const RATE: usize = 16000;
const OVERLAP: usize = RATE;

pub fn wav(samples: &[i16]) -> Vec<u8> {
    let size = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + size as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + size).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    out.extend_from_slice(&(RATE as u32).to_le_bytes());
    out.extend_from_slice(&((RATE * 2) as u32).to_le_bytes());
    out.extend_from_slice(b"\x02\0\x10\0data");
    out.extend_from_slice(&size.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

/// Consumes raw 16 kHz mono PCM. Disk is the queue; RAM holds at most one chunk.
pub fn capture(
    mut input: impl Read,
    path: &Path,
    cfg: &Config,
    tx: Sender<Chunk>,
    started: impl FnOnce(),
) -> Result<(f64, usize)> {
    let mut started = Some(started);
    let hard = (cfg.chunk_seconds as usize + 3) * RATE;
    let soft = cfg.chunk_seconds.saturating_sub(2) as usize * RATE;
    let limit = cfg.max_record_seconds as usize * RATE;
    let mut pcm = Vec::with_capacity(hard + OVERLAP);
    let mut prefix = Vec::<i16>::new();
    let mut total = 0usize;
    let mut core_start = 0usize;
    let mut pause = crate::pause::Pause::default();
    let mut index = 0;
    let mut bytes = [0u8; 4096];
    let mut pending = None;
    let open_live = |i: usize| {
        fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(path.join(format!("live-{i:04}.pcm")))
    };
    let mut live = open_live(index)?;
    loop {
        let n = input
            .read(&mut bytes)
            .context("Microphone audio read failed")?;
        if n == 0 {
            break;
        }
        live.write_all(&bytes[..n])
            .context("Cannot journal microphone audio")?;
        let mut offset = 0;
        if let Some(low) = pending.take() {
            let sample = i16::from_le_bytes([low, bytes[0]]);
            pause.sample(sample);
            pcm.push(sample);
            total += 1;
            offset = 1;
        }
        for pair in bytes[offset..n].as_chunks::<2>().0 {
            let sample = i16::from_le_bytes([pair[0], pair[1]]);
            pause.sample(sample);
            pcm.push(sample);
            total += 1;
        }
        if (n - offset) % 2 == 1 {
            pending = Some(bytes[n - 1]);
        }
        if total > 0
            && let Some(started) = started.take()
        {
            started();
        }
        let split = pcm.len() >= hard || (pcm.len() >= soft && pause.is_quiet());
        if (split || total >= limit) && pending.is_none() {
            live.sync_data()?;
            emit(path, Some(cfg), &prefix, &pcm, core_start, index, &tx)?;
            fs::remove_file(path.join(format!("live-{index:04}.pcm")))?;
            prefix = if cfg.provider.word_timestamps() {
                pcm[pcm.len().saturating_sub(OVERLAP)..].to_vec()
            } else {
                Vec::new()
            };
            core_start = total;
            pcm.clear();
            index += 1;
            live = open_live(index)?;
        }
        if total >= limit {
            break;
        }
    }
    let live_index = index;
    if pcm.len() >= RATE / 6 || (index > 0 && pcm.len() >= RATE / 100) {
        live.sync_data()?;
        emit(path, Some(cfg), &prefix, &pcm, core_start, index, &tx)?;
        index += 1;
    }
    fs::remove_file(path.join(format!("live-{live_index:04}.pcm")))?;
    Ok((total as f64 / RATE as f64, index))
}
fn emit(
    path: &Path,
    cfg: Option<&Config>,
    prefix: &[i16],
    pcm: &[i16],
    start: usize,
    index: usize,
    tx: &Sender<Chunk>,
) -> Result<()> {
    if cfg.is_some_and(|cfg| {
        store::tree_bytes(&crate::config::state_dir().join("sessions"))
            > cfg.max_storage_mb * 1024 * 1024
    }) {
        bail!("Recording storage limit reached; free space or raise max_storage_mb");
    }
    let peak = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
    let sum: f64 = pcm.iter().map(|s| f64::from(*s).powi(2)).sum();
    let rms = (sum / pcm.len().max(1) as f64).sqrt();
    let chunk = Chunk {
        index,
        file: format!("chunk-{index:04}.wav"),
        start_seconds: start.saturating_sub(prefix.len()) as f64 / RATE as f64,
        trim_seconds: prefix.len() as f64 / RATE as f64,
        duration_seconds: (prefix.len() + pcm.len()) as f64 / RATE as f64,
        silent: peak < 320 && rms < 32.0,
    };
    let samples: Vec<_> = prefix.iter().chain(pcm).copied().collect();
    store::atomic(&path.join(&chunk.file), &wav(&samples))?;
    store::json(&path.join(format!("chunk-{index:04}.json")), &chunk)?;
    // The journal is persisted before queueing, so failed requests can resume safely.
    tx.send(chunk).context("Transcription queue stopped")?;
    Ok(())
}

pub fn recording_command(cfg: &Config) -> std::process::Command {
    let mut cmd = std::process::Command::new(cfg.plan().audio_tool());
    // pw-cat monitors stdin for hangup. /dev/null would terminate capture immediately.
    cmd.stdin(std::process::Stdio::piped());
    match cfg.plan().audio {
        crate::platform::Capture::PipeWire => {
            cmd.args([
                "--raw",
                "--rate",
                "16000",
                "--channels",
                "1",
                "--format",
                "s16",
                "--latency",
                "20ms",
                "--media-role",
                "Communication",
                "--sample-count",
            ])
            .arg((u64::from(cfg.max_record_seconds) * RATE as u64).to_string());
            if let Some(target) = &cfg.microphone {
                cmd.arg("--target").arg(target);
            }
            cmd.arg("-");
        }
        crate::platform::Capture::PulseAudio => {
            cmd.args([
                "--raw",
                "--rate=16000",
                "--channels=1",
                "--format=s16le",
                "--latency-msec=20",
            ]);
            if let Some(target) = &cfg.microphone {
                cmd.arg("--device").arg(target);
            }
        }
        crate::platform::Capture::Alsa => {
            cmd.args([
                "--quiet",
                "--file-type=raw",
                "--format=S16_LE",
                "--rate=16000",
                "--channels=1",
            ]);
            if let Some(target) = &cfg.microphone {
                cmd.arg("--device").arg(target);
            }
        }
    }
    let parent = std::process::id() as i32;
    // SAFETY: only async-signal-safe libc calls are made between fork and exec.
    unsafe {
        cmd.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            if libc::getppid() != parent {
                libc::_exit(1);
            }
            Ok(())
        });
    }
    cmd
}

pub fn recover_live(path: &Path, _cfg: &Config) -> Result<()> {
    let mut files: Vec<_> = fs::read_dir(path)?
        .flatten()
        .filter(|e| {
            e.file_name().to_string_lossy().starts_with("live-")
                && e.path().extension().is_some_and(|e| e == "pcm")
        })
        .collect();
    files.sort_by_key(|e| e.file_name());
    for file in files {
        let name = file.file_name().to_string_lossy().to_string();
        let index: usize = name
            .trim_start_matches("live-")
            .trim_end_matches(".pcm")
            .parse()?;
        if path.join(format!("chunk-{index:04}.json")).exists() {
            fs::remove_file(file.path())?;
            continue;
        }
        let mut raw = Vec::new();
        fs::File::open(file.path())?
            .take(8 * 1024 * 1024 + 1)
            .read_to_end(&mut raw)?;
        if raw.len() > 8 * 1024 * 1024 {
            bail!("Recovery audio exceeds chunk limit");
        }
        let pcm: Vec<_> = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect();
        if pcm.len() < RATE / 100 {
            fs::remove_file(file.path())?;
            continue;
        }
        let previous = store::chunks(path)?.into_iter().rfind(|c| c.index < index);
        let start = previous
            .map(|c| ((c.start_seconds + c.duration_seconds) * RATE as f64).round() as usize)
            .unwrap_or(0);
        let (tx, rx) = std::sync::mpsc::channel();
        emit(path, None, &[], &pcm, start, index, &tx)?;
        drop(rx);
        fs::remove_file(file.path())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn readiness_follows_a_complete_journaled_sample_even_when_it_is_silent() {
        struct Bytes(std::io::Cursor<Vec<u8>>);
        impl Read for Bytes {
            fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
                self.0.read(&mut b[..1])
            }
        }
        for length in [0, 1, 2, 8] {
            let dir =
                std::env::temp_dir().join(format!("blab-ready-{}-{length}", std::process::id()));
            store::private_dir(&dir).unwrap();
            let (tx, _rx) = std::sync::mpsc::channel();
            let calls = std::cell::Cell::new(0);
            capture(
                Bytes(std::io::Cursor::new(vec![0; length])),
                &dir,
                &Config::default(),
                tx,
                || {
                    assert!(fs::metadata(dir.join("live-0000.pcm")).unwrap().len() >= 2);
                    calls.set(calls.get() + 1);
                },
            )
            .unwrap();
            assert_eq!(calls.get(), usize::from(length >= 2));
            fs::remove_dir_all(dir).unwrap();
        }
    }
    #[test]
    fn chunks_overlap_without_losing_core_audio_and_recover_a_crashed_tail() {
        let dir = std::env::temp_dir().join(format!("blab-boundary-test-{}", std::process::id()));
        store::private_dir(&dir).unwrap();
        let cfg = Config {
            chunk_seconds: 15,
            ..Default::default()
        };
        let samples: Vec<i16> = (0..RATE * 40).map(|i| 1000 + (i % 100) as i16).collect();
        let raw = samples
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect::<Vec<_>>();
        let (tx, rx) = std::sync::mpsc::channel();
        let (_, count) = capture(std::io::Cursor::new(raw), &dir, &cfg, tx, || {}).unwrap();
        assert!(count >= 3);
        let chunks: Vec<_> = rx.into_iter().collect();
        let mut recovered = Vec::new();
        for chunk in &chunks {
            let bytes = fs::read(dir.join(&chunk.file)).unwrap();
            let trim = (chunk.trim_seconds * RATE as f64) as usize;
            recovered.extend(
                bytes[44..]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .skip(trim)
                    .map(|b| i16::from_le_bytes(*b)),
            );
        }
        assert_eq!(recovered, samples);
        let index = count;
        let live = dir.join(format!("live-{index:04}.pcm"));
        store::atomic(
            &live,
            &vec![1234i16; RATE]
                .iter()
                .flat_map(|s| s.to_le_bytes())
                .collect::<Vec<_>>(),
        )
        .unwrap();
        recover_live(&dir, &cfg).unwrap();
        assert!(!live.exists());
        assert_eq!(store::chunks(&dir).unwrap().len(), count + 1);
        // Recovery is idempotent: it neither repeats successful chunks nor invents audio.
        recover_live(&dir, &cfg).unwrap();
        assert_eq!(store::chunks(&dir).unwrap().len(), count + 1);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn wav_has_correct_pcm_header() {
        let data = wav(&[0, 1234, -1234]);
        assert_eq!(data.len(), 50);
        assert_eq!(&data[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(data[24..28].try_into().unwrap()), 16000);
        assert_eq!(u32::from_le_bytes(data[40..44].try_into().unwrap()), 6);
        assert_eq!(&data[44..], &[0, 0, 210, 4, 46, 251]);
    }
    #[test]
    fn arbitrary_byte_boundaries_do_not_drop_samples() {
        struct Odd(std::io::Cursor<Vec<u8>>);
        impl Read for Odd {
            fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
                let n = b.len().min(317);
                self.0.read(&mut b[..n])
            }
        }
        let dir = std::env::temp_dir().join(format!("blab-audio-test-{}", std::process::id()));
        store::private_dir(&dir).unwrap();
        let samples = vec![1000i16; RATE * 2];
        let raw = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let (tx, rx) = std::sync::mpsc::channel();
        let (duration, n) = capture(
            Odd(std::io::Cursor::new(raw)),
            &dir,
            &Config::default(),
            tx,
            || {},
        )
        .unwrap();
        assert_eq!(duration, 2.0);
        assert_eq!(n, 1);
        let chunk = rx.recv().unwrap();
        assert!(!chunk.silent);
        assert_eq!(fs::read(dir.join(chunk.file)).unwrap(), wav(&samples));
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn recovery_does_not_discard_a_saved_tail_when_the_storage_budget_is_full() {
        let path = std::env::temp_dir().join(format!("blab-full-recovery-{}", std::process::id()));
        store::private_dir(&path).unwrap();
        let raw: Vec<_> = (0..320_i16).flat_map(i16::to_le_bytes).collect();
        fs::write(path.join("live-0000.pcm"), &raw).unwrap();
        let cfg = Config {
            max_storage_mb: 0,
            ..Default::default()
        };
        recover_live(&path, &cfg).unwrap();
        let wav = fs::read(path.join("chunk-0000.wav")).unwrap();
        assert_eq!(&wav[44..], raw);
        assert!(store::has_audio(&path));
        assert_eq!(store::chunks(&path).unwrap().len(), 1);
        fs::remove_dir_all(path).unwrap();
    }
}
