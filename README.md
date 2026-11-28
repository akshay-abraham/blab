<p align="center"><img src="https://raw.githubusercontent.com/akshay-abraham/balb/main/assets/balb.svg" width="112" height="112" alt="Balb logo"></p>

# Balb

### Hold Meta+Space. Yap your bullshit. Ctrl+V.

**Linux first. Rust powered. Performance obsessed.**

Your mouth has a clipboard now. Balb is a GPLv3 dictation app built for people who want to speak their mind and get on with their day. No floating GUI circus. No browser engine babysitting your hotkey. Just hold, yap, release, paste.

1. Hold **Meta+Space**.
2. Speak. Rant. Explain the bug to your rubber duck.
3. Release. Groq Whisper finishes the transcript.
4. Get the **“your yapping is ready”** notification.
5. Hit the programmer's favorite keybinding: **Ctrl+V**. Paste wherever you like.

No surprise auto-typing into the wrong window. You control the paste.

## Install

Currently targets **Fedora KDE Plasma on Wayland**. Rust **1.89+**, a C compiler, PipeWire, and a Groq API key are required.

English dictation is user-tested on Fedora 45 / KDE Plasma 6.8.3 / Wayland. Other systems and languages need testing; a Malayalam attempt was reported unsuccessful. See the [support matrix](docs/SUPPORT.md). Contributors are welcome to test, improve, and polish their own Linux setup.

System dependencies on Fedora KDE:

```sh
sudo dnf install gcc pipewire-utils wireplumber wl-clipboard libnotify xdg-desktop-portal-kde
```

Install a published release with Cargo:

```sh
cargo install balb --locked
balb setup
```

If the first crates.io release is not available yet, install from this source checkout:

```sh
cargo install --path . --locked
balb setup
```

Cargo warns about missing runtime tools. Setup checks your desktop and microphone, installs the per-user service/icon, and lets you add your API keys. Choose **Start / restart Balb**, then confirm KDE's shortcut prompt if shown. No root privileges are needed for the app itself.

Publishing is separate from pushing this repository; builds and commits do not publish automatically.

## Small listener. Big yap.

- **Rust core.** A sleeping, event-driven listener. Recording and networking run in a worker that exits when finished.
- **Long-rant friendly.** Bounded audio chunks upload while you speak. Word timestamps join the text; pauses help shape paragraphs.
- **Bring your API key.** Add a key, check its health, and get back to talking.
- **Ratatui setup.** Configure keys, microphone, shortcut, limits, and recovery in your terminal. It runs only when you open it.
- **Recoverable.** Incremental audio/results stay on disk if a request fails. Successful recordings shed their audio.
- **Housekeeping.** Private files, rotating diagnostics, automatic old-session cleanup. Keys and transcript text stay out of logs.

Groq handles transcription remotely: internet, provider limits, and API charges apply. Review important transcripts. A local idle sample measured **6.4 MiB RSS**, **4.0 MiB PSS**, and **zero CPU ticks over 10 seconds**. These are observations, not guarantees. [Measurement details](docs/PERFORMANCE.md).

## Useful commands

```sh
balb setup       # API keys, settings, health, recovery
balb doctor      # System dependency checks
balb status      # Idle, recording, or processing
balb copy        # Copy your latest transcript again
```

Details, storage paths, limits, and recovery: [the guide](docs/GUIDE.md).

## Yes, it's vibe coded

Balb is **AI-assisted and vibe coded with OpenAI Codex**, with human direction. Early project, real tests, GPLv3, no pretend security audit. Read the code, break it constructively, and send improvements.

[Contributing](CONTRIBUTING.md) · [Security & privacy](SECURITY.md) · [Changelog](CHANGELOG.md) · [GPLv3 license](LICENSE)

Future desktop, Linux, and model support: [the checklist](docs/ROADMAP.md). Help test a combination: [contributor test guide](docs/TESTING.md).
