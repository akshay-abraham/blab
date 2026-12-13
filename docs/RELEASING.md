# Releasing Blab

Version tags on `main` trigger the release workflow. Ordinary pushes and PRs
run checks. The tag must match the version in Cargo.toml.

1. Update Cargo.toml, Cargo.lock and CHANGELOG.md. Run the tests and verify the source package.
2. Push the commit to `main`, then push the matching annotated version tag.
3. Watch the Release action and verify the version on the package channel.

The workflow checks formatting, Clippy, Rust 1.89, tests, package verification,
security advisories and the release build. It then publishes the crate through
crates.io Trusted Publishing. Existing crate versions are left intact.

Blab 0.4.0 is a Cargo-only release. COPR builds for other release tags use
`akshayabraham/blab` for stable releases and `akshayabraham/blab-experimental`
for prereleases. The COPR job uses vendored dependencies to build and test the
RPM offline. Current install commands are in [the packaging guide](PACKAGING.md).

Cargo Trusted Publishing uses owner `akshay-abraham`, repository `blab`,
workflow `release.yml`, and environment `crates-io`. The Actions variable
`CRATES_IO_TRUSTED_PUBLISHING` enables it. COPR uses the `COPR_CONFIG` secret in
the `package-publishing` environment.
