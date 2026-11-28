<p align="center"><img src="../assets/blab.svg" width="112" height="112" alt="Blab logo"></p>

# Blab

**Hold to speak. Release to copy.**

A small Rust dictation app for Fedora KDE Plasma on Wayland. Hold **Meta+Space**, speak, then release. Blab finishes transcribing with Groq Whisper, saves the text, copies it to your clipboard, and sends a desktop notification. It then attempts automatic paste through the desktop keyboard portal (0.2.0 candidate). Clipboard delivery remains the primary result.

Blab is **AI-assisted and vibe coded with OpenAI Codex**, with direction and review from its human author. Treat this as an early project: the tests and documented limits matter more than claims about speed or reliability. Contributions, independent review, and reproducible measurements are welcome.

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

The SVG logo in `assets/` is used by the desktop launcher and notifications. The TUI uses a plain text header without terminal image rendering.

## Install from source

Requirements: a current Rust toolchain supporting edition 2024, a C compiler for TLS dependencies, KDE Plasma on Wayland with the Global Shortcuts portal, PipeWire, `pw-record`, `wl-copy`, `notify-send`, and a working Groq API key. `wpctl` is used by setup diagnostics.

On Fedora KDE, the relevant runtime packages are normally `pipewire-utils`, `wl-clipboard`, `libnotify`, and `wireplumber`. Blab does not install system packages or change device permissions.

```sh
cargo install --path . --locked
blab setup
```

Follow onboarding: check prerequisites, choose your hold shortcut, add a key, then start Blab. Open `blab` afterward for the everyday control center. KDE may ask you to confirm the hold shortcut the first time. The listener starts with your graphical session after it is enabled.

Installation writes the release binary, desktop launcher, icon, and user service under your home directory. No root privileges are needed. To stop and disable it:

```sh
systemctl --user disable --now blab.service
```

## Navigation and prerequisites

`blab setup` runs guided onboarding. `blab` opens the control center after onboarding; a first launch guides a new user automatically. Use ↑/↓ to choose, → or Enter to open/edit, and ← or Esc to go back. Input fields use ←/→, Home, End, Backspace, Delete, and Ctrl+U. API-key input stays hidden. Below 80×24, the app asks you to resize and preserves your place.

Press **p** for privacy, permissions, and the source link. The control center runs separately from the listener and opens without checking the desktop or contacting Groq. Rounded cards and a static waveform use native terminal cells; the idle interface waits for input without an animation timer. **Check setup** runs diagnostics only when requested.

Missing dependencies appear before listener startup. For Fedora and Arch, setup suggests a package-manager command. The **c** action copies that command and exits; review it in your shell and press Enter yourself. If the clipboard tool is missing, quit to print the command for manual selection. No parent-shell injection, automatic installation, or device-permission changes take place. Package suggestions do not certify Arch desktop compatibility.

Releasing the shortcut stops capture as soon as the desktop reports the release. There is no added grace timer. Press again after the previous take finishes to start a new one. Keyboards report key state, not how hard you press.

## Clipboard and automatic paste

In the 0.2.0 candidate, Blab saves text, copies it, and then requests a native Paste key through the desktop keyboard portal. There is no setup preference. KDE may show a keyboard-control permission dialog; this requests keyboard access only. Blab does not request screen capture or pointer control, install another input daemon, or change device permissions. An approved restore token is kept in an owner-only `paste-session.json` under the Blab configuration directory.

Run `blab paste-status` to check whether keyboard permission is ready, pending, or unavailable. If access was denied or revoked, restart Blab to request a new session. Clipboard delivery remains available while permission is pending or unavailable. The shortcut listener keeps handling keys while a portal permission dialog is open.

Paste is one attempt into the focused application. Blab cannot prove an editable field received it, never retries into another window, and does not bypass paste-blocking websites. The listener blocks pending paste on a new recording hold or screen lock. A dedicated Paste key avoids assuming that terminals use Ctrl+V; app bindings still need manual testing. A ready notification confirms clipboard delivery. Recovery and `blab copy` only copy, without typing into the terminal you are using.

