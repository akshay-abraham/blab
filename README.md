<p align="center"><img src="https://raw.githubusercontent.com/akshay-abraham/blab/main/assets/blab-icon.png" width="112" height="112" alt="Blab's burnt-orange loosewire speech icon"></p>

# Blab

### Your mouth just got a keybinding.

**Linux-first. Rust-powered. Hold, yap, done.**

Your voice should feel like an extension of your keyboard. Hold **Meta+Space**, speak your mind, release. Groq Whisper turns your rant into text. Blab saves it, copies it, then tries to paste. A **“your yapping is ready”** notification means it's on your clipboard, ready for **Ctrl+V** whenever you need it.

<p align="center"><kbd>Hold</kbd> → 🎙️ yap → <kbd>Release</kbd> → 📋 copied → ⚡ paste</p>

**Foot-terminal energy.** No floating overlay circus. No whole-ass browser engine for a microphone button. Your last gigabyte deserves better.

## ⚡ Install

**Prerequisites:** Rust **1.89+**, a C compiler, a Groq API key, and **KDE Plasma on Wayland** with PipeWire, WirePlumber, wl-clipboard, libnotify, and the Global Shortcuts portal. This release targets Fedora KDE; additional systems need testing.

```sh
cargo install blab --locked
blab setup
```

Setup checks your desktop, helps you choose a hold shortcut, and accepts your API key. Missing a tool? It shows a suggested install command for Fedora or Arch, with **copy command and exit**. Review it, install, and run setup again. Blab never runs a package manager for you.

KDE may ask you to approve the shortcut. The tiny listener starts at login; recording and transcription workers exit when done. Open **`blab`** any time for keys, settings, checks, and recordings. Run **`blab setup`** to revisit onboarding.

[crates.io](https://crates.io/crates/blab) · [GitHub releases](https://github.com/akshay-abraham/blab/releases) · [Full guide](docs/GUIDE.md)

## Built to stay out of the damn way

| Decision | What you get |
| --- | --- |
| Rust + native PipeWire capture | A recorder without a browser engine |
| One event-driven listener | Sleeps between shortcuts; no idle polling |
| Audio before HTTP setup | Capture gets first dibs |
| Pause-aware chunks near **25 seconds** | Groq works while you're still yapping |
| **150 ms** release grace | A tiny finger slip needn't end your thought |
| Workers that exit | Recording and API memory leave with the job |
| Local paragraph formatting | No extra formatting-model call |
| Saved text → clipboard → paste attempt | Paste trouble doesn't eat your words |

**Prototype idle sample: 6.4 MiB RSS, one thread, zero CPU ticks over 10 seconds.** That's one measured build on one laptop, not a universal promise. [Measurements and performance decisions](docs/PERFORMANCE.md).

Automatic paste uses an existing, working `ydotool` installation when available. It is best effort: focus, permissions, and application shortcuts vary. No extra daemon is installed. Your transcript stays saved and copied. Audio goes to Groq; internet, API limits, and provider charges apply. [Privacy](SECURITY.md).

## Bring your weird Linux

Help us get this tiny yapping machine working everywhere. **Test your setup, tick its checklist entry, and open a PR with versions, results, notes, and bugs.** Compatibility reports, performance fixes, UI polish, and documentation all count.

[System checklist](docs/SUPPORT.md) · [How to test](docs/TESTING.md) · [Contributing](CONTRIBUTING.md) · [Roadmap](docs/ROADMAP.md) · [Releases and CI](docs/RELEASING.md)

English dictation is user-tested on Fedora 45 / KDE Plasma 6.8.3 / Wayland. Other combinations need evidence; Malayalam needs improvement. Sarvam and expanded desktop support are planned.

Built by [Akshay](https://github.com/akshay-abraham). **AI-assisted and vibe coded with OpenAI Codex. GPLv3.** Early software, real tests, plenty to polish. [License](LICENSE).
