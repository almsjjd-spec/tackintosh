#!/usr/bin/env bash
# Builds the Calamares installer from the Arch User Repository (AUR) and puts the finished
# package into a small local package repository that the ISO build then installs from.
# Runs inside the Arch Linux build container (see ci-build.sh).
# Usage: build-calamares.sh <local-repo-dir>
set -euo pipefail

OUT="${1:?usage: build-calamares.sh <local-repo-dir>}"
H=/home/builder

pacman -S --noconfirm --needed base-devel git sudo

id builder >/dev/null 2>&1 || useradd -m builder
printf 'builder ALL=(ALL) NOPASSWD: ALL\n' > /etc/sudoers.d/builder
chmod 440 /etc/sudoers.d/builder

rm -rf "$H/aur-calamares"
runuser -u builder -- env HOME="$H" bash -c "
    set -e
    git clone --depth 1 https://aur.archlinux.org/calamares.git '$H/aur-calamares'
    cd '$H/aur-calamares'
    makepkg -s --noconfirm --needed
"

rm -rf "$OUT"
mkdir -p "$OUT"
for f in "$H"/aur-calamares/*.pkg.tar.*; do
    case "$f" in *-debug-*) continue ;; esac
    cp "$f" "$OUT/"
done
ls "$OUT"/calamares-*.pkg.tar.* >/dev/null   # fails (and so reports a problem) if nothing was built
repo-add "$OUT/tackintosh-local.db.tar.gz" "$OUT"/*.pkg.tar.*
ls -lh "$OUT"
