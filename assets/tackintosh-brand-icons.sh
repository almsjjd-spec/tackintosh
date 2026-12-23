#!/usr/bin/env bash
# Replaces KDE/Plasma and Arch distribution identity icons with tackintosh branding.
set -euo pipefail

SVG=/usr/share/tackintosh/tackintosh-logo.svg
PNG=/usr/share/tackintosh/tackintosh-logo.png
[ -s "$SVG" ] || exit 0

# Icons Plasma uses for its own windows: just the white tack from the logo, without the tile.
APP_ICONS=(plasma plasma-symbolic plasmashell kde kde-logo plasma-logo)
TACK="$(mktemp)"
trap 'rm -f "$TACK"' EXIT
sed '/url(#bg)/d' "$SVG" > "$TACK"
PLACE_ICONS=(start-here start-here-kde start-here-kde-plasma distributor-logo distributor-logo-archlinux archlinux archlinux-logo)

# Add the aliases to every app/place size directory already declared by the icon theme.
# This makes the replacement win over WhiteSur's own copies at all icon sizes.
for theme in /usr/share/icons/hicolor /usr/share/icons/WhiteSur*; do
    [ -d "$theme" ] || continue
    index="$theme/index.theme"
    [ -f "$index" ] || continue

    while IFS= read -r directory; do
        [ -n "$directory" ] || continue
        case "$directory" in
            */apps|apps|apps/*|*/places|places|places/*)
                mkdir -p "$theme/$directory"
                for name in "${APP_ICONS[@]}"; do
                    install -m644 "$TACK" "$theme/$directory/$name.svg"
                done
                for name in "${PLACE_ICONS[@]}"; do
                    install -m644 "$SVG" "$theme/$directory/$name.svg"
                done
                ;;
        esac
    done < <(awk '
        /^\[[^]]+\]$/ { section = substr($0, 2, length($0) - 2) }
        /^Context=(Applications|Places)$/ { print section }
    ' "$index")
done

# Arch's base filesystem package owns these legacy pixmap paths. Reapply our copies
# after its transactions so system-information tools using the fixed paths are branded too.
for name in archlinux-logo archlinux; do
    install -Dm644 "$SVG" "/usr/share/pixmaps/$name.svg"
    if [ -s "$PNG" ]; then
        install -Dm644 "$PNG" "/usr/share/pixmaps/$name.png"
    fi
done

for theme in /usr/share/icons/hicolor /usr/share/icons/WhiteSur*; do
    [ -d "$theme" ] || continue
    gtk-update-icon-cache -q -f "$theme" 2>/dev/null || true
done
