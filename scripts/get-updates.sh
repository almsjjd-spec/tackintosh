#!/usr/bin/env bash
# One-time setup for a tackintosh that was installed BEFORE Software Update existed.
# Run this in Konsole on the installed system (it asks for your password):
#   curl -fsSL https://raw.githubusercontent.com/almsjjd-spec/tackintosh/main/scripts/get-updates.sh | sudo bash
# It adds the [tackintosh] update repository, updates the system and installs tackintosh's parts
# (Software Update, the theme package and the HP boot-order fix).
#
# Older installs have tackintosh's theme, wallpapers and settings on disk as loose files that no
# package owns. Installing tackintosh-desktop would stop with "exists in filesystem" for every one
# of them, so tackintosh's parts are installed in a separate step that takes those files over.
set -uo pipefail
URL="https://almsjjd-spec.github.io/tackintosh/repo"
B2="# >>> tackintosh: update repository (kept by tackintosh-update) >>>"
E2="# <<< tackintosh: update repository <<<"

say()  { echo; echo "==> $*"; }
fail() { echo; echo "ERROR: $*"; exit 1; }

[ "$(id -u)" -eq 0 ] || fail "Please run it with sudo (see the top of this script)."
[ -d /run/archiso ]  && fail "This is the live session. Install tackintosh on a disk first."

# A lock left behind by a crash or a failed update blocks everything. Only remove it when idle.
if [ -e /var/lib/pacman/db.lck ]; then
    pgrep -x pacman >/dev/null 2>&1 \
        && fail "Another program is installing software right now. Try again when it has finished."
    rm -f /var/lib/pacman/db.lck
fi

# Replace any older [tackintosh] block (an earlier version of this script used another address).
say "Setting up the tackintosh update repository"
tmp="$(mktemp)"
awk -v b="$B2" -v e="$E2" '$0 == b { skip = 1; next } skip { if ($0 == e) skip = 0; next } { print }' \
    /etc/pacman.conf > "$tmp"
printf '\n%s\n[tackintosh]\nSigLevel = Optional TrustAll\nServer = %s\n%s\n' "$B2" "$URL" "$E2" >> "$tmp"
cat "$tmp" > /etc/pacman.conf
rm -f "$tmp"

# 1. Bring the rest of the system up to date first, so step 2 only touches tackintosh's parts.
say "Updating the system"
pacman -Sy --noconfirm || fail "The package lists could not be downloaded. Check the internet connection."
if pacman -Qu archlinux-keyring >/dev/null 2>&1; then
    pacman -S --noconfirm archlinux-keyring || fail "The package keys could not be updated."
fi
pacman -Su --noconfirm --ignore tackintosh,tackintosh-desktop,tackintosh-update,tackintosh-bootorder \
    || fail "The system update stopped. Run it again, or run: sudo pacman -Syu"

# 2. tackintosh's own parts. Adopt only existing, unowned paths that the missing
#    Tackintosh packages actually ship. This preserves the old-install migration without
#    allowing Pacman to overwrite unrelated files elsewhere on the system.
say "Checking older tackintosh files"
depends="$(pacman -Si tackintosh | sed -n 's/^Depends On *: *//p' | head -n1)"
read -r -a parts <<< "$depends"
parts+=(tackintosh)
missing=()
for p in "${parts[@]}"; do
    pacman -Q "$p" >/dev/null 2>&1 || missing+=("$p")
done

over=()
if [ "${#missing[@]}" -gt 0 ]; then
    pacman -Fy --noconfirm \
        || fail "The package file lists could not be downloaded, so older Tackintosh files cannot be safely adopted."

    for p in "${missing[@]}"; do
        files="$(pacman -Flq "$p")" \
            || fail "Could not inspect the file list for $p. No files have been overwritten."
        while IFS= read -r path; do
            [ -n "$path" ] || continue
            path="/${path#/}"
            if { [ -e "$path" ] || [ -L "$path" ]; } &&
               ! pacman -Qo "$path" >/dev/null 2>&1; then
                over+=(--overwrite "$path")
            fi
        done <<< "$files"
    done
fi

say "Installing tackintosh's parts"
pacman -S --noconfirm --needed "${over[@]}" tackintosh \
    || fail "tackintosh's parts could not be installed. Review the package-manager error above and try again."

# With the signing key installed, switch the update repository to "packages must be signed".
if [ -x /usr/lib/tackintosh-update/repo-setup ]; then
    /usr/lib/tackintosh-update/repo-setup || true
fi

echo
echo "Done. Restart the computer. Software Update is in the tackintosh logo menu."
