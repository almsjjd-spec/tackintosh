#!/usr/bin/env python3
"""Small wiring checks for the Plasma dock integration."""
import json
from pathlib import Path

layout = Path("assets/layout.js").read_text()
prepare = Path("scripts/prepare.sh").read_text()
package = Path("scripts/build-desktop-package.sh").read_text()
desktop_pkg = Path("desktop-package/PKGBUILD").read_text()
tile = Path("launchpad/org.tackintosh.launchpad/contents/ui/LaunchpadTile.qml").read_text()
finder_metadata_path = Path("dockfinder/org.tackintosh.dockfinder/metadata.json")
finder_qml = Path("dockfinder/org.tackintosh.dockfinder/contents/ui/main.qml").read_text()
metadata_path = Path("dockseparator/org.tackintosh.dockseparator/metadata.json")
divider_qml = Path("dockseparator/org.tackintosh.dockseparator/contents/ui/main.qml").read_text()
metadata = json.loads(metadata_path.read_text())
finder_metadata = json.loads(finder_metadata_path.read_text())

assert 'tasks.writeConfig("sortingStrategy", 1)' in layout
assert 'tasks.writeConfig("launchInPlace", true)' in layout
assert 'tasks.writeConfig("separateLaunchers", false)' in layout
assert 'tasks.writeConfig("showToolTips", true)' in layout
assert 'dock.addWidget("org.tackintosh.dockfinder")' in layout
assert "addDockFolderStack" not in layout
assert 'recentlyused:/files' in finder_qml
assert 'recentlyused:/locations' in finder_qml
assert 'xdg-user-dir DOWNLOAD' in finder_qml
assert "Behavior on opacity" in finder_qml and "Behavior on scale" in finder_qml
assert "Kirigami.Theme.backgroundColor" in finder_qml
assert "Recent Files" in finder_qml and "Recent Folders" in finder_qml and "Downloads" in finder_qml
assert "Folder.FolderModel" in finder_qml
assert "Folder.ItemViewAdapter" in finder_qml
assert "previews: true" in finder_qml
assert "adapterIconSize: 128" in finder_qml
assert "grid.currentItem" in finder_qml
assert "recentFiles.run(index)" in finder_qml
assert "This section is empty" in finder_qml
assert 'dock.addWidget("org.kde.plasma.trash")' in layout
assert layout.index('dock.addWidget("org.tackintosh.dockseparator")') < layout.index('dock.addWidget("org.tackintosh.dockfinder")') < layout.index('dock.addWidget("org.kde.plasma.trash")')
assert 'action.text = "Pin to Dock"' in tile
launchpad_window = Path("launchpad/org.tackintosh.launchpad/contents/ui/LaunchpadWindow.qml").read_text()
assert "dockDropActive" in launchpad_window
assert "function pinToDock(key)" in launchpad_window
assert 'appsModel.trigger(i, "addToTaskManager", null)' in launchpad_window
assert '"Add to Dock"' in launchpad_window
assert "Behavior on opacity" in launchpad_window
assert "kio-extras" in prepare
assert "'kio-extras'" in desktop_pkg
assert "step_dock_separator" in prepare
assert 'org.tackintosh.dockseparator' in prepare
assert 'dockseparator' in package.split('git -C "$REPO" rev-list --count HEAD --', 1)[1].split('2>/dev/null', 1)[0]
assert finder_metadata["KPlugin"]["Id"] == "org.tackintosh.dockfinder"
assert finder_metadata["KPackageStructure"] == "Plasma/Applet"
assert "org.tackintosh.dockfinder" in prepare
assert "step_dock_finder" in prepare
assert "dockfinder" in package.split('git -C "$REPO" rev-list --count HEAD --', 1)[1].split('2>/dev/null', 1)[0]
assert 'Plasmoid.icon: "folder"' in finder_qml
assert metadata["KPlugin"]["Id"] == "org.tackintosh.dockseparator"
assert metadata["KPackageStructure"] == "Plasma/Applet"
assert metadata["X-Plasma-API-Minimum-Version"] == "6.0"
assert "PlasmoidItem" in divider_qml
assert "Kirigami.Theme.textColor" in divider_qml

print("Dock layout, unified Finder popup, Launchpad action, divider packaging and metadata are wired.")
