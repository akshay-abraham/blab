# Where Blab stands

**0.3.0 is released**, published on 2026-11-29 to [crates.io](https://crates.io/crates/blab), [GitHub](https://github.com/akshay-abraham/blab/releases/tag/v0.3.0), Fedora COPR, and the signed Arch/APT feeds. [Install and update commands](PACKAGING.md). Package availability and physical desktop compatibility are separate: [support matrix](SUPPORT.md).

## Implemented

- [x] 100% Rust application, native terminal control center, GPLv3 source and original artwork.
- [x] Hold/release dictation, immediate release, native capture, pause-aware chunks around 25 seconds, and transcription while speaking.
- [x] Groq by default; onboarding/settings adapters for Ollama, Sarvam, and OpenAI.
- [x] Provider-specific private credentials, health checks, cooldowns, and fallback. Retry keeps the recording's original provider.
- [x] Skip cloud-key entry; recording without a key notifies and leaves the microphone off.
- [x] Copy-only default for new setups; optional keyboard-portal paste. Existing approved preferences migrate intact.
- [x] Saved audio/clipboard/shortcut/startup adapters, native X11/XKB shortcuts, and compositor start/stop commands.
- [x] PipeWire/PulseAudio/ALSA commands, Wayland/X11 clipboard helpers, systemd/XDG login startup.
- [x] Incremental recovery journal, saved transcript, at least 15 days of audio retention, and a retry screen.
- [x] Private files, bounded buffers and text, storage-pressure protection, rotating diagnostic logs.
- [x] Independent, event-driven TUI; hidden key input, arrows, resize handling, and permission explanations.
- [x] Dependency hints for Fedora, Arch, Debian/Ubuntu, openSUSE, Alpine; copy-and-exit without automatic installation.
- [x] Rust/PTY checks in five distribution userspaces and native shortcut tests on private Xvfb displays.
- [x] Cargo publication and checksummed GitHub release automation; separate prerelease handling.
- [x] Native Fedora 44/45 x86_64 builds, signed Arch x86_64 packages/database, and signed APT amd64 metadata.
- [x] Release-triggered publishing, package install/removal checks, signed source provenance, and weekly APT signature refresh.

## Evidence and open work

The 0.3.0 release passed 31 default unit tests, three PTY tests, and an explicitly run Xvfb regression. CI also passed Rust 1.89, formatting, Clippy, and package verification. Debian, Alpine/musl, Fedora, Arch, and openSUSE container jobs passed their automated suites. Containers do not certify physical desktops.

KDE Wayland has real-user Groq dictation evidence. The 0.3.0 listener restores the shortcut and approved paste session on that system. Other physical desktops, provider accounts, languages, suspend/device changes, and application-specific paste need contributors. See the exact [support matrix](SUPPORT.md).

- [ ] Live Ollama, Sarvam, and OpenAI transcription and language-quality checks.
- [ ] Physical GNOME, COSMIC, other Wayland compositors, X11, and non-systemd sessions.
- [ ] Keypress-to-audio latency, matched app comparisons, and slow/offline workloads.
- [ ] Further disk exhaustion, clipboard hangs, process crashes, and power-loss fault injection.
- [ ] Independent security review and reproducible binary builds.
- [ ] Native package upgrade and physical desktop lifecycle checks beyond the published build/install evidence: [testing](TESTING.md#package-installation-and-updates).
- [x] Configure crates.io trusted publishing with GitHub OIDC; no long-lived Cargo token is stored in CI.

## Next

Unreleased: two routine sound cues (recording started and clipboard ready), a disconnected cue for errors, and a static Plasma tray indicator. Feedback and tray visibility are configurable. GNOME paste permission changes are not included. See the [feedback guide](GUIDE.md#sounds-and-tray-indicator-next-update).

A 5 ms shortcut-release grace catches tiny release/repress gaps without starting a new take. Screen lock, shutdown and explicit stop bypass it. The timer exists only during a pending release.

Review README and TUI wording, gather system reports, then add optional whisper.cpp setup/adapters. No local runtime or weights are bundled today. The existing Ollama endpoint adapter remains separate from that planned work. [Roadmap](ROADMAP.md).

[Performance evidence](PERFORMANCE.md) · [Roadmap](ROADMAP.md) · [Test your setup](TESTING.md).
