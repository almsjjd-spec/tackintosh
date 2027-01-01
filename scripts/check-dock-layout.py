#!/usr/bin/env python3
"""Structural checks for the tackintosh Plasma dock integration."""
import json
from pathlib import Path

read = lambda path: Path(path).read_text(encoding="utf-8")
layout = read("assets/layout.js")
prepare = read("scripts/prepare.sh")
system_prepare = read("scripts/prepare.d/10-system.sh")
dock_prepare = read("scripts/prepare.d/35-dock.sh")
package = read("scripts/build-desktop-package.sh")
desktop_pkg = read("desktop-package/PKGBUILD")
defaults = read("desktop-package/tackintosh-defaults")
tile = read("launchpad/org.tackintosh.launchpad/contents/ui/LaunchpadTile.qml")
launchpad_window = read("launchpad/org.tackintosh.launchpad/contents/ui/LaunchpadWindow.qml")
finder_qml = read("dockfinder/org.tackintosh.dockfinder/contents/ui/main.qml")
divider_qml = read("dockseparator/org.tackintosh.dockseparator/contents/ui/main.qml")
dnd_qml = read("controlcenter/org.tackintosh.controlcenter/contents/ui/DndSettings.qml")
finder_icon = read("assets/tackintosh-finder.svg")
downloads_qml = read("dockdownloads/org.tackintosh.dockdownloads/contents/ui/main.qml")
finder_meta = json.loads(read("dockfinder/org.tackintosh.dockfinder/metadata.json"))
divider_meta = json.loads(read("dockseparator/org.tackintosh.dockseparator/metadata.json"))
downloads_meta = json.loads(read("dockdownloads/org.tackintosh.dockdownloads/metadata.json"))

# New-install dock composition and ordering.
ids = [
    'dock.addWidget("org.tackintosh.dockfinder")',
    'dock.addWidget(LAUNCHER)',
    'dock.addWidget("org.kde.plasma.icontasks")',
    'dock.addWidget("org.tackintosh.dockseparator")',
    'dock.addWidget("org.tackintosh.dockdownloads")',
    'dock.addWidget("org.kde.plasma.trash")',
]
positions = [layout.index(item) for item in ids]
assert positions == sorted(positions), "dock applets are not in the intended order"
assert "applications:org.kde.ark.desktop" not in layout
assert "dock.height = 76" in layout
for token in (
    'tasks.writeConfig("sortingStrategy", 1)',
    'tasks.writeConfig("launchInPlace", true)',
    'tasks.writeConfig("separateLaunchers", false)',
    'tasks.writeConfig("showToolTips", true)',
    'tasks.writeConfig("launchers", [',
    "firefox.desktop",
):
    assert token in layout, f"Dock layout missing {token}"

# Finder remains the recent-files browser; Downloads has its own stack.
for token in (
    "recentlyused:/files", "recentlyused:/locations", "Recent Files",
    "Recent Folders", "Downloads", "Folder.FolderModel",
    "Folder.ItemViewAdapter", "previews: true", "adapterIconSize: 128",
    'encodeURIComponent(path).replace(/%2F/g, "/")',
):
    assert token in finder_qml, f"Finder missing {token}"
for token in (
    'Plasmoid.title: "Downloads"', "sortMode: 2", "sortDesc: true",
    "latestItemView.currentItem", "folder-download",
    'commands.connectSource("xdg-user-dir DOWNLOAD")',
    "downloadsModel.run(index)", "Open in Finder",
):
    assert token in downloads_qml, f"Downloads applet missing {token}"
assert "Folder.FolderModel" in downloads_qml
for signal in ("onRowsInserted", "onRowsRemoved", "onRowsMoved", "onLayoutChanged", "onModelReset", "onDataChanged"):
    assert signal in downloads_qml, f"Downloads icon does not refresh after {signal}"
assert "org.kde.ark.desktop" not in downloads_qml

# Applet metadata and package integration.
for metadata, plugin_id in (
    (finder_meta, "org.tackintosh.dockfinder"),
    (divider_meta, "org.tackintosh.dockseparator"),
    (downloads_meta, "org.tackintosh.dockdownloads"),
):
    assert metadata["KPackageStructure"] == "Plasma/Applet"
    assert metadata["KPlugin"]["Id"] == plugin_id
    assert metadata["KPlugin"]["License"] == "GPL-3.0-or-later"
    assert metadata["X-Plasma-API-Minimum-Version"] == "6.0"
assert "step_dock_separator" in prepare and "step_dock_finder" in prepare
assert "step_dock_downloads" in prepare
for token in (
    "org.tackintosh.dockdownloads",
    "org.tackintosh.dockfinder",
    "org.tackintosh.dockseparator",
):
    assert token in dock_prepare
assert "kio-extras" in system_prepare and "'kio-extras'" in desktop_pkg
assert 'install -Dm644 "$ASSETS/tackintosh-finder.svg"' in system_prepare
assert '"Icon": "tackintosh-finder"' in read("dockfinder/org.tackintosh.dockfinder/metadata.json")
assert "tackintosh-finder" in finder_qml and "<svg" in finder_icon
assert "taskWidgets[t].remove()" not in defaults, "migration must preserve the Icons-Only Task Manager"
for token in ("settings.notificationsInhibitedByApplication", "settings.notificationsInhibitedUntil",
              "settings.screensMirrored = false", "onNotificationsInhibitedByApplicationChanged"):
    assert token in dnd_qml, f"Focus state handling missing {token}"
version_inputs = package.split('git -C "$REPO" rev-list --count HEAD --', 1)[1].split("2>/dev/null", 1)[0]
for name in ("dockfinder", "dockseparator", "dockdownloads"):
    assert name in version_inputs, f"{name} missing from package version inputs"

# Existing-account migration is versioned and checks every managed applet.
for token in (
    "dock-utilities-v3",
    "org.tackintosh.dockfinder",
    "org.tackintosh.dockseparator",
    "org.tackintosh.dockdownloads",
    "org.kde.plasma.trash",
    "TACKINTOSH_DOCK_UTILITIES_READY",
    "TACKINTOSH_DOCK_UTILITIES_PENDING",
    "existingWidgets[n].remove()",
    "if (existingWidgets.length === 0) dock.addWidget(managed[m])",
    "keptLaunchers = launchers.filter",
    'taskWidgets[t].writeConfig("launchers", keptLaunchers)',
    'dock_pending = not os.path.exists(os.path.join(STATE, "dock-utilities-v3"))',
    "finder.index = launchpad.index",
    "divider.index = mainTasks.index + 1",
    "downloads.index = divider.index + 1",
    "trash.index = downloads.index + 1",
):
    assert token in defaults, f"migration missing {token}"
compile(defaults, "tackintosh-defaults", "exec")

# Launchpad pinning and drag-to-dock wiring remain present.
assert 'action.text = "Pin to Dock"' in tile
assert "dockDropActive" in launchpad_window
assert "function pinToDock(key)" in launchpad_window
assert 'appsModel.trigger(i, "addToTaskManager", null)' in launchpad_window
assert '"Add to Dock"' in launchpad_window

print("Dock composition, Downloads stack, packaging, migration and Launchpad wiring are consistent.")
