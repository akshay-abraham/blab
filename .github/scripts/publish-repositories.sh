#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
: "${PACKAGE_REPO_SSH_KEY:?}" "${PACKAGES_GPG_PRIVATE_KEY:?}" "${PACKAGE_CHANNEL:?}"
case "$PACKAGE_CHANNEL" in stable|experimental) ;; *) exit 1;; esac
key=C8901CFC14D204147D07A098EF2686E2F0E59D2D
private=$(mktemp -d)
trap 'rm -rf "$private"' EXIT
chmod 700 "$private"
printf '%s\n' "$PACKAGE_REPO_SSH_KEY" > "$private/deploy-key"
printf '%s\n' "$PACKAGES_GPG_PRIVATE_KEY" > "$private/signing-key.asc"
chmod 600 "$private"/*
export GIT_SSH_COMMAND="ssh -i $private/deploy-key -o IdentitiesOnly=yes -o StrictHostKeyChecking=yes -o UserKnownHostsFile=$PWD/packaging/repositories/github_known_hosts"
git clone --depth 1 git@github.com:akshay-abraham/blab-packages.git site
apt_dir="site/apt/$PACKAGE_CHANNEL"
arch_dir="site/arch/$PACKAGE_CHANNEL/x86_64"
mkdir -p "$apt_dir/pool" "$arch_dir" site/provenance
if [[ ${REFRESH_ONLY:-false} != true ]]; then
    if [[ -f "site/provenance/$PACKAGE_CHANNEL.json" ]]; then
        previous=$(jq -r .version "site/provenance/$PACKAGE_CHANNEL.json")
        incoming_deb=${PACKAGE_VERSION/-/~}
        previous_deb=${previous/-/~}
        if dpkg --compare-versions "$incoming_deb" lt "$previous_deb"; then
            echo 'Refusing to downgrade the published channel.' >&2
            exit 1
        fi
    fi
    for package in out/deb/*.deb out/arch/*.pkg.tar.zst; do
        destination="$arch_dir/$(basename "$package")"
        if [[ "$package" == *.deb ]]; then destination="$apt_dir/pool/$(basename "$package")"; fi
        if [[ -f "$destination" ]]; then
            if ! cmp --silent "$package" "$destination"; then
                echo 'A package with this version already exists with different bytes. Bump its version.' >&2
                exit 1
            fi
        else
            cp "$package" "$destination"
        fi
    done
    jq -n --arg commit "$GITHUB_SHA" --arg version "$PACKAGE_VERSION" --arg channel "$PACKAGE_CHANNEL" \
        --arg run "https://github.com/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID" \
        '{source_commit:$commit,version:$version,channel:$channel,build_run:$run}' > "site/provenance/$PACKAGE_CHANNEL.json"
fi
export GNUPGHOME="$private/gnupg"
mkdir -m700 "$GNUPGHOME"
gpg --batch --import "$private/signing-key.asc"
actual=$(gpg --batch --with-colons --list-secret-keys "$key" | awk -F: '$1=="fpr"{print $10;exit}')
[[ $actual == "$key" ]]
if [[ ${REFRESH_ONLY:-false} != true ]]; then
    gpg --batch --yes --local-user "$key" --armor --detach-sign \
        --output "site/provenance/$PACKAGE_CHANNEL.json.asc" "site/provenance/$PACKAGE_CHANNEL.json"
fi
(
    cd "$apt_dir"
    rm -f Release Release.gpg InRelease
    apt-ftparchive packages pool > Packages
    gzip -n -c Packages > Packages.gz
    {
        printf 'Origin: Blab\nLabel: Blab %s\nCodename: blab-%s\nArchitectures: amd64\n' "$PACKAGE_CHANNEL" "$PACKAGE_CHANNEL"
        printf 'Valid-Until: %s\n' "$(LC_ALL=C date -u -R -d '+14 days')"
        apt-ftparchive release .
    } > Release
    gpg --batch --yes --local-user "$key" --digest-algo SHA256 --clearsign --output InRelease Release
    gpg --batch --yes --local-user "$key" --armor --detach-sign --output Release.gpg Release
    gpg --verify InRelease
)
# Native Arch tools generate and sign the package database. The secret is mounted
# only in this publication job, after independent artifact installation checks.
docker run --rm -v "$PWD/site:/site" -v "$private/signing-key.asc:/signing-key.asc:ro" \
    -e PACKAGE_CHANNEL -e SIGNING_KEY="$key" archlinux:base bash -euc '
        pacman -Syu --noconfirm --needed gnupg
        export GNUPGHOME=$(mktemp -d)
        chmod 700 "$GNUPGHOME"
        trap '\''rm -rf "$GNUPGHOME"'\'' EXIT
        gpg --batch --import /signing-key.asc
        cd "/site/arch/$PACKAGE_CHANNEL/x86_64"
        for package in ./*.pkg.tar.zst; do
            if [[ ! -f "$package.sig" ]]; then
                gpg --batch --yes --local-user "$SIGNING_KEY" --detach-sign "$package"
            fi
        done
        repo-add --new --sign --key "$SIGNING_KEY" "blab-$PACKAGE_CHANNEL.db.tar.gz" ./*.pkg.tar.zst
        for kind in db files; do
            base="blab-$PACKAGE_CHANNEL.$kind"
            gpg --batch --yes --local-user "$SIGNING_KEY" --detach-sign --output "$base.tar.gz.sig" "$base.tar.gz"
            rm -f "$base" "$base.sig"
            cp "$base.tar.gz" "$base"
            cp "$base.tar.gz.sig" "$base.sig"
        done
    '
# Flatten repo-add backup links too: Pages artifacts may not contain symlinks.
find site -type l -delete
cp packaging/repositories/keys/* site/keys/
(
    cd site
    git config user.name 'Blab release automation'
    git config user.email '41898282+github-actions[bot]@users.noreply.github.com'
    git add apt arch keys provenance
    if ! git diff --cached --quiet; then
        git commit -m "Update $PACKAGE_CHANNEL packages and signed metadata"
        git push origin main
    fi
)
