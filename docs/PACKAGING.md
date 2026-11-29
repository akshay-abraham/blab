# Package channels

Cargo is live. COPR has an experimental project with its first build in progress; the custom Arch and APT feeds are being prepared. Until a channel has a published repository URL and a working install check, its link is documentation, not an available package feed.

## Fedora COPR

- [x] Create the [experimental COPR project](https://copr.fedorainfracloud.org/coprs/akshayabraham/blab-experimental/).
- [x] Add an offline RPM recipe with runtime audio/clipboard alternatives and bundled licenses.
- [ ] Build on supported Fedora releases and architectures.
- [ ] Verify install, upgrade, login startup, removal, and signatures.
- [ ] Publish the COPR URL and its generated `dnf copr enable` command.

The recipe vendors locked dependencies during source generation. RPM compilation and tests run offline. It installs a binary, icon, and terminal launcher; startup and permissions remain first-run choices. Source: [RPM recipe](../packaging/rpm/blab.spec), [source builder](../packaging/rpm/make-srpm.sh).

COPR hosts builds and repositories. No private server is needed. [Getting started](https://docs.copr.fedorainfracloud.org/user_documentation.html).

## Custom Arch repository

- [ ] Build versioned Arch binary packages.
- [ ] Sign packages and repository metadata; document the signing fingerprint.
- [ ] Generate the pacman database and publish an atomic repository snapshot.
- [ ] Test key import, installation, upgrade, and stale/mismatched metadata.
- [ ] Publish the repository URL and pacman configuration.

## APT

- [ ] Prepare Debian packaging and supported Debian/Ubuntu targets.
- [ ] Build `.deb` packages and `Packages`/`Release` metadata.
- [ ] Sign `InRelease`; use a dedicated keyring and `signed-by` instructions.
- [ ] Publish an atomic repository snapshot and test install/upgrade/removal.
- [ ] Publish the source entry, signing fingerprint, and key-rotation procedure.

## Hosting and release automation

The custom Arch and APT feeds can start on static HTTPS hosting, such as GitHub Pages. A VPS or custom domain is optional. Keep signing private keys outside the source repository and release artifacts; public keys and fingerprints belong in the repository instructions. Review hosting limits before a larger rollout.

- [ ] Choose the publication URL and signing-key owner.
- [ ] Keep experimental packages separate from stable packages.
- [ ] Verify checksums, signatures, metadata, and rollback before updating a feed.
- [ ] Enable CI publishing only after each channel's credentials and signing process are ready.

[GitHub Pages](https://docs.github.com/en/pages/getting-started-with-github-pages/what-is-github-pages) · [Release process](RELEASING.md)
