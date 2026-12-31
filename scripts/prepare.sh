#!/usr/bin/env bash
# Assembles the tackintosh ISO profile on top of Arch's official "releng" profile.
# Runs inside the Arch Linux build container (see ci-build.sh).
# Usage: prepare.sh <profile-dir>
set -euo pipefail

# ------------------------------------------------------------------
# The one setting you may want to change: "light" or "dark".
VARIANT="light"
# "yes": the top-bar launcher is the Launchpad-style app grid (launchpad/ folder).
# "no": the standard full-screen Application Dashboard instead.
USE_LAUNCHPAD="yes"
# ------------------------------------------------------------------

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ASSETS="$REPO/assets"
source "$REPO/scripts/pins.env"
REPORT="${REPORT:-$REPO/out/build-report.txt}"
LOGDIR="${LOGDIR:-$REPO/out/logs}"
H=/home/builder

log()  { echo "[tackintosh] $*" | tee -a "$REPORT"; }
warn() { echo "[tackintosh] WARNING: $*" | tee -a "$REPORT"; }

# Print "KEY=value" only when value is not empty.
emit_if() { if [ -n "$2" ]; then echo "$1$2"; fi; return 0; }

# pick <dir> <regex>...  -> prints the first entry of <dir> matching the earliest regex.
# Set EXCLUDE_RE to hide entries (for example cursor themes among icon themes).
pick() {
    local dir="$1"; shift
    [ -d "$dir" ] || return 0
    local re hit
    for re in "$@"; do
        # (theme folder names are plain, so listing them with ls is fine here)
        # shellcheck disable=SC2010
        hit="$(ls -1 "$dir" 2>/dev/null | grep -Eiv "${EXCLUDE_RE:-^\$}" | grep -Ei "$re" | head -n1 || true)"
        if [ -n "$hit" ]; then
            printf '%s' "$hit"
            return 0
        fi
    done
    return 0
}

for part in "$REPO"/scripts/prepare.d/*.sh; do
    source "$part"
done

main() {
    PROFILE="${1:?usage: prepare.sh <profile-dir>}"
    AIR="$PROFILE/airootfs"
    mkdir -p "$LOGDIR" "$(dirname "$REPORT")" "$AIR"
    SESSION_FILE="plasma.desktop"
    KVANTUM_AVAILABLE=1
    LAUNCHER="org.kde.plasma.kickoff"
    LNF_ID="org.tackintosh.desktop"
    step_branding
    step_packages
    step_stock_themes
    step_launchpad
    step_dock_separator
    step_dock_finder
    step_dock_downloads
    step_controlcenter
    step_tackmenu
    step_themes
    step_prune_themes
    step_config
    step_desktop_and_services
    step_installer
    step_taskmanager
    step_gtk4
    step_permissions
    log "Profile ready"
}

if [ "${BASH_SOURCE[0]}" = "$0" ]; then
    main "$@"
fi
