# Install and update Blab

Pick one installation method. Cargo, Fedora COPR, and the signed Arch/APT feeds publish **0.3.0**. Arch and APT desktop support is experimental; package checks and real desktop tests are recorded separately in [SUPPORT.md](SUPPORT.md).

| Method | Available packages |
| --- | --- |
| [Cargo](#cargo-recommended) · recommended | Build from source with Rust 1.89+ and a C compiler |
| [Fedora COPR](#fedora-copr) | Fedora 44/45, x86_64 |
| [Arch repository](#custom-arch-repository) · experimental | x86_64 |
| [APT](#apt) · experimental | amd64, glibc 2.36+ |

Every method uses the same `blab setup` onboarding. Setup checks recording, clipboard, notification and shortcut capabilities. If a tool is missing, it suggests a command for your distribution. **c** copies the suggestion and exits; review and run it yourself, then reopen setup. No package installation happens automatically. [Onboarding guide](GUIDE.md#install-and-onboard).

## Cargo (recommended)

```sh
cargo install blab --locked
blab setup
```

Use a current Rust toolchain, at least **1.89**, and a C compiler. Put Cargo's binary directory, normally `~/.cargo/bin`, on `PATH`. `--locked` uses the dependency versions shipped with the crate. [Crates.io](https://crates.io/crates/blab).

## Fedora COPR

```sh
sudo dnf copr enable akshayabraham/blab
sudo dnf install blab
blab setup
```

The [COPR project](https://copr.fedorainfracloud.org/coprs/akshayabraham/blab/) has successful 0.3.0 builds for Fedora 44 and 45 on x86_64. DNF checks RPM signatures using COPR's own repository key. The Arch/APT key below is separate.

The RPM installs the binary, icon and terminal launcher. It depends on recording, clipboard and notification tools; setup still checks which adapters work in your desktop. Login startup and paste permission remain your choices. [RPM recipe](../packaging/rpm/blab.spec).

## Custom Arch repository

Experimental, **x86_64**. This is a signed binary repository, not the AUR.

Install the key-inspection and download tools if needed:

```sh
sudo pacman -Syu --needed curl gnupg
```

Import the public key only after its fingerprint matches. This block exits on a failed download or mismatch:

```sh
(
    set -eu
    blab_key=$(mktemp)
    trap 'rm -f "$blab_key"' EXIT
    curl --fail --silent --show-error --location \
        https://akshay-abraham.github.io/blab-packages/keys/blab-packages.asc \
        -o "$blab_key"
    blab_fpr=$(gpg --batch --show-keys --with-colons "$blab_key" |
        awk -F: '$1 == "fpr" { print $10; exit }')
    test "$blab_fpr" = C8901CFC14D204147D07A098EF2686E2F0E59D2D
    sudo pacman-key --add "$blab_key"
    sudo pacman-key --lsign-key "$blab_fpr"
)
```

After that succeeds, open `/etc/pacman.conf` with `sudoedit` and add this once:

```ini
[blab-stable]
SigLevel = Required DatabaseRequired
Server = https://akshay-abraham.github.io/blab-packages/arch/stable/$arch
```

Then install:

```sh
sudo pacman -Syu blab
blab setup
```

Both packages and the database are signed. Keep signature checks enabled and use full system upgrades on Arch.

## APT

Experimental, **amd64**. The package is built on Debian bookworm and requires **glibc 2.36+**. Use it on a compatible Debian, Ubuntu, Mint or other APT-based system; older releases need a compatible source build. Do not replace your system's libc to install Blab.

Install the repository setup tools:

```sh
sudo apt update
sudo apt install ca-certificates curl gnupg
```

Verify the key and add a dedicated repository entry:

```sh
(
    set -eu
    blab_key=$(mktemp)
    trap 'rm -f "$blab_key"' EXIT
    curl --fail --silent --show-error --location \
        https://akshay-abraham.github.io/blab-packages/keys/blab-packages.asc \
        -o "$blab_key"
    blab_fpr=$(gpg --batch --show-keys --with-colons "$blab_key" |
        awk -F: '$1 == "fpr" { print $10; exit }')
    test "$blab_fpr" = C8901CFC14D204147D07A098EF2686E2F0E59D2D
    sudo install -d -m 0755 /etc/apt/keyrings
    sudo install -m 0644 "$blab_key" /etc/apt/keyrings/blab.asc
    printf '%s\n' 'deb [arch=amd64 signed-by=/etc/apt/keyrings/blab.asc] https://akshay-abraham.github.io/blab-packages/apt/stable/ ./' |
        sudo tee /etc/apt/sources.list.d/blab.list >/dev/null
)
```

After that succeeds:

```sh
sudo apt update
sudo apt install blab
blab setup
```

The dedicated `signed-by` keyring limits the key to this repository. APT checks signed metadata and package hashes. Its metadata expires after 14 days and release automation refreshes signatures weekly. If a refresh fails and APT reports expired metadata, report it; keep expiry and signature checks enabled.

## Updates

Once the repository is configured, Blab updates through your normal package manager:

| Installed with | Update command |
| --- | --- |
| Cargo | `cargo install blab --locked` |
| DNF | `sudo dnf upgrade --refresh` |
| pacman | `sudo pacman -Syu` |
| APT | `sudo apt update && sudo apt upgrade` |

`apt update` refreshes the package list; `apt upgrade` installs updates. `cargo update` changes a source project's dependency lockfile, not your installed Blab binary.

Open `blab` and choose **Start / restart Blab** after an update so the listener uses the new binary. Your saved configuration, keys and recordings are kept. If the version seems unchanged, check `command -v blab` and `blab --version`: an older Cargo installation on `PATH` can shadow `/usr/bin/blab`.

## Signing and availability

The Arch/APT public signing fingerprint is:

```text
C890 1CFC 14D2 0414 7D07  A098 EF26 86E2 F0E5 9D2D
```

[Public key in source](../packaging/repositories/keys/blab-packages.asc) · [Package feeds](https://akshay-abraham.github.io/blab-packages/) · [Build provenance](https://akshay-abraham.github.io/blab-packages/provenance/stable.json) and its [signature](https://akshay-abraham.github.io/blab-packages/provenance/stable.json.asc).

The package feeds contain signed metadata, versioned packages and source/build provenance. Release automation builds and checks the packages before publishing them. These checks cover artifacts and container userspaces; physical desktop reports belong in [SUPPORT.md](SUPPORT.md).

Release tags publish stable packages; prerelease versions use separate experimental feeds and the `blab-experimental` COPR project. The commands above use stable feeds. [Maintainer release process](RELEASING.md).

To stop receiving native package updates, remove Blab through the package manager, then remove its repository configuration. Stop login startup from the control center first. Package removal leaves user-owned settings and recordings intact.
