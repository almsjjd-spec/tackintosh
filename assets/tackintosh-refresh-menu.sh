#!/usr/bin/env bash
# Adds "Refresh Desktop" to the desktop right-click menu (and makes F5 do the same), and
# makes the desktop icons flash briefly when you refresh, like Windows does.
# Plasma already has a refresh action but only wires it to the F5 key, so this edits the
# desktop's QML file. It only writes the file if every edit matched, and a pacman hook runs
# it again after plasma-desktop updates.
D=/usr/share/plasma/plasmoids/org.kde.desktopcontainment/contents/ui
L="$D/FolderViewLayer.qml"
V="$D/FolderView.qml"
MARK=/usr/share/tackintosh/refresh-menu.patched

if [ ! -f "$L" ] || [ ! -f "$V" ]; then
    echo "[tackintosh] WARNING: desktop files not found - no Refresh in the right-click menu"
    exit 0
fi
if grep -q 'tackintosh refresh' "$L"; then
    mkdir -p "$(dirname "$MARK")"; touch "$MARK"
    exit 0   # already done
fi

tmpL=$(mktemp); tmpV=$(mktemp)
cp "$L" "$tmpL"; cp "$V" "$tmpV"

# 1) put the model's "refresh" action into the menu, after "Icons"
sed -i 's/property var sharedActions: \["newMenu", "paste", "undo", "emptyTrash"\]/property var sharedActions: ["newMenu", "paste", "undo", "emptyTrash", "refresh"]/' "$tmpL"

# 2) the flash animation, placed just before the file's top-level Component.onCompleted
sed -i '/^    Component\.onCompleted: {$/i\
    // tackintosh refresh: the icons blink once when the desktop is refreshed, like Windows.\
    SequentialAnimation {\
        id: tackintoshRefreshFlash\
        NumberAnimation { target: folderView; property: "opacity"; to: 0; duration: 90 }\
        PauseAnimation { duration: 110 }\
        NumberAnimation { target: folderView; property: "opacity"; to: 1; duration: 150 }\
    }\
' "$tmpL"

# 3) start the flash whenever the refresh action runs
sed -i '/Plasmoid\.contextualActions\.push(actionSeparator);/a\
\
        const tackintoshRefresh = folderView.model.action("refresh");\
        if (tackintoshRefresh) {\
            tackintoshRefresh.triggered.connect(() => tackintoshRefreshFlash.restart());\
        }' "$tmpL"

# 4) F5 goes through the same action so it flashes too
sed -i 's/^\( *\)dir\.refresh();$/\1dir.action("refresh").trigger();/' "$tmpV"

ok=1
grep -q '"emptyTrash", "refresh"\]' "$tmpL" || ok=0
grep -q 'id: tackintoshRefreshFlash' "$tmpL" || ok=0
grep -q 'tackintoshRefreshFlash.restart' "$tmpL" || ok=0
grep -q 'dir.action("refresh").trigger();' "$tmpV" || ok=0
if [ "$ok" -ne 1 ]; then
    echo "[tackintosh] WARNING: desktop menu file looks different from expected - Refresh not added"
    rm -f "$tmpL" "$tmpV" "$MARK"
    exit 0
fi

cat "$tmpL" > "$L"; cat "$tmpV" > "$V"
rm -f "$tmpL" "$tmpV"
mkdir -p "$(dirname "$MARK")"; touch "$MARK"
echo "[tackintosh] desktop menu: Refresh added (icons flash when refreshed)"
exit 0
