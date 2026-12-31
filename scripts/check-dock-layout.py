#!/usr/bin/env python3
"""Structural checks for the tackintosh Plasma dock integration."""
import json
from pathlib import Path

read = lambda p: Path(p).read_text(encoding="utf-8")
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
assert 'applications:org.kde.ark.desktop' not in layout, "Ark must not be pinned as Downloads"
assert "dock.height = 76" in layout
assert 'tasks.writeConfig("sortingStrategy", 1)' in layout
assert 'tasks.writeConfig("launchInPlace", true)' in layout
assert 'tasks.writeConfig("separateLaunchers", false)' in layout
assert 'tasks.writeConfig("showToolTips", true)' in layout
assert 'tasks.writeConfig("launchers", [' in layout and "firefox.desktop" in layout

# Finder remains the recent-files browser; Downloads has its own Dock stack.
for token in ("recentlyused:/files", "recentlyused:/locations", "Recent Files",
              "Recent Folders", "Downloads", "Folder.FolderModel",
              "Folder.ItemViewAdapter", "previews: true", "adapterIconSize: 128",
              "encodeURIComponent(path).replace(/%2F/g, \"/\")"):
    assert token in finder_qml, f"Finder missing {token}"
assert "applications:org.kde.ark.desktop" not in downloads_qml
for token in ('Plasmoid.title: "Downloads"', "sortMode: 2", "sortDesc: true",
              "latestItemView.currentItem", "folder-download",
              'commands.connectSource("xdg-user-dir DOWNLOAD")',
              "downloadsModel.run(index)", "Open in Finder"):
    assert token in downloads_qml, f"Downloads applet missing {token}"
assert "Folder.FolderModel" in downloads_qml

# Plasma applet identities and packaging.
for meta, plugin_id in (
    (finder_meta, "org.tackintosh.dockfinder"),
    (divider_meta, "org.tackintosh.dockseparator"),
    (downloads_meta, "org.tackintosh.dockdownloads"),
):
    assert meta["KPackageStructure"] == "Plasma/Applet"
    assert meta["KPlugin"]["Id"] == plugin_id
    assert meta["KPlugin"]["License"] == "GPL-3.0-or-later"
    assert meta["X-Plasma-API-Minimum-Version"] == "6.0"
assert "step_dock_separator" in prepare and "step_dock_finder" in prepare
assert "step_dock_downloads" in prepare
assert "org.tackintosh.dockdownloads" in dock_prepare
assert "org.tackintosh.dockfinder" in dock_prepare
assert "org.tackintosh.dockseparator" in dock_prepare
assert "kio-extras" in system_prepare and "'kio-extras'" in desktop_pkg
version_inputs = package.split('git -C "$REPO" rev-list --count HEAD --', 1)[1].split('2>/dev/null', 1)[0]
for name in ("dockfinder", "dockseparator", "dockdownloads"):
    assert name in version_inputs, f"{name} missing from package version inputs"

# Existing-account migration is versioned, idempotent and waits for every applet.
for token in ("dock-utilities-v2", "org.tackintosh.dockfinder",
              "org.tackintosh.dockseparator", "org.tackintosh.dockdownloads",
              "org.kde.plasma.trash", "TACKINTOSH_DOCK_UTILITIES_READY",
              "TACKINTOSH_DOCK_UTILITIES_PENDING", "oldWidgets[n].remove()",
              "taskWidgets[t].remove()"):
    assert token in defaults, f"migration missing {token}"
compile(defaults, "tackintosh-defaults", "exec")

# Launchpad pinning and drag-to-dock wiring remain present.
assert 'action.text = "Pin to Dock"' in tile
assert "dockDropActive" in launchpad_window
assert "function pinToDock(key)" in launchpad_window
assert 'appsModel.trigger(i, "addToTaskManager", null)' in launchpad_window
assert '"Add to Dock"' in launchpad_window

# Basic delimiter checks catch accidental truncation in QML and layout sources.
def balanced(name, source):
    pairs = {")": "(", "]": "[", "}": "{"}
    stack = []
    quote = None
    escaped = False
    i = 0
    while i < len(source):
        c = source[i]
        if quote:
            if escaped:
                escaped = False
            elif c == "\\\\":
                escaped = True
            elif c == quote:
                quote = None
        elif source.startswith("//", i):
            end = source.find("\\n", i)
            i = len(source) if end < 0 else end
        elif source.startswith("/*", i):
            end = source.find("*/", i + 2)
            assert end >= 0, f"{name}: unclosed block comment"
            i = end + 1
        elif c in "\\"'":
            quote = c
        elif c in "([{":
            stack.append(c)
        elif c in pairs:
            assert stack and stack.pop() == pairs[c], f"{name}: unmatched {c} at {i}"
        i += 1
    assert quote is None, f"{name}: unclosed string"
    assert not stack, f"{name}: unclosed delimiter"

for name, source in (
    ("Finder QML", finder_qml), ("Divider QML", divider_qml),
    ("Downloads QML", downloads_qml), ("Launchpad QML", launchpad_window),
    ("Launchpad tile", tile), ("layout.js", layout),
):
    balanced(name, source)

print("Dock composition, Downloads stack, packaging, migration and Launchpad wiring are consistent.")
