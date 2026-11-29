#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# Source generation may use the network; the RPM build is strictly offline.
set -eu
umask 022
outdir=${1:?Usage: make-srpm.sh OUTPUT_DIRECTORY}
mkdir -p "$outdir"
outdir=$(cd "$outdir" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT HUP INT TERM
epoch=$(git log -1 --format=%ct)
version=$(git show HEAD:Cargo.toml | sed -n 's/^version = "\([^"]*\)"/\1/p' | head -n 1)
case "$version" in
    *-*) rpm_version="${version%%-*}~${version#*-}" ;;
    *) rpm_version=$version ;;
esac
tree="$work/blab-$version"
mkdir "$tree"
# Move the committed snapshot into its release directory, including dotfiles.
git archive HEAD | tar -x -C "$tree"
cd "$tree"
mkdir -p .cargo VENDORED-LICENSES
cargo vendor --locked --versioned-dirs vendor > .cargo/config.toml
cargo metadata --format-version 1 --locked --offline > "$work/metadata.json"
jq -r '.packages[] | [.name, .version, (.license // "UNKNOWN")] | @tsv' \
    "$work/metadata.json" > VENDORED-LICENSES/DEPENDENCIES.tsv
if jq -e '.packages[] | select(.license == null)' "$work/metadata.json" >/dev/null; then
    echo 'A dependency has no declared license; review it before publication.' >&2
    exit 1
fi
licenses=$(jq -r '[.packages[].license | gsub("\\s*/\\s*"; " OR ")] | unique | map("(" + . + ")") | join(" AND ")' "$work/metadata.json")
find vendor -type f \( -iname '*license*' -o -iname '*copying*' -o -iname 'notice*' \) -exec sh -c '
    for source do
        destination="VENDORED-LICENSES/${source#vendor/}"
        mkdir -p "$(dirname "$destination")"
        cp "$source" "$destination"
    done
' sh {} +
mkdir -p "$work/rpmbuild/SOURCES" "$work/rpmbuild/SPECS"
sed -e "s|@CRATE_VERSION@|$version|g" -e "s|@RPM_VERSION@|$rpm_version|g" \
    -e "s|@BUNDLED_LICENSES@|$licenses|g" packaging/rpm/blab.spec.in \
    > "$work/rpmbuild/SPECS/blab.spec"
tar --sort=name --mtime="@$epoch" --owner=0 --group=0 --numeric-owner \
    -czf "$work/rpmbuild/SOURCES/blab-$version.tar.gz" -C "$work" "blab-$version"
rpmbuild -bs --define "_topdir $work/rpmbuild" "$work/rpmbuild/SPECS/blab.spec"
cp "$work"/rpmbuild/SRPMS/*.src.rpm "$outdir/"
