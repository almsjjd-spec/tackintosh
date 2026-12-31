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
# On current Arch the glib-compile-resources tool lives in glib2-devel. The GTK theme installer
# needs it and silently gave up without it, so GTK apps got no WhiteSur look.
pacman -S --noconfirm --needed glib2-devel || true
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

# ---- Calamares is the only slow external package kept in the build cache.
# Its cache entry is valid only for the exact pinned AUR commit and exact package checksum.
source "$REPO/scripts/pins.env"
PKGCACHE="$REPO/pkgcache"
LOCAL="$REPO/build/localrepo"
CACHE_MANIFEST="$PKGCACHE/manifest"
mkdir -p "$PKGCACHE" "$OUT/logs" "$LOCAL"
rm -f "$PKGCACHE/fresh-build"

expected_source_commit() {
    case "$1" in
        calamares) printf '%s' "$CALAMARES_COMMIT" ;;
        *) return 1 ;;
    esac
}

cached_ok() {
    local name="$1" f entry cached_name cached_commit cached_version cached_sha
    local expected_commit package_info missing=""
    local files=()

    if [ "${FORCE_REBUILD:-0}" = "1" ]; then
        echo "a fresh build was requested"
        return 1
    fi
    expected_commit="$(expected_source_commit "$name")"
    shopt -s nullglob
    files=( "$PKGCACHE/$name"-[0-9]*.pkg.tar.* )
    shopt -u nullglob
    if [ "${#files[@]}" -ne 1 ] || [ ! -f "$CACHE_MANIFEST" ]; then
        echo "no single package with a source manifest is cached"
        return 1
    fi
    f="${files[0]}"
    entry="$(awk -v n="$name" '$1 == n { print; exit }' "$CACHE_MANIFEST")"
    if [ -z "$entry" ]; then
        echo "the cache has no source record"
        return 1
    fi
    read -r cached_name cached_commit cached_version cached_sha <<< "$entry"
    if [ "$cached_commit" != "$expected_commit" ]; then
        echo "the cached package was built from a different AUR commit"
        return 1
    fi
    if ! printf '%s  %s\n' "$cached_sha" "$f" | sha256sum -c --status; then
        echo "the cached package checksum does not match its manifest"
        return 1
    fi
    package_info="$(pacman -Qp "$f" 2>/dev/null || true)"
    if [ "$package_info" != "$name $cached_version" ]; then
        echo "the cached package metadata does not match its manifest"
        return 1
    fi
    if ! pacman -U --noconfirm --needed "$f" >"$OUT/logs/cache-$name.log" 2>&1; then
        echo "the saved copy no longer installs on the current Arch"
        return 1
    fi
    while IFS= read -r p; do
        [ -f "$p" ] && [ ! -L "$p" ] || continue
        head -c 4 "$p" 2>/dev/null | grep -q 'ELF' || continue
        if ldd "$p" 2>/dev/null | grep -q 'not found'; then missing="$p"; break; fi
    done < <(pacman -Qlq "$name" 2>/dev/null)
    if [ -n "$missing" ]; then
        echo "the saved copy needs a library that Arch has since changed ($missing)"
        return 1
    fi
    log "Calamares cache: verified $cached_version from pinned AUR commit $cached_commit"
    return 0
}

save_to_cache() {
    local name="$1" f version sha tmp
    local files=()
    shopt -s nullglob
    files=( "$LOCAL/$name"-[0-9]*.pkg.tar.* )
    shopt -u nullglob
    if [ "${#files[@]}" -ne 1 ]; then
        echo "[tackintosh] ERROR: expected exactly one $name package, found ${#files[@]}" | tee -a "$REPORT"
        return 1
    fi
    f="${files[0]}"
    version="$(pacman -Qp "$f" | awk '{print $2}')"
    sha="$(sha256sum "$f" | awk '{print $1}')"
    rm -f "$PKGCACHE/$name"-[0-9]*.pkg.tar.*
    cp "$f" "$PKGCACHE/"
    tmp="$CACHE_MANIFEST.tmp"
    if [ -f "$CACHE_MANIFEST" ]; then
        awk -v n="$name" '$1 != n' "$CACHE_MANIFEST" > "$tmp"
    else
        : > "$tmp"
    fi
    printf '%s %s %s %s\n' "$name" "$(expected_source_commit "$name")" "$version" "$sha" >> "$tmp"
    mv "$tmp" "$CACHE_MANIFEST"
    touch "$PKGCACHE/fresh-build"
    log "Saved Calamares $version with source commit and SHA-256 recorded"
}

