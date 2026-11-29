# Contributor testing checklist

Help turn “not yet tested” into reproducible evidence. Pick a small scenario and report the exact system; you do not need to complete every item to contribute.

## Environment

- [ ] Distribution and version; desktop/window manager and version.
- [ ] Wayland or X11; portal backend and audio service.
- [ ] Microphone and terminal emulator; terminal size for setup issues.
- [ ] Blab version/commit, model, language hint, and shortcut.

Useful commands: `blab version`, `blab doctor`, and `blab status`. Do not include keys or credential files in reports. Use deliberately non-sensitive speech for public examples.

## Setup and basic dictation

- [ ] First run guides desktop, shortcut, provider, key/model, paste choice, and startup.
- [ ] Arrow navigation works; `blab` opens the control center after onboarding.
- [ ] Missing-tool hints can be copied before exit, or printed when clipboard support is absent.
- [ ] Press **s** on failed dependency checks to continue onboarding; the checks remain visibly skipped.
- [ ] Repeat Check setup several times in the same TUI; an installed portal must not turn into a false missing-package result.
- [ ] Below 80×24, resize guidance appears and setup recovers after resizing.
- [ ] API-key input stays hidden and Ctrl+C restores the terminal.
- [ ] Hold starts capture, release stops it, and the microphone closes afterward.
- [ ] Ready notification arrives after text is available on the clipboard.
- [ ] Shortcut release stops capture immediately, without an added grace timer; re-pressing while processing shows the busy notification.
- [ ] Copy-only setup requests no keyboard permission; optional paste works after explicit desktop consent.
- [ ] Manual paste preserves Unicode, punctuation, and paragraphs.
- [ ] Worker exits after processing; listener remains quiet at idle.

- [ ] Skip cloud key entry; recording notifies without opening the microphone. Add a key later.
- [ ] Switch provider/model, then retry an older take; it must retain its original provider.
- [ ] Verify your saved audio/clipboard/shortcut/startup adapters and manual reconfiguration.

## Longer speech and language quality

- [ ] Speak for 60–90 seconds, pausing near 25 seconds.
- [ ] Check chunk order and boundaries for missing/duplicated words.
- [ ] Test names, technical terms, numbers, and language switching.
- [ ] Compare auto-language with an explicit hint; record the exact model.
- [ ] Have a fluent speaker assess Malayalam or other language output.

## Failure handling and desktop integration

- [ ] Short holds, silence, and a new hold during processing.
- [ ] Slow/offline network, invalid credentials, and provider throttling.
- [ ] Recovery after a crash; disk-full and clipboard-failure behavior.
- [ ] Successful and failed audio remain for at least 15 days; storage pressure does not evict them early.
- [ ] `blab retry` opens saved takes and offers Retry transcription, Copy transcript, and Open audio folder.
- [ ] Screen lock, suspend/resume, logout/login, and portal restart.
- [ ] Microphone changes, Bluetooth/USB disconnects, and default-input changes.
- [ ] Notifications, terminal layout, log rotation, and session cleanup.

## Automated checks

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The Rust test suite includes a real PTY check for resizing, hidden input, navigation, normal launch, and the retry screen. It uses isolated fake credentials and synthetic fixtures. Filesystem tests cover retention, storage-pressure protection, and recovery of a saved tail when the budget is full. The normal suite uses synthetic inputs and mock HTTP. The ignored live Groq test requires a real key and consumes API quota; keep it disabled in pull-request CI. For performance reports, separate listener RSS/PSS from worker/helper memory and state recording length and build profile. See [PERFORMANCE.md](PERFORMANCE.md).

## Optional desktop regression

Run this explicitly in a desktop session with a working Global Shortcuts portal. It queries the interface three times without creating a shortcut session or recording audio:

```sh
cargo test --locked repeated_portal_checks_keep_working_in_one_process -- --ignored
```

The live Groq test remains a separate opt-in check and consumes API quota.

## Native X11 regression

On a system with Xvfb installed, this uses a private display, never your actual keyboard:

```sh
cargo test --locked x11_hold_release_autorepeat_and_lock_modifiers -- --ignored
```

The distribution workflow runs Rust/PTY/Xvfb checks in Debian, Alpine/musl, Fedora, Arch, and openSUSE userspaces. Physical compositor, provider account, and language-quality reports remain separate.
