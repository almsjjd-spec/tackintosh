#!/usr/bin/env bash
# One-time setup for a tackintosh that was installed BEFORE Software Update existed.
# Run this in Konsole on the installed system (it asks for your password):
#   curl -fsSL https://raw.githubusercontent.com/almsjjd-spec/tackintosh/main/scripts/get-updates.sh | sudo bash
# It adds the [tackintosh] update repository, updates the system and installs tackintosh's parts
# (Software Update and the HP boot-order fix).
set -euo pipefail
URL="https://almsjjd-spec.github.io/tackintosh/repo"
B2="# >>> tackintosh: update repository (kept by tackintosh-update) >>>"
E2="# <<< tackintosh: update repository <<<"

if [ "$(id -u)" -ne 0 ]; then echo "Please run it with sudo (see the top of this script)."; exit 1; fi
if [ -d /run/archiso ]; then echo "This is the live session. Install tackintosh on a disk first."; exit 1; fi

# Replace any older [tackintosh] block (an earlier version of this script used another address).
tmp="$(mktemp)"
awk -v b="$B2" -v e="$E2" '$0 == b { skip = 1; next } skip { if ($0 == e) skip = 0; next } { print }' \
    /etc/pacman.conf > "$tmp"
printf '\n%s\n[tackintosh]\nSigLevel = Optional TrustAll\nServer = %s\n%s\n' "$B2" "$URL" "$E2" >> "$tmp"
cat "$tmp" > /etc/pacman.conf
rm -f "$tmp"
pacman -Syu --needed --noconfirm tackintosh
echo
echo "Done. Software Update is in the app grid and in the logo menu after your next login."
