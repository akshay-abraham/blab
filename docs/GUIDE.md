# Hold. Yap. Paste.

Blab is a Linux dictation tool written in Rust. Hold your shortcut, speak, release. The selected provider transcribes chunks while you talk; the finished text lands on your clipboard with a ready tone. Automatic paste is optional.

## Install and onboard

**Cargo, recommended:**

```sh
cargo install blab --locked
blab setup
```

Source builds need Rust 1.89+ and a C compiler. Binary packages are also available through [Fedora COPR](PACKAGING.md#fedora-copr), the [Arch repository](PACKAGING.md#custom-arch-repository), and [APT](PACKAGING.md#apt). Follow the one-time signed-repository instructions before installing with pacman or APT. Choose one method to avoid an older binary shadowing the new one on `PATH`.

Onboarding walks through **Desktop → Shortcut → Provider → Key/model → Paste → Go**. Groq is recommended; its key step shows [where to get an API key](https://console.groq.com/keys). A free tier is available, with limits. Other providers and desktop combinations need the testing listed in [SUPPORT.md](SUPPORT.md).

Setup selects and saves audio, clipboard, shortcut, and login adapters. It checks their tools and suggests an installation command if anything is missing. **c** copies that command and exits. Review it in your shell before running it. Without a clipboard helper, quit to print it for manual copying. **s** skips failed checks for that setup session; skipping does not install tools or mark failures successful.

No system package installation, shell-command injection, or device-permission changes happen automatically. Change adapters in **Settings → Desktop adapters** after switching sessions. [Platform guide](PLATFORMS.md).

After an update, open `blab` and choose **Start / restart Blab**. Repeating onboarding is not required unless you want to change the saved adapters. [Update commands](PACKAGING.md#updates).

A cloud key can be skipped. Trying to record without the selected provider's key shows a notification and leaves the microphone off. Add it later from the control center.

## Everyday controls

Run **`blab`** to open the control center. It is independent of the listener and does not probe the desktop or call a provider just by opening.

| Keys | Action |
| --- | --- |
| ↑ / ↓ | Select |
| → / Enter | Open or edit |
| ← / Esc | Back |
| p | Privacy and permissions |
| Home / End / ← / → | Move within an input |
| Ctrl+U | Clear an input |

Key entry stays hidden. Below 80×24, resize guidance preserves your place. Native terminal cards and a static waveform redraw on interaction; there is no idle animation loop.

Use the control center to start/stop login startup. Systemd sessions use a user service; other sessions use XDG autostart. Only the listener stays at login. Recording/API workers start on demand and leave after work. Only one take processes at once.

The next update adds a **5 ms shortcut-release grace**: a quick repress continues the same take. Screen lock, shutdown and explicit `blab stop` still stop capture immediately. Published 0.3.0 has no release grace. The timer runs only during a pending release, without idle polling.

## Sounds and tray indicator (next update)

Successful takes have two sounds: **enter** after microphone samples begin arriving,
and **exit** when text reaches the clipboard. Releasing the shortcut stops recording
without a sound or popup. A very short empty take leaves the clipboard alone and
has no completion sound. Errors use the **disconnected** sound plus an explanatory
notification; repeated reports of the same failure do not repeat the sound.

On Plasma, a small Blab speech-loop icon appears in the system tray. Its shape
changes for recording, processing and errors. It does not animate. Plasma controls
its placement and may put it in hidden items; choose “Always shown” in tray settings
if desired. Click the icon for its current status. The desktop's microphone privacy
indicator remains separate. Other desktops need a StatusNotifierItem host to show
Blab's icon; its absence does not stop recording or sounds.

In **Settings**, cycle **Feedback** between sounds, notifications (start and ready),
and silent. **Tray icon** can be disabled independently. Restart the listener after
changing these settings. Error explanations remain enabled in every mode. Sound
playback needs `pw-play`, `paplay`, or `aplay`, matching the saved audio adapter;
**Check setup** reports a missing helper. Muting output also mutes the cues.

Playback is best effort: output-device wakeup and Bluetooth can delay or suppress
a cue. Capture and clipboard delivery never wait for it. Use headphones if a start
tone from speakers is picked up by your microphone. The ready tone confirms the
clipboard, not that a focused application accepted an automatic paste.

## Copy and optional paste

New setups default to **copy only**. This opens no keyboard-control session. Keep it simple: Ctrl+V.

Choose **copy + paste** during onboarding or enable it in Settings to request keyboard access through the desktop portal. No screen/pointer access or extra input daemon is requested. Existing approved paste behavior is preserved during migration.

`blab paste-status` reports disabled, pending, ready, or unavailable. If permission was denied or revoked, restart the listener to request a new session. Recording and clipboard delivery remain available when automatic paste is unavailable.

Paste is one attempt into the focused application. The ready cue confirms clipboard delivery, not acceptance by an editable field. New holds and screen lock cancel pending paste. Unknown lock state blocks automatic paste. Recovery actions only copy; they do not type into your terminal.

## Providers and keys

Select Groq, Ollama, Sarvam, or OpenAI in onboarding or **Settings → Provider**. Set the model/language and local URL there too. Blab does not download models or start inference servers. Ollama needs an installed audio-capable model, rather than an ordinary chat model. Guided whisper.cpp installation and its adapter are planned, not available in 0.3.0. [Provider details](PROVIDERS.md).

Open **API keys**: **a** adds, **i** imports an env file, **d** removes after confirmation, **h** checks, **r** resets cooldown/rejection state. Accepted names include `GROQ_API_KEY`, `OLLAMA_API_KEY`, `SARVAM_API_KEY`, `OPENAI_API_KEY`, and numbered variants. Editing/importing the selected provider preserves other providers' keys. The import source is left alone.

```sh
blab setup --import-keys /absolute/path/to/keys.env
blab keys
```

Requests run sequentially with per-key rejection/cooldown handling. Health checks do not silently upload audio or prove remaining transcription quota. Sarvam health reports saved/unverified until a transcription is tried. API billing and provider data policies still apply.

## Saved audio and recovery

| Location | Purpose |
| --- | --- |
| `~/.config/blab/config-v3.toml` | Saved adapters, shortcut, provider, microphone, limits |
| `~/.config/blab/keys.env` | Private provider credentials |
| `~/.local/state/blab/sessions/` | Audio, provider snapshot, results, transcripts |
| `~/.local/state/blab/latest.txt` | Latest completed transcript |
| `~/.local/state/blab/logs/` | Rotating operational diagnostics |
| `$XDG_RUNTIME_DIR/blab/` | Private socket and locks |

XDG directory overrides are supported. Without `XDG_RUNTIME_DIR`, Blab uses a checked owner-only runtime directory. Legacy `config.toml` is read on migration and left intact for older binaries. Private directories/files use 0700/0600. Files are unencrypted, and clipboard history is controlled by your desktop.

There is **no fixed recording count**. Successful and failed audio stays for **at least 15 days** from the original recording, and retries do not reset that age. Cleanup runs on activity, never through an idle timer. Active and unexpired takes are protected.

The default 256 MiB budget stops new capture rather than deleting protected takes. Raise it in Settings for more room. Storage/device failure and audio that never reached disk cannot be recovered.

```sh
blab retry
# Or select a saved take directly:
blab retry ~/.local/state/blab/sessions/SESSION_ID
blab copy
```

The retry screen offers **Retry transcription**, **Copy transcript**, and **Open audio folder**. Retry reuses completed chunks and the recording's original provider configuration. A failure notification points to saved audio when any usable audio exists.

Defaults: approximately 25-second chunks (pause search from 23s, hard cut at 28s), 30-minute duration cap, minimum 15-day retention, 256 MiB storage, and up to five approximately 1 MiB diagnostic logs with seven-day rotated-log cleanup. Logs exclude audio, transcripts, full keys, and API response bodies.

## Development and limits

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Review important text: speech models and chunk boundaries can make mistakes. Network speed, quotas, desktop permissions, and focused applications affect completion and paste. Hardware lifecycle and additional physical desktop/provider combinations need testing.

[Performance and measurements](PERFORMANCE.md) · [Contributing](../CONTRIBUTING.md) · [Security](../SECURITY.md). Code and original artwork: **GPL-3.0-only**, provided without warranty. AI-assisted and vibe coded with Codex, directed and reviewed by its human author.
