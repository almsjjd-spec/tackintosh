#!/usr/bin/env bash
# Runs once at the end of the ISO build (from a pacman hook inside the build).
# Also removes the stock wallpapers. Marks KDE's stock icon and cursor themes (Breeze, Breeze Dark, "default", ...) as hidden,
# so System Settings only offers the WhiteSur ones. Hidden themes still work as fallbacks.
for d in /usr/share/icons/*/; do
    n="$(basename "$d")"
    case "$n" in WhiteSur*|hicolor|locolor) continue ;; esac
    f="${d}index.theme"
    [ -f "$f" ] || continue
    grep -q '^Hidden=' "$f" && continue
    sed -i '0,/^\[Icon Theme\]/s//[Icon Theme]\nHidden=true/' "$f"
    echo "[tackintosh] hidden from Settings: $n"
done
# Wallpapers: System Settings only offers tackintosh and tackintosh alt.
# (Our own two are added later, so everything installed by packages can go.)
for d in /usr/share/wallpapers/*/; do
    [ -d "$d" ] || continue
    case "$(basename "$d")" in tackintosh|tackintosh-alt) continue ;; esac
    rm -rf "$d"
    echo "[tackintosh] removed wallpaper: $(basename "$d")"
done
rm -f "$0"
