/*
    The full-screen window: blurred background, search box, pages of app icons.
    Built on Plasma's DashboardWindow, like the Application Dashboard.
    SPDX-License-Identifier: GPL-2.0-or-later
*/
pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.extras as PlasmaExtras
import org.kde.plasma.private.kicker as Kicker

import "arrange.js" as Arrange

Kicker.DashboardWindow {
    id: root

    required property Kicker.RootModel rootModel
    required property Kicker.RunnerModel runnerModel
    property var appsModel: null

    // Where each item sits: { key: slot number }. An item is an app (its id) or a folder
    // ("folder:<id>"). Slots run left to right, then down, then on to the next page.
    // Empty slots are allowed. The rules themselves are in arrange.js.
    property string savedLayout: ""
    property string savedFolders: ""
    property var slotOf: ({})
    property int usedPages: 1
    signal layoutEdited(string layout)
    signal foldersEdited(string foldersJson)

    // Folders: { id: { name, apps } }, the folder each app is in, and the folder ids in order.
    property var folders: ({})
    property var folderOf: ({})
    property var folderIds: []
    property int revision: 0
    // The id of the folder that is open right now, or "".
    property string openFolder: ""
    // True while the open folder's name is being typed.
    property bool renaming: false

    readonly property int perPage: columns * rowCount

    function currentOrder() {
        const order = [];
        for (let i = 0; i < keys.count; ++i) {
            const o = keys.objectAt(i);
            if (o) order.push(o.key);
        }
        return order;
    }

    function applyState(r) {
        folders = r.folders;
        folderOf = r.folderOf;
        folderIds = r.folderIds;
        slotOf = r.slots;
        if (folders[openFolder] === undefined) openFolder = "";
        revision += 1;
        countPages();
    }

    function rebuild() {
        const order = currentOrder();
        // The app list can be empty for a moment while it reloads; keep what we have then.
        if (order.length === 0) return;
        applyState(Arrange.settle(Arrange.parse(savedLayout), Arrange.parse(savedFolders), order));
    }

    // Apply a change made by the user and save it.
    function commit(change) {
        const order = currentOrder();
        if (order.length === 0) return;
        applyState(Arrange.settle(change.slots, change.folders, order));
        layoutEdited(JSON.stringify(slotOf));
        foldersEdited(JSON.stringify(folders));
    }

    function countPages() {
        let last = 0;
        for (const k in slotOf) last = Math.max(last, slotOf[k]);
        usedPages = Math.floor(last / perPage) + 1;
    }

    function moveItem(key, slot) {
        commit({ slots: Arrange.move(slotOf, key, slot), folders: folders });
    }

    function addToFolder(key, id) {
        if (folders[id] === undefined || folderOf[key] !== undefined) return;
        commit(Arrange.addToFolder(slotOf, folders, key, id));
    }

    function removeFromFolder(key) {
        if (folderOf[key] === undefined) return;
        commit(Arrange.removeFromFolder(slotOf, folders, key));
    }

    function dissolveFolder(id) {
        if (folders[id] === undefined) return;
        commit(Arrange.dissolveFolder(slotOf, folders, id));
    }

    function renameFolder(id, name) {
        if (folders[id] === undefined) return;
        const clean = (name || "").trim() || "Folder";
        if (folders[id].name === clean) return;
        commit({ slots: slotOf, folders: Arrange.renameFolder(folders, id, clean) });
    }

    // Dropping an app on the middle of another app makes a folder; on a folder it joins it.
    // Anywhere else in a cell, the two items trade places.
    function dropItem(key, isFolder, p) {
        const col = Math.max(0, Math.min(columns - 1, Math.floor(p.x / cellW)));
        const row = Math.max(0, Math.min(rowCount - 1, Math.floor(p.y / cellH)));
        const target = grid.currentPage * perPage + row * columns + col;
        const inCentre = Math.abs(p.x - (col + 0.5) * cellW) < cellW * 0.28
            && Math.abs(p.y - (row + 0.5) * cellH) < cellH * 0.3;
        const other = Arrange.occupant(slotOf, target, key);
        grid.dragging = false;
        grid.edge = 0;
        if (other !== "" && !isFolder && inCentre) {
            if (other.startsWith("folder:")) {
                addToFolder(key, other.substring(7));
            } else {
                commit(Arrange.createFolder(slotOf, folders, key, other, Arrange.newFolderId()));
            }
        } else {
            moveItem(key, target);
        }
        grid.snapTo(grid.currentPage);
    }

    // Keeps a dragged tile under the pointer and turns the page when it nears a side.
    function dragMove(tile, px, py) {
        const p = tile.mapToItem(grid, px, py);
        grid.dragging = true;
        grid.edge = p.x < cellW * 0.25 ? -1 : (p.x > grid.width - cellW * 0.25 ? 1 : 0);
        const q = tile.mapToItem(strip, px, py);
        tile.dragX = q.x - tile.width / 2;
        tile.dragY = q.y - tile.height / 2;
    }

    // Right-click entries.
    function appExtras(key) {
        const list = [];
        const subs = [];
        folderIds.forEach(id => subs.push({ text: folders[id].name, actionId: "_lp_tofolder", actionArgument: id }));
        if (subs.length > 0) {
            list.push({ text: "Add to Folder", icon: "folder", subActions: subs });
        }
        return list;
    }

    function folderAppExtras(key) {
        return [{ text: "Remove from Folder", icon: "edit-undo", actionId: "_lp_unfolder" }];
    }

    function appAction(key, actionId, actionArgument) {
        if (actionId === "_lp_tofolder") {
            addToFolder(key, actionArgument);
        } else if (actionId === "_lp_unfolder") {
            removeFromFolder(key);
        }
    }

    function folderAction(id, actionId) {
        if (actionId === "_lp_rename") {
            openFolder = id;
            renaming = true;
            Qt.callLater(() => {
                nameField.forceActiveFocus();
                nameField.selectAll();
            });
        } else if (actionId === "_lp_dissolve") {
            dissolveFolder(id);
        }
    }

    // The icons of the first apps in a folder, for its picture in the grid.
    // (`rev` is only here so the picture is refreshed whenever the layout changes.)
    function folderIcons(id, rev) {
        const f = folders[id];
        const icons = [];
        if (!f) return icons;
        for (let n = 0; n < f.apps.length && icons.length < 4; ++n) {
            for (let i = 0; i < keys.count; ++i) {
                const o = keys.objectAt(i);
                if (o && o.key === f.apps[n]) {
                    icons.push(o.model.decoration);
                    break;
                }
            }
        }
        return icons;
    }

    onPerPageChanged: countPages()


    signal interactionConcluded()

    readonly property bool searching: searchField.text !== ""

    // Grid size: about 7 x 5 icons on a full HD screen, fewer on small ones.
    readonly property int columns: width >= 1700 ? 7 : (width >= 1250 ? 6 : (width >= 900 ? 5 : 4))
    readonly property int cellW: Math.floor(Math.min(width * 0.82, columns * 190) / columns)
    readonly property int iconSize: Math.max(48, Math.min(112, Math.round(cellW * 0.55)))
    readonly property int cellH: Math.round(iconSize + Kirigami.Units.gridUnit * 3.4)
    readonly property int rowCount: Math.max(2, Math.min(5, Math.floor((height - Kirigami.Units.gridUnit * 14) / cellH)))

    // Typing goes to the search box, except while a folder is open: then it goes to the
    // folder's name box, which ignores it unless the name is being edited.
    keyEventProxy: openFolder !== "" ? nameField : searchField
    backgroundColor: "transparent"

    onKeyEscapePressed: {
        if (openFolder !== "") {
            openFolder = "";
        } else if (searching) {
            searchField.clear();
        } else {
            root.interactionConcluded();
        }
    }

    onActiveChanged: {
        if (!active && visible) {
            root.interactionConcluded();
        }
    }

    onOpenFolderChanged: {
        renaming = false;
        if (openFolder !== "" && folders[openFolder] !== undefined) {
            nameField.text = folders[openFolder].name;
        }
    }

    onVisibleChanged: {
        openFolder = "";
        searchField.clear();
        grid.currentPage = 0;
        if (visible) {
            searchField.forceActiveFocus(Qt.OtherFocusReason);
            openAnimation.restart();
        }
    }

    function launchFirstResult() {
        for (let i = 0; i < runnerModel.count; ++i) {
            const m = runnerModel.modelForRow(i);
            if (m && m.count > 0) {
                if (m.trigger(0, "", null)) {
                    root.interactionConcluded();
                }
                return;
            }
        }
    }

    mainItem: MouseArea {
        id: rootItem

        anchors.fill: parent

        // Light text on a dark, blurred background.
        Kirigami.Theme.colorSet: Kirigami.Theme.Complementary
        Kirigami.Theme.inherit: false

        // Clicking the empty background closes the launcher, as in Launchpad.
        onClicked: root.interactionConcluded()

        Instantiator {
            id: keys

            model: root.appsModel
            delegate: QtObject {
                required property var model
                readonly property string key: model.favoriteId || model.display
            }
            onObjectAdded: Qt.callLater(root.rebuild)
            onObjectRemoved: Qt.callLater(root.rebuild)
        }

        Rectangle {
            anchors.fill: parent
            color: "black"
            opacity: 0.45
        }

        Item {
            id: content

            anchors.fill: parent

            ParallelAnimation {
                id: openAnimation

                NumberAnimation {
                    target: content
                    property: "opacity"
                    from: 0
                    to: 1
                    duration: 180
                }
                NumberAnimation {
                    target: content
                    property: "scale"
                    from: 1.06
                    to: 1
                    duration: 220
                    easing.type: Easing.OutCubic
                }
            }

            PlasmaExtras.SearchField {
                id: searchField

                anchors.horizontalCenter: parent.horizontalCenter
                y: Kirigami.Units.gridUnit * 3
                width: Kirigami.Units.gridUnit * 16
                placeholderText: "Search"
                focus: true

                function clear() {
                    text = "";
                }

                onTextChanged: root.runnerModel.query = text
                onAccepted: root.launchFirstResult()

                Keys.onPressed: event => {
                    // Left / Right turn the pages while the search box is empty; once you
                    // type something they move the cursor in the text as usual.
                    const noText = !root.searching;
                    if (event.key === Qt.Key_PageDown || (noText && event.key === Qt.Key_Right)) {
                        grid.snapTo(grid.currentPage + 1);
                        event.accepted = true;
                    } else if (event.key === Qt.Key_PageUp || (noText && event.key === Qt.Key_Left)) {
                        grid.snapTo(grid.currentPage - 1);
                        event.accepted = true;
                    }
                }
            }

            // ---- the pages of apps ----
            Item {
                id: pager

                visible: !root.searching
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.top: searchField.bottom
                anchors.topMargin: Kirigami.Units.gridUnit * 2
                width: root.cellW * root.columns
                height: root.cellH * root.rowCount

                Item {
                    id: grid

                    anchors.fill: parent
                    clip: true

                    property int currentPage: 0
                    property bool dragging: false
                    property int edge: 0
                    // one spare empty page while dragging
                    readonly property int pageCount: root.usedPages + (dragging ? 1 : 0)

                    function snapTo(page) {
                        currentPage = Math.max(0, Math.min(pageCount - 1, page));
                    }

                    // Holding a dragged icon at the left or right side turns the page.
                    Timer {
                        interval: 700
                        repeat: true
                        running: grid.dragging && grid.edge !== 0
                        onTriggered: grid.snapTo(grid.currentPage + grid.edge)
                    }

                    Item {
                        id: strip

                        width: grid.width * grid.pageCount
                        height: grid.height
                        x: -grid.currentPage * grid.width

                        Behavior on x {
                            NumberAnimation { duration: 260; easing.type: Easing.OutCubic }
                        }

                        Repeater {
                            model: root.appsModel

                            delegate: LaunchpadTile {
                                id: appTile

                                readonly property string key: model.favoriteId || model.display
                                readonly property int slot: root.slotOf[key] ?? index
                                property real dragX: 0
                                property real dragY: 0

                                // apps inside a folder are shown in the folder, not here
                                visible: root.folderOf[key] === undefined
                                width: root.cellW
                                height: root.cellH
                                x: held ? dragX : Math.floor(slot / root.perPage) * grid.width + (slot % root.columns) * root.cellW
                                y: held ? dragY : Math.floor((slot % root.perPage) / root.columns) * root.cellH
                                z: held ? 5 : 0
                                draggable: true
                                sourceModel: root.appsModel
                                iconSize: root.iconSize
                                extraActions: root.appExtras(key)

                                onLaunched: root.interactionConcluded()
                                onExtraAction: (actionId, actionArgument) => root.appAction(key, actionId, actionArgument)
                                onDragged: (px, py) => root.dragMove(appTile, px, py)
                                onDropped: (px, py) => root.dropItem(key, false, appTile.mapToItem(grid, px, py))
                            }
                        }

                        Repeater {
                            model: root.folderIds

                            delegate: FolderTile {
                                id: folderTile

                                required property string modelData

                                readonly property string key: "folder:" + modelData
                                readonly property int slot: root.slotOf[key] ?? 0
                                property real dragX: 0
                                property real dragY: 0

                                width: root.cellW
                                height: root.cellH
                                x: held ? dragX : Math.floor(slot / root.perPage) * grid.width + (slot % root.columns) * root.cellW
                                y: held ? dragY : Math.floor((slot % root.perPage) / root.columns) * root.cellH
                                z: held ? 5 : 0
                                iconSize: root.iconSize
                                name: root.folders[modelData] ? root.folders[modelData].name : ""
                                icons: root.folderIcons(modelData, root.revision)
                                extraActions: [
                                    { text: "Rename", icon: "edit-rename", actionId: "_lp_rename" },
                                    { text: "Dissolve Folder", icon: "edit-delete", actionId: "_lp_dissolve" }
                                ]

                                onOpened: root.openFolder = modelData
                                onExtraAction: (actionId, actionArgument) => root.folderAction(modelData, actionId)
                                onDragged: (px, py) => root.dragMove(folderTile, px, py)
                                onDropped: (px, py) => root.dropItem(key, true, folderTile.mapToItem(grid, px, py))
                            }
                        }
                    }
                }

                // Mouse wheel / touchpad: one page per scroll. This sits on top of the grid
                // (the grid would otherwise swallow the wheel) and lets clicks pass through.
                MouseArea {
                    anchors.fill: parent
                    z: 10
                    acceptedButtons: Qt.NoButton
                    onWheel: wheel => {
                        wheel.accepted = true;
                        if (wheelLock.running) {
                            // still the same scroll (or its touchpad glide): keep waiting
                            wheelLock.restart();
                            return;
                        }
                        const d = Math.abs(wheel.angleDelta.y) >= Math.abs(wheel.angleDelta.x)
                            ? wheel.angleDelta.y : wheel.angleDelta.x;
                        if (d < 0) {
                            grid.snapTo(grid.currentPage + 1);
                        } else if (d > 0) {
                            grid.snapTo(grid.currentPage - 1);
                        }
                        wheelLock.restart();
                    }
                }

                Timer {
                    id: wheelLock

                    interval: 250
                }

                // Page dots.
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.top: parent.bottom
                    anchors.topMargin: Kirigami.Units.gridUnit
                    spacing: Kirigami.Units.gridUnit * 0.7
                    visible: grid.pageCount > 1

                    Repeater {
                        model: grid.pageCount

                        Rectangle {
                            id: dot

                            required property int index

                            width: Kirigami.Units.gridUnit * 0.6
                            height: width
                            radius: width / 2
                            color: "white"
                            opacity: dot.index === grid.currentPage ? 0.95 : 0.35

                            MouseArea {
                                anchors.fill: parent
                                anchors.margins: -Kirigami.Units.smallSpacing
                                onClicked: grid.snapTo(dot.index)
                            }
                        }
                    }
                }
            }

            // ---- search results ----
            ListView {
                id: results

                visible: root.searching
                anchors.top: searchField.bottom
                anchors.topMargin: Kirigami.Units.gridUnit * 2
                anchors.bottom: parent.bottom
                anchors.bottomMargin: Kirigami.Units.gridUnit * 2
                anchors.horizontalCenter: parent.horizontalCenter
                width: root.cellW * root.columns
                clip: true
                spacing: Kirigami.Units.largeSpacing
                model: root.runnerModel

                delegate: ColumnLayout {
                    id: section

                    required property int index

                    readonly property var sectionModel: root.runnerModel.modelForRow(index)

                    width: results.width
                    visible: sectionModel !== null && sectionModel !== undefined && sectionModel.count > 0
                    // Layouts do not size themselves inside a ListView, so do it here.
                    height: visible ? implicitHeight : 0

                    PlasmaComponents.Label {
                        Layout.fillWidth: true
                        text: section.sectionModel ? section.sectionModel.description : ""
                        font.bold: true
                        opacity: 0.7
                    }

                    Flow {
                        Layout.fillWidth: true

                        Repeater {
                            model: section.sectionModel

                            delegate: LaunchpadTile {
                                width: root.cellW
                                height: root.cellH
                                sourceModel: section.sectionModel
                                iconSize: root.iconSize

                                onLaunched: root.interactionConcluded()
                            }
                        }
                    }
                }
            }

            // ---- an open folder ----
            Item {
                id: folderView

                readonly property var current: root.folders[root.openFolder]
                readonly property int count: current ? current.apps.length : 0
                readonly property int cols: Math.max(1, Math.min(count, root.columns > 5 ? 5 : 4))
                readonly property int rows: Math.max(1, Math.ceil(count / cols))

                anchors.fill: parent
                visible: current !== undefined && !root.searching
                z: 20

                // Clicking outside the folder closes the folder (not the whole launcher).
                MouseArea {
                    anchors.fill: parent
                    onClicked: root.openFolder = ""
                }

                Rectangle {
                    anchors.centerIn: parent
                    width: folderView.cols * root.cellW + Kirigami.Units.gridUnit * 4
                    height: folderView.rows * root.cellH + Kirigami.Units.gridUnit * 8
                    radius: 28
                    color: Qt.rgba(0.1, 0.1, 0.13, 0.88)
                    border.width: 1
                    border.color: Qt.rgba(1, 1, 1, 0.18)

                    // keeps clicks on the panel from closing the folder
                    MouseArea {
                        anchors.fill: parent
                    }

                    PlasmaComponents.TextField {
                        id: nameField

                        anchors.top: parent.top
                        anchors.topMargin: Kirigami.Units.gridUnit * 1.5
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: Kirigami.Units.gridUnit * 14
                        horizontalAlignment: Text.AlignHCenter
                        placeholderText: "Folder name"
                        readOnly: !root.renaming

                        onEditingFinished: {
                            root.renaming = false;
                            root.renameFolder(root.openFolder, text);
                        }
                    }

                    // Click the name to change it.
                    MouseArea {
                        anchors.fill: nameField
                        enabled: !root.renaming
                        onClicked: {
                            root.renaming = true;
                            nameField.forceActiveFocus();
                            nameField.selectAll();
                        }
                    }

                    Flow {
                        anchors.top: nameField.bottom
                        anchors.topMargin: Kirigami.Units.gridUnit * 1.5
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: folderView.cols * root.cellW

                        Repeater {
                            model: root.appsModel

                            delegate: LaunchpadTile {
                                readonly property string key: model.favoriteId || model.display

                                visible: root.openFolder !== "" && root.folderOf[key] === root.openFolder
                                width: root.cellW
                                height: root.cellH
                                sourceModel: root.appsModel
                                iconSize: root.iconSize
                                extraActions: root.folderAppExtras(key)

                                onLaunched: root.interactionConcluded()
                                onExtraAction: (actionId, actionArgument) => root.appAction(key, actionId, actionArgument)
                            }
                        }
                    }
                }
            }
        }
    }
}
