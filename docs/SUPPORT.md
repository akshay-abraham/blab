# Linux testing checklist

Test the configuration you use. Run the [short checklist](TESTING.md), then check the matching box in a PR with your exact versions and results. If anything fails, leave it unchecked and link a bug report. Add a row when your combination is missing.

## Physical desktop workflow

- [x] **Fedora 45 · KDE Plasma 6.8.3 · Wayland:** user-tested hold, Groq English transcription, clipboard, notifications, and accepted 0.2.0 paste behavior. The 0.3.0 listener/portal checks and controlled public-audio transcription passed; additional physical scenarios remain open.
- [ ] **GNOME · Wayland:** verify backend/version, shortcut consent, lock, and paste.
- [ ] **COSMIC · Wayland:** verify portal capabilities, release events, clipboard, and lock.
- [ ] **Arch / derivatives · KDE or GNOME:** adapters implemented; add distribution and desktop versions.
- [ ] **Debian / Ubuntu / openSUSE · Wayland:** add separate rows for exact combinations.
- [ ] **Sway / Hyprland / Niri / other WMs:** external press/release commands documented; verify compositor version and lock hook.
- [ ] **KDE / GNOME / XFCE / Cinnamon / MATE / LXQt / Budgie · X11:** native shortcut and clipboard adapters implemented; physical tests needed.
- [ ] **i3 / bspwm / Openbox · X11:** verify bindings, notifications, and lifecycle.
- [ ] **Non-systemd sessions:** XDG autostart implemented; verify login, shutdown, and runtime-directory behavior.
- [ ] **ARM64 / other architectures:** independent builds and hardware tests needed.

## Automated distribution checks

| Userspace | Build, Rust tests, PTY, private Xvfb |
| --- | --- |
| Debian / glibc | Passed |
| Alpine / musl | Passed |
| Fedora | Passed |
| Arch | Passed |
| openSUSE Tumbleweed | Passed |

These are x86_64 Linux container jobs, without a physical compositor. [Workflow](../.github/workflows/linux.yml). Setup checks capabilities and saves a plan; it does not certify systems by name. [Desktop adapters](PLATFORMS.md).

## Package channels

0.3.0 publication checked on 2026-11-29. [Install and update commands](PACKAGING.md).

| Channel | Build/publication evidence | Further testing welcome |
| --- | --- | --- |
| Cargo | Published on crates.io; package verification and release checks passed | Builds and updates on more Linux toolchains/hardware |
| Fedora COPR | 0.3.0-2 builds succeeded for Fedora 44/45 x86_64; repository published | Clean repository install, upgrade, removal and login lifecycle |
| Arch · experimental | 0.3.0-1 x86_64 package; artifact install/removal checks; published database signature verified | Real pacman repository setup/upgrade and desktop workflow |
| APT · experimental | 0.3.0-1 amd64 package; artifact install/removal checks; published InRelease signature verified | Repository setup/upgrade on compatible Debian, Ubuntu, Mint and other systems |

APT packages require glibc 2.36+. The Arch/APT provenance signature also verifies against the published key. Package checks do not establish physical desktop support. Use the [package checklist](TESTING.md#package-installation-and-updates) and add exact versions and results.

## Providers and languages

| Provider / model | Evidence |
| --- | --- |
| Groq / Whisper Large V3 Turbo, English | User dictation and live public-audio requests |
| Groq / Whisper Large V3 | Configurable; real dictation still needed |
| Groq / Malayalam automatic detection | User reported unsuccessful output; compare explicit language and model |
| Sarvam / Saaras v4 | Implemented; mocked request/auth/timestamps, live account and Malayalam checks pending |
| OpenAI / gpt-transcribe | Implemented; mocked request/auth, live account checks pending |
| Ollama / audio-capable model | Implemented API adapter; mocked request/auth, real model/server checks pending |
| Other languages / mixed speech | Fluent-speaker quality checks needed |

These are app/configuration results, rather than model accuracy benchmarks. [Provider setup](PROVIDERS.md).

## Share your result

Use [TESTING.md](TESTING.md). Include distribution, desktop, session type, portal/audio versions, provider/model, language, shortcut, and result. Mark **tested**, **partial**, or **failed**. Check the matching box in a PR and add notes or a bug link. Partial results and small fixes are welcome.
