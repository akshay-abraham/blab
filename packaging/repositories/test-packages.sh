#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
set -eu
kind=${1:?deb or arch}
case "$kind" in
    deb)
        docker run --rm -v "$PWD/out:/packages:ro" debian:bookworm-slim sh -ec '
            apt-get update
            apt-get install -y --no-install-recommends /packages/*.deb
            blab --version
            blab --help >/dev/null
            dpkg --verify blab
            test ! -e /root/.config/blab/config-v3.toml
            test ! -e /root/.config/systemd/user/blab.service
            apt-get remove -y blab
            test ! -e /usr/bin/blab
        '
        ;;
    arch)
        docker run --rm -v "$PWD/out:/packages:ro" archlinux:base sh -ec '
            pacman -Syu --noconfirm
            pacman -U --noconfirm /packages/*.pkg.tar.zst
            blab --version
            blab --help >/dev/null
            pacman -Qk blab
            test ! -e /root/.config/blab/config-v3.toml
            test ! -e /root/.config/systemd/user/blab.service
            pacman -R --noconfirm blab
            test ! -e /usr/bin/blab
        '
        ;;
    *) exit 1;;
esac
