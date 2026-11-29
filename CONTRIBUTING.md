# Contributing to Blab

## Help test every Linux flavour

You do not need a code patch to contribute. A useful compatibility report can move the project forward.

1. Pick your exact distribution, desktop/window manager, and Wayland/X11 combination in [the system checklist](docs/SUPPORT.md), or add a new entry.
2. Follow [the testing checklist](docs/TESTING.md). Record versions, model/language settings, and which checks passed or failed.
3. Open a PR updating the system entry. Check its box only when the core hold → record → release → clipboard → manual-paste workflow passes on that exact setup.
4. Add concise notes and links to any bugs. For a partially working setup, leave the box unchecked and describe what remains broken. Fixes and polish can be part of the same PR or separate patches.

Do not mark another version, desktop, protocol, or language as tested by inference. Include only deliberately non-sensitive examples and redacted diagnostics; never commit API keys or private recordings/transcripts.

## Code and review

Blab is an early, AI-assisted project. Small, reviewable changes with clear evidence are especially useful. Please describe the concrete problem, resulting behavior, test coverage, and any performance or privacy implications.

By contributing, you agree to license your contribution under GPL-3.0-only. Do not submit code or artwork you cannot license that way. Be respectful and constructive toward other contributors.

Before sending a patch, run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`. `cargo test --locked` also checks the real terminal UI through a native Rust PTY test. This uses isolated fake credentials and never records audio or calls an API. Keep `Cargo.lock` committed. Tests should exercise meaningful behavior and use synthetic audio or mock HTTP responses; they must not require real credentials or record a developer's microphone without deliberate action.

Keep the listener event driven. Put desktop selection in `platform.rs`, shortcuts in `shortcuts.rs`, capture in `audio.rs`, provider requests in `transcribe.rs`, storage in `store.rs`, and terminal rendering in `setup/ui.rs`. Select platform adapters during setup rather than detecting the OS in the audio loop. See the [reviewer map](docs/ARCHITECTURE.md).

Never put keys, actual transcripts, recordings, or private environment files in commits, screenshots, issue reports, or CI output. See SECURITY.md for reporting guidance.

For bugs, include the Blab version, Linux distribution, desktop/Wayland or X11 session, how to reproduce, expected and actual behavior, and redacted operational logs. For performance reports, distinguish listener RSS/PSS from peak worker memory, include helper processes, and state recording length and build profile.

## Review and releases

Small PRs are easiest to verify. Disclose AI assistance when it helps reviewers understand the work; the author remains responsible for every line, license, and test. No CLA or copyright transfer is required. Follow the [community guidelines](CODE_OF_CONDUCT.md).

Ordinary pushes run checks. Package/crate publication follows a release event, with separate experimental and stable channels. Stable release requires maintainer authorization; the maintainer may approve automated validation in place of a manual gate. Report security concerns through [private security reporting](https://github.com/akshay-abraham/blab/security/advisories/new).
