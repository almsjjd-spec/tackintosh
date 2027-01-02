# shellcheck shell=bash
# Part of scripts/prepare.sh, which sources this file.

# ---------------------------------------------------------------- Launchpad-style launcher
# The app grid that opens when you click the logo in the top bar. If the folder is missing, or
# USE_LAUNCHPAD is "no", the standard Application Dashboard stays.
step_launchpad() {
    if [ "$USE_LAUNCHPAD" != "yes" ]; then
        log "Launchpad launcher switched off - keeping $LAUNCHER"
        return 0
    fi
    local SRC="$REPO/launchpad/org.tackintosh.launchpad"
    if [ ! -d "$SRC" ]; then
        warn "launchpad folder not found - keeping $LAUNCHER as the launcher"
        return 0
    fi
    log "Adding the Launchpad-style launcher"
    local DST="$AIR/usr/share/plasma/plasmoids/org.tackintosh.launchpad"
    mkdir -p "$DST"
    cp -a "$SRC/." "$DST/"
    LAUNCHER="org.tackintosh.launchpad"
    log "Selected panel launcher: Launchpad ($LAUNCHER)"
}

# ---------------------------------------------------------------- Control Center
# A small panel applet for Wi-Fi, Bluetooth, brightness and sound controls.
step_controlcenter() {
    local SRC="$REPO/controlcenter/org.tackintosh.controlcenter"
    if [ ! -d "$SRC" ]; then
        warn "Control Center source not found - skipping the panel applet"
        return 0
    fi
    log "Adding the tackintosh Control Center"
    local DST="$AIR/usr/share/plasma/plasmoids/org.tackintosh.controlcenter"
    mkdir -p "$DST"
    cp -a "$SRC/." "$DST/"
    # The search button next to it is optional: if its folder is missing, the top bar just has no magnifier.
    local SEARCH="$REPO/controlcenter/org.tackintosh.search"
    if [ -d "$SEARCH" ]; then
        local SDST="$AIR/usr/share/plasma/plasmoids/org.tackintosh.search"
        mkdir -p "$SDST"
        cp -a "$SEARCH/." "$SDST/"
    fi
}

# ---------------------------------------------------------------- logo menu (power buttons)
# The tackintosh logo in the top-left corner opens a menu with Sleep / Restart / Shut Down /
# Lock Screen / Log Out, in the same place as the Apple menu. If the folder is missing, the
# logo keeps opening the launcher as before.
step_tackmenu() {
    TACKMENU=""
    local SRC="$REPO/tackmenu/org.tackintosh.tackmenu"
    if [ ! -d "$SRC" ]; then
        warn "tackmenu folder not found - the logo keeps opening the launcher (no power buttons)"
        return 0
    fi
    log "Adding the logo menu with the shut down and restart buttons"
    local DST="$AIR/usr/share/plasma/plasmoids/org.tackintosh.tackmenu"
    mkdir -p "$DST"
    cp -a "$SRC/." "$DST/"
    TACKMENU="org.tackintosh.tackmenu"
}
