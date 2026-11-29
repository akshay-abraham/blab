# Releasing Blab

Every push to `main` and every pull request runs formatting, Clippy, synthetic/mock tests, a real PTY check, package verification, and a Rust 1.89 minimum-version check. No microphone or paid API access is required. Actions are pinned to commit hashes; Dependabot proposes dependency and action updates.

## Ship a release

1. Review the [manual candidate checklist](RELEASE-CHECKLIST.md), record actual test evidence and remaining gaps, and obtain explicit maintainer approval.
2. Update `Cargo.toml`, `Cargo.lock`, and `CHANGELOG.md`; commit and push to `main`.
3. Wait for CI to pass.
4. Push a matching version tag:

```sh
git tag -a v0.2.0 -m 'Blab 0.2.0'
git push origin v0.2.0
```

Hyphenated version tags are published as GitHub prereleases without replacing the latest stable release. An experimental COPR build can test a pinned branch commit without publishing a stable Cargo/GitHub release. See [packaging](PACKAGING.md).

The tag workflow reruns checks, verifies the tag matches Cargo and belongs to `main`, builds on Ubuntu 24.04, and creates a GitHub release containing the Linux x86_64 binary, license, README, and SHA-256 checksums. The binary requires glibc 2.39 or newer; Cargo installation remains the recommended portable route. A successful build does not certify additional desktops or distributions.

## Enable automatic crates.io publishing once

Use [crates.io trusted publishing](https://crates.io/docs/trusted-publishing), which exchanges GitHub's short-lived identity for a publish token. Never upload your local Cargo token or credentials file to the repository.

In the Blab crate's settings, add this trusted publisher:

| Field | Value |
| --- | --- |
| GitHub owner | `akshay-abraham` |
| Repository | `blab` |
| Workflow | `release.yml` |
| Environment | `crates-io` |

Create the GitHub Actions environment `crates-io`, then enable the repository variable:

```sh
gh api --method PUT repos/akshay-abraham/blab/environments/crates-io
gh variable set CRATES_IO_TRUSTED_PUBLISHING --body true --repo akshay-abraham/blab
```

Only enable that variable after the trusted publisher is saved. GitHub releases work without it; automatic Cargo publishing stays skipped until configured. Published versions are immutable; an already-published version is skipped.

Until then, after CI passes, publish locally:

```sh
cargo publish --locked
```

Live desktop and language checks remain contributor work. See [TESTING.md](TESTING.md) and [SUPPORT.md](SUPPORT.md).
