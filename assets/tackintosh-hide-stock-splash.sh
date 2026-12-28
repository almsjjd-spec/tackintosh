#!/usr/bin/env bash
# Removes KDE's own splash screens (Breeze, Breeze Dark, Breeze Twilight ...) so System Settings >
# Appearance > Splash Screen only offers the tackintosh ones. A theme is listed as a splash
# screen only if it has a contents/splash folder, so removing that folder is enough: the rest of
# the theme (lock screen, log-out screen) is not touched.
# Runs from a pacman hook after Plasma or tackintosh-desktop is installed or updated, so the
# stock splash screens don't come back.
for d in /usr/share/plasma/look-and-feel/*/; do
    [ -d "$d" ] || continue
    case "$(basename "$d")" in org.tackintosh.*) continue ;; esac
    if [ -d "${d}contents/splash" ]; then
        rm -rf "${d}contents/splash"
        echo "[tackintosh] removed stock splash screen: $(basename "$d")"
    fi
done
exit 0
