#!/usr/bin/env python3
"""Small wiring checks for the Plasma dock integration."""
import json
from pathlib import Path

layout = Path("assets/layout.js").read_text()
prepare = Path("scripts/prepare.sh").read_text()
package = Path("scripts/build-desktop-package.sh").read_text()
desktop_pkg = Path("desktop-package/PKGBUILD").read_text()
tile = Path("launchpad/org.tackintosh.launchpad/contents/ui/LaunchpadTile.qml").read_text()
metadata_path = Path("dockseparator/org.tackintosh.dockseparator/metadata.json")
divider_qml = Path("dockseparator/org.tackintosh.dockseparator/contents/ui/main.qml").read_text()
metadata = json.loads(metadata_path.read_text())

assert 'tasks.writeConfig("sortingStrategy", 1)' in layout
assert 'tasks.writeConfig("launchInPlace", true)' in layout
assert 'tasks.writeConfig("separateLaunchers", false)' in layout
assert 'tasks.writeConfig("showToolTips", true)' in layout
assert '"recentlyused:/files/?limit=12"' in layout
assert '"recentlyused:/locations/?limit=8"' in layout
assert 'userDataPath("downloads")' in layout
assert 'dock.addWidget("org.kde.plasma.trash")' in layout
assert 'dock.addWidget("org.tackintosh.dockseparator")' in layout
assert 'action.text = "Pin to Dock"' in tile
assert "kio-extras" in prepare
assert "'kio-extras'" in desktop_pkg
assert "step_dock_separator" in prepare
assert 'org.tackintosh.dockseparator' in prepare
assert 'dockseparator' in package.split('git -C "$REPO" rev-list --count HEAD --', 1)[1].split('2>/dev/null', 1)[0]
assert metadata["KPlugin"]["Id"] == "org.tackintosh.dockseparator"
assert metadata["KPackageStructure"] == "Plasma/Applet"
assert metadata["X-Plasma-API-Minimum-Version"] == "6.0"
assert "PlasmoidItem" in divider_qml
assert "Kirigami.Theme.textColor" in divider_qml

print("Dock layout, Launchpad action, divider packaging and metadata are wired.")
