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

try {
    workspace.windowActivated.connect(function (win) {
        notifyActive(win);
    });
} catch (e) {}
try {
    workspace.windowAdded.connect(function (win) {
        notifyRunning();
    });
} catch (e) {}
try {
    workspace.windowRemoved.connect(function (win) {
        notifyRunning();
        try { notifyActive(workspace.activeWindow); } catch (e) {}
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
    notifyRunning();
    notifyActive(workspace.activeWindow);
} catch (e) {}
