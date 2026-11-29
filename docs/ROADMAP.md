# What is next

Checked means implemented, with evidence linked beside it. Physical system/provider validation has its own [matrix](SUPPORT.md).

## Wayland

- [x] Global Shortcuts portal with hold/release events and Wayland clipboard.
- [x] External compositor press/release commands; [binding examples](PLATFORMS.md).
- [ ] Validate more portal backends, compositor versions, and restarts.

## X11

- [x] Native XKB hold/release; ignore lock modifiers and autorepeat.
- [x] Xclip/Xsel clipboard adapters.
- [x] Private Xvfb tests for modifier-release order, Caps Lock, and repeats.
- [ ] Physical desktop/layout/application tests.

## KDE

- [x] Real Wayland hold/transcription/clipboard/notifications; accepted 0.2.0 paste.
- [x] Candidate shortcut/paste session restoration and setup checks.
- [ ] Candidate manual acceptance, X11, suspend, and device lifecycle.

## GNOME

- [x] Shared portal and GNOME lock-state adapters.
- [ ] Validate portal versions, consent, paste, notifications, and login.

## COSMIC

- [ ] Verify portal press/release, clipboard, lock, and startup on a real session.

## Other desktops and window managers

- [x] Saved audio, clipboard, shortcut, and login plans selected during setup.
- [x] PipeWire/PulseAudio/ALSA and systemd/XDG startup implementations.
- [x] Dependency hints for Fedora, Arch, Debian/Ubuntu, openSUSE, Alpine.
- [x] Debian, Alpine/musl, Fedora, Arch, and openSUSE automated suites.
- [ ] Validate XFCE, Cinnamon, MATE, LXQt, Budgie, Sway, Hyprland, Niri, i3, bspwm, Openbox.
- [ ] Detect stale session plans automatically; today rerun setup or change adapters.
- [ ] Notification fallback without a desktop notification service.
- [ ] ARM64 and additional libc/architecture builds.

## Models

- [x] Groq Turbo/Large V3; provider selection, model/language settings, private keys.
- [x] Sarvam v4, OpenAI transcription, and Ollama audio API adapters.
- [x] Provider-specific limits, authentication, timestamps, original-provider retry.
- [x] Key skip with a no-key notification before microphone access.
- [ ] Live additional-provider/model validation, native Malayalam, mixed speech.
- [ ] Vocabulary hints and broader audio-compatible server coverage.
- [ ] Next-version local-model redesign: Groq for light hardware, external whisper.cpp and Parakeet setup commands with automatic connection. No bundled runtimes or model weights; local adapters stay experimental.

## Packages

- [x] Cargo and checksummed GitHub releases with prerelease handling.
- [x] Experimental COPR project and offline RPM recipe.
- [ ] COPR build/install/upgrade/removal validation.
- [ ] Signed custom Arch and APT repositories and automated publication.

[Package checklist](PACKAGING.md).

## Recovery, security, performance

- [x] At least 15-day audio retention, retry screen, protected storage budget.
- [x] Incremental transcript progress, bounded buffers/text, worker exit after work.
- [x] Separate event-driven TUI; paste disabled creates no keyboard session.
- [x] Private credentials, URL validation, no credential-bearing redirects or telemetry.
- [x] Standalone Rust RSS/PSS sampler and current-build measurements.
- [ ] Controlled keypress-to-capture and completion latency benchmarks.
- [ ] Slow/offline workloads, real disk exhaustion, clipboard hangs, wider crash coverage.
- [ ] Independent security/privacy review and reproducible-build verification.
