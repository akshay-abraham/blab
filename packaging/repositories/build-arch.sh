#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
set -eu
pacman -Syu --noconfirm --needed base-devel rust jq git
mkdir -p /tmp/arch-build /out
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' /work/Cargo.toml | head -n 1 | tr -d '-')
# Only committed files: no target tree, credentials, or local recordings.
git -C /work -c safe.directory=/work archive --prefix=blab/ --output=/tmp/arch-build/blab-source.tar HEAD
gzip -n /tmp/arch-build/blab-source.tar
cp /work/packaging/repositories/license-bundle.sh /tmp/arch-build/
source_sha=$(sha256sum /tmp/arch-build/blab-source.tar.gz | cut -d' ' -f1)
license_sha=$(sha256sum /tmp/arch-build/license-bundle.sh | cut -d' ' -f1)
sed -e "s/@VERSION@/$version/" -e "s/@SOURCE_SHA@/$source_sha/" -e "s/@LICENSE_SHA@/$license_sha/" \
    /work/packaging/repositories/PKGBUILD.in > /tmp/arch-build/PKGBUILD
useradd --create-home builder
chown -R builder:builder /tmp/arch-build /out
cd /tmp/arch-build
runuser -u builder -- makepkg --noconfirm --nodeps --cleanbuild
cp ./*.pkg.tar.zst /out/
