<p align="center"><img src="https://raw.githubusercontent.com/akshay-abraham/balb/main/assets/balb.svg" width="112" height="112" alt="Balb logo"></p>

# Balb

### Hold Meta+Space. Yap your bullshit. Ctrl+V.

**Your mouth just got a keybinding. Linux-first. Rust-powered. Performance obsessed.**

Your voice should feel like an extension of your keyboard. Hold, speak, release. Balb sends a **“your yapping is ready”** notification. Hit the programmer's favorite keybinding—**Ctrl+V**—and paste wherever you like.

<p align="center"><kbd>Meta</kbd> + <kbd>Space</kbd> → yap → release → notification → <kbd>Ctrl</kbd> + <kbd>V</kbd></p>

**Foot-terminal energy:** start snappy, stay small, get out of the way. No floating overlay circus. No whole-ass browser engine for a microphone button. Your last gigabyte deserves better.

Long rant? Groq Whisper transcribes chunks while you speak, with pauses near **25 seconds** shaping the cuts. Balb keeps the pieces in order, adds paragraph breaks, and copies the finished text. You control the paste.

**Local idle-listener sample: 6.4 MiB RSS. One thread. Zero CPU ticks over 10 seconds.** [Numbers and limits](docs/PERFORMANCE.md).

## Speed is the feature

| We chose | So your laptop gets |
| --- | --- |
| Rust + native PipeWire capture | A recorder, not a browser engine |
| One event-driven listener | Sleep between shortcuts; no idle polling |
| Audio before setup work | Capture starts before HTTP setup and notifications |
| Bounded, pause-aware chunks | Small buffers; transcription starts while you talk |
| Workers that exit | Recording/API memory goes away after the job |
| Groq inference + local formatting | No local model, GPU load, or extra formatting-model call |

Setup, SVG rendering, and platform checks stay out of the recording loop. Recovery adds deliberate disk I/O so a network tantrum doesn't eat your rant. [Every decision, measurement, and trade-off](docs/PERFORMANCE.md).

## Install

First release: **Fedora KDE Plasma on Wayland + Groq**. Requires Rust **1.89+** and a Groq API key.

Suggested Fedora KDE dependencies—check the command for your distribution/version:

```sh
sudo dnf install gcc pipewire-utils wireplumber wl-clipboard libnotify xdg-desktop-portal-kde
```

Install a published release:

```sh
cargo install balb --locked
balb setup
```

Add your key, pick a hold shortcut, and choose **Start / restart Balb**. KDE may ask you to confirm the binding once. Setup lives in your terminal; the little listener starts at login and workers exit when they're done.

From a source checkout, use `cargo install --path . --locked` instead. This also works before the first crates.io publication.

Audio goes to Groq; internet, API limits, and provider charges apply. [Privacy and security](SECURITY.md).

## Bring your weird Linux

Help us get this tiny yapping machine working everywhere. **Test your setup, tick its checklist entry, and open a PR with versions, results, notes, and any bugs.** Compatibility reports, performance fixes, UI polish, and documentation patches are welcome.

[System checklist](docs/SUPPORT.md) · [How to test](docs/TESTING.md) · [Contributing](CONTRIBUTING.md) · [Roadmap](docs/ROADMAP.md) · [Full guide](docs/GUIDE.md)

English dictation is user-tested on Fedora 45 / KDE Plasma 6.8.3 / Wayland. Other combinations need evidence; Malayalam needs improvement. Sarvam and expanded OS support are planned.

Built by [Akshay](https://github.com/akshay-abraham). **AI-assisted and vibe coded with OpenAI Codex. GPLv3.** Early software, real tests, plenty to polish. [License](LICENSE).
