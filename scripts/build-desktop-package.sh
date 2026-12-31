#!/usr/bin/env bash
# Builds the tackintosh-desktop package: everything tackintosh adds to the system (theme,
# WhiteSur, Launchpad, logo menu, wallpapers, logo, settings for new users, small fixes and
# their pacman hooks), so installed computers get these changes through Software Update.
#
# What goes in is worked out, not listed by hand: it is every file scripts/prepare.sh adds to
# Arch's live-ISO profile, minus the parts that only belong to the live USB (live user, installer,
# autologin, hostname, services). Runs inside the Arch build container.
#
# Two ways to run it:
#   build-desktop-package.sh <out-dir>                               runs prepare.sh itself (update workflow)
#   build-desktop-package.sh <out-dir> <profile-dir> <releng-list>   uses the ISO build's profile; then the
#                                                                    packaged files are taken OUT of the
#                                                                    profile, because the package brings them
set -euo pipefail

OUT="${1:?usage: build-desktop-package.sh <out-dir> [<profile-dir> <releng-file-list>]}"
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
H=/home/builder
WORK=/tmp/tackintosh-desktop
mkdir -p "$OUT"
git config --global --add safe.directory "$REPO" 2>/dev/null || true
say() { echo "[tackintosh-desktop] $*"; }

if [ -n "${2:-}" ]; then
    PROFILE="$2"; LIST="$3"; MODE=iso
else
    MODE=standalone
    pacman -Syu --noconfirm --needed archiso git sassc glib2 gtk3 libxml2 imagemagick which sudo base-devel python >/dev/null
    pacman -S --noconfirm --needed glib2-devel >/dev/null 2>&1 || true
    id builder >/dev/null 2>&1 || useradd -m builder
    printf 'builder ALL=(ALL) NOPASSWD: ALL\n' > /etc/sudoers.d/builder
    chmod 440 /etc/sudoers.d/builder
    PROFILE=/tmp/tackintosh-profile
    rm -rf "$PROFILE"
    cp -r /usr/share/archiso/configs/releng "$PROFILE"
    LIST=/tmp/tackintosh-releng.list
    (cd "$PROFILE/airootfs" && find . -mindepth 1 \( -type f -o -type l \) | sed 's|^\./||' | sort) > "$LIST"
    mkdir -p "$OUT/logs"
    REPORT="$OUT/desktop-package-report.txt" LOGDIR="$OUT/logs" \
        bash "$REPO/scripts/prepare.sh" "$PROFILE"
fi
AIR="$PROFILE/airootfs"
[ -d "$AIR/usr/share/plasma" ] || { say "prepare.sh did not run - nothing to package"; exit 1; }

# ---- 1. which files are tackintosh's
rm -rf "$WORK"; mkdir -p "$WORK/stage"
(cd "$AIR" && find . -mindepth 1 \( -type f -o -type l \) | sed 's|^\./||' | sort) > "$WORK/all.list"
sort "$LIST" > "$WORK/releng.list"
# Live-USB-only parts. They stay in the ISO and are never part of updates:
#   hostname, language and login settings (the installer writes them for the real system),
#   services and the live user, the installer and its files.
comm -23 "$WORK/all.list" "$WORK/releng.list" | grep -vE \
    -e '^etc/(hostname|locale\.gen|locale\.conf|pacman\.conf|passwd|group|shadow|gshadow)$' \
    -e '^etc/(sddm\.conf\.d|systemd|sudoers\.d|pacman\.d/mirrorlist)(/|$)' \
    -e '^root/' \
    -e '^usr/local/bin/tackintosh-(create-liveuser|installer|post-install|firstboot)$' \
    -e '^usr/share/tackintosh/calamares/' \
    -e '^usr/local/bin/tackintosh-hide-stock    -e '^usr/share/applications/tackintosh-installer\.desktop$' \
    > "$WORK/files.list" || true
