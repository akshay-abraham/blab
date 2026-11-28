# Linux support and provider checklist

Checked items are implemented, with validation on the current Fedora KDE Wayland system. Unchecked items need implementation or validation. Supporting one distribution does not certify every desktop or window manager on it.

## Wayland

- [x] Global Shortcuts portal with press/release events.
- [x] Clipboard delivery through wl-clipboard.
- [ ] Validate additional portal backends and compositor restarts.
- [ ] Document a hold-shortcut integration for compositors without the portal.

## X11

- [ ] Native global press/release shortcut adapter.
- [ ] Clipboard adapter and correct ownership lifetime.
- [ ] Test keyboard layouts, lock keys, autorepeat, and modifier-release order.

## KDE Plasma

- [x] Wayland desktop and portal prerequisite checks.
- [x] Native desktop notifications and app icon.
- [x] Screen-lock stop hook.
- [x] End-to-end physical hold/release test after shortcut approval (user-confirmed).
- [ ] Test X11 sessions separately.

## GNOME / Fedora Workstation

- [ ] Validate shortcut portal support and first-run permission flow.
- [ ] Validate notifications, clipboard, lock, suspend, and logout.
- [ ] Document any version-specific shortcut limitations.

## COSMIC

- [ ] Validate portal support and hold/release events.
- [ ] Validate clipboard, notifications, lock, and session startup.

## Other desktops and window managers

- [ ] XFCE, Cinnamon, MATE, LXQt, and Budgie.
- [ ] Sway, Hyprland, Niri, and other Wayland compositors.
- [ ] i3, bspwm, Openbox, and other X11 window managers.
- [ ] Detect capabilities during setup/startup and save the selected adapters.
- [ ] Provide clear unsupported-capability messages instead of silent failures.

## Platform setup: current checks and future adapter selection

- [ ] Detect distribution/version, desktop/WM, display protocol, and available capabilities during setup.
- [x] Check prerequisites before listener startup; offer copy-and-exit for missing-tool commands and explicit session-only skipping without marking failures as passed.
- [x] Suggest Fedora dnf and Arch pacman commands for missing tools, with copy-and-exit and a review notice. Package suggestions do not certify desktop support.
- [ ] Add and validate Debian/Ubuntu, openSUSE, and other package suggestions.
- [x] Label suggestions: **Suggested install command, review it for your distribution and version.** Do not execute package-manager commands automatically.
- [ ] After checks pass, save the selected audio, shortcut, clipboard, notification, and startup adapters.
- [ ] Resolve the adapter implementations once; avoid OS/display-server detection branches in each recording or clipboard operation.
- [ ] If the session configuration changes, request reconfiguration instead of silently using an incompatible cached adapter.

## Audio, notifications, clipboard, and startup

- [x] Native PipeWire recording with bounded chunks and recovery journal.
- [x] Private Unix-socket server/client control; no HTTP server.
- [x] Desktop notifications through libnotify.
- [x] Per-user systemd service installation.
- [x] Keep only the hotkey listener at login; recording/API workers start on demand and exit after processing.
- [ ] PulseAudio and ALSA adapters where PipeWire is unavailable.
- [ ] Notification fallback when no desktop notification service exists.
- [ ] XDG autostart and non-systemd session integration.
- [ ] Test suspend/resume, device unplug/reconnect, and default-microphone changes.

## Distributions and packaging

- [x] Local-source Cargo installation with runtime-tool warnings.
- [x] First-run dependency checks and Fedora KDE package list.
- [ ] Arch and derivatives, Debian/Ubuntu, openSUSE, and additional distributions.
- [ ] musl/Alpine, ARM64, and other supported Rust Linux targets.
- [x] Published Cargo release; tag-triggered CI builds and checksummed Linux x86_64 archives.
- [ ] Independently verify reproducible binary builds.
- [ ] Distribution-specific package recipes and dependency names.

## Models and providers

- [x] Groq Whisper Large V3 Turbo and Large V3 configuration.
- [x] Add/import/remove API keys, masked health checks, automatic fallback.
- [x] Keep key scheduling and retries internal; setup exposes only adding, removing, and checking API keys.
- [ ] Provider adapter interface with consistent errors, limits, and retries.
- [ ] Sarvam Saaras v4: hidden API-key entry, provider selection, native-script Malayalam (`ml-IN`), code-mixed speech, and word timestamps. Not implemented or tested in the current release.
- [ ] Ollama / self-hosted backends: verify audio-transcription capabilities before selecting an implementation.
- [ ] Self-hosted Whisper-compatible transcription endpoint.
- [ ] OpenAI API key with the currently recommended transcription model; review model deprecations before implementation. Not implemented or tested in the current release.
- [ ] Vocabulary hints for names, terminal names, and project-specific terms.
- [ ] Provider-specific model selection and health checks in setup.

## Retention and recovery

- [x] Keep successful and failed audio for at least 15 days.
- [x] Preserve original recording age through retries; protect active and unexpired sessions from cleanup.
- [x] Stop new capture at the storage ceiling instead of evicting protected audio.
- [x] Dedicated retry TUI and notifications that distinguish saved audio from failed capture.
- [x] Regression tests for retention boundaries, full-budget tail recovery, and per-key HTTP 429 failover.

## Quality and performance

- [x] Bounded capture buffers; worker exits after processing.
- [x] Atomic recovery files and owner-only private storage.
- [x] First-run hold-shortcut selection and minimum terminal-size handling.
- [x] Document a local idle RSS/PSS and CPU measurement.
- [ ] Benchmark end-to-end audio startup and release-to-clipboard latency.
- [x] Mock auth rejection and HTTP 429 per-key failover; storage-pressure and saved-tail recovery regressions.
- [ ] Actual disk exhaustion, clipboard failure/hangs, abrupt termination, and broader crash-window tests.
- [ ] Independent security and privacy review.

See [STATUS.md](STATUS.md) for the release audit, [SUPPORT.md](SUPPORT.md) for tested systems and [TESTING.md](TESTING.md) to help validate, improve, or polish a combination. Provider references: [Sarvam current STT](https://docs.sarvam.ai/api/api-guides-tutorials/speech-to-text/overview), [OpenAI current transcription guidance](https://developers.openai.com/api/docs/guides/speech-to-text).