if reason="$(cached_ok calamares)"; then
    cp "$PKGCACHE"/calamares-[0-9]*.pkg.tar.* "$LOCAL/"
    log "Installer (Calamares): using verified cached package ($(basename "$(ls "$LOCAL"/calamares-[0-9]*.pkg.tar.* | head -n1)"))"
else
    log "Installer (Calamares): rebuilding from pinned AUR source ($reason)"
    if bash "$REPO/scripts/build-calamares.sh" "$LOCAL" > "$OUT/logs/calamares-build.log" 2>&1; then
        log "Installer package built"
        save_to_cache calamares
    else
        {
            echo "[tackintosh] ERROR: the installer could not be built. Last 40 lines of its log:"
            tail -n 40 "$OUT/logs/calamares-build.log"
        } | tee -a "$REPORT"
        exit 1
    fi
fi

# Mission Center is in Arch's official repositories. Do not build or cache the obsolete AUR copy.
log "Mission Center: using the official Arch repository package"
# tackintosh's own packages (Software Update). Small and quick, so built fresh every time.
log "tackintosh packages (Software Update): building them"
if bash "$REPO/scripts/build-tackintosh-packages.sh" "$LOCAL" "${TACK_GITHUB_REPO:-almsjjd-spec/tackintosh}" \
        > "$OUT/logs/tackintosh-packages.log" 2>&1; then
    log "tackintosh packages built: $(cd "$LOCAL" && ls tackintosh-*.pkg.tar.* | tr '\n' ' ')"
else
    {
        echo "[tackintosh] ERROR: tackintosh's own packages could not be built. Last 30 lines of the log:"
        tail -n 30 "$OUT/logs/tackintosh-packages.log"
    } | tee -a "$REPORT"
    exit 1
fi

# One package list for the ISO build (the build scripts make it too, but not when both copies came from the saved ones).
if ls "$LOCAL"/*.pkg.tar.* >/dev/null 2>&1; then
    rm -f "$LOCAL"/tackintosh-local.db* "$LOCAL"/tackintosh-local.files*
    repo-add "$LOCAL/tackintosh-local.db.tar.gz" "$LOCAL"/*.pkg.tar.* >/dev/null 2>&1 \
        || echo "[tackintosh] WARNING: could not make the local package list" | tee -a "$REPORT"
fi

# Remember which files Arch's live profile brings, so the desktop package below can tell
# tackintosh's own files apart from them.
(cd "$PROFILE/airootfs" && find . -mindepth 1 \( -type f -o -type l \) | sed 's|^\./||' | sort) \
    > "$REPO/build/releng-airootfs.list"

# Capture the exact Mission Center version offered by the Arch repositories used for this ISO.
MISSION_CENTER_REPO_VERSION="$(pacman -Si mission-center 2>/dev/null | awk '$1 == "Version" { print $3; exit }')"
if [ -n "$MISSION_CENTER_REPO_VERSION" ]; then
    log "Mission Center: Arch repository offers $MISSION_CENTER_REPO_VERSION"
else
    log "WARNING: Mission Center is not currently available from the configured Arch repositories"
fi

bash "$REPO/scripts/prepare.sh" "$PROFILE"

# tackintosh-desktop: everything prepare.sh just added (theme, Launchpad, menu, settings, fixes)
# becomes one package, so installed computers get changes to it through Software Update.
# If it can't be built, the files simply stay in the ISO the old way.
log "tackintosh-desktop: packaging the theme, apps and settings"
if bash "$REPO/scripts/build-desktop-package.sh" "$LOCAL" "$PROFILE" "$REPO/build/releng-airootfs.list" \
        > "$OUT/logs/desktop-package.log" 2>&1; then
    log "$(grep -h 'built tackintosh-desktop\|moved ' "$OUT/logs/desktop-package.log" | tr '\n' ' ')"
    rm -f "$LOCAL"/tackintosh-local.db* "$LOCAL"/tackintosh-local.files*
    repo-add "$LOCAL/tackintosh-local.db.tar.gz" "$LOCAL"/*.pkg.tar.* >/dev/null 2>&1 \
        || echo "[tackintosh] WARNING: could not update the local package list" | tee -a "$REPORT"
else
    {
        echo "[tackintosh] ERROR: tackintosh-desktop could not be packaged, so the build stops. Last 30 lines:"
        tail -n 30 "$OUT/logs/desktop-package.log"
    } | tee -a "$REPORT"
    exit 1
fi

# Software Update goes into the ISO. When it is installed, it also adds the [tackintosh]
# repository to the system's pacman.conf, so installed computers can get updates.
if ls "$LOCAL"/tackintosh-update-*.pkg.tar.* >/dev/null 2>&1; then
    if ! grep -q '^\[tackintosh-local\]' "$PROFILE/pacman.conf"; then
        printf '\n[tackintosh-local]\nSigLevel = Optional TrustAll\nServer = file://%s\n' "$LOCAL" >> "$PROFILE/pacman.conf"
    fi
    # Every part of tackintosh that was built (Software Update, boot-order fix, ...) goes in.
    for d in "$REPO"/packages/*/ "$REPO"/desktop-package/; do
        n="$(basename "$d")"
        [ "$n" = desktop-package ] && n=tackintosh-desktop
        # The "tackintosh" package needs all the parts; leave it out if one of them is missing.
        if [ "$n" = tackintosh ] && ! ls "$LOCAL"/tackintosh-desktop-[0-9]*.pkg.tar.* >/dev/null 2>&1; then
            log "Leaving out the tackintosh package (tackintosh-desktop is missing)"
            continue
        fi
        if ls "$LOCAL/$n"-[0-9]*.pkg.tar.* >/dev/null 2>&1; then
            printf '%s\n' "$n" >> "$PROFILE/packages.x86_64"
            log "Adding $n"
        fi
    done
