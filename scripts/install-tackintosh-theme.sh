#!/bin/bash
#
# install-tackintosh-theme.sh
# ---------------------------
# Applies the tackintosh look & feel to KWin/Plasma on Arch Linux.
#
#   * Backs up ~/.config/kwinrc
#   * Installs kwin-effect-chromatic-glass into ~/.local/share/kwin/effects/
#   * Configures KWin: left-side window buttons, blur, magic-lamp, and the
#     chromatic glass effect
#   * Installs the KWin bridge script, which registers Meta+Space
#     (Spotlight) and Meta+A (Launchpad) shortcuts and pushes window state
#   * Reloads KWin configuration cleanly over D-Bus (no compositor restart)
#
# Run as your normal user. Requires kwriteconfig6 (kconfigwidgets) if present;
# otherwise falls back to editing kwinrc directly.
#
# Idempotent: safe to re-run; existing group blocks are replaced, not appended.
#
# Safety: this only touches KWin configuration files and reloads KWin via its
# D-Bus reconfigure method. It does not kill or restart kwin_wayland and will
# never kick you out of your graphical session.
#
# NOTE (KWin 6): effect enablement lives under the [Plugins] group in kwinrc
# (blurEnabled=true, chromatic-glassEnabled=true). Older KWin 5 group/key
# aliases are kept for compatibility.

set -euo pipefail

KWINRC="$HOME/.config/kwinrc"
BACKUP_DIR="$HOME/.config/tackintosh-backups"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
EFFECT_DST="$HOME/.local/share/kwin/effects/chromatic-glass"
KWIN_BRIDGE_DST="$HOME/.local/share/kwin/scripts/kwin-window-bridge"
mkdir -p "$BACKUP_DIR"

ts="$(date +%Y%m%d-%H%M%S)"

have_kwriteconfig6() {
    command -v kwriteconfig6 >/dev/null 2>&1
}

