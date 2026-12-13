# A map for reviewers

One Rust binary, separate process roles. The terminal UI and audio/API worker are not part of the listener's idle loop. There is no browser runtime or dynamic plugin loader.

```text
control center → saved configuration
keyboard → listener → recording worker → native capture → disk journal
                                └──────→ selected provider → ordered text
                                                    → clipboard → optional paste
```

| Module | Responsibility |
| --- | --- |
| `config.rs`, `platform.rs` | Validated configuration and adapters chosen during setup |
| `shortcuts.rs`, `lock.rs` | Event-driven portal/XKB/compositor input and lock-state monitoring |
| `feedback.rs`, `tray.rs` | Bounded worker events, event-only sounds and Plasma tray state |
| `desktop.rs`, `paste.rs` | Listener lifecycle, private socket, clipboard, notifications, permission-gated paste |
| `worker.rs`, `audio.rs`, `pause.rs` | Capture lifetime, cheap energy cuts, bounded chunks and disk journal |
| `provider.rs`, `transcribe.rs` | Provider URLs/schema/auth, request scheduling, timing normalization, transcript journal |
| `store.rs` | Private/atomic files, locks, retention, budget, operational logs |
| `setup.rs`, `setup/ui.rs` | Onboarding, settings, diagnostics, recovery, native terminal rendering |
| `tests/terminal.rs` | Real PTY navigation, resize, hidden-key and onboarding regressions |

## Review priorities

- **Idle work:** no recorder, model, API client, terminal renderer, cleanup timer, or polling loop created by Blab between takes. Clipboard ownership can involve a desktop helper.
- **Feedback:** each worker owns a stdout event pipe; no transcript data is sent through it. A latest-value channel replaces obsolete cues instead of queueing playback. One short-lived player at a time, with a two-second deadline; the listener owns and reaps it. Tray changes use the existing async runtime and a separate D-Bus connection. No animation or idle polling.
- **Capture order:** key/configuration/storage checks precede native capture; HTTP initialization and notifications follow it.
- **Resources:** chunks are bounded; disk is the backlog. Provider responses have a 4 MiB cap, recovery JSON and accumulated text have separate limits. Duration and storage ceilings stop capture.
- **Privacy:** selected provider only, no credential-bearing redirects, local HTTP restricted to loopback, no telemetry or transcript execution. Private files are unencrypted.
- **Recovery:** audio is journaled before upload, chunk results before transcript progress. Retry restores the original provider; successful work is reused.
- **Desktop permissions:** optional paste requests keyboard access only. New holds/lock cancel pending paste. Unknown lock state blocks paste; unsupported lock services need compositor stop hooks.
- **Unsafe code:** limited to documented OS interfaces: process signals/lifecycle, descriptor registration, file locking, and native terminal/process tests. Review ownership and failure paths at each call site.
- **Known open validation:** real disk exhaustion, clipboard hangs, abrupt process/power loss, physical desktop lifecycles, and additional providers/languages. Automated checks do not certify those cases.

## Reproduce evidence

Run the commands in [TESTING.md](TESTING.md). Real microphone/API tests are opt-in; ordinary CI uses synthetic inputs, mock HTTP, PTYs and private Xvfb. [PERFORMANCE.md](PERFORMANCE.md) records exact builds, scope, exclusions, and raw samples. [SECURITY.md](../SECURITY.md) describes boundaries, not an independent audit.

The source and original artwork use GPL-3.0-only. Dependencies keep their own licenses. Binary packages include dependency notices and a locked dependency manifest. Release/package automation and public signing keys are in the repository; private keys are not. See [RELEASING.md](RELEASING.md).

Cargo, Fedora RPM, Arch and APT packages contain the same application roles, without inference runtimes or model weights. Native packages add an icon and terminal launcher; onboarding selects startup, adapters and permissions. [Install and update instructions](PACKAGING.md).
