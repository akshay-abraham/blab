# Roadmap

## Next update: wording and launch

- [ ] Walk through the TUI together and replace confusing, forced, or unnecessary messages.
- [ ] Rewrite the README together: what Blab does, installation, measured performance, and how to help.
- [ ] Keep the current feature set for this update. No new model integration.
- [ ] Release the copy changes after review.
- [ ] Write the Reddit post in Akshay's voice and choose the other launch channels. [Launch notes](LAUNCH.md).

## Help test more Linux setups

Pick your own system and use the [testing checklist](TESTING.md). Check its entry in [SUPPORT.md](SUPPORT.md) only after testing that exact combination. If something fails, open an issue and link it beside the entry.

- [ ] Wayland: hold/release, clipboard, optional paste, permissions and screen lock.
- [ ] X11: shortcut layouts, modifiers, autorepeat and clipboard.
- [ ] KDE, GNOME, COSMIC and other desktops/window managers: add exact versions and results.
- [ ] PipeWire, PulseAudio and ALSA: test the microphone and device changes.
- [ ] systemd and XDG autostart: test login, shutdown and restart.
- [ ] Saved recordings: retry, copy, retention and failure messages.

Reports from working setups are useful too. A short report with versions and reproduction steps helps us fix the next bug.

## Next feature: whisper.cpp adapters

Local-model implementation is on hold during the wording update. The next feature milestone is an optional whisper.cpp integration.

- [ ] Add a Rust adapter for an externally installed whisper.cpp runtime.
- [ ] Guide installation and model selection; reuse a compatible existing installation.
- [ ] Keep runtimes and model weights out of the default Blab packages.
- [ ] Check readiness and connect automatically after setup.
- [ ] Reuse the loaded model across chunks; measure startup, active RAM and idle behavior before choosing the keepalive policy.
- [ ] Keep cloud-only operation free of local-model processes, loading and background probes.
- [ ] Mark local support experimental until real-system testing establishes what works.
