# Install and update Blab

Use Cargo for **0.4.0**. Fedora COPR carries the previous release. Package and desktop test results are recorded in [SUPPORT.md](SUPPORT.md).

| Method | Available packages |
| --- | --- |
| [Cargo](#cargo-recommended) · recommended | Build from source with Rust 1.89+ and a C compiler |
| [Fedora COPR](#fedora-copr) | Fedora 44/45, x86_64 |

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

The [COPR project](https://copr.fedorainfracloud.org/coprs/akshayabraham/blab/) has successful 0.3.0 builds for Fedora 44 and 45 on x86_64. DNF checks RPM signatures using COPR's own repository key.

The RPM installs the binary, icon and terminal launcher. It depends on recording, clipboard and notification tools; setup still checks which adapters work in your desktop. Login startup and paste permission remain your choices. [RPM recipe](../packaging/rpm/blab.spec).

## Updates

Once the repository is configured, Blab updates through your normal package manager:

| Installed with | Update command |
| --- | --- |
| Cargo | `cargo install blab --locked` |
| DNF | `sudo dnf upgrade --refresh` |

`cargo update` changes a source project's dependency lockfile, not your installed Blab binary.

Open `blab` and choose **Start / restart Blab** after an update so the listener uses the new binary. Your saved configuration, keys and recordings are kept. If the version seems unchanged, check `command -v blab` and `blab --version`: an older Cargo installation on `PATH` can shadow `/usr/bin/blab`.

## Switching from the retired Arch or APT feeds

Remove the `[blab-stable]` entry from `/etc/pacman.conf` or the Blab entry from
`/etc/apt/sources.list.d/`, depending on how you installed it. Remove the old
package through the same package manager, then follow the Cargo instructions
above and restart Blab. Saved configuration and recordings stay in your home
directory.
