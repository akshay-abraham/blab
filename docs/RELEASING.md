# Releasing Blab

Ordinary pushes and PRs run checks. A published GitHub release or matching version-tag push triggers publication. 0.3.0 is published to crates.io, GitHub, Fedora COPR and the signed Arch/APT feeds. [User installation commands](PACKAGING.md).

## The next release

1. Update Cargo.toml, Cargo.lock and CHANGELOG.md in a reviewed PR. Wait for checks and merge.
2. Publish a GitHub release with the matching version tag, targeting main. Alternatively, push the matching annotated tag and let the workflow create the release.
3. Watch the Release action. It checks, builds, signs, and publishes Cargo, COPR, Arch and APT. A failed channel stays visibly failed; fix it and rerun the relevant jobs.

No local `cargo publish` is needed for the normal release path. Native builds still take time. Stable tags must belong to main and match Cargo. Hyphenated versions use experimental channels and GitHub prerelease status.

## What automation does

| Job | Result |
| --- | --- |
| CI and security | Formatting, Clippy, unit/PTY/private-Xvfb tests, Rust 1.89, package checks, current RustSec advisories, redacted history scan |
| Binary | Optimized x86_64 archive, source reference, dependency notices, SHA-256 checksums and GPG signature |
| Cargo | Short-lived GitHub OIDC token scoped by the registered trusted publisher; already-published versions are skipped |
| COPR | Builds the released commit with vendored dependencies and offline RPM compilation/tests |
| Arch / APT | Native package builds, clean artifact installation/removal checks, signed packages/metadata, signed source provenance |
| Repository hosting | A repo-scoped SSH deploy key writes blab-packages; that repo verifies signatures before Pages deployment |

The downloadable Ubuntu-built binary requires glibc 2.39+. Debian packages build on bookworm for glibc 2.36+. Native package builds and automated userspace checks do not certify every physical desktop.

Stable destinations: COPR `akshayabraham/blab`, Arch `arch/stable/x86_64`, APT `apt/stable` under [blab-packages](https://akshay-abraham.github.io/blab-packages/). Prereleases use the `blab-experimental` COPR project and `experimental` feed paths. Neither channel publishes to the AUR.

After publication, check the visible version, source commit and signatures in each feed. Confirm the README and [packaging guide](PACKAGING.md) still match the available architectures and commands. Users need to restart the listener after upgrading.

## Credentials and signing

Cargo trusted publishing is configured for owner `akshay-abraham`, repository `blab`, workflow `release.yml`, environment `crates-io`. The repository variable `CRATES_IO_TRUSTED_PUBLISHING` enables it. No long-lived Cargo token is stored in Actions.

`COPR_CONFIG`, `PACKAGES_GPG_PRIVATE_KEY`, and `PACKAGE_REPO_SSH_KEY` are encrypted Actions secrets. The deploy key can write only the package-hosting repo. Private signing keys never belong in source, artifacts, logs, or issue reports. The public key and full fingerprint are committed under packaging/repositories/keys. Back up private signing material securely; rotate/revoke a compromised key and publish verified replacement instructions.

A weekly job refreshes existing APT metadata signatures before its 14-day expiry, without rebuilding or publishing a new app version. Stable and experimental channels are separate. Missing channels are skipped; network/signing failures fail the job. COPR credentials and signing keys expire, so monitor failed Actions and renew them before expiry.

## Testing publication machinery

The Release workflow's manual package action validates branch packages and can publish experimental versions without publishing a stable crate. Stable publication follows the actual release path. Check package install/upgrade/signatures and the live feed before calling a channel available. [Package channels](PACKAGING.md).

Additional desktop, provider-account, language and failure-mode evidence belongs in [SUPPORT.md](SUPPORT.md) and [TESTING.md](TESTING.md). Release authorization is not a claim those scenarios were manually tested.
