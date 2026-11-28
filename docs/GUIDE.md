<p align="center"><img src="../assets/balb.svg" width="112" height="112" alt="Balb logo"></p>

# Balb

**Hold to speak. Release to copy.**

A small Rust dictation app for Fedora KDE Plasma on Wayland. Hold **Meta+Space**, speak, then release. Balb finishes transcribing with Groq Whisper, saves the text, copies it to your clipboard, and sends a desktop notification. You choose where to paste.

Balb is **AI-assisted and vibe coded with OpenAI Codex**, with direction and review from its human author. Treat this as an early project: the tests and documented limits matter more than claims about speed or reliability. Contributions, independent review, and reproducible measurements are welcome.

## What it does

- Keeps an event-driven shortcut listener asleep between events. No microphone capture while idle.
- Starts a separate worker for recording and transcription; it exits after finishing.
- Captures 16 kHz mono PCM through the native PipeWire recorder.
- Transcribes bounded chunks while you speak, with a one-second context overlap and word timestamps to merge boundaries.
- Supports adding API keys and checking their health; retry and fallback details are handled automatically.
- Saves audio and chunk results incrementally, so failed sessions can resume without redoing successful chunks.
- Adds paragraph breaks from pauses and sentence boundaries without an extra LLM request or rewriting your speech.
- Provides a **Ratatui + Crossterm** setup interface for credentials, health checks, microphone selection, limits, and recovery.
- Rotates diagnostic logs and cleans up old sessions. Logs contain operational events, never full keys, audio, or transcripts.

The SVG logo in `assets/` is used by the desktop launcher and notifications. The TUI uses a matching text mark for ordinary terminal compatibility.

## Install from source

Requirements: a current Rust toolchain supporting edition 2024, a C compiler for TLS dependencies, KDE Plasma on Wayland with the Global Shortcuts portal, PipeWire, `pw-record`, `wl-copy`, `notify-send`, and a working Groq API key. `wpctl` is used by setup diagnostics.

On Fedora KDE, the relevant runtime packages are normally `pipewire-utils`, `wl-clipboard`, `libnotify`, and `wireplumber`. Balb does not install system packages or change device permissions.

```sh
cargo install --path . --locked
balb setup
```

In setup, add a key or import an env file, then select **Start / restart Balb**. KDE may ask you to confirm the hold shortcut the first time. The listener starts with your graphical session after it is enabled.

Installation writes the release binary, desktop launcher, icon, and user service under your home directory. No root privileges are needed. To stop and disable it:

```sh
systemctl --user disable --now balb.service
```

## API keys

Open `balb setup` → **API keys**. `a` adds a key with hidden input, `i` imports an env file, `d` removes the selected key after confirmation, `h` checks each key, and `r` resets saved cooldown/rejection state.

Accepted env names are `GROQ_API_KEY` and numbered names such as `GROQ_API_KEY_1`. An import replaces Balb's key list and leaves the source file alone. Full credentials never appear in the UI or command arguments. Health checks validate credentials and model visibility; they do not prove available transcription quota. The normal transcription path detects API errors and updates cooldown state.

For noninteractive import:

```sh
balb setup --import-keys /absolute/path/to/keys.env
balb keys
```

Balb respects each key's `Retry-After` response, handles temporary server/network failures, and skips rejected credentials. Requests are sequential, with a baseline minimum spacing of 3.1 seconds. Short recordings are subject to Groq's minimum billing interval. Audio is sent to **Groq**, so network availability and the provider's data handling policies apply. See [speech-to-text documentation](https://console.groq.com/docs/speech-to-text).

## Files and recovery

| Location | Purpose |
| --- | --- |
| `~/.config/balb/config.toml` | Shortcut, microphone, model and limits |
| `~/.config/balb/keys.env` | Owner-only API credentials |
| `~/.local/state/balb/sessions/` | Audio journal, partial results, saved transcripts |
| `~/.local/state/balb/latest.txt` | Latest completed transcript |
| `~/.local/state/balb/pool.json` | Key fingerprints and cooldown/rejection state; no full keys |
| `~/.local/state/balb/logs/` | Rotating operational diagnostics |
| `$XDG_RUNTIME_DIR/balb/` | Owner-only control socket and process locks |

XDG config/state overrides are supported. Private directories are mode `0700`, private files `0600`. Recordings and transcripts are **not encrypted at rest**; they are readable by your user and privileged local processes. The Wayland clipboard is intentionally shared with the desktop and may be retained by KDE's clipboard history.

Successful sessions delete their audio after clipboard delivery and keep the transcript until cleanup. Interrupted sessions retain pending audio and successful chunk results. Use setup's **Recordings** page or:

```sh
balb retry ~/.local/state/balb/sessions/SESSION_ID
balb copy
```

Defaults: 25-second target chunks (pause search from 23 seconds, hard boundary at 28 seconds), up to 30 minutes per hold, seven-day session retention, a 256 MiB session budget, and up to five approximately 1 MiB log files with seven-day age cleanup. Cleanup runs at startup and before recordings, so Balb does not need an idle cleanup timer. The most recent transcript is kept separately for `balb copy`.

## Performance and limitations

The design avoids Electron, a webview, local inference, constant polling, and extra formatting API calls. Setup's refresh timer exists only while the TUI is open. Exact resident memory, CPU use, and release-to-clipboard latency depend on the build, desktop, recording length, and network; **do not treat planning estimates as benchmarks**.

This release targets **Fedora KDE Wayland**. Other desktops and X11 need validated shortcut, notification, audio, and clipboard adapters. The modules are separated to make that work possible; universal Linux support is not claimed.

Only one recording/transcription session runs at a time. A new hold during processing shows a busy notification. Screen lock stops active recording; the configured duration cap also bounds a missed release. Power loss may lose recent filesystem buffers. Chunk boundaries and Whisper itself can introduce transcription errors, so review important text before using it.

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release --locked -j 2
```

See [CONTRIBUTING.md](../CONTRIBUTING.md), [SECURITY.md](../SECURITY.md), and [CHANGELOG.md](../CHANGELOG.md). No keys, recordings, logs, or transcripts belong in the repository.

## License

Copyright © 2026 Balb contributors. Code and original logo artwork are licensed under **GNU GPL version 3 only**, SPDX `GPL-3.0-only`. See [LICENSE](../LICENSE). Dependencies retain their own licenses. Provided without warranty.
