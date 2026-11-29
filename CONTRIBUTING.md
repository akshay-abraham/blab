# Contributing to Blab

The most useful help right now is testing Blab on different Linux setups. A working-system report is as welcome as a bug report.

## Test your setup

1. Note your Blab version, distribution, desktop or window manager, and Wayland/X11 session.
2. Try the [short checklist](docs/TESTING.md). Record what passed, failed, or was not tested.
3. If the core workflow works, open a PR updating [SUPPORT.md](docs/SUPPORT.md). Add your exact versions and check that system's box.
4. If something fails, [open a bug report](https://github.com/akshay-abraham/blab/issues/new/choose). Include reproduction steps, expected/actual behavior and redacted `blab doctor` output. Leave the system unchecked and link the issue.

Partial reports are useful. Report only the combinations and features you actually tested. Include provider/model and language when the problem involves transcription. Never attach API keys, credential files, or private audio/transcripts. Report vulnerabilities through [private security reporting](https://github.com/akshay-abraham/blab/security/advisories/new).

Package reports help too: use the current [Cargo, DNF, Arch or APT instructions](docs/PACKAGING.md), record your install method and exact version, and try the [install/update checklist](docs/TESTING.md#package-installation-and-updates). A passing container build does not establish physical desktop support.

## Send a patch

Describe the problem, the change and how you checked it. Keep patches small. For Rust changes, run:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Documentation and test reports do not need a Rust build. Ordinary tests use synthetic inputs and mock services; live microphone/API checks require deliberate action.

Keep the listener event driven, recording independent of the TUI, and heavy work out of the capture-start path. Performance claims should include measurements and their scope. [Architecture](docs/ARCHITECTURE.md) · [Performance](docs/PERFORMANCE.md).

Contributions use **GPL-3.0-only**. No CLA or copyright transfer is required. You are responsible for the code, licenses and evidence you submit, including AI-assisted work. Follow the [community guidelines](CODE_OF_CONDUCT.md).

The [roadmap](docs/ROADMAP.md) covers the current copy update and the next whisper.cpp milestone.
