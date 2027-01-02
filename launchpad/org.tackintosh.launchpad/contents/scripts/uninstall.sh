#!/usr/bin/env bash
# Launchpad's Uninstall.
#   list         prints the desktop ids of apps that can be removed
#   remove <id>  asks for the password and removes that app's package
# SPDX-License-Identifier: GPL-3.0-or-later
export LC_ALL=C
APPS=${TACK_APPS_DIR:-/usr/share/applications}
LIVE=${TACK_LIVE_DIR:-/run/archiso}

# Parts of the desktop stay, as does anything another package needs.
removable() {
    [[ $1 =~ ^(tackintosh.*|plasma.*|kwin.*|sddm.*|bluedevil|powerdevil|kscreen|kde.*|systemsettings|dolphin|konsole|calamares|linux.*|pacman.*|kvantum.*|qt[56]-.*|breeze.*|xdg-.*|xorg.*|mesa.*|pipewire.*|wireplumber|networkmanager|polkit.*|sudo|systemd.*)$ ]] && return 1
    pacman -Qi "$1" | grep -q '^Required By *: None$'
}

case "${1:-}" in
    list)
        pacman -Qo "$APPS"/*.desktop 2>/dev/null | while read -r path _ _ _ pkg _; do
            removable "$pkg" && basename "$path"
        done
        exit 0 ;;
    remove)
        id=${2:-}
        [[ $id =~ ^[A-Za-z0-9._-]+\.desktop$ ]] || exit 2
        pkg=$(pacman -Qqo "$APPS/$id") || exit 1
        removable "$pkg" || exit 1
        # The live user has no password to type, but may use sudo without one.
        if [ -d "$LIVE" ]; then as_root=(sudo -n); else as_root=(pkexec); fi
        "${as_root[@]}" pacman -R --noconfirm "$pkg" \
            || notify-send --app-name=Launchpad "Could not uninstall $pkg" ;;
    *) exit 2 ;;
esac