else
    echo "[tackintosh] WARNING: Software Update was not built - this ISO can't update itself" | tee -a "$REPORT"
fi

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

# Verify the exact Mission Center package version present in the finished ISO against the
# Arch repository version observed before profile assembly. A newer repository package is fine.
AF="/tmp/archiso-work/x86_64/airootfs"
MISSION_CENTER_ISO_VERSION="$(pacman --root "$AF" -Q mission-center 2>/dev/null | awk '{print $2}')"
if [ -n "$MISSION_CENTER_REPO_VERSION" ]; then
    if [ -z "$MISSION_CENTER_ISO_VERSION" ]; then
        echo "[tackintosh] ERROR: Mission Center was available from Arch but is missing from the ISO" | tee -a "$REPORT"
        exit 1
    fi
    log "Mission Center: ISO contains $MISSION_CENTER_ISO_VERSION (Arch repository offered $MISSION_CENTER_REPO_VERSION)"
    if [ "$(vercmp "$MISSION_CENTER_ISO_VERSION" "$MISSION_CENTER_REPO_VERSION")" -lt 0 ]; then
        echo "[tackintosh] ERROR: Mission Center in the ISO is older than the Arch repository version observed during the build" | tee -a "$REPORT"
        exit 1
    fi
elif [ -n "$MISSION_CENTER_ISO_VERSION" ]; then
    log "Mission Center: ISO contains $MISSION_CENTER_ISO_VERSION (repository version was unavailable for comparison)"
else
    log "WARNING: Mission Center is absent from the ISO"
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
            case "$n" in
                org.tackintosh.*) echo "[tackintosh] WARNING: tackintosh global theme is missing defaults/layouts (won't work or show in Settings): $n" | tee -a "$REPORT" ;;
                *)                log "  hidden: $n" ;;
            esac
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
    for cs in WhiteSur WhiteSurDark; do
        if [ ! -f "$SAF/usr/share/color-schemes/$cs.colors" ]; then
            echo "[tackintosh] WARNING: color scheme missing from the ISO: $cs.colors" | tee -a "$REPORT"
        fi
    done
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
    if [ -x "$SAF/usr/bin/tackintosh-update" ] && grep -q '^\[tackintosh\]' "$SAF/etc/pacman.conf" 2>/dev/null; then
        log "Software Update: in the ISO, and the [tackintosh] update repository is set up"
    else
        log "WARNING: Software Update or the [tackintosh] repository is missing from the ISO"
    fi
    if [ -d "$SAF/var/lib/pacman/local" ] && ls -d "$SAF"/var/lib/pacman/local/tackintosh-desktop-* >/dev/null 2>&1; then
        log "tackintosh-desktop: installed as a package (theme, menu and settings get updates)"
    else
        log "WARNING: tackintosh-desktop is not installed as a package - theme changes won't arrive as updates"
    fi
    if [ -L "$SAF/etc/systemd/system/multi-user.target.wants/tackintosh-bootorder.service" ]; then
        log "HP fix: tackintosh-bootorder.service is in the ISO and switched on"
    else
        log "WARNING: the HP boot-order fix (tackintosh-bootorder.service) is missing from the ISO"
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
else
    echo "[tackintosh] WARNING: no installer in this ISO (live-only image)" | tee -a "$REPORT"
fi

chmod -R a+rX "$OUT"
log "Done:"
ls -lh "$OUT"/*.iso | tee -a "$REPORT"
