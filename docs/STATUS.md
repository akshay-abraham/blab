# Where Blab stands

**0.3.0 release preparation.** The maintainer authorized automated testing and publication on 2026-11-29. Additional platform/provider combinations retain their experimental status. [Validation checklist](RELEASE-CHECKLIST.md).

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

## Evidence and open work

The current source passes 31 default unit tests, three PTY tests, and an explicitly run Xvfb regression. CI also passes Rust 1.89, formatting, Clippy, and package verification. Debian, Alpine/musl, Fedora, Arch, and openSUSE container jobs pass their automated suites. Containers do not certify physical desktops.

KDE Wayland has real-user Groq dictation evidence. The candidate restores the listener and approved paste session on that system. Other physical desktops, provider accounts, languages, suspend/device changes, and application-specific paste need contributors. See the exact [support matrix](SUPPORT.md).

- [x] Maintainer authorizes automated validation and publication; unperformed manual scenarios remain unchecked.
- [ ] Live Ollama, Sarvam, and OpenAI transcription and language-quality checks.
- [ ] Physical GNOME, COSMIC, other Wayland compositors, X11, and non-systemd sessions.
- [ ] Keypress-to-audio latency, matched app comparisons, and slow/offline workloads.
- [ ] Further disk exhaustion, clipboard hangs, process crashes, and power-loss fault injection.
- [ ] Independent security review and reproducible binary builds.
- [ ] Package-channel validation and signing: [packaging](PACKAGING.md).
- [x] Configure crates.io trusted publishing with GitHub OIDC; no long-lived Cargo token is stored in CI.

[Performance evidence](PERFORMANCE.md) · [Roadmap](ROADMAP.md) · [Test your setup](TESTING.md).
