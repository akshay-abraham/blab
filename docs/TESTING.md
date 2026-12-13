# Test Blab on your setup

Use non-sensitive speech and your own provider account. Provider limits or charges may apply. Pick the checks you can try; mark the rest untested.

## Record the environment

```sh
blab --version
blab doctor
blab status
```

Add your installation method and distribution/version, desktop or WM/version, Wayland/X11 session, audio service, selected adapters, shortcut, provider/model and language. For TUI problems, include terminal name and size. Remove private information before sharing diagnostics.

## Package installation and updates

Use the [current install commands](PACKAGING.md). Cargo is recommended; Fedora COPR, Arch and APT packages are also published. Test one method at a time on a disposable system or a machine where changing that package is safe.

- [ ] Install from the documented channel and record `command -v blab` and `blab --version`.
- [ ] For a native repository, verify that signature checks remain enabled and package metadata refreshes without errors.
- [ ] Open `blab setup`; check dependency suggestions and **c** to copy a command and exit without installing anything automatically.
- [ ] When a newer version is available, use the documented update command, restart the listener, and check that keys, settings and saved takes survive.
- [ ] Try login startup and shutdown on your real desktop; note systemd or XDG autostart.
- [ ] If testing removal, disable login startup first. Check that the package is removed and user-owned recordings remain intact.

Do not claim an upgrade passed when only a fresh install was tested. Automated Arch/APT artifact installation/removal and successful COPR builds are separate from real repository, desktop and upgrade results. Add evidence to the package table in [SUPPORT.md](SUPPORT.md#package-channels).

## Core checklist

- [ ] Install and complete onboarding; open `blab` afterward.
- [ ] Hold the shortcut, speak, and release. The microphone stops on release.
- [ ] The start tone follows microphone readiness; release is quiet; the ready tone follows clipboard delivery.
- [ ] Manual paste preserves the text and paragraphs.
- [ ] Copy-only mode requests no keyboard-control permission.
- [ ] If enabled, automatic paste works in the application you tested. Name it.
- [ ] The worker finishes and the listener returns to idle.

If these pass, update your exact system in [SUPPORT.md](SUPPORT.md). A build or container test alone does not check off a physical desktop.

## Feedback checks

- [ ] Plasma: verify Blab's speech-loop tray icon in light/dark themes and at 100%/200% scale. Check idle, recording, processing and error shapes; no animation or extra microphone icon.
- [ ] Try Feedback settings: sounds, notifications, silent; tray off independently. Restart the listener after each change.
- [ ] Quick taps and release during startup: no delayed start tone after stop, no success tone for empty takes.
- [ ] Failure: disconnected tone once per error episode, actionable notification, saved audio still recoverable. A later successful take resets the indicator.
- [ ] Muted/disconnected output or missing player: recording and clipboard still work. No recursive error sounds or orphaned players.
- [ ] Restart the Plasma panel: the icon registers again without restarting Blab.
- [ ] Under memory/CPU pressure, record cue delay and helper memory. Test speakers, wired audio, and Bluetooth separately; do not infer audible latency from process spawn time.

A private session bus exercises tray export and host restart without touching the
real panel:

```sh
dbus-run-session -- env BLAB_TEST_PRIVATE_BUS=1 cargo test --locked tray_exports_state -- --ignored --nocapture
```

## More checks, if you have time

- [ ] Speak for 60–90 seconds. Check order, repetitions and boundaries near 25 seconds.
- [ ] Try your language, names and technical terms; note the model and language hint.
- [ ] Skip a cloud key: recording should notify and keep the microphone off. Add the key later.
- [ ] Try silence, a short hold, and pressing again during processing.
- [ ] Disconnect the network or microphone; note what was saved and reported.
- [ ] Open `blab retry`; check retry, copy and open-folder actions.
- [ ] Switch providers, then retry an older take. It should use its original provider.
- [ ] Test screen lock, suspend/resume, login startup and a changed input device.
- [ ] Repeat Check setup and navigate with arrows. Shrink below 80×24, then resize.
- [ ] Check hidden key input and terminal restoration after Ctrl+C.

For failures, [open an issue](https://github.com/akshay-abraham/blab/issues/new/choose) with the steps, expected/actual result, exact system and redacted diagnostics. Link the issue in the support entry and leave its box unchecked. Do not test destructive disk/power failures on important data.

## Automated and optional developer checks

The [contribution guide](../CONTRIBUTING.md) lists the normal Rust checks. CI also runs PTY tests and a private-Xvfb shortcut regression in several Linux userspaces.

With Xvfb installed, this test uses a private display, never your real keyboard:

```sh
cargo test --locked x11_hold_release_autorepeat_and_lock_modifiers -- --ignored
```

In a desktop with the shortcuts portal, this queries it three times without recording:

```sh
cargo test --locked repeated_portal_checks_keep_working_in_one_process -- --ignored
```

The ignored live Groq test consumes API quota. Run it only deliberately with a real key and the documented public-audio fixture. Performance reports should include listener and worker/helper memory separately, recording length and build profile. [Measurement method](PERFORMANCE.md).