Dependency reports provide **s** to skip checks and continue this setup session. A skipped check stays a skipped check; recording tools and a working shortcut backend are still required. Reopen Check setup later to diagnose the system again.

## API keys

Open `blab` → **API keys**. `a` adds a key with hidden input, `i` imports an env file, `d` removes the selected key after confirmation, `h` checks each key, and `r` resets saved cooldown/rejection state.

Accepted env names are `GROQ_API_KEY` and numbered names such as `GROQ_API_KEY_1`. An import replaces Blab's key list and leaves the source file alone. Full credentials never appear in the UI or command arguments. Health checks validate credentials and model visibility; they do not prove available transcription quota. The normal transcription path detects API errors and updates cooldown state.

For noninteractive import:

```sh
blab setup --import-keys /absolute/path/to/keys.env
blab keys
```

Blab respects each key's `Retry-After` response, handles temporary server/network failures, and skips rejected credentials. Requests are sequential, with a baseline minimum spacing of 3.1 seconds. Short recordings are subject to Groq's minimum billing interval. Audio is sent to **Groq**, so network availability and the provider's data handling policies apply. See [speech-to-text documentation](https://console.groq.com/docs/speech-to-text).

## Files and recovery

| Location | Purpose |
| --- | --- |
| `~/.config/blab/config.toml` | Shortcut, microphone, model and limits |
| `~/.config/blab/keys.env` | Owner-only API credentials |
| `~/.local/state/blab/sessions/` | Audio journal, partial results, saved transcripts |
| `~/.local/state/blab/latest.txt` | Latest completed transcript |
| `~/.local/state/blab/pool.json` | Key fingerprints and cooldown/rejection state; no full keys |
| `~/.local/state/blab/logs/` | Rotating operational diagnostics |
| `$XDG_RUNTIME_DIR/blab/` | Owner-only control socket and process locks |

XDG config/state overrides are supported. Private directories are mode `0700`, private files `0600`. Recordings and transcripts are **not encrypted at rest**; they are readable by your user and privileged local processes. The Wayland clipboard is intentionally shared with the desktop and may be retained by KDE's clipboard history.

Audio, transcripts, and completed chunk results stay saved for at least 15 days from the recording's original timestamp, including successful and failed takes. Retrying does not restart that clock. Cleanup runs on app activity; a locked, active session is never deleted. Raising retention extends this period. Previously deleted audio from older releases cannot be recovered.

There is no fixed recording count. The default 256 MiB budget is roughly two hours of 16 kHz mono 16-bit audio after overlap and metadata. The budget stops new capture rather than evicting protected takes; a take already being recorded may exceed it by journal/chunk overhead before stopping. Existing audio can still be recovered at the limit, subject to actual free disk space. Raise the limit in **Settings** if you need more room.

A failure notification explains whether any audio reached disk. If audio was saved, it includes the take's folder and points to the retry screen. Run `blab retry`, choose a take, then **Retry transcription**. **Copy transcript** reuses completed text; **Open audio folder** exposes the saved WAV chunks. Retrying resumes pending chunks instead of paying to transcribe completed work again.

Open the control center's **Recordings** page or:

```sh
blab retry
# Or resume a particular take directly:
blab retry ~/.local/state/blab/sessions/SESSION_ID
blab copy
```

Defaults: 25-second target chunks (pause search from 23 seconds, hard boundary at 28 seconds), up to 30 minutes per hold, 15-day minimum audio/session retention, a 256 MiB session budget, and up to five approximately 1 MiB log files with seven-day age cleanup. Cleanup runs at listener startup and after recordings, so Blab does not need an idle cleanup timer. The most recent transcript is kept separately for `blab copy`.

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

Copyright © 2026 Blab contributors. Code and original logo artwork are licensed under **GNU GPL version 3 only**, SPDX `GPL-3.0-only`. See [LICENSE](../LICENSE). Dependencies retain their own licenses. Provided without warranty.
