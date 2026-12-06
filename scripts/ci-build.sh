#!/usr/bin/env bash
# Runs INSIDE an Arch Linux container (started by the GitHub workflow).
# Builds the tackintosh ISO into ./out
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$REPO/out"
mkdir -p "$OUT"
export REPORT="$OUT/build-report.txt"
: > "$REPORT"
log() { echo "[tackintosh] $*" | tee -a "$REPORT"; }

log "Preparing the build container"
pacman-key --init
pacman-key --populate archlinux
sed -i 's/^CheckSpace/#CheckSpace/' /etc/pacman.conf
pacman -Syu --noconfirm --needed archiso git sassc glib2 gtk3 libxml2 imagemagick which sudo base-devel
# A normal user for building themes and packages (they refuse to run as root).
id builder >/dev/null 2>&1 || useradd -m builder
printf 'builder ALL=(ALL) NOPASSWD: ALL\n' > /etc/sudoers.d/builder
chmod 440 /etc/sudoers.d/builder
pacman -Fy --noconfirm >/dev/null 2>&1 || pacman -Fy

PROFILE="$REPO/build/profile"
rm -rf "$REPO/build"
mkdir -p "$REPO/build"
# Start from Arch's own official live-ISO profile so boot menus always match the archiso version.
cp -r /usr/share/archiso/configs/releng "$PROFILE"
sed -i 's/^CheckSpace/#CheckSpace/' "$PROFILE/pacman.conf"

# The installer (Calamares) is not in Arch's normal repositories, so build it from the AUR.
# If that fails, the ISO is still built, just without the installer.
mkdir -p "$OUT/logs"
log "Building the installer (Calamares) from the AUR"
if bash "$REPO/scripts/build-calamares.sh" "$REPO/build/localrepo" > "$OUT/logs/calamares-build.log" 2>&1; then
    log "Installer package built"
else
    {
        echo "[tackintosh] WARNING: the installer could not be built. Last 40 lines of its log:"
        tail -n 40 "$OUT/logs/calamares-build.log"
    } | tee -a "$REPORT"
    rm -rf "$REPO/build/localrepo"
fi

# The task manager (Mission Center) also comes from the AUR. If it fails, the ISO is still built.
log "Building the task manager (Mission Center) from the AUR"
if bash "$REPO/scripts/build-mission-center.sh" "$REPO/build/localrepo" > "$OUT/logs/mission-center-build.log" 2>&1; then
    log "Task manager package built"
else
    {
        echo "[tackintosh] WARNING: the task manager could not be built. Last 30 lines of its log:"
        tail -n 30 "$OUT/logs/mission-center-build.log"
    } | tee -a "$REPORT"
fi

bash "$REPO/scripts/prepare.sh" "$PROFILE"

log "Building the ISO - this is the long part (20-40 minutes)"
mkdir -p "$OUT/logs"
if ! mkarchiso -v -w /tmp/archiso-work -o "$OUT" "$PROFILE" 2>&1 | tee "$OUT/logs/mkarchiso.log"; then
    {
        echo "[tackintosh] ERROR: mkarchiso failed. Last 60 lines of its output:"
        tail -n 60 "$OUT/logs/mkarchiso.log"
    } >> "$REPORT"
    chmod -R a+rX "$OUT"
    exit 1
fi

