# Release validation

**0.3.0 was released on 2026-11-29.** The checked items record that release's evidence. Repeat automated checks for each new candidate; unperformed physical tests below remain open. [Current status](STATUS.md) · [Install commands](PACKAGING.md).

## Automated evidence

- [x] Formatting, Clippy, Rust 1.89, Cargo package verification.
- [x] 31 default unit tests, three PTY checks, explicit private-Xvfb regression.
- [x] Debian, Alpine/musl, Fedora, Arch, openSUSE container suites.
- [x] Mock provider schemas/auth, isolated credentials, cooldown/failover, recovery, storage protection.
- [x] PTY onboarding: provider selection, hidden keys, key skip, paste consent.
- [x] No-key worker exits before microphone capture or session creation.
- [x] Current KDE listener restores shortcut and paste session; doctor passes.
- [x] Released 0.3.0 build measured at idle and during Groq public-sample transcription.
- [x] Cargo and GitHub publication; checksummed archive and checksum signature.
- [x] COPR 0.3.0-2 builds for Fedora 44/45 x86_64 succeeded.
- [x] Arch/APT artifact installation/removal checks and publication.
- [x] Published Arch database, APT metadata and source-provenance signatures verified against the public fingerprint.

## Physical checks still welcome

- [ ] Complete onboarding, choose shortcut/provider, navigate the control center.
- [ ] Choose copy only: no keyboard-control prompt; hold/release and manual paste work.
- [ ] Enable paste: approve keyboard-only access; try editor, browser field, terminal.
- [ ] Decline permission: recording and clipboard remain usable.
- [ ] Skip cloud key: error tone and missing-key explanation, microphone stays off.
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
- [ ] Native repositories: clean setup/install, upgrade, signatures, removal and login lifecycle. [Package checks](TESTING.md#package-installation-and-updates).

Record versions and results in [SUPPORT.md](SUPPORT.md). Untested rows stay unchecked. [Publishing steps](RELEASING.md).
