#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
set -eu
out=${1:?Usage: license-bundle.sh OUTPUT}
mkdir -p "$out"
out=$(cd "$out" && pwd)
cargo metadata --locked --offline --format-version 1 > "$out/dependencies.json"
jq -r '.packages[] | [.name,.version,(.license // "UNKNOWN")] | @tsv' "$out/dependencies.json" > "$out/DEPENDENCIES.tsv"
if jq -e '.packages[] | select(.license == null)' "$out/dependencies.json" >/dev/null; then
    echo 'Review missing dependency license metadata before publication.' >&2
    exit 1
fi
jq -r '.packages[] | [.name,.version,.manifest_path] | @tsv' "$out/dependencies.json" |
while IFS="$(printf '\t')" read -r name version manifest; do
    directory=$(dirname "$manifest")
    mkdir -p "$out/$name-$version"
    (
        cd "$directory"
        find . -type d \( -name .git -o -name target \) -prune -o -type f \( -iname '*license*' -o -iname '*copying*' -o -iname '*copyright*' -o -iname 'notice*' -o -iname 'readme*' \) -exec sh -c '
            destination=$1; shift
            for source do
                relative=${source#./}
                mkdir -p "$destination/$(dirname "$relative")"
                cp "$source" "$destination/$relative"
            done
        ' sh "$out/$name-$version" {} +
    )
done
# Remove builder-local absolute paths while retaining exact versions/licenses/sources.
jq '{packages:[.packages[]|{name,version,license,source}],version:1}' "$out/dependencies.json" > "$out/manifest.json"
cp Cargo.lock "$out/Cargo.lock"
rm "$out/dependencies.json"
