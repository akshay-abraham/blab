<p align="center"><img src="https://raw.githubusercontent.com/akshay-abraham/blab/main/assets/blab-icon.png" width="112" height="112" alt="Blab's burnt-orange loosewire icon"></p>

# Blab <sup>experimental</sup>

### Your mouth just got a keybinding.

**100% Rust.**

Hold **Meta+Space**. Yap. Release. Your words land on the clipboard. **Ctrl+V**, and get on with your life. Enable automatic paste if you want Blab to handle that last step too.

Your last gigabyte deserves better than a whole-ass browser attached to a microphone. Linux first. Performance first. Foot energy.

## ⚡ Install

```sh
cargo install blab --locked
blab setup
```

Rust **1.89+** and a C compiler are needed to build. Setup checks the desktop's audio, clipboard, and notification tools, saves its adapters, and offers dependency commands when something is missing.

[Cargo](https://crates.io/crates/blab) · [Fedora / COPR](docs/PACKAGING.md#fedora-copr) · [Arch repository](docs/PACKAGING.md#custom-arch-repository) · [APT](docs/PACKAGING.md#apt)

<sub>Package feeds are next; those links track their progress. Cargo installs stable; this branch previews the next release.</sub>

<details>
<summary>Try this branch</summary>

```sh
cargo install --git https://github.com/akshay-abraham/blab --branch next/0.3.0 --locked
blab setup
```

Restart an existing listener after upgrading. Open `blab` for the everyday control center.

</details>

[Get a Groq key](https://console.groq.com/keys). Free tier, with limits. **Groq, not Elon's Grok.** Different q. Different party.

## Tiny when you're quiet. Busy only when you yap.

| Phase | App RAM |
| --- | --- |
| Idle listener | **5.9 MiB** |
| Recording + transcription | **24.4 MiB** sampled peak |

RSS samples from the experimental build with Groq. [Method, PSS, and raw results](docs/PERFORMANCE.md). Local model-server RAM is extra.

- **Idle:** the hotkey listener waits. No recorder, API worker, or TUI running in the background.
- **Mic first:** capture starts before the HTTP client and notifications.
- **Work ahead:** pause-aware chunks around **25 seconds** transcribe while you're still speaking.
- **Clean exit:** the worker leaves when the take is done. Transcript progress appends instead of rereading your entire rant.

Groq is the recommended default. Onboarding also offers **Ollama, Sarvam, and OpenAI**. Only your selected provider receives audio. [Engines and setup](docs/PROVIDERS.md).

**Clipboard always comes first.** Paste asks for desktop keyboard permission. Want to keep it lean? Choose copy only. No keyboard-control session. Ctrl+V still slaps.

## Your good idea doesn't go to ashes

Audio stays saved for **at least 15 days**, including after success. A bad connection can ruin your mood, not the recovery journal. Run **`blab retry`**, pick the take, and retry. Finished chunks are reused.

Files are private to your user, unencrypted. The storage limit protects saved takes and stops new capture when full. [Recovery and privacy](SECURITY.md).

## Bring your weird Linux

Wayland, X11, desktop portals, compositor bindings, PipeWire, PulseAudio, ALSA, systemd, XDG autostart. Small adapters. One keyboard habit.

[Test a combination and send a PR](docs/SUPPORT.md). Versions, notes, bugs, measurements, and polish welcome. [Desktop guide](docs/PLATFORMS.md) · [Roadmap](docs/ROADMAP.md).

Built by [Akshay](https://github.com/akshay-abraham). **GPLv3. Vibe coded with Codex.**
