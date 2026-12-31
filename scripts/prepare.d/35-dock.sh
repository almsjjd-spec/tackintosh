# shellcheck shell=bash
# ---------------------------------------------------------------- Dock divider
# A small visible separator for the app and file-utility sections of the dock.
step_dock_separator() {
    local SRC="$REPO/dockseparator/org.tackintosh.dockseparator"
    if [ ! -f "$SRC/metadata.json" ] || [ ! -f "$SRC/contents/ui/main.qml" ]; then
        warn "dock divider source is incomplete - skipping the custom divider"
        return 0
    fi
    log "Adding the tackintosh dock divider"
    local DST="$AIR/usr/share/plasma/plasmoids/org.tackintosh.dockseparator"
    mkdir -p "$DST"
    cp -a "$SRC/." "$DST/"
}

# ---------------------------------------------------------------- Finder dock entry
step_dock_finder() {
    local SRC="$REPO/dockfinder/org.tackintosh.dockfinder"
    if [ ! -f "$SRC/metadata.json" ] || [ ! -f "$SRC/contents/ui/main.qml" ]; then
        warn "Finder dock applet source is incomplete - skipping it"
        return 0
    fi
    log "Adding the unified Finder dock applet"
    local DST="$AIR/usr/share/plasma/plasmoids/org.tackintosh.dockfinder"
    mkdir -p "$DST"
    cp -a "$SRC/." "$DST/"
}


# ---------------------------------------------------------------- Downloads dock stack
step_dock_downloads() {
    local SRC="$REPO/dockdownloads/org.tackintosh.dockdownloads"
    if [ ! -f "$SRC/metadata.json" ] || [ ! -f "$SRC/contents/ui/main.qml" ]; then
        warn "Downloads stack source is incomplete - skipping it"
        return 0
    fi
    log "Adding the macOS-style Downloads dock stack"
    local DST="$AIR/usr/share/plasma/plasmoids/org.tackintosh.dockdownloads"
    mkdir -p "$DST"
    cp -a "$SRC/." "$DST/"
}
