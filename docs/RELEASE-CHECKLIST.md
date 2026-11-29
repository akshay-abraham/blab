# Candidate acceptance

Candidate **0.3.0-rc.1**. Stable **0.2.0** remains published. An experimental RPM build is separate from stable release approval.

## Automated evidence

- [x] Formatting, Clippy, Rust 1.89, Cargo package verification.
- [x] 31 default unit tests, three PTY checks, explicit private-Xvfb regression.
- [x] Debian, Alpine/musl, Fedora, Arch, openSUSE container suites.
- [x] Mock provider schemas/auth, isolated credentials, cooldown/failover, recovery, storage protection.
- [x] PTY onboarding: provider selection, hidden keys, key skip, paste consent.
- [x] No-key worker exits before microphone capture or session creation.
- [x] Current KDE listener restores shortcut and paste session; doctor passes.
- [x] Optimized candidate measured at idle and during Groq public-sample transcription.

## Manual checks before stable

- [ ] Maintainer accepts this candidate and approves stable publication.
- [ ] Complete onboarding, choose shortcut/provider, navigate the control center.
- [ ] Choose copy only: no keyboard-control prompt; hold/release and manual paste work.
- [ ] Enable paste: approve keyboard-only access; try editor, browser field, terminal.
- [ ] Decline permission: recording and clipboard remain usable.
- [ ] Skip cloud key: missing-key notification, microphone stays off.
- [ ] Add key later and complete a take without repeating onboarding.
- [ ] Speak for 60–90 seconds; check ordering, repetitions, paragraphs, chunk boundaries.
- [ ] Lock or start another hold while paste is pending; stale paste stays cancelled.
- [ ] Verify saved takes, retry, copy, and open-folder actions.
- [ ] Repeat Check setup; shrink below 80×24, then resize to recover.

## Expand evidence independently

- [ ] Live Ollama/Sarvam/OpenAI and multilingual quality.
- [ ] Physical desktops, X11, non-systemd startup, architectures.
- [ ] Suspend/resume, portal restart, hardware/layout/device changes.
- [ ] Disk exhaustion, clipboard failure/hangs, abrupt termination.
- [ ] COPR clean install, upgrade, signatures, removal.

Record versions and results in [SUPPORT.md](SUPPORT.md). Untested rows stay unchecked. [Publishing steps](RELEASING.md).
