#!/usr/bin/env bash
# Runs once at the end of the ISO build (from a pacman hook inside the build).
#  1. Marks KDE's stock icon and cursor themes (Breeze, ...) as hidden, so System Settings only
#     offers the WhiteSur ones. Hidden themes still work as fallbacks.
#  2. Removes the stock wallpapers.
#  3. Hides every program from the app grid / menus except the ones tackintosh ships on purpose.
#     (NoDisplay only hides the menu entry. The program stays installed and still opens files.)
#  4. Makes every way of starting the installer use tackintosh's own installer settings.
#  5. Gives Mission Center its Ctrl+Shift+Esc shortcut.
# Afterwards the script and its hook delete themselves, so apps installed later are NOT hidden.

# --- 1. icon and cursor themes
for d in /usr/share/icons/*/; do
    n="$(basename "$d")"
    case "$n" in WhiteSur*|hicolor|locolor) continue ;; esac
    f="${d}index.theme"
    [ -f "$f" ] || continue
    grep -q '^Hidden=' "$f" && continue
    sed -i '0,/^\[Icon Theme\]/s//[Icon Theme]\nHidden=true/' "$f"
    echo "[tackintosh] hidden from Settings: $n"
done

# --- 2. wallpapers: System Settings only offers tackintosh and tackintosh alt
for d in /usr/share/wallpapers/*/; do
    [ -d "$d" ] || continue
    case "$(basename "$d")" in tackintosh|tackintosh-alt) continue ;; esac
    rm -rf "$d"
    echo "[tackintosh] removed wallpaper: $(basename "$d")"
done

# --- 3. app grid: only these stay visible
KEEP=" org.kde.dolphin.desktop org.kde.konsole.desktop firefox.desktop org.kde.ark.desktop \
 org.kde.gwenview.desktop org.kde.spectacle.desktop geany.desktop tackintosh-fastfetch.desktop \
 systemsettings.desktop org.kde.systemsettings.desktop io.missioncenter.MissionCenter.desktop \
 tackintosh-installer.desktop "
hidden=0
for f in /usr/share/applications/*.desktop; do
    [ -f "$f" ] || continue
    b="$(basename "$f")"
    case "$KEEP" in *" $b "*) continue ;; esac
    if grep -q '^NoDisplay=' "$f"; then
        sed -i 's/^NoDisplay=.*/NoDisplay=true/' "$f"
    else
        sed -i '0,/^\[Desktop Entry\]/s//[Desktop Entry]\nNoDisplay=true/' "$f"
    fi
    hidden=$((hidden + 1))
    echo "[tackintosh] hidden app: $b"
done
echo "[tackintosh] hidden from the app grid: $hidden programs"

# These utilities are never part of the tackintosh app grid, even if the keep-list changes.
for f in /usr/share/applications/*.desktop; do
    [ -f "$f" ] || continue
    if grep -Eiq '^(Name|Name\[[^]]+\])=.*(nvtop|GNOME-GTK-Theme-Setting)' "$f"; then
        if grep -q '^NoDisplay=' "$f"; then
            sed -i 's/^NoDisplay=.*/NoDisplay=true/' "$f"
        else
            sed -i '0,/^\[Desktop Entry\]/s//[Desktop Entry]\nNoDisplay=true/' "$f"
        fi
        echo "[tackintosh] explicitly hidden utility: $(basename "$f")"
    fi
done

# --- 4. installer: our settings replace Calamares' example ones everywhere, so the stock
#        "Install System" entry (now hidden) can never start with the wrong modules.
if [ -d /usr/share/tackintosh/calamares ] && [ -d /etc/calamares ]; then
    cp -a /usr/share/tackintosh/calamares/. /etc/calamares/
    rm -f /etc/calamares/modules/initramfs.conf
    echo "[tackintosh] installer: tackintosh settings put in /etc/calamares"
fi

# --- 5. Ctrl+Shift+Esc opens Mission Center (KDE reads the shortcut from the program's entry)
mc=/usr/share/applications/io.missioncenter.MissionCenter.desktop
if [ -f "$mc" ] && ! grep -q '^X-KDE-Shortcuts=' "$mc"; then
    sed -i '0,/^\[Desktop Entry\]/s//[Desktop Entry]\nX-KDE-Shortcuts=Ctrl+Shift+Esc/' "$mc"
    echo "[tackintosh] Mission Center: Ctrl+Shift+Esc shortcut added"
fi

rm -f /etc/pacman.d/hooks/50-tackintosh-hide-stock.hook "$0"
