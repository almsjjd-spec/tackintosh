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
