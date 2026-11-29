#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
set -eu
cd /work
apt-get update
apt-get install -y --no-install-recommends gcc jq binutils dpkg-dev desktop-file-utils
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)
case "$version" in *-*) deb_version="${version%%-*}~${version#*-}";; *) deb_version=$version;; esac
cargo fetch --locked
CARGO_BUILD_JOBS=2 cargo build --release --locked --offline
sh packaging/repositories/license-bundle.sh /tmp/blab-licenses
stage=/tmp/blab-deb
mkdir -p "$stage/DEBIAN" "$stage/usr/share/doc/blab"
install -Dm755 target/release/blab "$stage/usr/bin/blab"
install -Dm644 assets/blab.svg "$stage/usr/share/icons/hicolor/scalable/apps/io.github.blab.Dictation.svg"
install -Dm644 packaging/rpm/io.github.blab.Dictation.desktop "$stage/usr/share/applications/io.github.blab.Dictation.desktop"
install -m644 LICENSE "$stage/usr/share/doc/blab/copyright"
cp -r /tmp/blab-licenses "$stage/usr/share/doc/blab/dependency-licenses"
cat > "$stage/DEBIAN/control" <<CONTROL
Package: blab
Version: $deb_version-1
Section: sound
Priority: optional
Architecture: amd64
Maintainer: Blab contributors <akshaykroobenabraham@gmail.com>
Homepage: https://github.com/akshay-abraham/blab
Depends: libc6 (>= 2.36), libgcc-s1, libnotify-bin
Recommends: pipewire-bin | pulseaudio-utils | alsa-utils, wl-clipboard | xclip | xsel
Suggests: xdg-desktop-portal
Description: Your mouth just got a keybinding
 Performance-first Linux dictation in Rust. Hold, speak, release to copy.
 Groq by default; optional automatic paste and experimental provider adapters.
CONTROL
(cd "$stage" && find usr -type f -exec md5sum {} + > DEBIAN/md5sums)
mkdir -p /out
dpkg-deb --build --root-owner-group "$stage" "/out/blab_${deb_version}-1_amd64.deb"
desktop-file-validate "$stage/usr/share/applications/io.github.blab.Dictation.desktop"
target/release/blab --version
