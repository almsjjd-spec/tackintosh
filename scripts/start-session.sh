#!/bin/bash
#
# start-session.sh
# ----------------
# Launches the tackintosh shell session with the environment variables it
# expects:
#
#   * XDG_CURRENT_DESKTOP=KDE        (tells toolkits/themes we are KDE-like)
#   * GTK_MODULES=appmenu-gtk-module (global menu support)
#   * QT_QPA_PLATFORMTHEME=kde       (QT apps follow the KDE theme)
#
# Usage (nested, safe):
#   WAYLAND_DISPLAY=wayland-nested dbus-run-session -- kwin_wayland --xwayland \
#     --exit-with-session=./scripts/start-session.sh
#
# Safety: never run kwin_wayland --exit-with-session=... directly on your
# active graphical session. Always test inside a nested compositor or a VM.

set -euo pipefail

export XDG_CURRENT_DESKTOP=KDE
export GTK_MODULES="${GTK_MODULES:-appmenu-gtk-module}"
export QT_QPA_PLATFORMTHEME="${QT_QPA_PLATFORMTHEME:-kde}"

# Make sure the rust toolchain and the local linker wrapper are on PATH.
. "$HOME/.cargo/env" 2>/dev/null || true
export PATH="/home/alam/.local/bin:$PATH"

# Prefer the installed binary if present, otherwise the release build in-tree.
SHELL_BIN="/usr/bin/tackintosh-shell"
if [[ ! -x "$SHELL_BIN" ]]; then
    SHELL_BIN="$PWD/target/release/tackintosh-shell"
fi

exec "$SHELL_BIN"
