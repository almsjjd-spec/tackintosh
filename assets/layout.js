// tackintosh desktop layout for KDE Plasma 6
// - top bar styled like a menu bar: logo menu, window menus, tray, clock
// - floating, centered dock at the bottom with pinned apps
// Anything that might not exist on a given Plasma version is wrapped in
// safe() so one unsupported setting can never leave you with a blank desktop.

var WALLPAPER = "file:///usr/share/wallpapers/tackintosh";

function safe(fn) {
    try { fn(); } catch (e) { /* ignore and carry on */ }
}

// ---- wallpaper ----
safe(function () {
    var desktops = desktopsForActivity(currentActivity());
    for (var i = 0; i < desktops.length; i++) {
        var d = desktops[i];
        d.wallpaperPlugin = "org.kde.image";
        d.currentConfigGroup = ["Wallpaper", "org.kde.image", "General"];
        d.writeConfig("Image", WALLPAPER);
    }
});

// ---- top bar ----
var top = new Panel();
top.location = "top";
top.height = 28;
safe(function () { top.hiding = "none"; });
safe(function () { top.floating = false; });
// The panel opacity placeholder below is filled in when the ISO is built
// (currently "translucent" for both themes).
safe(function () { top.opacity = "@PANEL_OPACITY@"; });

// Launcher on the logo. LAUNCHER is filled in when the ISO is built:
// the full-screen Application Dashboard (from kdeplasma-addons) when it is available,
// otherwise the standard start menu in grid mode.
var LAUNCHER = "@LAUNCHER@";
var FAVORITES = [
    "org.kde.dolphin.desktop",
    "firefox.desktop",
    "org.kde.konsole.desktop",
    "geany.desktop",
    "org.kde.gwenview.desktop",
    "tackintosh-fastfetch.desktop",
    "systemsettings.desktop"
];
// The logo in the corner is the tackintosh menu (sleep, restart, shut down...), like the
// Apple menu. The app grid then lives in the dock, like Launchpad. TACKMENU is filled in
// when the ISO is built; if the menu widget is missing it is the launcher itself, as before.
var TACKMENU = "@TACKMENU@";
var logo = top.addWidget(TACKMENU);
safe(function () {
    logo.currentConfigGroup = ["General"];
    logo.writeConfig("icon", "tackintosh-logo");
    if (TACKMENU === LAUNCHER) {
        logo.writeConfig("alphaSort", true);
        if (LAUNCHER === "org.kde.plasma.kickoff") {
            logo.writeConfig("applicationsDisplay", 0);   // 0 = grid
            logo.writeConfig("favoritesDisplay", 0);      // 0 = grid
            logo.writeConfig("favorites", FAVORITES);
        } else {
            logo.writeConfig("favoriteApps", FAVORITES);
        }
    }
});

top.addWidget("org.kde.plasma.appmenu");
top.addWidget("org.kde.plasma.panelspacer");
top.addWidget("org.kde.plasma.systemtray");
top.addWidget("org.tackintosh.controlcenter");

var clock = top.addWidget("org.kde.plasma.digitalclock");
safe(function () {
    clock.currentConfigGroup = ["Appearance"];
    clock.writeConfig("showDate", true);
    clock.writeConfig("dateDisplayFormat", "BesideTime");
    clock.writeConfig("dateFormat", "custom");
    clock.writeConfig("customDateFormat", "ddd d MMM");
});

// ---- dock ----
var dock = new Panel();
dock.location = "bottom";
dock.height = 64;
safe(function () { dock.alignment = "center"; });
safe(function () { dock.lengthMode = "fit"; });
safe(function () { dock.floating = true; });
// The dock slides away whenever a window touches it (including a maximized or full-screen
// window) and comes back when you move the mouse to the bottom edge of the screen.
safe(function () { dock.hiding = "dodgewindows"; });
safe(function () { dock.opacity = "@PANEL_OPACITY@"; });
// fallback bounds in case "fit" is not available on this Plasma version
safe(function () { dock.minimumLength = 320; });
safe(function () { dock.maximumLength = 900; });

