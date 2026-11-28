# Contributing to Balb

Balb is an early, AI-assisted project. Small, reviewable changes with clear evidence are especially useful. Please describe the concrete problem, resulting behavior, test coverage, and any performance or privacy implications.

By contributing, you agree to license your contribution under GPL-3.0-only. Do not submit code or artwork you cannot license that way. Be respectful and constructive toward other contributors.

Before sending a patch, run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`. Run `cargo build --locked` and `python3 scripts/check-tui.py target/debug/balb` to check the real terminal UI. This uses isolated fake credentials and never records audio or calls an API. Keep `Cargo.lock` committed. Tests should exercise meaningful behavior and use synthetic audio or mock HTTP responses; they must not require real credentials or record a developer's microphone without deliberate action.

Keep the listener event driven. Desktop-specific behavior belongs in `desktop.rs`, capture in `audio.rs`, API/pool logic in `groq.rs`, storage in `store.rs`, and setup UI in `setup.rs`. Future platform adapters should be selected during setup/startup, rather than repeatedly detected in the recording loop.

Never put keys, actual transcripts, recordings, or private environment files in commits, screenshots, issue reports, or CI output. See SECURITY.md for reporting guidance.

For bugs, include the Balb version, Linux distribution, desktop/Wayland or X11 session, how to reproduce, expected and actual behavior, and redacted operational logs. For performance reports, distinguish listener RSS/PSS from peak worker memory, include helper processes, and state recording length and build profile.