n="$(wc -l < "$WORK/files.list")"
[ "$n" -gt 100 ] || { say "only $n files found - something went wrong, not packaging"; exit 1; }
tar -C "$AIR" -cf - -T "$WORK/files.list" | tar -C "$WORK/stage" -xf -
chmod 755 "$WORK/stage/usr/local/bin/"* 2>/dev/null || true
# The task-manager shortcut (Ctrl+Shift+Esc) is only added when Mission Center is in the ISO;
# installed computers have it, so new users always get the shortcut.
KGS="$WORK/stage/etc/skel/.config/kglobalshortcutsrc"
if [ -f "$KGS" ] && ! grep -q 'io.missioncenter.MissionCenter.desktop' "$KGS"; then
    printf '\n[services][io.missioncenter.MissionCenter.desktop]\n_launch=Ctrl+Shift+Esc\n' >> "$KGS"
fi
say "$n files from the build"

# ---- 2. default settings for "apply new defaults" (light and dark), plus the starting point
#         for new users (so a brand-new user is never asked about defaults they already have)
D="$WORK/stage/usr/share/tackintosh/defaults"
mkdir -p "$D/light" "$D/dark"
cp -a "$WORK/stage/etc/skel/." "$D/light/"
DARKROOT="$WORK/dark-root"
rm -rf "$DARKROOT"; mkdir -p "$DARKROOT/etc"; ln -s "$AIR/usr" "$DARKROOT/usr"
# The variables set inside are read by prepare.sh, which is sourced there.
# shellcheck disable=SC2034
(
    set +eu
    source "$REPO/scripts/prepare.sh"
    PROFILE="$WORK/fake-profile"; AIR="$DARKROOT"; VARIANT=dark; KVANTUM_AVAILABLE=1
    REPORT=/dev/null; LOGDIR="$WORK/logs"; mkdir -p "$LOGDIR"
    step_config >/dev/null 2>&1
) || true
if [ -d "$DARKROOT/etc/skel" ]; then
    cp -a "$DARKROOT/etc/skel/." "$D/dark/"
    KGS="$D/dark/.config/kglobalshortcutsrc"
    if [ -f "$KGS" ] && ! grep -q 'io.missioncenter.MissionCenter.desktop' "$KGS"; then
        printf '\n[services][io.missioncenter.MissionCenter.desktop]\n_launch=Ctrl+Shift+Esc\n' >> "$KGS"
    fi
else
    say "WARNING: could not make the dark defaults - dark-theme users won't be offered new defaults"
fi
sed -n 's/^SCALE=//p' "$REPO/assets/tackintosh-default-scale.sh" | head -n1 > "$D/scale"

# ---- 3. the package
n="$(git -C "$REPO" rev-list --count HEAD -- assets launchpad controlcenter tackmenu dockseparator dockfinder dockdownloads desktop-package VERSION scripts/prepare.sh scripts/prepare.d scripts/pins.env scripts/build-desktop-package.sh 2>/dev/null || echo 0)"
VER="1.0.${n:-0}"
echo "$VER" > "$D/version"
# The version people see in About This tackintosh. Raise it in the VERSION file for each release.
cp "$REPO/VERSION" "$WORK/stage/usr/share/tackintosh/release"
# New users start out "up to date" with these defaults.
U="$WORK/stage/etc/skel/.local/share/tackintosh/defaults"
mkdir -p "$U/baseline"
cp -a "$D/light/." "$U/baseline/"
echo "$VER" > "$U/applied-version"
# New accounts already get a tackintosh splash screen (/etc/skel/.config/ksplashrc), so they are never
# asked about it. Keep this number the same as OFFER_VERSION in desktop-package/tackintosh-splash.
mkdir -p "$WORK/stage/etc/skel/.local/share/tackintosh/splash"
echo 1 > "$WORK/stage/etc/skel/.local/share/tackintosh/splash/offered"
cp "$D/scale" "$U/baseline-scale"
LJS="$WORK/stage/usr/share/plasma/shells/org.kde.plasma.desktop/contents/layout.js"
[ -f "$LJS" ] && cp "$LJS" "$U/baseline-layout.js"