if (TACKMENU !== LAUNCHER) {
    var launchpad = dock.addWidget(LAUNCHER);
    safe(function () {
        launchpad.currentConfigGroup = ["General"];
        launchpad.writeConfig("icon", "tackintosh-launchpad");
        launchpad.writeConfig("alphaSort", true);
        if (LAUNCHER === "org.kde.plasma.kickoff") {
            launchpad.writeConfig("applicationsDisplay", 0);
            launchpad.writeConfig("favoritesDisplay", 0);
            launchpad.writeConfig("favorites", FAVORITES);
        } else {
            launchpad.writeConfig("favoriteApps", FAVORITES);
        }
    });
}

var tasks = dock.addWidget("org.kde.plasma.icontasks");
safe(function () {
    tasks.currentConfigGroup = ["General"];
    // Keep the order the user chooses and let a running window occupy its
    // pinned launcher's position, instead of sorting icons alphabetically.
    tasks.writeConfig("sortingStrategy", 1); // TaskManager::TasksModel::SortManual
    tasks.writeConfig("launchInPlace", true);
    tasks.writeConfig("separateLaunchers", false);
    tasks.writeConfig("showToolTips", true); // Includes the small window previews.
    tasks.writeConfig("showOnlyCurrentDesktop", false);
    tasks.writeConfig("showOnlyCurrentActivity", false);
    tasks.writeConfig("showOnlyCurrentScreen", false);
    tasks.writeConfig("wheelEnabled", false);
    tasks.writeConfig("launchers", [
        "applications:org.kde.dolphin.desktop",
        "applications:firefox.desktop",
        "applications:org.kde.konsole.desktop",
        "applications:geany.desktop",
        "applications:org.kde.gwenview.desktop",
        "applications:systemsettings.desktop"
    ]);
});

// The Icons-Only Task Manager already supplies the real dock behavior: launchers,
// running-window grouping, drag reordering, context actions and hover previews.
// Keep those interactions native instead of maintaining a second, competing app model.
//
// A Folder View applet in a panel is a compact folder icon that opens its full
// representation as a popup. This gives the Dock native file handling and previews.
function addDockFolderStack(url, icon) {
    if (!knownWidgetTypes.includes("org.kde.plasma.folder")) {
        return null;
    }

    var stack = dock.addWidget("org.kde.plasma.folder");
    safe(function () {
        stack.currentConfigGroup = ["General"];
        stack.writeConfig("url", url);
        stack.writeConfig("useCustomIcon", true);
        stack.writeConfig("icon", icon);
        stack.writeConfig("labelMode", 0);
        stack.writeConfig("viewMode", 0);       // Icon grid, like a macOS stack.
        stack.writeConfig("iconSize", 2);       // 48 px; fits the dock popup.
        stack.writeConfig("previews", true);
        stack.writeConfig("toolTips", false);
        stack.writeConfig("sortMode", 4);       // Date.
        stack.writeConfig("sortDesc", true);    // Newest first.
        stack.writeConfig("sortDirsFirst", true);
        stack.reloadConfig();
    });
    return stack;
}

// Separate recent files from Downloads, just as Finder exposes both recent
// items and the Downloads folder. KIO's recently-used worker is installed below.
addDockFolderStack("recentlyused:/files/?limit=12", "document-open-recent");
addDockFolderStack("recentlyused:/locations/?limit=8", "folder-open-recent");
addDockFolderStack("file://" + userDataPath("downloads"), "folder-downloads");

// A real divider (not an invisible panel spacer) separates app launchers from
// file utilities. The widget is reusable, so users can add more dividers later.
if (knownWidgetTypes.includes("org.tackintosh.dockseparator")) {
    dock.addWidget("org.tackintosh.dockseparator");
}

// Trash stays a native Plasma applet so its full/empty state and empty-trash
// confirmation follow KDE's file-management behavior.
if (knownWidgetTypes.includes("org.kde.plasma.trash")) {
    dock.addWidget("org.kde.plasma.trash");
}
