#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
set -eu
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT HUP INT TERM
archive=gitleaks_8.30.1_linux_x64.tar.gz
curl --fail --location --silent --show-error --retry 3 --max-time 120 \
    "https://github.com/gitleaks/gitleaks/releases/download/v8.30.1/$archive" -o "$work/$archive"
printf '%s  %s\n' 551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb "$work/$archive" | sha256sum --check
tar -xzf "$work/$archive" -C "$work"
"$work/gitleaks" git --redact --log-opts=--all --no-banner
