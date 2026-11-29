<p align="center">
  <img src="https://raw.githubusercontent.com/akshay-abraham/blab/main/assets/blab-icon.png" width="96" alt="Blab's burnt-orange loosewire icon">
</p>

<h1 align="center">Blab</h1>

<p align="center">
  <strong>Your mouth just got a keybinding.</strong><br>
  <strong>Speed first. 100% Rust.</strong> Linux native. Open source.
</p>

<p align="center">
  <a href="https://crates.io/crates/blab"><img src="https://img.shields.io/crates/v/blab?style=flat-square&amp;color=e07a3f" alt="Latest release on crates.io"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPLv3-e07a3f?style=flat-square" alt="GPLv3 license"></a>
</p>

<p align="center">
  <a href="#-install">Install</a> ·
  <a href="#performance">Performance</a> ·
  <a href="#bring-your-linux">Contribute</a> ·
  <a href="docs/README.md">Docs</a>
</p>

| Hold | Speak | Release |
| :---: | :---: | :---: |
| <kbd>Meta</kbd> + <kbd>Space</kbd> | Say the thing. | Copied. <kbd>Ctrl</kbd> + <kbd>V</kbd>. |

Choose your shortcut during setup. Automatic paste is optional.

My laptop is 13 years old and has no RAM to waste. Voice typing helps me think and build faster. It should feel like another key on my keyboard.

**Some dictation apps ship a whole fucking browser. For a microphone.** [OpenWhispr uses Electron and React](https://github.com/OpenWhispr/openwhispr/blob/main/package.json).

Blab is **modular Rust**: an event-driven hotkey listener at idle, a recording and transcription worker only when needed. The TUI runs separately; the worker exits when done. Every megabyte and CPU cycle has to earn its keep.

Sam Altman and I are coming for every megabyte wasted on a microphone button. *Sam does not know he's on this team.*

**Trust me, this thing absolutely flies.** [Try it](#-install) on your ancient laptop, or the one keeping a million Chrome tabs on life support. [Learn how](#where-the-speed-comes-from).

> [!NOTE]
> **Privacy:** Blab sends your recorded audio to **Groq by default** for transcription. No telemetry. Audio and transcripts are also saved on your machine, unencrypted. [Privacy details](SECURITY.md).

## ⚡ Install

### Cargo · recommended

```sh
cargo install blab --locked
blab setup
```

Needs Rust **1.89+** and a C compiler. Prefer a binary package? Pick one below.

<details>
<summary><strong>Fedora</strong> · DNF / COPR</summary>

```sh
sudo dnf copr enable akshayabraham/blab
sudo dnf install blab
blab setup
```

Fedora 44/45, x86_64. [Repository details](docs/PACKAGING.md#fedora-copr).

</details>

<details>
<summary><strong>Arch</strong> · <sub>experimental</sub></summary>

Add the [signed repository once](docs/PACKAGING.md#custom-arch-repository), then:

```sh
sudo pacman -Syu blab
blab setup
```

x86_64.

</details>

<details>
<summary><strong>APT</strong> · <sub>experimental</sub></summary>

Debian, Ubuntu, Mint and other compatible APT systems: add the [signed repository once](docs/PACKAGING.md#apt), then:

```sh
sudo apt update
sudo apt install blab
blab setup
```

amd64, glibc 2.36+.

</details>

> [!TIP]
> Grab a [free Groq API key](https://console.groq.com/keys) for stupidly fast cloud transcription, or connect your own [audio-capable server](docs/PROVIDERS.md). **Groq, not Elon's Grok.** Setup checks the desktop tools for you.

Open **`blab`** for settings, keys and recordings. [Update commands](docs/PACKAGING.md#updates).

## Performance

**Tiny when you're quiet. Busy only when you yap.**

| Idle listener | Recording + transcription |
| :---: | :---: |
| **5.9 MiB** | **24.2 MiB** sampled peak |

RSS samples from 0.3.0 with Groq on one machine, not memory limits.[^ram]

### Where the speed comes from

- **Wait cheaply.** The listener sleeps between events. No idle recorder, API worker or TUI.
- **Record first.** Capture starts before HTTP setup and notifications. Desktop adapters are saved during setup.
- **Work while you talk.** Pause-aware chunks around **25 seconds** transcribe before release. Bounded buffers keep long speeches from filling RAM.
- **Leave when done.** The worker exits after the take. The control center runs separately, when opened.

Groq is the default. Other [provider adapters](docs/PROVIDERS.md) need testing; whisper.cpp setup is [next](docs/ROADMAP.md). Cloud users load no local model.

**Copy first.** Automatic paste needs desktop keyboard permission. Skip it and use <kbd>Ctrl</kbd> + <kbd>V</kbd>. No telemetry; audio goes to your selected provider.

> [!NOTE]
> **Wi-Fi gave up. Blab saved the audio.** Audio stays saved for **at least 15 days**. **`blab retry`** reuses finished chunks. Files are private, unencrypted; full storage stops capture rather than deleting protected takes. [Recovery](docs/GUIDE.md#saved-audio-and-recovery) · [Privacy](SECURITY.md).

## Bring your Linux

Help test your desktop or window manager. Run the [checklist](docs/TESTING.md), check your exact system in [SUPPORT.md](docs/SUPPORT.md), and send a PR with versions and notes. Found a bug? [Open an issue](https://github.com/akshay-abraham/blab/issues/new/choose).

[Contributing](CONTRIBUTING.md) · [Desktop adapters](docs/PLATFORMS.md) · [All docs](docs/README.md)

---

Built by [Akshay](https://github.com/akshay-abraham). **GPLv3. Vibe coded with Codex.**

[^ram]: Copy-only configuration; active totals include the listener, worker and observed helpers. Existing desktop/audio services and external model servers are excluded. [Measurement method and raw results](docs/PERFORMANCE.md).
