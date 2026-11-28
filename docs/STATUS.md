# What is finished, and what still needs work?

> This audit describes Blab 0.2.0, approved after maintainer acceptance of the local 0.2.0-rc.2 build on Fedora KDE Wayland. It includes native keyboard-portal paste, skippable dependency checks, immediate release, and the refreshed control center. Approval does not certify every application or failure scenario. See [the release checklist](RELEASE-CHECKLIST.md).

Scope: the current **Fedora KDE Plasma / Wayland / Groq** release. Checked items have code or evidence described below. Hardware, language, and failure scenarios still need their own validation.

## Shipped

- [x] Rust application and Rust automated tests; no Python source files on `main`.
- [x] Hold shortcut, login listener, immediate stop on release, and native PipeWire capture.
- [x] Pause-aware chunks near 25 seconds; transcription continues while speaking.
- [x] Groq keys: hidden add/import/remove, health reports, random request selection, individual cooldowns, and failover.
- [x] Saved transcripts, clipboard delivery, and ready/failure notifications.
- [x] At least 15 days of audio retention, with protection from early storage-pressure eviction.
- [x] `blab retry`: select a take, retry unfinished work, copy text, or open its audio folder.
- [x] Guided onboarding, everyday control center, arrow navigation, hidden inputs, and terminal resize handling.
- [x] Separate event-driven TUI with native cards, a static waveform, and a privacy/permissions page. Opening it does not probe the desktop or listener.
- [x] Keyboard-only desktop portal session for best-effort paste; native permission restored on the current system and `blab paste-status` reports `ready`.
- [x] Fedora/Arch missing-tool suggestions, with copy-and-exit and a manual-copy fallback.
- [x] Repeated portal checks use fresh D-Bus connections; a connection failure does not imply that an installed backend needs reinstalling.
- [x] GPLv3, branding, SVG/PNG assets, contribution docs, and AI-assistance disclosure.
- [x] Cargo publication and tag-triggered GitHub releases with SHA-256 checksums.
- [x] CI: formatting, Clippy, core/mock tests, native Rust PTY checks, Rust 1.89 compatibility, and Cargo package verification.
- [x] Website featured project and launch badge deployed.

## Implemented, with important validation still open

- [ ] **Automatic paste across applications:** 0.2.0 uses the keyboard-only desktop portal after clipboard delivery; it needs no ydotool helper. The maintainer accepted the local build, but insertion across browser fields, editors, and terminals still needs an application/version matrix. Portal acceptance does not prove that a field consumed Paste.
- [ ] **Desktop lifecycle:** validate screen lock, suspend/resume, portal restart, logout/login, USB/Bluetooth disconnects, and default-microphone changes as separate scenarios. The screen-lock stop hook is implemented.
- [ ] **Physical shortcut edges:** test rapid re-presses, modifier-release order, autorepeat, different layouts, and long holds on real hardware. Release stops capture without an added grace timer.
- [ ] **Failure coverage:** auth rejection and HTTP 429 failover, storage-pressure retention, full-budget tail recovery, timestamp overlap, and truncated journals have automated coverage. Actual filesystem exhaustion, clipboard hangs/failure, abrupt power loss, and all crash windows need more coverage.
- [ ] **Language quality:** English with Groq Turbo is user-tested. Other models/languages and mixed speech need evidence; Malayalam auto-detection was reported unsuccessful.

## Performance and review still needed

- [ ] Controlled keypress-to-capture and release-to-clipboard benchmarks.
- [ ] Current-release peak worker/helper memory and CPU measurements under long recordings and network failure.
- [ ] A matched OpenWhispr comparison before publishing comparative RAM or speed numbers.
- [ ] Independently verified reproducible binary builds.
- [ ] Independent security/privacy review. Existing private-file checks and mock tests cover part of the implementation; they do not establish an independent audit.

The documented 6.4 MiB idle RSS result is a labelled prototype sample. Retained audio uses disk space; it is not held in RAM between recordings. See [PERFORMANCE.md](PERFORMANCE.md).

## Release housekeeping

- [ ] **Automatic Cargo publishing:** the workflow exists, but the trusted publisher and repository variable must be configured once. Until enabled, releases are published locally with Cargo. See [RELEASING.md](RELEASING.md).
- [ ] **Old `balb` crate deletion:** its release is yanked. Full deletion requires the signed-in crates.io web flow.

## Future platform and provider work

- [ ] More Linux distributions, desktops, X11, startup systems, and CPU/libc targets.
- [ ] Sarvam, OpenAI transcription, and self-hosted backends; verify an audio API before claiming Ollama compatibility.
- [ ] More provider/model controls and vocabulary hints.

Use [ROADMAP.md](ROADMAP.md) for implementation checklists and [SUPPORT.md](SUPPORT.md) for exact systems/models that have been tested. Test reports and fixes are welcome.
