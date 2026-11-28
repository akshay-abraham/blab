# Support and test status

Balb 0.1.0 targets **Groq + KDE Plasma on Wayland**. Broader Linux and provider support is a roadmap, not a compatibility guarantee. We welcome contributors to test, improve, and polish additional systems.

## Systems

| Distribution / system | Desktop / display server | Status |
| --- | --- | --- |
| Fedora 45 | KDE Plasma 6.8.3 / Wayland | User-tested: hold, transcribe, clipboard, manual paste and notifications |
| Fedora Workstation | GNOME / Wayland | Not yet tested |
| Arch and derivatives | KDE or GNOME / Wayland | Not yet tested |
| Pop!_OS / other distributions | COSMIC / Wayland | Not yet tested |
| Debian / Ubuntu / openSUSE | Wayland desktops | Not yet tested |
| Other Linux systems | Sway / Hyprland / Niri | Not yet tested; missing shortcut portals need a native adapter |
| Any distribution | KDE / GNOME / XFCE / Cinnamon / MATE / LXQt / Budgie on X11 | Planned: X11 shortcut and clipboard adapters needed |
| Any distribution | i3 / bspwm / Openbox | Planned: X11 and session integration needed |
| Non-systemd distributions | Any desktop | Planned: alternate session startup needed |
| ARM64 / musl / other Linux targets | Any desktop | Not yet tested |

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
