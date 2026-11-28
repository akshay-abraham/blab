# Support and test status

The published Blab release targets **Groq + KDE Plasma on Wayland**. Broader Linux and provider support is a roadmap, not a compatibility guarantee. We welcome contributors to test, improve, and polish additional systems.

## Systems

Check a box only after the core workflow passes on that exact combination. Add versions, notes, and bug links in your PR.

- [x] **Fedora 45 · KDE Plasma 6.8.3 · Wayland**: user-tested hold, transcription, clipboard, manual paste, and notifications; English/Groq.
- [ ] **Fedora Workstation · GNOME · Wayland**: not yet tested.
- [ ] **Arch / derivatives · KDE · Wayland**: not yet tested.
- [ ] **Arch / derivatives · GNOME · Wayland**: not yet tested.
- [ ] **Pop!_OS / other distributions · COSMIC · Wayland**: not yet tested.
- [ ] **Debian / Ubuntu / openSUSE · Wayland desktops**: not yet tested; add separate rows for exact combinations.
- [ ] **Sway / Hyprland / Niri / other Wayland WMs**: not yet tested; missing shortcut portals need a native adapter.
- [ ] **KDE / GNOME / XFCE / Cinnamon / MATE / LXQt / Budgie · X11**: planned X11 shortcut and clipboard adapters are needed first.
- [ ] **i3 / bspwm / Openbox · X11**: planned X11 and session integration needed.
- [ ] **Non-systemd distributions**: alternate session startup planned.
- [ ] **ARM64 / musl / other Linux targets**: build and runtime tests needed.

Setup checks capabilities rather than rejecting a desktop by name. That does not certify an untested combination.

## Providers and languages

| Provider / model | Status |
| --- | --- |
| Groq / Whisper Large V3 Turbo, English | User-tested; public-sample live API check also passed |
| Groq / Whisper Large V3 | Implemented configuration; real dictation not yet tested |
| Groq / Malayalam with the current automatic-language configuration | Reported unsuccessful; needs explicit-language and model comparisons |
| Other languages and mixed-language speech | Not yet tested |
| Sarvam / Saaras v4 | Planned; private API-key entry and Malayalam testing requested |
| OpenAI transcription API | Planned |
| Ollama / self-hosted ASR | Planned; speech capability and API compatibility must be verified |

These are app/configuration results, not general accuracy benchmarks. The current release has no Sarvam or OpenAI provider implementation.

## Help test your system

Follow [TESTING.md](TESTING.md). Report the exact distribution, desktop, Wayland/X11 session, provider/model, language hint, shortcut, and result. Mark a combination **tested**, **partially working**, or **failed**. Your unusual Linux setup is welcome here; small fixes, measurements, UI polish, and documentation improvements all help.