B="$H/pkg-tackintosh-desktop"
rm -rf "$B"; cp -a "$REPO/desktop-package" "$B"
sed -i -E -e "s|^pkgver=.*|pkgver=$VER|" -e "s|^_stage=.*|_stage='$WORK/stage'|" "$B/PKGBUILD"
chown -R builder:builder "$B" "$WORK"
runuser -u builder -- env HOME="$H" bash -c "cd '$B' && makepkg -d -f --noconfirm" >/dev/null
cp "$B"/tackintosh-desktop-*.pkg.tar.zst "$OUT/"
say "built tackintosh-desktop $VER"

# ---- 4. ISO build: the package brings these files now, so take them out of the profile
#         (mkarchiso stops with "conflicting files" otherwise).
if [ "$MODE" = iso ]; then
    (cd "$AIR" && xargs -d '\n' rm -f < "$WORK/files.list")
    while IFS= read -r f; do
        case "$f" in usr/local/bin/*)
            sed -i "\|\[\"/$f\"\]|d" "$PROFILE/profiledef.sh" ;;
        esac
    done < "$WORK/files.list"
    say "moved $(wc -l < "$WORK/files.list") files from the ISO profile into the package"
fi
 \
    -e '^usr/local/bin/tackintosh-iso-test-log    -e '^usr/share/applications/tackintosh-installer\.desktop$' \
    > "$WORK/files.list" || true
n="$(wc -l < "$WORK/files.list")"
[ "$n" -gt 100 ] || { say "only $n files found - something went wrong, not packaging"; exit 1; }
tar -C "$AIR" -cf - -T "$WORK/files.list" | tar -C "$WORK/stage" -xf -
chmod 755 "$WORK/stage/usr/local/bin/"* 2>/dev/null || true
# The task-manager shortcut (Ctrl+Shift+Esc) is only added when Mission Center is in the ISO;
# installed computers have it, so new users always get the shortcut.
KGS="$WORK/stage/etc/skel/.config/kglobalshortcutsrc"
if [ -f "$KGS" ] && ! grep -q 'io.missioncenter.MissionCenter.desktop' "$KGS"; then
    printf '\n[services][io.missioncenter.MissionCenter.desktop]\n_launch=Ctrl+Shift+Esc\n' >> "$KGS"
fi
say "$n files from the build"

# ---- 2. default settings for "apply new defaults" (light and dark), plus the starting point
#         for new users (so a brand-new user is never asked about defaults they already have)
D="$WORK/stage/usr/share/tackintosh/defaults"
mkdir -p "$D/light" "$D/dark"
cp -a "$WORK/stage/etc/skel/." "$D/light/"
DARKROOT="$WORK/dark-root"
rm -rf "$DARKROOT"; mkdir -p "$DARKROOT/etc"; ln -s "$AIR/usr" "$DARKROOT/usr"
# The variables set inside are read by prepare.sh, which is sourced there.
# shellcheck disable=SC2034
(
    set +eu
    source "$REPO/scripts/prepare.sh"
    PROFILE="$WORK/fake-profile"; AIR="$DARKROOT"; VARIANT=dark; KVANTUM_AVAILABLE=1
    REPORT=/dev/null; LOGDIR="$WORK/logs"; mkdir -p "$LOGDIR"
    step_config >/dev/null 2>&1
) || true
if [ -d "$DARKROOT/etc/skel" ]; then
    cp -a "$DARKROOT/etc/skel/." "$D/dark/"
    KGS="$D/dark/.config/kglobalshortcutsrc"
    if [ -f "$KGS" ] && ! grep -q 'io.missioncenter.MissionCenter.desktop' "$KGS"; then
        printf '\n[services][io.missioncenter.MissionCenter.desktop]\n_launch=Ctrl+Shift+Esc\n' >> "$KGS"
    fi
else
    say "WARNING: could not make the dark defaults - dark-theme users won't be offered new defaults"
fi
sed -n 's/^SCALE=//p' "$REPO/assets/tackintosh-default-scale.sh" | head -n1 > "$D/scale"

# ---- 3. the package
n="$(git -C "$REPO" rev-list --count HEAD -- assets launchpad controlcenter tackmenu dockseparator dockfinder dockdownloads desktop-package VERSION scripts/prepare.sh scripts/prepare.d scripts/pins.env scripts/build-desktop-package.sh 2>/dev/null || echo 0)"
VER="1.0.${n:-0}"
echo "$VER" > "$D/version"
# The version people see in About This tackintosh. Raise it in the VERSION file for each release.
cp "$REPO/VERSION" "$WORK/stage/usr/share/tackintosh/release"
# New users start out "up to date" with these defaults.
U="$WORK/stage/etc/skel/.local/share/tackintosh/defaults"
mkdir -p "$U/baseline"
cp -a "$D/light/." "$U/baseline/"
echo "$VER" > "$U/applied-version"
# New accounts already get a tackintosh splash screen (/etc/skel/.config/ksplashrc), so they are never
# asked about it. Keep this number the same as OFFER_VERSION in desktop-package/tackintosh-splash.
mkdir -p "$WORK/stage/etc/skel/.local/share/tackintosh/splash"
echo 1 > "$WORK/stage/etc/skel/.local/share/tackintosh/splash/offered"
cp "$D/scale" "$U/baseline-scale"
LJS="$WORK/stage/usr/share/plasma/shells/org.kde.plasma.desktop/contents/layout.js"
[ -f "$LJS" ] && cp "$LJS" "$U/baseline-layout.js"

B="$H/pkg-tackintosh-desktop"
rm -rf "$B"; cp -a "$REPO/desktop-package" "$B"
sed -i -E -e "s|^pkgver=.*|pkgver=$VER|" -e "s|^_stage=.*|_stage='$WORK/stage'|" "$B/PKGBUILD"
chown -R builder:builder "$B" "$WORK"
runuser -u builder -- env HOME="$H" bash -c "cd '$B' && makepkg -d -f --noconfirm" >/dev/null
cp "$B"/tackintosh-desktop-*.pkg.tar.zst "$OUT/"
say "built tackintosh-desktop $VER"

# ---- 4. ISO build: the package brings these files now, so take them out of the profile
#         (mkarchiso stops with "conflicting files" otherwise).
if [ "$MODE" = iso ]; then
    (cd "$AIR" && xargs -d '\n' rm -f < "$WORK/files.list")
    while IFS= read -r f; do
        case "$f" in usr/local/bin/*)
            sed -i "\|\[\"/$f\"\]|d" "$PROFILE/profiledef.sh" ;;
        esac
    done < "$WORK/files.list"
    say "moved $(wc -l < "$WORK/files.list") files from the ISO profile into the package"
fi
 \
    -e '^usr/lib/systemd/system/tackintosh-iso-test-log\.service    -e '^usr/share/applications/tackintosh-installer\.desktop$' \
    > "$WORK/files.list" || true
n="$(wc -l < "$WORK/files.list")"
[ "$n" -gt 100 ] || { say "only $n files found - something went wrong, not packaging"; exit 1; }
tar -C "$AIR" -cf - -T "$WORK/files.list" | tar -C "$WORK/stage" -xf -
chmod 755 "$WORK/stage/usr/local/bin/"* 2>/dev/null || true
# The task-manager shortcut (Ctrl+Shift+Esc) is only added when Mission Center is in the ISO;
# installed computers have it, so new users always get the shortcut.
KGS="$WORK/stage/etc/skel/.config/kglobalshortcutsrc"
if [ -f "$KGS" ] && ! grep -q 'io.missioncenter.MissionCenter.desktop' "$KGS"; then
    printf '\n[services][io.missioncenter.MissionCenter.desktop]\n_launch=Ctrl+Shift+Esc\n' >> "$KGS"
fi
say "$n files from the build"

# ---- 2. default settings for "apply new defaults" (light and dark), plus the starting point
#         for new users (so a brand-new user is never asked about defaults they already have)
D="$WORK/stage/usr/share/tackintosh/defaults"
mkdir -p "$D/light" "$D/dark"
cp -a "$WORK/stage/etc/skel/." "$D/light/"
DARKROOT="$WORK/dark-root"
rm -rf "$DARKROOT"; mkdir -p "$DARKROOT/etc"; ln -s "$AIR/usr" "$DARKROOT/usr"
# The variables set inside are read by prepare.sh, which is sourced there.
# shellcheck disable=SC2034
(
    set +eu
    source "$REPO/scripts/prepare.sh"
    PROFILE="$WORK/fake-profile"; AIR="$DARKROOT"; VARIANT=dark; KVANTUM_AVAILABLE=1
    REPORT=/dev/null; LOGDIR="$WORK/logs"; mkdir -p "$LOGDIR"
    step_config >/dev/null 2>&1
) || true
if [ -d "$DARKROOT/etc/skel" ]; then
    cp -a "$DARKROOT/etc/skel/." "$D/dark/"
    KGS="$D/dark/.config/kglobalshortcutsrc"
    if [ -f "$KGS" ] && ! grep -q 'io.missioncenter.MissionCenter.desktop' "$KGS"; then
        printf '\n[services][io.missioncenter.MissionCenter.desktop]\n_launch=Ctrl+Shift+Esc\n' >> "$KGS"
    fi
else
    say "WARNING: could not make the dark defaults - dark-theme users won't be offered new defaults"
fi
sed -n 's/^SCALE=//p' "$REPO/assets/tackintosh-default-scale.sh" | head -n1 > "$D/scale"

# ---- 3. the package
n="$(git -C "$REPO" rev-list --count HEAD -- assets launchpad controlcenter tackmenu dockseparator dockfinder dockdownloads desktop-package VERSION scripts/prepare.sh scripts/prepare.d scripts/pins.env scripts/build-desktop-package.sh 2>/dev/null || echo 0)"
VER="1.0.${n:-0}"
echo "$VER" > "$D/version"
# The version people see in About This tackintosh. Raise it in the VERSION file for each release.
cp "$REPO/VERSION" "$WORK/stage/usr/share/tackintosh/release"
# New users start out "up to date" with these defaults.
U="$WORK/stage/etc/skel/.local/share/tackintosh/defaults"
mkdir -p "$U/baseline"
cp -a "$D/light/." "$U/baseline/"
echo "$VER" > "$U/applied-version"
# New accounts already get a tackintosh splash screen (/etc/skel/.config/ksplashrc), so they are never
# asked about it. Keep this number the same as OFFER_VERSION in desktop-package/tackintosh-splash.
mkdir -p "$WORK/stage/etc/skel/.local/share/tackintosh/splash"
echo 1 > "$WORK/stage/etc/skel/.local/share/tackintosh/splash/offered"
cp "$D/scale" "$U/baseline-scale"
LJS="$WORK/stage/usr/share/plasma/shells/org.kde.plasma.desktop/contents/layout.js"
[ -f "$LJS" ] && cp "$LJS" "$U/baseline-layout.js"

B="$H/pkg-tackintosh-desktop"
rm -rf "$B"; cp -a "$REPO/desktop-package" "$B"
sed -i -E -e "s|^pkgver=.*|pkgver=$VER|" -e "s|^_stage=.*|_stage='$WORK/stage'|" "$B/PKGBUILD"
chown -R builder:builder "$B" "$WORK"
runuser -u builder -- env HOME="$H" bash -c "cd '$B' && makepkg -d -f --noconfirm" >/dev/null
cp "$B"/tackintosh-desktop-*.pkg.tar.zst "$OUT/"
say "built tackintosh-desktop $VER"

# ---- 4. ISO build: the package brings these files now, so take them out of the profile
#         (mkarchiso stops with "conflicting files" otherwise).
if [ "$MODE" = iso ]; then
    (cd "$AIR" && xargs -d '\n' rm -f < "$WORK/files.list")
    while IFS= read -r f; do
        case "$f" in usr/local/bin/*)
            sed -i "\|\[\"/$f\"\]|d" "$PROFILE/profiledef.sh" ;;
        esac
    done < "$WORK/files.list"
    say "moved $(wc -l < "$WORK/files.list") files from the ISO profile into the package"
fi
 \
    -e '^etc/pacman\.d/hooks/50-tackintosh-hide-stock\.hook    -e '^usr/share/applications/tackintosh-installer\.desktop$' \
    > "$WORK/files.list" || true
n="$(wc -l < "$WORK/files.list")"
[ "$n" -gt 100 ] || { say "only $n files found - something went wrong, not packaging"; exit 1; }
tar -C "$AIR" -cf - -T "$WORK/files.list" | tar -C "$WORK/stage" -xf -
chmod 755 "$WORK/stage/usr/local/bin/"* 2>/dev/null || true
# The task-manager shortcut (Ctrl+Shift+Esc) is only added when Mission Center is in the ISO;
# installed computers have it, so new users always get the shortcut.
KGS="$WORK/stage/etc/skel/.config/kglobalshortcutsrc"
if [ -f "$KGS" ] && ! grep -q 'io.missioncenter.MissionCenter.desktop' "$KGS"; then
    printf '\n[services][io.missioncenter.MissionCenter.desktop]\n_launch=Ctrl+Shift+Esc\n' >> "$KGS"
fi
say "$n files from the build"

# ---- 2. default settings for "apply new defaults" (light and dark), plus the starting point
#         for new users (so a brand-new user is never asked about defaults they already have)
D="$WORK/stage/usr/share/tackintosh/defaults"
mkdir -p "$D/light" "$D/dark"
cp -a "$WORK/stage/etc/skel/." "$D/light/"
DARKROOT="$WORK/dark-root"
rm -rf "$DARKROOT"; mkdir -p "$DARKROOT/etc"; ln -s "$AIR/usr" "$DARKROOT/usr"
# The variables set inside are read by prepare.sh, which is sourced there.
# shellcheck disable=SC2034
(
    set +eu
    source "$REPO/scripts/prepare.sh"
    PROFILE="$WORK/fake-profile"; AIR="$DARKROOT"; VARIANT=dark; KVANTUM_AVAILABLE=1
    REPORT=/dev/null; LOGDIR="$WORK/logs"; mkdir -p "$LOGDIR"
    step_config >/dev/null 2>&1
) || true
if [ -d "$DARKROOT/etc/skel" ]; then
    cp -a "$DARKROOT/etc/skel/." "$D/dark/"
    KGS="$D/dark/.config/kglobalshortcutsrc"
    if [ -f "$KGS" ] && ! grep -q 'io.missioncenter.MissionCenter.desktop' "$KGS"; then
        printf '\n[services][io.missioncenter.MissionCenter.desktop]\n_launch=Ctrl+Shift+Esc\n' >> "$KGS"
    fi
else
    say "WARNING: could not make the dark defaults - dark-theme users won't be offered new defaults"
fi
sed -n 's/^SCALE=//p' "$REPO/assets/tackintosh-default-scale.sh" | head -n1 > "$D/scale"

# ---- 3. the package
n="$(git -C "$REPO" rev-list --count HEAD -- assets launchpad controlcenter tackmenu dockseparator dockfinder dockdownloads desktop-package VERSION scripts/prepare.sh scripts/prepare.d scripts/pins.env scripts/build-desktop-package.sh 2>/dev/null || echo 0)"
VER="1.0.${n:-0}"
echo "$VER" > "$D/version"
# The version people see in About This tackintosh. Raise it in the VERSION file for each release.
cp "$REPO/VERSION" "$WORK/stage/usr/share/tackintosh/release"
# New users start out "up to date" with these defaults.
U="$WORK/stage/etc/skel/.local/share/tackintosh/defaults"
mkdir -p "$U/baseline"
cp -a "$D/light/." "$U/baseline/"
echo "$VER" > "$U/applied-version"
# New accounts already get a tackintosh splash screen (/etc/skel/.config/ksplashrc), so they are never
# asked about it. Keep this number the same as OFFER_VERSION in desktop-package/tackintosh-splash.
mkdir -p "$WORK/stage/etc/skel/.local/share/tackintosh/splash"
echo 1 > "$WORK/stage/etc/skel/.local/share/tackintosh/splash/offered"
cp "$D/scale" "$U/baseline-scale"
LJS="$WORK/stage/usr/share/plasma/shells/org.kde.plasma.desktop/contents/layout.js"
[ -f "$LJS" ] && cp "$LJS" "$U/baseline-layout.js"

B="$H/pkg-tackintosh-desktop"
rm -rf "$B"; cp -a "$REPO/desktop-package" "$B"
sed -i -E -e "s|^pkgver=.*|pkgver=$VER|" -e "s|^_stage=.*|_stage='$WORK/stage'|" "$B/PKGBUILD"
chown -R builder:builder "$B" "$WORK"
runuser -u builder -- env HOME="$H" bash -c "cd '$B' && makepkg -d -f --noconfirm" >/dev/null
cp "$B"/tackintosh-desktop-*.pkg.tar.zst "$OUT/"
say "built tackintosh-desktop $VER"

# ---- 4. ISO build: the package brings these files now, so take them out of the profile
#         (mkarchiso stops with "conflicting files" otherwise).
if [ "$MODE" = iso ]; then
    (cd "$AIR" && xargs -d '\n' rm -f < "$WORK/files.list")
    while IFS= read -r f; do
        case "$f" in usr/local/bin/*)
            sed -i "\|\[\"/$f\"\]|d" "$PROFILE/profiledef.sh" ;;
        esac
    done < "$WORK/files.list"
    say "moved $(wc -l < "$WORK/files.list") files from the ISO profile into the package"
fi
 \
    -e '^usr/share/applications/tackintosh-installer\.desktop$' \
    > "$WORK/files.list" || true
n="$(wc -l < "$WORK/files.list")"
[ "$n" -gt 100 ] || { say "only $n files found - something went wrong, not packaging"; exit 1; }
tar -C "$AIR" -cf - -T "$WORK/files.list" | tar -C "$WORK/stage" -xf -
chmod 755 "$WORK/stage/usr/local/bin/"* 2>/dev/null || true
# The task-manager shortcut (Ctrl+Shift+Esc) is only added when Mission Center is in the ISO;
# installed computers have it, so new users always get the shortcut.
KGS="$WORK/stage/etc/skel/.config/kglobalshortcutsrc"
if [ -f "$KGS" ] && ! grep -q 'io.missioncenter.MissionCenter.desktop' "$KGS"; then
    printf '\n[services][io.missioncenter.MissionCenter.desktop]\n_launch=Ctrl+Shift+Esc\n' >> "$KGS"
fi
say "$n files from the build"

# ---- 2. default settings for "apply new defaults" (light and dark), plus the starting point
#         for new users (so a brand-new user is never asked about defaults they already have)
D="$WORK/stage/usr/share/tackintosh/defaults"
mkdir -p "$D/light" "$D/dark"
cp -a "$WORK/stage/etc/skel/." "$D/light/"
DARKROOT="$WORK/dark-root"
rm -rf "$DARKROOT"; mkdir -p "$DARKROOT/etc"; ln -s "$AIR/usr" "$DARKROOT/usr"
# The variables set inside are read by prepare.sh, which is sourced there.
# shellcheck disable=SC2034
(
    set +eu
    source "$REPO/scripts/prepare.sh"
    PROFILE="$WORK/fake-profile"; AIR="$DARKROOT"; VARIANT=dark; KVANTUM_AVAILABLE=1
    REPORT=/dev/null; LOGDIR="$WORK/logs"; mkdir -p "$LOGDIR"
    step_config >/dev/null 2>&1
) || true
if [ -d "$DARKROOT/etc/skel" ]; then
    cp -a "$DARKROOT/etc/skel/." "$D/dark/"
    KGS="$D/dark/.config/kglobalshortcutsrc"
    if [ -f "$KGS" ] && ! grep -q 'io.missioncenter.MissionCenter.desktop' "$KGS"; then
        printf '\n[services][io.missioncenter.MissionCenter.desktop]\n_launch=Ctrl+Shift+Esc\n' >> "$KGS"
    fi
else
    say "WARNING: could not make the dark defaults - dark-theme users won't be offered new defaults"
fi
sed -n 's/^SCALE=//p' "$REPO/assets/tackintosh-default-scale.sh" | head -n1 > "$D/scale"

# ---- 3. the package
n="$(git -C "$REPO" rev-list --count HEAD -- assets launchpad controlcenter tackmenu dockseparator dockfinder dockdownloads desktop-package VERSION scripts/prepare.sh scripts/prepare.d scripts/pins.env scripts/build-desktop-package.sh 2>/dev/null || echo 0)"
VER="1.0.${n:-0}"
echo "$VER" > "$D/version"
# The version people see in About This tackintosh. Raise it in the VERSION file for each release.
cp "$REPO/VERSION" "$WORK/stage/usr/share/tackintosh/release"
# New users start out "up to date" with these defaults.
U="$WORK/stage/etc/skel/.local/share/tackintosh/defaults"
mkdir -p "$U/baseline"
cp -a "$D/light/." "$U/baseline/"
echo "$VER" > "$U/applied-version"
# New accounts already get a tackintosh splash screen (/etc/skel/.config/ksplashrc), so they are never
# asked about it. Keep this number the same as OFFER_VERSION in desktop-package/tackintosh-splash.
mkdir -p "$WORK/stage/etc/skel/.local/share/tackintosh/splash"
echo 1 > "$WORK/stage/etc/skel/.local/share/tackintosh/splash/offered"
cp "$D/scale" "$U/baseline-scale"
LJS="$WORK/stage/usr/share/plasma/shells/org.kde.plasma.desktop/contents/layout.js"
[ -f "$LJS" ] && cp "$LJS" "$U/baseline-layout.js"

B="$H/pkg-tackintosh-desktop"
rm -rf "$B"; cp -a "$REPO/desktop-package" "$B"
sed -i -E -e "s|^pkgver=.*|pkgver=$VER|" -e "s|^_stage=.*|_stage='$WORK/stage'|" "$B/PKGBUILD"
chown -R builder:builder "$B" "$WORK"
runuser -u builder -- env HOME="$H" bash -c "cd '$B' && makepkg -d -f --noconfirm" >/dev/null
cp "$B"/tackintosh-desktop-*.pkg.tar.zst "$OUT/"
say "built tackintosh-desktop $VER"

# ---- 4. ISO build: the package brings these files now, so take them out of the profile
#         (mkarchiso stops with "conflicting files" otherwise).
if [ "$MODE" = iso ]; then
    (cd "$AIR" && xargs -d '\n' rm -f < "$WORK/files.list")
    while IFS= read -r f; do
        case "$f" in usr/local/bin/*)
            sed -i "\|\[\"/$f\"\]|d" "$PROFILE/profiledef.sh" ;;
        esac
    done < "$WORK/files.list"
    say "moved $(wc -l < "$WORK/files.list") files from the ISO profile into the package"
fi