# Remove an existing [group] block (from the group header up to the next
# group header or EOF) so re-runs replace rather than duplicate entries.
remove_group() {
    local file="$1" group="$2"
    [[ -f "$file" ]] || return 0
    # Escape the group name for use in a regex bracket-free match.
    tmp="$(mktemp)"
    awk -v grp="[$group]" '
        BEGIN { skip=0 }
        /^\[/ {
            if ($0 == grp) { skip=1; next }
            skip=0
        }
        !skip { print }
    ' "$file" > "$tmp"
    mv "$tmp" "$file"
}

# ---------------------------------------------------------------------------
# 1. Back up kwinrc
# ---------------------------------------------------------------------------
if [[ -f "$KWINRC" ]]; then
    cp -a "$KWINRC" "$BACKUP_DIR/kwinrc.$ts.bak"
    echo "tackintosh-theme: backed up kwinrc to $BACKUP_DIR/kwinrc.$ts.bak"
else
    echo "tackintosh-theme: no existing kwinrc; will create one"
fi

# ---------------------------------------------------------------------------
# 2. Install the KWin 6 chromatic glass shader effect package
# ---------------------------------------------------------------------------
EFFECT_SRC=""
for candidate in \
    "$SCRIPT_DIR/../kwin-effect-chromatic-glass" \
    "$SCRIPT_DIR/kwin-effect-chromatic-glass" \
    "/usr/share/tackintosh-shell/kwin-effect-chromatic-glass" \
    "/usr/share/kwin/effects/chromatic-glass"; do
    if [[ -f "$candidate/metadata.json" ]]; then
        EFFECT_SRC="$candidate"
        break
    fi
done

if [[ -n "$EFFECT_SRC" ]]; then
    mkdir -p "$HOME/.local/share/kwin/effects"
    rm -rf "$EFFECT_DST"
    cp -r "$EFFECT_SRC" "$EFFECT_DST"
    echo "tackintosh-theme: installed chromatic glass effect to $EFFECT_DST"
else
    echo "tackintosh-theme: chromatic-glass effect source not found; skipping install"
fi

# ---------------------------------------------------------------------------
# 2b. Install the KWin 6 window bridge script (active window + running apps)
# ---------------------------------------------------------------------------
# Pushes workspace.windowActivated / windowAdded / windowRemoved updates to
# org.tackintosh.Shell over D-Bus so TackMenu shows the focused app name and
# the dock updates running dots in real time. Also registers Meta+Space
# (Spotlight) and Meta+A (Launchpad) shortcuts via registerShortcut().
BRIDGE_SRC=""
for candidate in \
    "$SCRIPT_DIR/../kwin-window-bridge" \
    "$SCRIPT_DIR/kwin-window-bridge" \
    "/usr/share/kwin/scripts/kwin-window-bridge" \
    "/usr/share/tackintosh-shell/kwin-window-bridge"; do
    if [[ -f "$candidate/metadata.json" && -f "$candidate/contents/code/main.js" ]]; then
        BRIDGE_SRC="$candidate"
        break
    fi
done

if [[ -n "$BRIDGE_SRC" ]]; then
    rm -rf "$KWIN_BRIDGE_DST"
    mkdir -p "$(dirname "$KWIN_BRIDGE_DST")"
    cp -r "$BRIDGE_SRC" "$KWIN_BRIDGE_DST"
else
# Fallback embedded copy for standalone installs without the source tree.
rm -rf "$KWIN_BRIDGE_DST"
mkdir -p "$KWIN_BRIDGE_DST/contents/code"
cat > "$KWIN_BRIDGE_DST/metadata.json" <<'KWIN_BRIDGE_METADATA'
{
  "KPackageStructure": "KWin/Script",
  "KPlugin": {
    "Id": "kwin-window-bridge",
    "Name": "Tackintosh Window Bridge",
    "Description": "Pushes active window and running app updates to org.tackintosh.Shell and registers shell shortcuts",
    "Version": "0.1.0",
    "License": "GPL-3.0-or-later",
    "EnabledByDefault": true
  },
  "X-Plasma-API": "javascript",
  "X-Plasma-MainScript": "code/main.js"
}
KWIN_BRIDGE_METADATA
cat > "$KWIN_BRIDGE_DST/contents/code/main.js" <<'KWIN_BRIDGE_MAIN'
const SHELL_SERVICE = "org.tackintosh.Shell";
const SHELL_PATH = "/org/tackintosh/Shell";
const SHELL_IFACE = "org.tackintosh.Shell";

function windowAppId(win) {
    if (!win) {
        return "";
    }
    var candidates = [];
    try { candidates.push(win.desktopFileName); } catch (e) {}
    try { candidates.push(win.resourceClass); } catch (e) {}
    try { candidates.push(win.resourceName); } catch (e) {}
    for (var i = 0; i < candidates.length; ++i) {
        if (candidates[i] !== undefined && candidates[i] !== null) {
            var value = String(candidates[i]).trim();
            if (value.length > 0 && value !== "undefined") {
                return value;
            }
        }
    }
    return "";
}

function windowIdOf(win) {
    if (!win) {
        return 0;
    }
    try {
        if (typeof win.windowId === "number") {
            return win.windowId;
        }
    } catch (e) {}
    return 0;
}

function notifyActive(win) {
    if (!win) {
        callDBus(SHELL_SERVICE, SHELL_PATH, SHELL_IFACE,
                 "NotifyActiveWindowJoined", "", "", "0");
        return;
    }
    var appId = windowAppId(win);
    var title = "";
    try { title = String(win.caption || ""); } catch (e) {}
    var id = windowIdOf(win);
    callDBus(SHELL_SERVICE, SHELL_PATH, SHELL_IFACE,
             "NotifyActiveWindowJoined", appId, title, String(id));
}

function listWindows() {
    var wins = [];
    try {
        if (typeof workspace.windowList === "function") {
            wins = workspace.windowList();
        } else if (typeof workspace.clientList === "function") {
            wins = workspace.clientList();
        }
    } catch (e) {}
    return wins || [];
}

function notifyRunning() {
    var wins = listWindows();
    var ids = [];
    for (var i = 0; i < wins.length; ++i) {
        var win = wins[i];
        if (!win) {
            continue;
        }
        var appId = windowAppId(win);
        if (appId.length > 0 && ids.indexOf(appId) === -1) {
            ids.push(appId);
        }
    }
    // Joined string avoids KWin callDBus serializing JS arrays as `av`.
    callDBus(SHELL_SERVICE, SHELL_PATH, SHELL_IFACE,
             "NotifyRunningAppsJoined", ids.join("\n"));
}

function windowRect(win) {
    if (!win) {
        return null;
    }
    try {
        var g = win.frameGeometry;
        if (g) {
            return { x: g.x, y: g.y, width: g.width, height: g.height };
        }
    } catch (e) {}
    try {
        var g2 = win.geometry;
        if (g2) {
            return { x: g2.x, y: g2.y, width: g2.width, height: g2.height };
        }
    } catch (e) {}
    return null;
}

function isDockDodgeCandidate(win) {
    if (!win) {
        return false;
    }
    var appId = windowAppId(win).toLowerCase();
    if (appId.indexOf("tackintosh-shell") !== -1) {
        return false;
    }
    try { if (win.minimized) return false; } catch (e) {}
    try { if (win.hidden) return false; } catch (e) {}
    try {
        if (win.desktops && win.desktops.length > 0 && !win.onAllDesktops &&
            win.desktops.indexOf(workspace.currentDesktop) === -1) {
            return false;
        }
    } catch (e) {}
    return true;
}

function computeDockOcclusion() {
    try { if (workspace.showingDesktop) return false; } catch (e) {}
    var wins = listWindows();
    for (var i = 0; i < wins.length; ++i) {
        var win = wins[i];
        if (!isDockDodgeCandidate(win)) {
            continue;
        }
        var rect = windowRect(win);
        if (!rect || rect.width <= 0 || rect.height <= 0) {
            continue;
        }
        var area = null;
        try { area = workspace.clientArea(KWin.FullArea, win); } catch (e) {}
        if (!area) {
            try { area = workspace.clientArea(KWin.FullScreenArea, win); } catch (e) {}
        }
        if (!area) {
            continue;
        }
        var areaBottom = area.y + area.height;
        var areaRight = area.x + area.width;
        // The dock capsule is ~72px tall; add breathing room for smart hiding.
        var dockZone = 84;
        var touchesHorizontally = rect.x < areaRight && rect.x + rect.width > area.x;
        var reachesBottomZone = rect.y + rect.height >= areaBottom - dockZone;
        if (touchesHorizontally && reachesBottomZone) {
            return true;
        }
        try {
            if (win.fullScreen || win.maximized) {
                return true;
            }
        } catch (e) {}
    }
    return false;
}

var dockOcclusionLast = null;

function notifyDockOcclusion() {
    var occluded = computeDockOcclusion();
    if (occluded === dockOcclusionLast) {
        return;
    }
    dockOcclusionLast = occluded;
    callDBus(SHELL_SERVICE, SHELL_PATH, SHELL_IFACE,
             "NotifyDockOcclusionJoined", occluded ? "1" : "0");
}

function watchWindow(win) {
    if (!win) {
        return;
    }
    var signals = [
        "windowFrameGeometryChanged",
        "frameGeometryChanged",
        "geometryChanged",
        "clientGeometryChanged",
        "minimizedChanged",
        "fullScreenChanged",
        "maximizedChanged",
        "desktopsChanged"
    ];
    for (var i = 0; i < signals.length; ++i) {
        try {
            var sig = win[signals[i]];
            if (sig && typeof sig.connect === "function") {
                sig.connect(function () { notifyDockOcclusion(); });
            }
        } catch (e) {}
    }
}

try {
    workspace.windowActivated.connect(function (win) {
        notifyActive(win);
        notifyDockOcclusion();
    });
} catch (e) {}
try {
    workspace.windowAdded.connect(function (win) {
        watchWindow(win);
        notifyRunning();
        notifyDockOcclusion();
    });
} catch (e) {}
try {
    workspace.windowRemoved.connect(function (win) {
        notifyRunning();
        try { notifyActive(workspace.activeWindow); } catch (e) {}
        notifyDockOcclusion();
    });
} catch (e) {}
try {
    workspace.currentDesktopChanged.connect(function () {
        notifyDockOcclusion();
    });
} catch (e) {}
try {
    workspace.showingDesktopChanged.connect(function () {
        notifyDockOcclusion();
    });
} catch (e) {}

// Global shortcuts are registered directly by KWin: the script triggers the
// shell over D-Bus, so no kglobalaccel entry or external tool is needed.
function registerShellShortcut(id, title, keySequence, method) {
    try {
        if (typeof registerShortcut === "function") {
            registerShortcut(id, title, keySequence, function () {
                callDBus(SHELL_SERVICE, SHELL_PATH, SHELL_IFACE, method);
            });
        }
    } catch (e) {}
}
registerShellShortcut("tackintosh-spotlight", "Tackintosh Spotlight",
                      "Meta+Space", "ToggleSpotlight");
registerShellShortcut("tackintosh-launchpad", "Tackintosh Launchpad",
                      "Meta+A", "ToggleLaunchpad");

try {
    var existing = listWindows();
    for (var i = 0; i < existing.length; ++i) {
        watchWindow(existing[i]);
    }
    notifyRunning();
    notifyActive(workspace.activeWindow);
    notifyDockOcclusion();
} catch (e) {}
KWIN_BRIDGE_MAIN
fi
echo "tackintosh-theme: installed KWin window bridge script to $KWIN_BRIDGE_DST"

# ---------------------------------------------------------------------------
# 3. KWin: left-side window buttons (macOS/tackintosh style)
# ---------------------------------------------------------------------------
# [Buttons] left= controls which buttons appear on the left side.
#   left: menu,minimize,maximize,close   right: (none)
if have_kwriteconfig6; then
    kwriteconfig6 --file "$KWINRC" --group Buttons --key left "menu,minimize,maximize,close"
    kwriteconfig6 --file "$KWINRC" --group Buttons --key right ""
else
    remove_group "$KWINRC" "Buttons"
    {
        echo ""
        echo "[Buttons]"
        echo "left=menu,minimize,maximize,close"
        echo "right="
    } >> "$KWINRC"
fi
echo "tackintosh-theme: configured left-side window buttons"

# ---------------------------------------------------------------------------
# 4. KWin: blur + magic-lamp + chromatic glass effects
# ---------------------------------------------------------------------------
if have_kwriteconfig6; then
    # KWin 6 effect enablement (the authoritative group).
    kwriteconfig6 --file "$KWINRC" --group Plugins --key blurEnabled true
    kwriteconfig6 --file "$KWINRC" --group Plugins --key contrastEnabled true
    kwriteconfig6 --file "$KWINRC" --group Plugins --key magiclampEnabled true
    kwriteconfig6 --file "$KWINRC" --group Plugins --key chromatic-glassEnabled true
    kwriteconfig6 --file "$KWINRC" --group Plugins --key kwin-window-bridgeEnabled true
    # Legacy KWin 5 style groups kept in sync for compatibility.
    kwriteconfig6 --file "$KWINRC" --group Blur --key enabled true
    kwriteconfig6 --file "$KWINRC" --group Blur --key blurBehind true
    kwriteconfig6 --file "$KWINRC" --group MagicLamp --key enabled true
else
    remove_group "$KWINRC" "Plugins"
    remove_group "$KWINRC" "Blur"
    remove_group "$KWINRC" "MagicLamp"
    {
        echo ""
        echo "[Plugins]"
        echo "blurEnabled=true"
        echo "magiclampEnabled=true"
        echo "chromatic-glassEnabled=true"
        echo "kwin-window-bridgeEnabled=true"
        echo ""
        echo "[Blur]"
        echo "enabled=true"
        echo "blurBehind=true"
        echo ""
        echo "[MagicLamp]"
        echo "enabled=true"
    } >> "$KWINRC"
fi
echo "tackintosh-theme: enabled blur, magic-lamp and chromatic-glass effects"

# ---------------------------------------------------------------------------
# 5. Global shortcuts (Meta+Space Spotlight, Meta+A Launchpad)
# ---------------------------------------------------------------------------
# Registered by the kwin-window-bridge KWin script via registerShortcut(),
# which calls org.tackintosh.Shell over D-Bus. Nothing to write here.
echo "tackintosh-theme: Meta+Space (Spotlight) and Meta+A (Launchpad) are registered by kwin-window-bridge"

# ---------------------------------------------------------------------------
# 6. Reload KWin cleanly via D-Bus reconfigure (never kill the compositor)
# ---------------------------------------------------------------------------
reload_kwin() {
    if command -v qdbus6 >/dev/null 2>&1; then
        if qdbus6 org.kde.KWin /KWin reconfigure >/dev/null 2>&1; then
            return 0
        fi
    fi
    if command -v dbus-send >/dev/null 2>&1; then
        if dbus-send --session --type=method_call --dest=org.kde.KWin \
            /KWin org.kde.KWin.reconfigure >/dev/null 2>&1; then
            return 0
        fi
    fi
    return 1
}

if reload_kwin; then
    echo "tackintosh-theme: reloaded KWin configuration over D-Bus"
else
    echo "tackintosh-theme: could not reach a running KWin over D-Bus"
    echo "                 (safe if not logged into KWin; otherwise config applies on next login)"
fi

# Try to start the window bridge script immediately if KWin is running. The
# script is also enabled in [Plugins], so it loads on the next KWin start.
if command -v qdbus6 >/dev/null 2>&1; then
    bridge_id="$(qdbus6 org.kde.KWin /Scripting \
        org.kde.kwin.Scripting.loadScript \
        "$KWIN_BRIDGE_DST/contents/code/main.js" 2>/dev/null || true)"
    if [[ "$bridge_id" =~ ^[0-9]+$ ]]; then
        qdbus6 org.kde.KWin /Scripting org.kde.kwin.Scripting.start \
            >/dev/null 2>&1 || true
        echo "tackintosh-theme: started KWin window bridge script"
    fi
fi

# ---------------------------------------------------------------------------
# Done
# ---------------------------------------------------------------------------
echo
echo "tackintosh-theme: KWin theme applied."
echo "Note: the chromatic-glass shader effect is installed under"
echo "      ~/.local/share/kwin/effects/chromatic-glass and enabled in [Plugins]."
echo "      To test safely (nested):"
echo "        WAYLAND_DISPLAY=wayland-nested dbus-run-session -- kwin_wayland --xwayland \\"
echo "          --exit-with-session=./target/release/tackintosh-shell"
echo
echo "WARNING: Never run kwin_wayland --exit-with-session=... on your active"
echo "         graphical session — it will crash your compositor."
