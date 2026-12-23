#!/usr/bin/env bash
# Apply the Launchpad Super shortcut to existing Plasma applet instances.
# Plasma reads [Shortcuts] global when the applet is restored, so this is
# written during the package transaction and takes effect on the next login.

set -euo pipefail

for passwd_entry in /home/*; do
    [[ -d "$passwd_entry" ]] || continue
    user="${passwd_entry##*/}"
    home="$passwd_entry"
    config="$home/.config/plasma-org.kde.plasma.desktop-appletsrc"
    [[ -f "$config" ]] || continue

    group="$(awk '
        /^\[Containments\]\[[0-9]+\]\[Applets\]\[[0-9]+\]$/ {
            applet_group = $0
            in_applet = 1
            next
        }
        /^\[/ { in_applet = 0 }
        in_applet && /^plugin=org\.tackintosh\.launchpad$/ {
            print applet_group
            exit
        }
    ' "$config")"
    [[ -n "$group" ]] || continue
    [[ "$group" =~ ^\[Containments\]\[([0-9]+)\]\[Applets\]\[([0-9]+)\]$ ]] || continue
    containment_id="${BASH_REMATCH[1]}"
    applet_id="${BASH_REMATCH[2]}"

    current="$(runuser -u "$user" -- env HOME="$home" kreadconfig6 \
        --file "$config" \
        --group Containments --group "$containment_id" \
        --group Applets --group "$applet_id" \
        --group Shortcuts --key global 2>/dev/null || true)"
    [[ -n "$current" ]] && continue

    runuser -u "$user" -- env HOME="$home" kwriteconfig6 \
        --file "$config" \
        --group Containments --group "$containment_id" \
        --group Applets --group "$applet_id" \
        --group Shortcuts --key global Meta
    echo "Configured Super to open Launchpad for user $user; it takes effect at next Plasma login."
done
