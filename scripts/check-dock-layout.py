#!/usr/bin/env python3
"""Small wiring checks for the Plasma dock integration."""
import json
from pathlib import Path

layout = Path("assets/layout.js").read_text()
prepare = Path("scripts/prepare.sh").read_text()
package = Path("scripts/build-desktop-package.sh").read_text()
desktop_pkg = Path("desktop-package/PKGBUILD").read_text()
defaults = Path("desktop-package/tackintosh-defaults").read_text()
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
assert "grid.movementStarted.connect(previewAdapter.viewScrolled)" in finder_qml
assert "Kirigami.Theme.colorsChanged.connect(previewAdapter.adapterPaletteChanged)" in finder_qml
assert 'encodeURIComponent(path).replace(/%2F/g, "/")' in finder_qml
assert "grid.currentItem" in finder_qml
assert "recentFiles.run(index)" in finder_qml
assert "This section is empty" in finder_qml
assert 'dock.addWidget("org.kde.plasma.trash")' in layout
assert layout.index('dock.addWidget("org.tackintosh.dockfinder")') < layout.index('dock.addWidget("org.tackintosh.dockseparator")') < layout.index('dock.addWidget("org.kde.plasma.trash")')
assert 'applications:org.kde.ark.desktop' in layout
assert "dock.height = 76" in layout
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

assert "file://" in finder_qml and "encodeURI(path)" in finder_qml
assert "def ensure_dock_utilities" in defaults and "ensure_dock_utilities()" in defaults
assert 'typeof knownWidgetTypes !== "undefined"' in defaults
assert '"TACKINTOSH_DOCK_UTILITIES_READY"' in defaults
assert '"TACKINTOSH_DOCK_UTILITIES_PENDING"' in defaults
assert 'dock.widgets(required[0]).length > 0' in defaults
assert 'dock.widgets(required[1]).length > 0' in defaults
assert 'dock.widgets(required[2]).length > 0' in defaults
assert finder_metadata["KPlugin"]["License"] == metadata["KPlugin"]["License"] == "GPL-3.0-or-later"
assert "launchpadSurface.height * 0.2" in launchpad_window

# Real syntax checks, not only string matching.
compile(defaults, "tackintosh-defaults", "exec")


def balanced(name, text):
    """Braces, brackets and parentheses must pair up (strings and comments skipped)."""
    stack, i, pairs = [], 0, {")": "(", "]": "[", "}": "{"}
    while i < len(text):
        c = text[i]
        if text.startswith("//", i):
            i = text.find("\n", i) if "\n" in text[i:] else len(text)
        elif text.startswith("/*", i):
            i = text.find("*/", i) + 2
        elif c in "\"'`":
            j = i + 1
            while text[j] != c:
                j += 2 if text[j] == "\\" else 1
            i = j
        elif c in "([{":
            stack.append(c)
        elif c in pairs:
            assert stack and stack.pop() == pairs[c], f"{name}: unbalanced {c} near offset {i}"
        i += 1
    assert not stack, f"{name}: unclosed {stack[-1]}"


for qml in (finder_qml, divider_qml, launchpad_window, tile):
    balanced("QML", qml)
balanced("layout.js", layout)

print("Dock layout, unified Finder popup, Launchpad action, divider packaging and metadata are wired.")
