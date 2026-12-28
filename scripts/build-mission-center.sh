#!/usr/bin/env bash
# Builds Mission Center (a task manager like the Windows one) from the AUR and adds it to the
# same local package repository as Calamares. Runs inside the Arch build container.
# Usage: build-mission-center.sh <local-repo-dir>
set -euo pipefail

OUT="${1:?usage: build-mission-center.sh <local-repo-dir>}"
H=/home/builder

pacman -S --noconfirm --needed base-devel git sudo
id builder >/dev/null 2>&1 || useradd -m builder
printf 'builder ALL=(ALL) NOPASSWD: ALL\n' > /etc/sudoers.d/builder
chmod 440 /etc/sudoers.d/builder

rm -rf "$H/aur-mission-center"
runuser -u builder -- env HOME="$H" bash -c "
    set -e
    git clone --depth 1 https://aur.archlinux.org/mission-center.git '$H/aur-mission-center'
    cd '$H/aur-mission-center'
    makepkg -s --noconfirm --needed
"

mkdir -p "$OUT"
for f in "$H"/aur-mission-center/*.pkg.tar.*; do
    case "$f" in *-debug-*) continue ;; esac
    cp "$f" "$OUT/"
done
ls "$OUT"/mission-center-*.pkg.tar.* >/dev/null   # fails if nothing was built
rm -f "$OUT"/tackintosh-local.db* "$OUT"/tackintosh-local.files*
repo-add "$OUT/tackintosh-local.db.tar.gz" "$OUT"/*.pkg.tar.*
