#!/usr/bin/env bash
# Builds Mission Center from the AUR and adds it to the tackintosh package repository.
# Runs inside the Arch build container.
# Usage: build-mission-center.sh <local-repo-dir>
set -euo pipefail

OUT="${1:?usage: build-mission-center.sh <local-repo-dir>}"
H=/home/builder
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REQUESTED_MISSION_CENTER_COMMIT="${MISSION_CENTER_COMMIT:-}"
source "$SCRIPT_DIR/pins.env"
# The publisher supplies the current AUR HEAD. ISO builds can still use the reviewed pin.
MISSION_CENTER_COMMIT="${REQUESTED_MISSION_CENTER_COMMIT:-$MISSION_CENTER_COMMIT}"
if [[ ! "$MISSION_CENTER_COMMIT" =~ ^[0-9a-f]{40}$ ]]; then
    echo "ERROR: MISSION_CENTER_COMMIT must be a 40-character AUR commit" >&2
    exit 1
fi

pacman -S --noconfirm --needed base-devel git sudo
id builder >/dev/null 2>&1 || useradd -m builder
printf 'builder ALL=(ALL) NOPASSWD: ALL\n' > /etc/sudoers.d/builder
chmod 440 /etc/sudoers.d/builder

rm -rf "$H/aur-mission-center"
runuser -u builder -- env HOME="$H" MISSION_CENTER_COMMIT="$MISSION_CENTER_COMMIT" bash -c '
    set -e
    git clone -q https://aur.archlinux.org/mission-center.git "$HOME/aur-mission-center"
    cd "$HOME/aur-mission-center"
    git checkout -q --detach "$MISSION_CENTER_COMMIT"
    actual_commit="$(git rev-parse HEAD)"
    [ "$actual_commit" = "$MISSION_CENTER_COMMIT" ] || {
        echo "AUR checkout does not match the requested commit" >&2
        exit 1
    }
    makepkg -s --noconfirm --needed
'

mkdir -p "$OUT"
shopt -s nullglob
packages=( "$H"/aur-mission-center/*.pkg.tar.* )
shopt -u nullglob
copied=0
for f in "${packages[@]}"; do
    case "$f" in *-debug-*) continue ;; esac
    cp "$f" "$OUT/"
    copied=$((copied + 1))
done
if [ "$copied" -eq 0 ] || ! compgen -G "$OUT/mission-center-*.pkg.tar.*" >/dev/null; then
    echo "ERROR: AUR build produced no Mission Center package" >&2
    exit 1
fi
rm -f "$OUT"/tackintosh-local.db* "$OUT"/tackintosh-local.files*
repo-add "$OUT/tackintosh-local.db.tar.gz" "$OUT"/*.pkg.tar.*
