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
        // Plasma reads an applet's global shortcut from its instance-level
        // [Shortcuts] group during restore(). Setting it here avoids assigning
        // QKeySequence from QML, which Plasma's QML engine cannot convert.
        launchpad.currentConfigGroup = ["Shortcuts"];
        launchpad.writeConfig("global", "Meta");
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
    tasks.writeConfig("launchers", [
        "applications:org.kde.dolphin.desktop",
        "applications:firefox.desktop",
        "applications:org.kde.konsole.desktop",
        "applications:geany.desktop",
        "applications:org.kde.gwenview.desktop",
        "applications:systemsettings.desktop"
    ]);
});
