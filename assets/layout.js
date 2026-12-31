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
var tray = top.addWidget("org.kde.plasma.systemtray");
// Keep the clipboard behind the tray arrow so the bar stays as quiet as a Mac's.
safe(function () {
    var trayId = tray.readConfig("SystrayContainmentId");
    var trayContainment = trayId ? desktopById(trayId) : null;
    if (trayContainment) {
        trayContainment.currentConfigGroup = ["General"];
        trayContainment.writeConfig("hiddenItems", ["org.kde.plasma.clipboard"]);
    }
});
// Magnifier (opens search), then the Control Center, then the clock.
safe(function () { top.addWidget("org.tackintosh.search"); });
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
dock.height = 76;
safe(function () { dock.alignment = "center"; });
safe(function () { dock.lengthMode = "fit"; });
safe(function () { dock.floating = true; });
// The dock slides away whenever a window touches it (including a maximized or full-screen
// window) and comes back when you move the mouse to the bottom edge of the screen.
safe(function () { dock.hiding = "dodgewindows"; });
safe(function () { dock.opacity = "@PANEL_OPACITY@"; });
// fallback bounds in case "fit" is not available on this Plasma version
safe(function () { dock.minimumLength = 320; });
safe(function () { dock.maximumLength = 760; });

// Finder is the first icon, followed by Launchpad and the browser.
if (knownWidgetTypes.includes("org.tackintosh.dockfinder")) {
    dock.addWidget("org.tackintosh.dockfinder");
}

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
        "applications:firefox.desktop"
    ]);
});

// The Icons-Only Task Manager already supplies the real dock behavior: launchers,
// running-window grouping, drag reordering, context actions and hover previews.
// Keep those interactions native instead of maintaining a second, competing app model.
//
// A real divider (not an invisible panel spacer) separates app launchers from
// file utilities. The widget is reusable, so users can add more dividers later.
if (knownWidgetTypes.includes("org.tackintosh.dockseparator")) {
    dock.addWidget("org.tackintosh.dockseparator");
}

// Archive Manager sits on the utility side of the divider.
var utilities = dock.addWidget("org.kde.plasma.icontasks");
safe(function () {
    utilities.currentConfigGroup = ["General"];
    utilities.writeConfig("launchers", ["applications:org.kde.ark.desktop"]);
    utilities.writeConfig("sortingStrategy", 1);
    utilities.writeConfig("launchInPlace", true);
    utilities.writeConfig("separateLaunchers", false);
    utilities.writeConfig("showToolTips", true);
    utilities.writeConfig("showOnlyCurrentDesktop", false);
    utilities.writeConfig("showOnlyCurrentActivity", false);
    utilities.writeConfig("showOnlyCurrentScreen", false);
});

// Trash stays a native Plasma applet so its full/empty state and empty-trash
// confirmation follow KDE's file-management behavior.
if (knownWidgetTypes.includes("org.kde.plasma.trash")) {
    dock.addWidget("org.kde.plasma.trash");
}
