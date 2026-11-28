# Blab 0.2.0 release checklist

The maintainer accepted the local `0.2.0-rc.2` build and approved release on 2026-11-28, on Fedora 45 / KDE Plasma 6.8.3 / Wayland. Unchecked scenarios below remain open regression work; acceptance does not claim each one was individually tested.

- [x] Maintainer acceptance and release approval.

## Changes to test

- [ ] Run `blab`, open **Check setup**, go back, and repeat at least three times. An installed, reachable portal should remain OK.
- [ ] Open `blab` while the listener is stopped. Navigation and **p** for privacy should work without starting it or running desktop checks.
- [ ] Resize the TUI to 80 × 24 and verify the menu, onboarding, privacy page, and input dialog remain usable.
- [ ] Release the hold shortcut and verify capture ends immediately, without the previous 150 ms grace period.
- [ ] If dependency checks fail, press **s** to skip checks and continue onboarding. Skipping leaves required tools required; it does not install them or mark the failed checks successful.
- [x] Approve the native KDE keyboard-control dialog. Blab requests keyboard access only, without screen capture, pointer control, or another input daemon.
- [x] `blab paste-status` reports `ready` after approval and after restarting the local candidate.
- [ ] In an empty editor or browser text field, hold the recording shortcut, speak, and release. The result appears once and remains on the clipboard.
- [ ] Test a text-entry program inside Foot. The native Paste key should use Foot's clipboard binding.
- [ ] Copy the result manually with Ctrl+V in a normal text field; ensure Unicode and paragraphs survive.
- [ ] Reject keyboard permission and confirm recording and clipboard delivery still work. Restart Blab to request permission again.
- [ ] Re-press the recording shortcut or lock the screen while a paste is pending; a cancelled paste must not be inserted later.
- [ ] Verify **Recordings** still offers Retry transcription, Copy transcript, and Open audio folder, with retained audio.

## Automated evidence

- Rust formatting, Clippy, unit/mock HTTP tests, and native PTY integration tests.
- Repeated portal checks against the real desktop are an opt-in regression test; no microphone recording or Groq request is involved.
- Paste gate cancellation, release after a failed press, and release after a timed-out press use synthetic tests without injecting input.
- The PTY test uses a missing D-Bus socket to exercise dependency-check skipping consistently.

## Work beyond 0.2.0

- [ ] Additional Linux distributions, desktops, X11, architectures, and providers.
- [ ] Controlled keypress-to-audio, release-to-clipboard, and peak-worker-memory benchmarks.
- [ ] Physical suspend/resume, portal restart, device unplug/reconnect, and keyboard-layout validation.
- [ ] Further fault injection for filesystem exhaustion, clipboard failure, and process crashes.
- [ ] Independent security/privacy review and independently reproducible binary builds.
- [ ] Configure crates.io trusted publishing, then enable its repository variable. GitHub tag releases already work; Cargo publication is currently manual.
- [ ] Finish browser-side deletion of the mistaken `balb` crate if desired; its published version is already yanked.

## Release steps

Set the stable version to `0.2.0`, update the changelog, and pass CI on the exact release commit. Merge the approved changes, push the stable version tag, and publish the crate. Future releases require their own maintainer approval.
