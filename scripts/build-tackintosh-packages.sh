#!/usr/bin/env bash
# Builds tackintosh's own packages (every folder in packages/) into <out-dir>.
# Runs inside an Arch Linux container: the ISO build uses it, and so does the
# "Publish tackintosh updates" workflow, which puts them in the [tackintosh] repository.
# Version of each package: 1.0.<number of changes to its folder>, so any change to a folder
# becomes a new update without editing version numbers by hand.
# Usage: build-tackintosh-packages.sh <out-dir> [owner/repo on GitHub]
set -euo pipefail

OUT="${1:?usage: build-tackintosh-packages.sh <out-dir> [owner/repo]}"
GH="${2:-${TACK_GITHUB_REPO:-almsjjd-spec/tackintosh}}"
OWNER="${GH%%/*}"; NAME="${GH#*/}"
REPO_URL="https://${OWNER,,}.github.io/$NAME/repo"   # GitHub Pages, not a release
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
H=/home/builder

pacman -S --noconfirm --needed base-devel git sudo >/dev/null
id builder >/dev/null 2>&1 || useradd -m builder
git config --global --add safe.directory "$REPO" 2>/dev/null || true
mkdir -p "$OUT"

for dir in "$REPO"/packages/*/; do
    [ -f "$dir/PKGBUILD" ] || continue
    name="$(basename "$dir")"
    n="$(git -C "$REPO" rev-list --count HEAD -- "packages/$name" 2>/dev/null || echo 0)"
    work="$H/pkg-$name"
    rm -rf "$work"
    cp -a "$dir" "$work"
    sed -i -E -e "s|^pkgver=.*|pkgver=1.0.${n:-0}|" -e "s|^_repo_url=.*|_repo_url='$REPO_URL'|" "$work/PKGBUILD"
    chown -R builder:builder "$work"
    # -d: these packages only copy files, so their dependencies don't need installing here.
    runuser -u builder -- env HOME="$H" bash -c "cd '$work' && makepkg -d -f --noconfirm"
    cp "$work"/*.pkg.tar.zst "$OUT/"
    echo "[tackintosh] built $name 1.0.${n:-0}"
done
