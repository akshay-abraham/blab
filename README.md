<p align="center"><img src="https://raw.githubusercontent.com/akshay-abraham/blab/main/assets/blab-icon.png" width="112" height="112" alt="Blab's burnt-orange loosewire speech icon"></p>

# Blab

> **0.2.0 candidate:** native automatic paste and skippable dependency checks are under manual testing. The current crates.io release is still 0.1.2. [Test checklist](docs/RELEASE-CHECKLIST.md).

### Your mouth just got a keybinding.

**100% Rust application and tests. Linux-first. Hold, yap, done.**

Your voice should feel like an extension of your keyboard. Hold **Meta+Space**, speak your mind, release. Groq Whisper turns your rant into text. Blab saves it, copies it, then tries to paste. A **“your yapping is ready”** notification means it's on your clipboard, ready for **Ctrl+V** whenever you need it.

<p align="center"><kbd>Hold</kbd> → 🎙️ yap → <kbd>Release</kbd> → 📋 copied → ⚡ paste</p>

**We do not need a whole-ass Chromium RAM hog to use a fucking microphone.**

I have a **13-year-old laptop**. I know what RAM is worth. Sam Altman and I are coming for every gigabyte wasted on a microphone button. *Sam does not know he's on this team.*

[OpenWhispr](https://github.com/OpenWhispr/openwhispr#tech-stack) brings Electron and React. **Blab brings Rust and a keybinding.** Your voice should feel native, fast, and as ordinary as pressing a key. Foot-terminal energy: stay small, start snappy, get out of the way. Your last gigabyte deserves better.

## ⚡ Install

**Prerequisites:** Rust **1.89+**, a C compiler, a Groq API key, and **KDE Plasma on Wayland** with PipeWire, WirePlumber, wl-clipboard, libnotify, and the Global Shortcuts portal. This release targets Fedora KDE; additional systems need testing.

```sh
cargo install blab --locked
blab setup
```

Setup checks your desktop, helps you choose a hold shortcut, and accepts your API key. Missing a tool? It shows a suggested install command for Fedora or Arch, with **copy command and exit**. Review it, install, and run setup again, or press **s** to skip the checks for this setup session. Required tools remain required to record. Blab never runs a package manager for you.

KDE may ask you to approve the shortcut. The tiny listener starts at login; recording and transcription workers exit when done. Open **`blab`** any time for keys, settings, checks, and recordings. Run **`blab setup`** to revisit onboarding.

[crates.io](https://crates.io/crates/blab) · [GitHub releases](https://github.com/akshay-abraham/blab/releases) · [Full guide](docs/GUIDE.md)

## Small footprint. Your thoughts still get a safety net.

Going small doesn't mean letting a network tantrum burn your best idea. Blab saves audio and completed chunks, keeps recordings for **at least 15 days**, and lets you retry from the terminal. No fixed recording count; the default **256 MiB** storage budget holds roughly **two hours of audio**, depending on chunk overlap and metadata. If it fills, Blab protects those takes and stops new capture. Raise the limit in Settings when needed.

Transcription failed? **Don't worry, yaar. Your saved audio isn't going to ashes.**

```sh
blab retry
```

Pick your take → **Retry transcription**. Completed work is reused. Audio stays saved after success, too. Your files stay private to your user; Blab does not encrypt them. [Retention and recovery](docs/GUIDE.md#files-and-recovery).

## Built to stay out of the damn way

| Decision | What you get |
| --- | --- |
| Rust + native PipeWire capture | A recorder without a browser engine |
| One event-driven listener | Sleeps between shortcuts; no idle polling |
| Audio before HTTP setup | Capture gets first dibs |
| Pause-aware chunks near **25 seconds** | Groq works while you're still yapping |
| **Immediate release** | No added wait between shortcut release and stopping capture |
| Workers that exit | Recording and API memory leave with the job |
| Local paragraph formatting | No extra formatting-model call |
| Saved text → clipboard → paste attempt | Paste trouble doesn't eat your words |

**Prototype idle sample: 6.4 MiB RSS, one thread, zero CPU ticks over 10 seconds.** That's one measured build on one laptop, not a universal promise. [Measurements and performance decisions](docs/PERFORMANCE.md).

The 0.2.0 candidate uses the desktop keyboard portal for automatic paste, after native permission approval. It sends a single Paste key press and release, without a separate input daemon. Paste remains best effort: focus, permissions, and application bindings vary. Your transcript stays saved and copied. Audio goes to Groq; internet, API limits, and provider charges apply. [Privacy](SECURITY.md).

**Groq Whisper is the default for fast cloud transcription.** Local inference doesn't need to compete with the rest of your laptop for memory. Self-hosted transcription, including an Ollama integration if it can supply the needed audio API, is on the [roadmap](docs/ROADMAP.md). Those backends are future work, not a feature we're pretending ships today.

| | Blab | OpenWhispr |
| --- | --- | --- |
| Application | Rust | Electron + React |
| Interface | Hold shortcut + terminal control center | Graphical desktop app |
| Transcription today | Groq Whisper | Local and cloud models |
| Platform scope | Fedora KDE Wayland validated; more Linux support planned | macOS, Windows, Linux |

That's an architecture comparison, not a made-up RAM shootout. Our prototype measurement is linked above; a matched benchmark of both apps is still needed. OpenWhispr stack and backend claims come from its [README](https://github.com/OpenWhispr/openwhispr).

## Bring your weird Linux

Help us get this tiny yapping machine working everywhere. **Test your setup, tick its checklist entry, and open a PR with versions, results, notes, and bugs.** Compatibility reports, performance fixes, UI polish, and documentation all count.

[System checklist](docs/SUPPORT.md) · [How to test](docs/TESTING.md) · [Contributing](CONTRIBUTING.md) · [Roadmap](docs/ROADMAP.md) · [Releases and CI](docs/RELEASING.md)

English dictation is user-tested on Fedora 45 / KDE Plasma 6.8.3 / Wayland. Other combinations need evidence; Malayalam needs improvement. Sarvam and expanded desktop support are planned.

Built by [Akshay](https://github.com/akshay-abraham). **AI-assisted and vibe coded with OpenAI Codex. GPLv3.** Early software, real tests, plenty to polish. [License](LICENSE).