# Report which global themes System Settings will list (a theme is listed when it has
# a "defaults" or a "layouts" part). Only the two tackintosh themes should be listed.
LF="/tmp/archiso-work/x86_64/airootfs/usr/share/plasma/look-and-feel"
if [ -d "$LF" ]; then
    log "Global themes inside the ISO:"
    for d in "$LF"/*/; do
        n="$(basename "$d")"
        if [ -e "$d/contents/defaults" ] || [ -e "$d/contents/layouts" ]; then
            case "$n" in
                org.tackintosh.*) log "  listed in Settings: $n" ;;
                *)                echo "[tackintosh] WARNING: stock theme still listed in Settings: $n" | tee -a "$REPORT" ;;
            esac
        else
            log "  hidden: $n"
        fi
    done
fi

# What the other System Settings pages will offer. Anything that is not WhiteSur or tackintosh
# (and not hidden) is listed here as a WARNING, so a stock entry that slipped through is visible.
SAF="/tmp/archiso-work/x86_64/airootfs"
if [ -d "$SAF/usr/share" ]; then
    stock_warn() { echo "[tackintosh] WARNING: stock entry still visible in Settings ($1): $2" | tee -a "$REPORT"; }
    log "What System Settings will offer:"
    shown=""
    for d in "$SAF"/usr/share/icons/*/; do
        n="$(basename "$d")"; f="${d}index.theme"
        [ -f "$f" ] || continue
        grep -q '^Hidden=true' "$f" && continue
        if [ -d "${d}cursors" ]; then kind="pointers"; else kind="icons"; fi
        shown="$shown $kind:$n"
        case "$n" in WhiteSur*) ;; *) stock_warn "$kind" "$n" ;; esac
    done
    log "  icons and pointers:${shown:- none}"
    shown=""
    for d in "$SAF"/usr/share/plasma/desktoptheme/*/; do
        n="$(basename "$d")"
        if [ -f "${d}metadata.json" ]; then shown="$shown $n"; case "$n" in WhiteSur*) ;; *) stock_warn "Plasma style" "$n" ;; esac
        elif [ -f "${d}metadata.desktop" ] && ! grep -q '^NoDisplay=true' "${d}metadata.desktop"; then shown="$shown $n"; case "$n" in WhiteSur*) ;; *) stock_warn "Plasma style" "$n" ;; esac
        fi
    done
    log "  Plasma styles:${shown:- none}"
    shown=""
    for f in "$SAF"/usr/share/color-schemes/*.colors; do
        [ -f "$f" ] || continue
        n="$(basename "$f" .colors)"; shown="$shown $n"
        case "$n" in WhiteSur*) ;; *) stock_warn "colors" "$n" ;; esac
    done
    log "  color schemes:${shown:- none}"
    shown=""
    for d in "$SAF"/usr/share/sddm/themes/*/; do
        [ -d "$d" ] || continue
        n="$(basename "$d")"; shown="$shown $n"
        case "$n" in breeze) ;; *) stock_warn "login screen" "$n" ;; esac
    done
    log "  login screens:${shown:- none}"
    shown=""
    for d in "$SAF"/usr/share/aurorae/themes/*/; do [ -d "$d" ] && shown="$shown $(basename "$d")"; done
    for f in "$SAF"/usr/lib/qt6/plugins/org.kde.kdecoration3/*.so; do
        [ -f "$f" ] || continue
        n="$(basename "$f" .so)"; shown="$shown $n(plugin)"
        case "$n" in org.kde.kwin.aurorae) ;; *) stock_warn "window decoration" "$n" ;; esac
    done
    log "  window decorations:${shown:- none}"
    if [ -f "$SAF/usr/share/plasma/plasmoids/org.tackintosh.launchpad/metadata.json" ]; then
        log "Launcher: Launchpad-style app grid is in the ISO"
    else
        log "Launcher: standard Application Dashboard (Launchpad widget not in this ISO)"
    fi
    if ls "$SAF"/usr/bin/missioncenter >/dev/null 2>&1; then
        log "Task manager: Mission Center is in the ISO (Ctrl+Shift+Esc)"
    else
        log "WARNING: Mission Center is NOT in the ISO"
    fi
    if [ -f "$SAF/usr/share/tackintosh/refresh-menu.patched" ]; then
        log "Desktop menu: Refresh added (icons flash when refreshed)"
    else
        log "WARNING: Refresh was NOT added to the desktop right-click menu (see the build log)"
    fi
    if [ -f "$SAF/usr/share/tackintosh/shakecursor.patched" ]; then
        log "Shake cursor: big pointer shortened by 1 second"
    else
        log "WARNING: shake cursor timing was NOT changed (see the build log)"
    fi
    if [ -f "$SAF/usr/share/plasma/plasmoids/org.tackintosh.tackmenu/metadata.json" ]; then
        log "Logo menu: shut down / restart menu is in the ISO"
    else
        log "WARNING: logo menu (shut down / restart) is NOT in the ISO"
    fi
fi

# Check that the installer made it into the ISO.
AF="/tmp/archiso-work/x86_64/airootfs"
if [ -x "$AF/usr/bin/calamares" ] && [ -f "$AF/usr/share/tackintosh/calamares/settings.conf" ]; then
    log "Installer: calamares is in the ISO"
    if [ -x "$AF/usr/local/bin/tackintosh-installer" ]; then
        log "Installer launcher: executable"
    else
        echo "[tackintosh] WARNING: installer launcher is NOT executable in the ISO" | tee -a "$REPORT"
    fi
    if grep -q 'initramfs' "$AF/usr/share/tackintosh/calamares/settings.conf"; then
        echo "[tackintosh] WARNING: stale initramfs module reference found in Tackintosh settings" | tee -a "$REPORT"
    else
        log "Installer settings: no stale initramfs module reference"
    fi
    if ! cmp -s "$REPO/installer/calamares/settings.conf" "$AF/usr/share/tackintosh/calamares/settings.conf"; then
        echo "[tackintosh] WARNING: ISO installer settings differ from repository source" | tee -a "$REPORT"
    else
        log "Installer settings: repository configuration verified in ISO"
    fi
else
    echo "[tackintosh] WARNING: no installer in this ISO (live-only image)" | tee -a "$REPORT"
fi

chmod -R a+rX "$OUT"
log "Done:"
ls -lh "$OUT"/*.iso | tee -a "$REPORT"
