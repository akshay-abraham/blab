#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# Official RustSec binary pinned by release SHA-256; advisory data stays current.
set -eu
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT HUP INT TERM
archive=cargo-audit-x86_64-unknown-linux-gnu-v0.23.0.tgz
curl --fail --location --silent --show-error --retry 3 --max-time 120 \
    "https://github.com/rustsec/rustsec/releases/download/cargo-audit/v0.23.0/$archive" -o "$work/$archive"
printf '%s  %s\n' b77993532b253fcbf550996d7716465ec3d734d4e74e7f87bfb65a19add0fb59 "$work/$archive" | sha256sum --check
tar -xzf "$work/$archive" -C "$work"
"$work/cargo-audit-x86_64-unknown-linux-gnu-v0.23.0/cargo-audit" audit --deny warnings
