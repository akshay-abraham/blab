# Changelog

## 0.4.0

- Publish 0.4.0 through Cargo. Retire Arch and APT publication.
- Require patched serde_json 1.0.157; refresh Serde 1.0.230 and pin-project-lite 0.2.19 to clear current RustSec findings and yanked-version warnings.
- Replace routine start/stop/ready popups with enter and clipboard-ready tones; release stays quiet. Use the disconnected tone for errors, with explanatory notifications and duplicate-error suppression.
- Add a static Plasma tray indicator with original Breeze-style Blab speech-loop SVGs. Publish worker state over a per-take pipe; no GUI toolkit, animation, polling or persistent playback stream.
- Add Feedback (sounds / notifications / silent) and Tray icon settings. Native players are bounded, cancelled when obsolete, and reaped; setup checks the matching playback helper.
- Confirm recording from microphone samples, bound capture startup to five seconds, report unexpected microphone exits, and signal clipboard readiness before optional paste delivery. GNOME permission behavior is unchanged.

- Add a 5 ms shortcut-release grace. A quick repress continues the same take; screen lock, explicit stop and shutdown still stop capture immediately. No idle polling or extra dependency.

## 0.3.0: 2026-11-29

- Upgrade Ratatui/Crossterm and resolve RustSec cache unsoundness and unmaintained-dependency warnings; select only the UI backend and layout-cache features needed here.

- Keep Groq as the recommended default; add Ollama, Sarvam, and OpenAI adapters behind provider selection.
- Select a provider during onboarding, skip a cloud key when needed, and keep provider credentials and cooldown state separate.
- Make automatic paste a choice: new setups default to copy only; existing approved paste settings are preserved.
- Use current OpenAI transcription requests and Sarvam word timestamps; providers without word timing use non-overlapping chunks.
- Save audio, clipboard, shortcut, and login adapters during setup, including native X11 hold events and non-systemd startup.
- Test builds and X11 events in Debian, Alpine/musl, Fedora, Arch, and openSUSE containers.
- Append transcript progress instead of rereading the whole take after each chunk; bound recovery and transcript sizes.
- Share the shortcut connection with lock monitoring, keep notification waits out of the listener, and add a standalone Rust RSS/PSS sampler.
- Publish RAM samples and method: the released 0.3.0 build measured 5.9 MiB idle RSS and 24.2 MiB highest sampled active RSS across three live Groq public-audio trials on one machine.
- Shorten the README and update the website performance card.
- Publish Fedora 44/45 COPR builds, signed Arch and APT feeds, and source/build provenance. Build RPMs offline with vendored dependencies.
- Automate release publication through GitHub Actions and crates.io OIDC, with native package checks and weekly APT metadata-signature refresh.

## 0.2.0: 2026-11-28

- Replace the optional ydotool path with a keyboard-only desktop portal session and clipboard-first native Paste key delivery.
- Keep the listener responsive during authorization and input delivery, invalidate pending paste after a new hold or screen lock, and release the key after errors/timeouts.
- Add `blab paste-status` and show permission status in diagnostics.
- Add **s** to skip dependency checks for the current setup session.
- Remove the 150 ms key-release grace: stop capture immediately when the desktop reports release.
- Refresh the native TUI with rounded cards, an orange waveform, onboarding steps, and clearer keyboard hints.
- Add a privacy and permissions page with the source link, Groq network use, and local storage boundaries.
- Open the control center without probing the desktop or listener; block on terminal events at idle and run requested checks in a background task.
- Release after maintainer acceptance of the local 0.2.0-rc.2 build on Fedora KDE Wayland. Broader platform, language, lifecycle, and failure validation remain open.

## Portal fix included in 0.2.0

- Fix repeated setup checks incorrectly reporting an installed Global Shortcuts portal as missing. Each short-lived check now owns a fresh D-Bus connection.
- Distinguish an unreachable portal from a missing KDE backend; avoid unnecessary reinstall suggestions.
- Add a real-desktop repeated-probe regression and an HTTP 429 per-key cooldown/failover regression.
- Send the actual application version in the Groq HTTP user agent.
- Refresh the release-status checklist with remaining validation and publishing work.

## 0.1.2: 2026-11-28

- Retain successful and failed audio for at least 15 days; storage pressure cannot evict protected sessions.
- Preserve original recording timestamps across retries and recover saved tails even at the storage limit.
- Reassuring failure notifications point to saved audio and `blab retry`; avoid claiming audio exists when nothing reached disk.
- Add a dedicated retry TUI with Retry transcription, Copy transcript, and Open audio folder actions.
- Replace the Python terminal test with a native Rust PTY integration test; remove Python from CI commands.
- Document the Rust design, recovery safety net, and a sourced OpenWhispr architecture comparison.

## 0.1.1: 2026-11-28

- Open the control center with `blab`; run guided onboarding with `blab setup`.
- Clean native terminal layout, arrow navigation, editable input cursors, and quieter navigation hints.
- Dependency suggestions for Fedora and Arch, with copy-command-and-exit guidance.
- 150 ms key-release grace; clipboard-first best-effort automatic paste through an existing ydotool helper.
- Restore the loosewire squircle and use a PNG with transparent outer corners for the README.
- Expand CI with Rust minimum-version and package checks; add version-tag releases, checksummed archives, and optional trusted publishing.

## 0.1.0: 2026-11-28

- Initial GPLv3 Rust implementation for Fedora KDE Wayland.
- Hold shortcut, PipeWire recording, chunked Groq Whisper transcription, clipboard delivery, and notifications.
- Random per-request API-key selection, independent cooldowns and failover.
- Incremental recovery journals, private storage, rotating logs, and session cleanup.
- Ratatui setup for API keys, settings, diagnostics, and recovery.
- Original SVG logo; explicit disclosure of AI-assisted / vibe-coded development.
- Pause-aware 25-second chunk targets, fast capture startup, and measured idle listener usage.
- Real terminal regression checks for resizing, hidden credentials, and clean exit.
- Explicit support matrix and contributor checklists. Sarvam and expanded OS support remain planned.

- Corrected the app, crate, and repository name to Blab.
- Made the burnt-orange SVG transparent and removed TUI image rendering and its dependencies.
