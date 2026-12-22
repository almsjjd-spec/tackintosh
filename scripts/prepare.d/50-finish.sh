# shellcheck shell=bash
# Part of scripts/prepare.sh, which sources this file.

# ---------------------------------------------------------------- panels, login screen, services
step_desktop_and_services() {
    log "Installing panel layout, login screen and services"

    # System Settings > Appearance > Global Theme: only our own two themes are offered,
    # "tackintosh" (light) and "tackintosh Dark". Everything else is removed or hidden.
    local LFD="$AIR/usr/share/plasma/look-and-feel"
    mkdir -p "$LFD"
    find "$LFD" -mindepth 1 -maxdepth 1 ! -name 'org.tackintosh.*' -exec rm -rf {} + 2>/dev/null || true
    make_lookandfeel org.tackintosh.desktop      "tackintosh"      light
    make_lookandfeel org.tackintosh.desktop-dark "tackintosh Dark" dark

    # Belt and braces: the shell's own default layout follows the variant this ISO boots with.
    local BOOT_OPACITY="translucent"
    install -Dm644 "$ASSETS/layout.js" "$AIR/usr/share/plasma/shells/org.kde.plasma.desktop/contents/layout.js"
    sed -i -e "s|@LAUNCHER@|${LAUNCHER}|" -e "s|@TACKMENU@|${TACKMENU:-$LAUNCHER}|" -e "s|@PANEL_OPACITY@|${BOOT_OPACITY}|g" \
        "$AIR/usr/share/plasma/shells/org.kde.plasma.desktop/contents/layout.js"

    # Login screen
    mkdir -p "$AIR/etc/sddm.conf.d" "$AIR/usr/share/sddm/themes/breeze"
    cat > "$AIR/etc/sddm.conf.d/10-tackintosh.conf" <<EOF
[Autologin]
User=liveuser
Session=${SESSION_FILE}

[Theme]
Current=breeze
EOF
    cat > "$AIR/usr/share/sddm/themes/breeze/theme.conf.user" <<'EOF'
[General]
background=/usr/share/backgrounds/tackintosh/tackintosh.jpg
type=image
EOF

    # Live user + services
    install -Dm644 "$ASSETS/tackintosh-liveuser.service" "$AIR/etc/systemd/system/tackintosh-liveuser.service"
    install -Dm644 "$ASSETS/tackintosh-create-liveuser.sh" "$AIR/usr/local/bin/tackintosh-create-liveuser"

    local SYS="$AIR/etc/systemd/system"
    mkdir -p "$SYS/multi-user.target.wants" "$SYS/bluetooth.target.wants"
    # releng uses systemd-networkd + iwd; the desktop uses NetworkManager instead.
    find "$SYS" -maxdepth 2 \( -name 'systemd-networkd*' -o -name 'iwd.service' \) -exec rm -rf {} + 2>/dev/null || true
    ln -sfn /etc/systemd/system/tackintosh-liveuser.service "$SYS/multi-user.target.wants/tackintosh-liveuser.service"
    ln -sfn /usr/lib/systemd/system/NetworkManager.service  "$SYS/multi-user.target.wants/NetworkManager.service"
    ln -sfn /usr/lib/systemd/system/bluetooth.service       "$SYS/bluetooth.target.wants/bluetooth.service"
    ln -sfn /usr/lib/systemd/system/sddm.service            "$SYS/display-manager.service"
    ln -sfn /usr/lib/systemd/system/graphical.target        "$SYS/default.target"
}

# ---------------------------------------------------------------- installer (Calamares)
# Adds the task manager (Mission Center) if it was built; Ctrl+Shift+Esc opens it, like on Windows.
step_taskmanager() {
    local LOCAL_REPO="$REPO/build/localrepo"
    if ! ls "$LOCAL_REPO"/mission-center-*.pkg.tar.* >/dev/null 2>&1; then
        warn "Mission Center was not built - the ISO has no Windows-style task manager"
        return 0
    fi
    log "Adding the task manager (Mission Center)"
    if ! grep -q '^\[tackintosh-local\]' "$PROFILE/pacman.conf"; then
        printf '\n[tackintosh-local]\nSigLevel = Optional TrustAll\nServer = file://%s\n' "$LOCAL_REPO" >> "$PROFILE/pacman.conf"
    fi
    printf 'mission-center\n' >> "$PROFILE/packages.x86_64"
    mkdir -p "$AIR/etc/skel/.config"
    printf '\n[services][io.missioncenter.MissionCenter.desktop]\n_launch=Ctrl+Shift+Esc\n' \
        >> "$AIR/etc/skel/.config/kglobalshortcutsrc"
}

# Adds the graphical installer so the ISO can install tackintosh to a disk, not just run live.
# If the installer package could not be built, the ISO is still built as a live-only image.
step_installer() {
    local LOCAL_REPO="$REPO/build/localrepo"
    if ! ls "$LOCAL_REPO"/calamares-*.pkg.tar.* >/dev/null 2>&1; then
        warn "The installer (Calamares) was not built - this ISO is live-only and cannot install to a disk"
        return 0
    fi
    log "Adding the installer (Calamares)"

    # The package comes from a small local repository (unsigned, local only).
    cat >> "$PROFILE/pacman.conf" <<EOF

[tackintosh-local]
SigLevel = Optional TrustAll
Server = file://$LOCAL_REPO
EOF
    printf 'calamares\n' >> "$PROFILE/packages.x86_64"
    # os-prober lets the bootloader list other systems (for example Windows).
    if pacman -Si os-prober >/dev/null 2>&1; then printf 'os-prober\n' >> "$PROFILE/packages.x86_64"; fi

    # Installer settings and branding live in our own folder; the launcher copies them over
    # Calamares' example files when it starts (the package owns /etc/calamares).
    local D="$AIR/usr/share/tackintosh/calamares"
    mkdir -p "$D"
    cp -a "$REPO/installer/calamares/." "$D/"
    install -Dm644 "$ASSETS/tackintosh-logo.svg" "$D/branding/tackintosh/logo.svg"
    local IMC; if command -v magick >/dev/null 2>&1; then IMC=(magick); else IMC=(convert); fi
    "${IMC[@]}" "$ASSETS/tackintosh.jpg" -resize '1000x' -quality 85 "$D/branding/tackintosh/welcome.jpg" \
        || warn "could not make the installer welcome picture"

    install -Dm755 "$REPO/installer/tackintosh-installer"         "$AIR/usr/local/bin/tackintosh-installer"
    install -Dm755 "$REPO/installer/tackintosh-post-install.sh"   "$AIR/usr/local/bin/tackintosh-post-install"
    install -Dm755 "$REPO/installer/tackintosh-firstboot.sh"      "$AIR/usr/local/bin/tackintosh-firstboot"
    install -Dm644 "$REPO/installer/tackintosh-firstboot.service" "$AIR/etc/systemd/system/tackintosh-firstboot.service"
    install -Dm644 "$REPO/installer/tackintosh-installer.desktop" "$AIR/usr/share/applications/tackintosh-installer.desktop"
}

# mkarchiso copies airootfs without keeping file modes: everything ends up 644 unless it is
# listed in profiledef.sh. That is why the installer said "missing executable permissions".
step_permissions() {
    log "Setting executable permissions"
    local f n=0
    for f in "$AIR"/usr/local/bin/*; do
        [ -f "$f" ] || continue
        printf 'file_permissions+=(["/usr/local/bin/%s"]="0:0:755")\n' "$(basename "$f")" >> "$PROFILE/profiledef.sh"
        n=$((n + 1))
    done
    log "$n programs in /usr/local/bin are marked executable"
}
