#!/usr/bin/env bash
# The two package channels, kept on the "pages-state" branch: repo/ (stable) and testing/.
# GitHub Pages replaces the whole site on every deploy, so both are always deployed together.
# Usage: channel.sh load <dir> | save <dir>
set -euo pipefail
DIR="${2:?usage: channel.sh load|save <dir>}"
BRANCH=pages-state
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
die() { echo "::error::$*"; exit 1; }

load() {
    local found=0
    git -C "$ROOT" ls-remote --exit-code --heads origin "$BRANCH" >/dev/null || found=$?
    [ "$found" = 0 ] || [ "$found" = 2 ] || die "Could not reach GitHub to read the $BRANCH branch."
    mkdir -p "$DIR"
    if [ "$found" = 0 ]; then
        git -C "$ROOT" fetch -q --depth 1 origin "$BRANCH"
        git -C "$ROOT" archive FETCH_HEAD | tar -x -C "$DIR"
    else
        # First run only: take stable exactly as it is published now. Any failed download stops the run.
        local url="${LIVE_URL:?LIVE_URL is needed for the first run}" f name
        mkdir -p "$DIR/repo"
        for f in tackintosh.db tackintosh.db.tar.gz tackintosh.files tackintosh.files.tar.gz; do
            curl -fsSL --retry 3 -o "$DIR/repo/$f" "$url/$f" || die "Could not download the published $f"
        done
        while IFS= read -r name; do
            for f in "$name" "$name.sig"; do
                curl -fsSL --retry 3 -o "$DIR/repo/$f" "$url/$f" || die "Could not download the published $f"
            done
        done < <(tar -xzOf "$DIR/repo/tackintosh.db" --wildcards '*/desc' | awk '/^%FILENAME%$/ { getline; print }')
    fi
    ls "$DIR"/repo/*.pkg.tar.zst >/dev/null 2>&1 || die "No stable packages found; refusing to continue."

    # Nothing from the saved copy is reused or republished unless its signature is good.
    local home pkg
    home="$(mktemp -d)"
    GNUPGHOME="$home" gpg --batch --quiet --import "$ROOT/packages/tackintosh-keyring/tackintosh.gpg"
    for pkg in "$DIR"/*/*.pkg.tar.zst; do
        GNUPGHOME="$home" gpg --batch --quiet --verify "$pkg.sig" "$pkg" 2>/dev/null \
            || die "Bad or missing signature: ${pkg#"$DIR"/}"
    done
    rm -rf "$home"
}

save() {
    # One commit without history, so old packages don't pile up in the repository.
    local index tree commit
    index="$(mktemp)"
    trap 'rm -f "$index"' EXIT
    GIT_INDEX_FILE="$index" git -C "$ROOT" read-tree --empty
    GIT_INDEX_FILE="$index" git -C "$ROOT" --work-tree="$(cd "$DIR" && pwd)" add -f -A
    tree="$(GIT_INDEX_FILE="$index" git -C "$ROOT" write-tree)"
    commit="$(git -C "$ROOT" -c user.name=github-actions -c user.email=github-actions@users.noreply.github.com \
        commit-tree "$tree" -m "Published package channels")"
    git -C "$ROOT" push -qf origin "$commit:refs/heads/$BRANCH"
}

case "${1:-}" in load) load ;; save) save ;; *) die "unknown command: ${1:-}" ;; esac
