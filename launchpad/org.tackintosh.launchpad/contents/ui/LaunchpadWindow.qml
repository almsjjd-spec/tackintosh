/*
    The full-screen window: blurred background, search box, pages of app icons.
    Built on Plasma's DashboardWindow, like the Application Dashboard.

    SPDX-FileCopyrightText: 2015 Eike Hein <hein@kde.org>
    SPDX-FileCopyrightText: 2026 tackintosh contributors
    SPDX-License-Identifier: GPL-2.0-or-later
*/
pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import org.kde.layershell as LayerShell
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.extras as PlasmaExtras
import org.kde.plasma.private.kicker as Kicker

import "arrange.js" as Arrange

Kicker.DashboardWindow {
    id: root

    // A full-screen layer-shell surface, so the blur also covers the strip around the Dock.
    // It sits on the Top layer and main.qml lifts the Dock to Overlay while it is open: KWin
    // stacks a higher layer above a lower one however old each window is.
    // dockSpace is the height the grid keeps clear for the Dock.
    property int dockSpace: 0
    LayerShell.Window.scope: "tackintosh-launchpad"
    LayerShell.Window.layer: LayerShell.Window.LayerTop
    // -1: cover the space panels reserve for themselves.
    LayerShell.Window.exclusionZone: -1
    LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorBottom
        | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityOnDemand

    // Follows the light or dark theme (set by main.qml).
    property bool dark: true
    readonly property color ink: dark ? "white" : "#1d1d1f"
    readonly property color outline: dark ? Qt.rgba(0, 0, 0, 0.55) : Qt.rgba(1, 1, 1, 0.7)
    readonly property color surface: dark ? Qt.rgba(0.16, 0.16, 0.18, 0.92) : Qt.rgba(0.96, 0.96, 0.97, 0.94)

    // Apps whose package can be removed, and the one waiting for confirmation.
    property var removable: ({})
    property string confirmKey: ""
    property string confirmName: ""
    signal uninstallRequested(string key)

    function askUninstall(key, name) {
        confirmName = name;
        confirmKey = key;
    }

    property int folderPage: 0

    // "" keeps the hand-made order; see Arrange.sortSlots for the others.
    property string sortMode: ""
    property string savedUses: ""
    signal sortEdited(string mode)
    signal usesEdited(string usesJson)
    // Why the last folder name was refused.
    property string nameError: ""
    onRenamingChanged: if (renaming) nameError = ""

    // The tile being dragged (drawn by a copy above everything), and whether an app has been
    // held outside its folder long enough for the folder to get out of the way.
    property Item dragTile: null
    property point ghostPoint: Qt.point(0, 0)
    property bool draggingOut: false

    function moveGhost(tile, px, py) {
        dragTile = tile;
        ghostPoint = tile.mapToItem(content, px, py);
    }

    function outsideFolder(tile, px, py) {
        const p = tile.mapToItem(folderPanel, px, py);
        return p.x < 0 || p.y < 0 || p.x > folderPanel.width || p.y > folderPanel.height;
    }

    // An app being dragged inside an open folder. Held outside it for a moment, the folder
    // closes and the drag carries on over the grid.
    function folderDrag(tile, px, py) {
        moveGhost(tile, px, py);
        if (draggingOut) {
            hoverGrid(tile, tile.key, px, py);
            return;
        }
        dragPoint = tile.mapToItem(grid, px, py);
        if (!outsideFolder(tile, px, py)) leaveTimer.stop();
        else if (!leaveTimer.running) leaveTimer.start();
        const q = tile.mapToItem(folderFlow, px, py);
        tile.dragX = q.x - tile.width / 2;
        tile.dragY = q.y - tile.height / 2;
    }

    function dropFromFolder(tile, key, px, py) {
        leaveTimer.stop();
        if (!draggingOut) {
            if (!outsideFolder(tile, px, py)) {
                endDrag();
                return;
            }
            hoverGrid(tile, key, px, py);
        }
        dropItem(key);
    }

    required property Kicker.RootModel rootModel
    required property Kicker.RunnerModel runnerModel
    property var appsModel: null

    // Where each item sits: { key: slot number }. An item is an app (its id) or a folder
    // ("folder:<id>"). Slots run left to right, then down, then on to the next page.
    // There are never gaps: apps always sit next to each other. The rules are in arrange.js.
    property string savedLayout: ""
    property string savedFolders: ""
    property string savedHidden: ""
    signal hiddenEdited(string hiddenJson)
    // Apps hidden from the Launchpad (still found by search): a list, and the same as a lookup.
    property var hiddenKeys: []
    property var hiddenMap: ({})
    // False until the saved layout has been read once. Nothing is saved before that.
    property bool ready: false
    property var slotOf: ({})
    property int usedPages: 1
    property int itemCount: 0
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

    // While an app or folder is being dragged: which one, and the spot under the pointer (in
    // the grid's own coordinates).
    property string dragKey: ""
    property int dragTarget: -1
    property point dragPoint: Qt.point(0, 0)

    // Where everything is drawn: the real layout, or, while dragging, the layout with a gap
    // opened where the dragged item would land (the other apps slide aside to show it).
    // Drag one app onto another (or onto a folder) to group them.
    property string mergeKey: ""
    property int pendingSlot: -1
    // Jiggle mode (press and hold, or hold Alt) and the keyboard selection.
    property bool editing: false
    property int kbSlot: -1
    property point folderOrigin: Qt.point(width / 2, height / 2)

    function keyAt(slot) {
        return Object.keys(shownSlots).find(k => shownSlots[k] === slot && k !== dragKey) || "";
    }

    function moveSelection(step) {
        if (itemCount === 0) return;
        kbSlot = kbSlot < 0 ? grid.currentPage * perPage : Math.max(0, Math.min(itemCount - 1, kbSlot + step));
        grid.snapTo(Math.floor(kbSlot / perPage));
    }

    function activateSelection() {
        const key = keyAt(kbSlot);
        for (let i = 0; i < strip.children.length; ++i) {
            const t = strip.children[i];
            if (t.key === key && t.visible) {
                if (t.opened) t.opened(); else t.activate();
                return;
            }
        }
    }

    // Keyboard selection inside an open folder.
    property int kbFolder: -1
    function folderTiles() {
        const list = [];
        for (let i = 0; i < folderFlow.children.length; ++i) {
            const t = folderFlow.children[i];
            if (t.key !== undefined && t.pos >= 0) list.push(t);
        }
        return list.sort((a, b) => a.pos - b.pos);
    }
    function folderKey(event) {
        if (renaming) return;
        const steps = {};
        steps[Qt.Key_Left] = -1;
        steps[Qt.Key_Backtab] = -1;
        steps[Qt.Key_Right] = 1;
        steps[Qt.Key_Tab] = 1;
        steps[Qt.Key_Up] = -folderView.cols;
        steps[Qt.Key_Down] = folderView.cols;
        const tiles = folderTiles();
        if (steps[event.key] !== undefined && tiles.length > 0) {
            kbFolder = kbFolder < 0 ? 0 : Math.max(0, Math.min(tiles.length - 1, kbFolder + steps[event.key]));
            folderPage = Math.floor(kbFolder / 4);
            event.accepted = true;
        } else if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && tiles[kbFolder]) {
            tiles[kbFolder].activate();
            event.accepted = true;
        }
    }

    function showFolder(id, tile) {
        folderOrigin = tile.mapToItem(content, tile.width / 2, tile.height / 2);
        openFolder = id;
    }

    readonly property var shownSlots: (dragKey !== "" && dragTarget >= 0)
        ? Arrange.move(slotOf, dragKey, dragTarget) : slotOf

    // Picking the apps for a new folder (right-click an empty part > New Folder).
    property bool selecting: false
    property var selectedKeys: ({})
    readonly property int selectedCount: Object.keys(selectedKeys).length

    function currentOrder() {
        const order = [];
        for (let i = 0; i < keys.count; ++i) {
            const o = keys.objectAt(i);
            if (o) order.push(o.key);
        }
        return order;
    }

    function applyState(r, hidden) {
        hiddenKeys = hidden;
        const map = {};
        hidden.forEach(k => { map[k] = true; });
        hiddenMap = map;
        folders = r.folders;
        folderOf = r.folderOf;
        folderIds = r.folderIds;
        slotOf = sortSlots(r.slots);
        if (folders[openFolder] === undefined) openFolder = "";
        revision += 1;
        ready = true;
        countPages();
    }

    function rebuild() {
        const order = currentOrder();
        // The app list can be empty for a moment while it reloads; keep what we have then.
        if (order.length === 0) return;
        const hidden = Arrange.parseList(savedHidden);
        applyState(Arrange.settle(Arrange.parse(savedLayout), Arrange.parse(savedFolders), order, hidden), hidden);
    }

    // Apply a change made by the user and save it.
    function commit(change) {
        const order = currentOrder();
        if (order.length === 0 || !ready) return;
        const hidden = change.hidden !== undefined ? change.hidden : hiddenKeys;
        applyState(Arrange.settle(change.slots, change.folders, order, hidden), hidden);
        layoutEdited(JSON.stringify(slotOf));
        foldersEdited(JSON.stringify(folders));
        if (change.hidden !== undefined) {
            hiddenEdited(JSON.stringify(hiddenKeys));
        }
    }

    function countPages() {
        let last = 0;
        for (const k in slotOf) last = Math.max(last, slotOf[k]);
        usedPages = Math.floor(last / perPage) + 1;
        itemCount = Object.keys(slotOf).length;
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
        const clean = (name || "").trim() || Arrange.uniqueName(folders, "Folder", id);
        if (folders[id].name === clean) return;
        if (Arrange.nameTaken(folders, clean, id)) {
            nameError = "There is already a folder called \u201c" + clean + "\u201d.";
            return;
        }
        commit({ slots: slotOf, folders: Arrange.renameFolder(folders, id, clean) });
    }

    function hideApp(key) {
        if (hiddenMap[key] === true) return;
        const left = Arrange.removeFromFolder(slotOf, folders, key);
        commit({ slots: left.slots, folders: left.folders, hidden: hiddenKeys.concat([key]) });
    }

    function sortSlots(slots) {
        if (sortMode === "") return slots;
        const names = {};
        const saved = Arrange.parse(savedUses);
        const uses = Object.assign({}, saved);
        for (let i = 0; i < keys.count; ++i) {
            const o = keys.objectAt(i);
            if (o) names[o.key] = o.model.display;
        }
        folderIds.forEach(id => {
            names["folder:" + id] = folders[id].name;
            uses["folder:" + id] = folders[id].apps.reduce((sum, k) => sum + (saved[k] || 0), 0);
        });
        return Arrange.sortSlots(slots, names, sortMode, uses);
    }

    function setSort(mode) {
        sortMode = mode;
        sortEdited(mode);
        commit({ slots: slotOf, folders: folders });
    }

    function countUse(key) {
        const uses = Arrange.parse(savedUses);
        uses[key] = (uses[key] || 0) + 1;
        usesEdited(JSON.stringify(uses));
    }

    // The "Sort By" submenu, with a tick after the choice in use.
    function sortMenu() {
        const choices = [["", "Manual Order"], ["az", "Name (A to Z)"], ["za", "Name (Z to A)"],
                         ["folders", "Folders First"], ["used", "Most Used"]];
        return {
            text: "Sort By",
            icon: "view-sort",
            subActions: choices.map(c => ({ text: c[1] + (sortMode === c[0] ? "  \u2713" : ""),
                                            actionId: "_lp_sort_" + c[0] }))
        };
    }

    function showHiddenApps() {
        commit({ slots: slotOf, folders: folders, hidden: [] });
    }

    // Called on every pointer move while dragging, and again when the page turns: works out
    // which spot is under the pointer. On the same page the spot only changes once the pointer
    // is well inside the next cell, so the icons do not flicker back and forth along the line
    // between two cells.
    function updateDrag() {
        if (dragKey === "") return;
        const p = dragPoint;
        const col = Math.max(0, Math.min(columns - 1, Math.floor(p.x / cellW)));
        const row = Math.max(0, Math.min(rowCount - 1, Math.floor(p.y / cellH)));
        const target = grid.currentPage * perPage + row * columns + col;
        // Resting on the middle of another item groups; near its edge makes room instead.
        const central = Math.abs(p.x - (col + 0.5) * cellW) < cellW * 0.25
            && Math.abs(p.y - (row + 0.5) * cellH) < cellH * 0.3;
        const holder = keyAt(target);
        if (central && holder !== "" && !dragKey.startsWith("folder:")) {
            mergeKey = holder;
            pendingSlot = -1;
            reorderTimer.stop();
            return;
        }
        mergeKey = "";
        if (target !== pendingSlot) {
            pendingSlot = target;
            reorderTimer.restart();
        }
    }

    // The grid side of a drag: where the item would land, and page turns near a side.
    function hoverGrid(tile, key, px, py) {
        const p = tile.mapToItem(grid, px, py);
        dragKey = key;
        dragPoint = p;
        grid.dragging = true;
        grid.edge = p.x < cellW * 0.25 ? -1 : (p.x > grid.width - cellW * 0.25 ? 1 : 0);
        updateDrag();
    }

    // Keeps a dragged tile under the pointer.
    function dragMove(tile, px, py) {
        moveGhost(tile, px, py);
        const q = tile.mapToItem(strip, px, py);
        hoverGrid(tile, tile.key, px, py);
        tile.dragX = q.x - tile.width / 2;
        tile.dragY = q.y - tile.height / 2;
    }

    function endDrag() {
        leaveTimer.stop();
        if (draggingOut) {
            openFolder = "";
            draggingOut = false;
        }
        dragTile = null;
        dragKey = "";
        dragTarget = -1;
        mergeKey = "";
        pendingSlot = -1;
        reorderTimer.stop();
        grid.dragging = false;
        grid.edge = 0;
    }

    // Letting go: the item settles into the spot that was opened for it. An app that came
    // from a folder leaves the folder first.
    function dropItem(key) {
        const onto = mergeKey;
        const target = pendingSlot >= 0 ? pendingSlot : dragTarget;
        const fromFolder = folderOf[key] !== undefined;
        const base = fromFolder ? Arrange.removeFromFolder(slotOf, folders, key)
                                : { slots: slotOf, folders: folders };
        if (onto.startsWith("folder:")) {
            if (base.folders[onto.slice(7)] !== undefined) {
                commit(Arrange.addToFolder(base.slots, base.folders, key, onto.slice(7)));
            }
        } else if (onto !== "") {
            // Just after the other app, so the new folder takes that app's place.
            const slots = Object.assign({}, base.slots);
            slots[key] = slots[onto] + 0.5;
            commit(Arrange.makeFolder(slots, base.folders, [onto, key], Arrange.newFolderId(), "New Folder"));
        } else if (target >= 0) {
            commit({ slots: Arrange.move(base.slots, key, target), folders: base.folders });
        } else if (fromFolder) {
            commit(base);
        }
        endDrag();
        grid.snapTo(grid.currentPage);
    }

    // ---- making a folder: right-click an empty part > New Folder, tick the apps, click Done
    function startSelecting() {
        openFolder = "";
        searchField.clear();
        selectedKeys = ({});
        selecting = true;
    }

    function cancelSelecting() {
        selecting = false;
        selectedKeys = ({});
    }

    function toggleSelected(key) {
        const next = Object.assign({}, selectedKeys);
        if (next[key] === true) {
            delete next[key];
        } else {
            next[key] = true;
        }
        selectedKeys = next;
    }

    // Done: the ticked apps become a folder, which opens with its name ready to type.
    function finishSelecting() {
        const picked = Object.keys(selectedKeys).filter(k => folderOf[k] === undefined
            && hiddenMap[k] !== true && slotOf[k] !== undefined);
        cancelSelecting();
        // A folder must contain at least two apps; a single app should remain a standalone tile.
        if (picked.length < 2) return;
        const id = Arrange.newFolderId();
        commit(Arrange.makeFolder(slotOf, folders, picked, id, "New Folder"));
        if (folders[id] === undefined) return;
        folderOrigin = Qt.point(width / 2, height / 2);
        openFolder = id;
        renaming = true;
        Qt.callLater(() => {
            nameField.forceActiveFocus();
            nameField.selectAll();
        });
    }

    // Right-click entries.
    function appExtras(key) {
        const list = [];
        const subs = [];
        folderIds.filter(id => folders[id]).forEach(id => subs.push({ text: folders[id].name, actionId: "_lp_tofolder", actionArgument: id }));
        if (subs.length > 0) {
            list.push({ text: "Add to Folder", icon: "folder", subActions: subs });
        }
        list.push({ text: "Hide from Launchpad", icon: "view-hidden", actionId: "_lp_hide" });
        if (removable[key] === true) {
            list.push({ text: "Uninstall", icon: "edit-delete", actionId: "_lp_uninstall" });
        }
        list.push(sortMenu());
        return list;
    }

    function folderAppExtras(key) {
        const list = [
            { text: "Remove from Folder", icon: "edit-undo", actionId: "_lp_unfolder" },
            { text: "Hide from Launchpad", icon: "view-hidden", actionId: "_lp_hide" }
        ];
        if (removable[key] === true) {
            list.push({ text: "Uninstall", icon: "edit-delete", actionId: "_lp_uninstall" });
        }
        return list;
    }

    function appAction(key, actionId, actionArgument) {
        if (actionId.startsWith("_lp_sort_")) {
            setSort(actionId.slice(9));
        } else if (actionId === "_lp_tofolder") {
            addToFolder(key, actionArgument);
        } else if (actionId === "_lp_unfolder") {
            removeFromFolder(key);
        } else if (actionId === "_lp_hide") {
            hideApp(key);
        } else if (actionId === "_lp_uninstall") {
            for (let i = 0; i < keys.count; ++i) {
                const o = keys.objectAt(i);
                if (o && o.key === key) askUninstall(key, o.model.display);
            }
        }
    }

    // Right-click on an empty part of the screen.
    function backgroundActions() {
        const list = [{
            text: "New Folder",
            icon: "folder-new",
            actionId: "_lp_newfolder"
        }, sortMenu()];
        if (hiddenKeys.length > 0) {
            list.push({ type: "separator" });
            list.push({ text: "Show Hidden Apps (" + hiddenKeys.length + ")", icon: "view-visible", actionId: "_lp_unhide" });
        }
        return list;
    }

    function backgroundAction(actionId) {
        if (actionId === "_lp_newfolder") {
            startSelecting();
        } else if (actionId.startsWith("_lp_sort_")) {
            setSort(actionId.slice(9));
        } else if (actionId === "_lp_unhide") {
            showHiddenApps();
        }
    }

    function folderAction(id, actionId) {
        if (actionId === "_lp_rename") {
            folderOrigin = Qt.point(width / 2, height / 2);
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

    // True while the closing animation runs; the window is hidden when it ends.
    property bool closing: false

    function dismiss() {
        if (!visible || closing) return;
        openAnimation.stop();
        closing = true;
        closeAnimation.restart();
    }

    // Used by the dock button and the Super key.
    function toggleAnimated() {
        if (!visible) {
            toggle();
        } else if (closing) {
            closeAnimation.stop();
            closing = false;
            openAnimation.restart();
        } else {
            dismiss();
        }
    }

    readonly property bool searching: searchField.text !== ""

    // Always 7 x 5; icons shrink to fit smaller or more scaled screens.
    readonly property int columns: 7
    readonly property int rowCount: 5
    readonly property int cellW: Math.floor(Math.min(width * 0.9, columns * 190) / columns)
    readonly property int iconSize: Math.max(24, Math.min(112, Math.round(cellW * 0.55),
        Math.floor((height - dockSpace - Kirigami.Units.gridUnit * 10) / rowCount - Kirigami.Units.gridUnit * 2.4)))
    readonly property int cellH: Math.round(iconSize + Kirigami.Units.gridUnit * 2.4)

    // Typing goes to the search box, except while a folder is open: then it goes to the
    // folder's name box, which ignores it unless the name is being edited.
    keyEventProxy: openFolder !== "" ? nameField : searchField
    backgroundColor: "transparent"

    onKeyEscapePressed: {
        if (confirmKey !== "") {
            confirmKey = "";
        } else if (selecting) {
            cancelSelecting();
        } else if (openFolder !== "") {
            openFolder = "";
        } else if (editing) {
            editing = false;
        } else if (searching) {
            searchField.clear();
        } else {
            root.dismiss();
        }
    }

    onActiveChanged: {
        if (!active && visible) {
            root.dismiss();
        }
    }

    onOpenFolderChanged: {
        renaming = false;
        nameError = "";
        kbFolder = -1;
        folderPage = 0;
        // Keys go to the folder while it is open, then back to the search box.
        Qt.callLater(() => (openFolder !== "" ? nameField : searchField).forceActiveFocus());
        if (openFolder !== "" && folders[openFolder] !== undefined) {
            nameField.text = folders[openFolder].name;
        }
    }

    onVisibleChanged: {
        endDrag();
        cancelSelecting();
        openFolder = "";
        if (visible && sortMode === "used") rebuild();
        editing = false;
        confirmKey = "";
        kbSlot = -1;
        searchField.clear();
        grid.currentPage = 0;
        closeAnimation.stop();
        closing = false;
        if (visible) {
            searchField.forceActiveFocus(Qt.OtherFocusReason);
            scrim.opacity = 0;
            content.opacity = 0;
            content.scale = 1.14;
            openAnimation.restart();
        }
    }

    function launchFirstResult() {
        for (let i = 0; i < runnerModel.count; ++i) {
            const m = runnerModel.modelForRow(i);
            if (m && m.count > 0) {
                if (m.trigger(0, "", null)) {
                    root.dismiss();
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
        // Right-clicking it opens a small menu (New Folder, Sort By, Show Hidden Apps).
        // While apps are being picked for a folder, clicks here do nothing.
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: mouse => {
            if (root.selecting) {
                return;
            }
            if (mouse.button === Qt.RightButton) {
                backgroundMenu.actionList = root.backgroundActions();
                backgroundMenu.open(mouse.x, mouse.y);
            } else if (root.editing) {
                root.editing = false;
            } else {
                root.dismiss();
            }
        }

        TileMenu {
            id: backgroundMenu

            visualParent: rootItem

            onActionClicked: (actionId, actionArgument) => root.backgroundAction(actionId)
        }

        Timer {
            id: reorderTimer
            interval: 250
            // A sorted grid puts everything back in order, so no gap is opened in it.
            onTriggered: if (root.sortMode === "") root.dragTarget = root.pendingSlot
        }

        Timer {
            id: leaveTimer
            interval: 500
            onTriggered: {
                if (!root.dragTile) return;
                root.draggingOut = true;
                root.dragKey = root.dragTile.key;
                grid.dragging = true;
                root.updateDrag();
            }
        }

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

        // Dims the blurred desktop behind the window.
        Rectangle {
            id: scrim

            anchors.fill: parent
            color: root.dark ? Qt.rgba(20 / 255, 20 / 255, 24 / 255, 0.48) : Qt.rgba(1, 1, 1, 0.3)
        }

        // Ignores clicks while the window is closing.
        MouseArea {
            anchors.fill: parent
            z: 100
            enabled: root.closing
            acceptedButtons: Qt.AllButtons
        }

        Item {
            id: content

            anchors.fill: parent
            anchors.bottomMargin: root.dockSpace

            // Spread the fingers to close, as on a Mac, on devices where Qt delivers the gesture.
            PinchHandler {
                target: null
                onActiveScaleChanged: {
                    if (!active || root.closing) return;
                    openAnimation.stop();
                    const amount = Math.max(0, Math.min(1, (activeScale - 1) / 0.4));
                    content.scale = 1 + 0.14 * amount;
                    scrim.opacity = 1 - amount;
                }
                onActiveChanged: {
                    if (active || root.closing) return;
                    if (scrim.opacity < 0.5) root.dismiss(); else openAnimation.restart();
                }
            }

            ParallelAnimation {
                id: openAnimation

                NumberAnimation { target: scrim; property: "opacity"; to: 1; duration: 280; easing.type: Easing.OutQuint }
                NumberAnimation { target: content; property: "opacity"; to: 1; duration: 280; easing.type: Easing.OutQuint }
                NumberAnimation { target: content; property: "scale"; to: 1; duration: 280; easing.type: Easing.OutQuint }
            }

            ParallelAnimation {
                id: closeAnimation

                NumberAnimation { target: scrim; property: "opacity"; to: 0; duration: 250; easing.type: Easing.OutCubic }
                NumberAnimation { target: content; property: "opacity"; to: 0; duration: 250; easing.type: Easing.OutCubic }
                NumberAnimation { target: content; property: "scale"; to: 1.12; duration: 250; easing.type: Easing.OutCubic }

                onFinished: {
                    root.closing = false;
                    root.interactionConcluded();
                }
            }

            PlasmaExtras.SearchField {
                id: searchField

                anchors.horizontalCenter: parent.horizontalCenter
                y: Kirigami.Units.gridUnit * 3
                width: Kirigami.Units.gridUnit * 16
                height: Math.round(Kirigami.Units.gridUnit * 2)
                color: root.ink
                placeholderTextColor: Qt.alpha(root.ink, 0.6)
                placeholderText: "Search"
                focus: true
                enabled: !root.selecting
                horizontalAlignment: TextInput.AlignHCenter
                background: Rectangle {
                    radius: height / 2
                    color: Qt.alpha(root.ink, 0.12)
                    border.width: 1
                    border.color: Qt.alpha(root.ink, searchField.activeFocus ? 0.4 : 0.2)
                }

                function clear() {
                    text = "";
                }

                onTextChanged: {
                    root.kbSlot = -1;
                    root.runnerModel.query = text;
                }
                onAccepted: {
                    if (root.searching) root.launchFirstResult();
                    else if (root.kbSlot >= 0) root.activateSelection();
                }

                Keys.onPressed: event => {
                    if (event.key === Qt.Key_Alt) {
                        root.editing = true;
                        return;
                    }
                    // Arrows move the selection while the box is empty; in text they move the cursor.
                    const steps = {};
                    steps[Qt.Key_Left] = -1;
                    steps[Qt.Key_Right] = 1;
                    steps[Qt.Key_Up] = -root.columns;
                    steps[Qt.Key_Down] = root.columns;
                    if (event.key === Qt.Key_PageDown) {
                        grid.snapTo(grid.currentPage + 1);
                        event.accepted = true;
                    } else if (event.key === Qt.Key_PageUp) {
                        grid.snapTo(grid.currentPage - 1);
                        event.accepted = true;
                    } else if (!root.searching && (event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab)) {
                        root.moveSelection(event.key === Qt.Key_Tab ? 1 : -1);
                        event.accepted = true;
                    } else if (!root.searching && steps[event.key] !== undefined) {
                        root.moveSelection(steps[event.key]);
                        event.accepted = true;
                    }
                }
                Keys.onReleased: event => {
                    if (event.key === Qt.Key_Alt) root.editing = false;
                }
            }

            // Leaves jiggle mode and keeps Launchpad open.
            PlasmaComponents.Button {
                visible: root.editing && !root.selecting
                anchors.left: searchField.right
                anchors.leftMargin: Kirigami.Units.gridUnit
                anchors.verticalCenter: searchField.verticalCenter
                text: "Done"
                onClicked: root.editing = false
            }

            // The tile being dragged, drawn above the clipped pages and the folder.
            ShaderEffectSource {
                z: 40
                sourceItem: root.dragTile
                visible: root.dragTile !== null
                hideSource: true
                width: root.cellW
                height: root.cellH
                x: root.ghostPoint.x - width / 2
                y: root.ghostPoint.y - height / 2
                scale: 1.12
                opacity: 0.92
            }

            // Asks before anything is removed.
            Rectangle {
                anchors.fill: parent
                anchors.bottomMargin: -root.dockSpace
                visible: root.confirmKey !== ""
                z: 50
                color: Qt.rgba(0, 0, 0, 0.35)

                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.AllButtons
                    onWheel: wheel => wheel.accepted = true
                }

                Rectangle {
                    anchors.centerIn: parent
                    width: Kirigami.Units.gridUnit * 20
                    height: confirmColumn.implicitHeight + Kirigami.Units.gridUnit * 3
                    radius: 18
                    color: root.surface

                    ColumnLayout {
                        id: confirmColumn
                        anchors.centerIn: parent
                        width: parent.width - Kirigami.Units.gridUnit * 3
                        spacing: Kirigami.Units.largeSpacing

                        PlasmaComponents.Label {
                            Layout.fillWidth: true
                            horizontalAlignment: Text.AlignHCenter
                            wrapMode: Text.Wrap
                            textFormat: Text.PlainText
                            color: root.ink
                            text: "Uninstall " + root.confirmName + "?"
                        }
                        RowLayout {
                            Layout.alignment: Qt.AlignHCenter

                            PlasmaComponents.Button {
                                text: "Cancel"
                                onClicked: root.confirmKey = ""
                            }
                            PlasmaComponents.Button {
                                text: "Uninstall"
                                onClicked: {
                                    const key = root.confirmKey;
                                    root.confirmKey = "";
                                    // Close first, so the password window is not covered.
                                    root.dismiss();
                                    root.uninstallRequested(key);
                                }
                            }
                        }
                    }
                }
            }

            // ---- the pages of apps ----
            Item {
                id: pager

                opacity: root.searching ? 0 : 1
                visible: opacity > 0
                enabled: !root.searching
                Behavior on opacity { NumberAnimation { duration: 160 } }
                layer.enabled: folderView.progress > 0
                layer.effect: MultiEffect {
                    blurEnabled: true
                    blurMax: 32
                    blur: folderView.progress
                }
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.top: searchField.bottom
                anchors.topMargin: Kirigami.Units.gridUnit * 2
                width: root.cellW * root.columns
                height: root.cellH * root.rowCount

                Item {
                    id: grid

                    anchors.fill: parent
                    // Always, so the neighbouring pages never show beside this one.
                    clip: true

                    property int currentPage: 0
                    property bool dragging: false
                    property int edge: 0
                    // one spare empty page while dragging, but only when the last page is full
                    readonly property int pageCount: root.usedPages + (dragging && root.itemCount > 0 && root.itemCount % root.perPage === 0 ? 1 : 0)

                    function snapTo(page) {
                        currentPage = Math.max(0, Math.min(pageCount - 1, page));
                    }

                    // After a page turn the pointer is over a different spot.
                    onCurrentPageChanged: root.updateDrag()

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
                        x: -grid.currentPage * grid.width + swipe.offset

                        Behavior on x {
                            enabled: !swipe.active
                            NumberAnimation { duration: 260; easing.type: Easing.OutCubic }
                        }

                        Repeater {
                            model: root.appsModel

                            delegate: LaunchpadTile {
                                id: appTile

                                readonly property string key: model.favoriteId || model.display
                                readonly property int slot: root.shownSlots[key] ?? index
                                property real dragX: 0
                                property real dragY: 0

                                // apps inside a folder are shown in the folder, not here
                                visible: root.folderOf[key] === undefined && root.hiddenMap[key] !== true
                                width: root.cellW
                                height: root.cellH
                                x: held ? dragX : Math.floor(slot / root.perPage) * grid.width + (slot % root.columns) * root.cellW
                                y: held ? dragY : Math.floor((slot % root.perPage) / root.columns) * root.cellH
                                draggable: root.editing && !root.selecting
                                holdable: !root.selecting
                                removable: root.removable[key] === true
                                ink: root.ink
                                outline: root.outline
                                onUninstall: root.askUninstall(key, model.display)
                                editing: root.editing
                                focused: root.kbSlot === slot
                                merging: root.mergeKey === key
                                onHeldLong: root.editing = true
                                selectMode: root.selecting
                                selected: root.selectedKeys[key] === true
                                sourceModel: root.appsModel
                                iconSize: root.iconSize
                                extraActions: root.appExtras(key)

                                onToggled: root.toggleSelected(key)
                                onLaunched: {
                                    root.countUse(key);
                                    root.dismiss();
                                }
                                onExtraAction: (actionId, actionArgument) => root.appAction(key, actionId, actionArgument)
                                onDragged: (px, py) => root.dragMove(appTile, px, py)
                                onDropped: (px, py) => root.dropItem(key)
                                onDragCanceled: root.endDrag()

                                // the others glide aside to open the spot; the dropped one settles in
                                Behavior on x {
                                    enabled: !appTile.held
                                    NumberAnimation { duration: 260; easing.type: Easing.OutQuart }
                                }
                                Behavior on y {
                                    enabled: !appTile.held
                                    NumberAnimation { duration: 260; easing.type: Easing.OutQuart }
                                }
                            }
                        }

                        Repeater {
                            model: root.folderIds

                            delegate: FolderTile {
                                id: folderTile

                                required property string modelData

                                readonly property string key: "folder:" + modelData
                                readonly property int slot: root.shownSlots[key] ?? 0
                                property real dragX: 0
                                property real dragY: 0

                                width: root.cellW
                                height: root.cellH
                                x: held ? dragX : Math.floor(slot / root.perPage) * grid.width + (slot % root.columns) * root.cellW
                                y: held ? dragY : Math.floor((slot % root.perPage) / root.columns) * root.cellH
                                opacity: root.selecting ? 0.4 : 1
                                enabled: !root.selecting
                                draggable: root.editing
                                ink: root.ink
                                outline: root.outline
                                surface: root.surface
                                iconSize: root.iconSize
                                name: root.folders[modelData] ? root.folders[modelData].name : ""
                                icons: root.folderIcons(modelData, root.revision)
                                extraActions: [
                                    { text: "Rename", icon: "edit-rename", actionId: "_lp_rename" },
                                    { text: "Dissolve Folder", icon: "edit-delete", actionId: "_lp_dissolve" }
                                ]

                                editing: root.editing
                                focused: root.kbSlot === slot
                                merging: root.mergeKey === key
                                onHeldLong: root.editing = true
                                onOpened: root.showFolder(modelData, folderTile)
                                onExtraAction: (actionId, actionArgument) => root.folderAction(modelData, actionId)
                                onDragged: (px, py) => root.dragMove(folderTile, px, py)
                                onDropped: (px, py) => root.dropItem(key)
                                onDragCanceled: root.endDrag()

                                Behavior on x {
                                    enabled: !folderTile.held
                                    NumberAnimation { duration: 260; easing.type: Easing.OutQuart }
                                }
                                Behavior on y {
                                    enabled: !folderTile.held
                                    NumberAnimation { duration: 260; easing.type: Easing.OutQuart }
                                }
                                Behavior on opacity {
                                    NumberAnimation { duration: 140 }
                                }
                            }
                        }
                    }
                }

                // Drag an empty part of the grid sideways to turn the page; the ends resist.
                DragHandler {
                    id: swipe
                    property real offset: 0
                    property real last: 0
                    target: null
                    yAxis.enabled: false
                    enabled: root.dragKey === "" && !root.editing
                    onActiveTranslationChanged: {
                        if (!active) return;
                        const x = activeTranslation.x;
                        const atEnd = (x > 0 && grid.currentPage === 0) || (x < 0 && grid.currentPage === grid.pageCount - 1);
                        last = x;
                        offset = atEnd ? x * 0.3 : x;
                    }
                    onActiveChanged: {
                        if (active) return;
                        const turn = Math.abs(last) > grid.width * 0.15 ? (last < 0 ? 1 : -1) : 0;
                        offset = 0;
                        last = 0;
                        grid.snapTo(grid.currentPage + turn);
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
                            color: root.ink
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
                        color: root.ink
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
                                ink: root.ink
                                outline: root.outline

                                onLaunched: root.dismiss()
                            }
                        }
                    }
                }
            }

            // ---- the bar shown while picking apps for a new folder ----
            Rectangle {
                id: selectBar

                visible: root.selecting
                z: 30
                anchors.horizontalCenter: parent.horizontalCenter
                // Takes the search box's place, so it never covers a row of apps.
                anchors.verticalCenter: searchField.verticalCenter
                width: selectRow.implicitWidth + Kirigami.Units.gridUnit * 3
                height: selectRow.implicitHeight + Kirigami.Units.gridUnit * 1.6
                radius: height / 2
                color: Qt.rgba(0.1, 0.1, 0.13, 0.88)
                border.width: 1
                border.color: Qt.rgba(1, 1, 1, 0.18)

                // keeps clicks on the bar from reaching the background
                MouseArea {
                    anchors.fill: parent
                }

                RowLayout {
                    id: selectRow

                    anchors.centerIn: parent
                    spacing: Kirigami.Units.largeSpacing

                    PlasmaComponents.Label {
                        text: root.selectedCount === 0 ? "Choose the apps for the new folder"
                            : (root.selectedCount === 1 ? "1 app chosen" : root.selectedCount + " apps chosen")
                    }

                    PlasmaComponents.Button {
                        text: "Cancel"
                        onClicked: root.cancelSelecting()
                    }

                    PlasmaComponents.Button {
                        text: "Done"
                        enabled: root.selectedCount >= 2
                        highlighted: true
                        onClicked: root.finishSelecting()
                    }
                }
            }

            // ---- an open folder ----
            Item {
                id: folderView

                // Kept while closing, so the folder can shrink back with its apps in it.
                property string shownFolder: ""
                readonly property bool open: root.openFolder !== "" && !root.searching
                property real progress: open && !root.draggingOut ? 1 : 0
                Behavior on progress { NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }
                Connections {
                    target: root
                    function onOpenFolderChanged() {
                        if (root.openFolder !== "") folderView.shownFolder = root.openFolder;
                    }
                }
                readonly property var current: root.folders[shownFolder]
                readonly property int count: current ? current.apps.length : 0
                readonly property int cols: 2
                readonly property int pages: Math.max(1, Math.ceil(count / 4))
                onPagesChanged: root.folderPage = Math.min(root.folderPage, pages - 1)
                anchors.fill: parent
                visible: current !== undefined && !root.searching && (open || progress > 0)
                enabled: open
                z: 20

                Rectangle {
                    anchors.fill: parent
                    anchors.bottomMargin: -root.dockSpace
                    color: "black"
                    opacity: 0.3 * folderView.progress
                }

                // Clicking outside the folder closes the folder (not the whole launcher).
                MouseArea {
                    anchors.fill: parent
                    anchors.bottomMargin: -root.dockSpace
                    hoverEnabled: true
                    onClicked: root.openFolder = ""
                }

                // The wheel turns folder pages only, never the Launchpad pages behind.
                MouseArea {
                    anchors.fill: parent
                    z: 10
                    acceptedButtons: Qt.NoButton
                    onWheel: wheel => {
                        wheel.accepted = true;
                        const busy = folderWheelLock.running;
                        folderWheelLock.restart();
                        if (busy) return;
                        const d = Math.abs(wheel.angleDelta.y) >= Math.abs(wheel.angleDelta.x)
                            ? wheel.angleDelta.y : wheel.angleDelta.x;
                        if (d !== 0) {
                            root.folderPage = Math.max(0, Math.min(folderView.pages - 1, root.folderPage + (d < 0 ? 1 : -1)));
                        }
                    }
                }
                Timer {
                    id: folderWheelLock
                    interval: 250
                }

                Rectangle {
                    id: folderPanel

                    anchors.centerIn: parent
                    width: folderView.cols * root.cellW + Kirigami.Units.gridUnit * 4
                    height: 2 * root.cellH + Kirigami.Units.gridUnit * 9
                    radius: 28
                    opacity: folderView.progress
                    scale: 0.2 + 0.8 * folderView.progress
                    transform: Translate {
                        x: (root.folderOrigin.x - folderView.width / 2) * (1 - folderView.progress)
                        y: (root.folderOrigin.y - folderView.height / 2) * (1 - folderView.progress)
                    }
                    color: root.surface
                    border.width: 1
                    border.color: Qt.alpha(root.ink, 0.18)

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
                        color: root.ink
                        background: Rectangle {
                            radius: 8
                            color: Qt.alpha(root.ink, root.renaming ? 0.12 : 0)
                        }
                        readOnly: !root.renaming
                        Keys.onPressed: event => root.folderKey(event)

                        onEditingFinished: {
                            root.renaming = false;
                            root.renameFolder(root.openFolder, text);
                            const f = root.folders[root.openFolder];
                            if (f) text = f.name;
                        }
                    }

                    PlasmaComponents.Label {
                        anchors.top: nameField.bottom
                        anchors.horizontalCenter: parent.horizontalCenter
                        visible: root.nameError !== ""
                        text: root.nameError
                        textFormat: Text.PlainText
                        color: root.ink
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

                    Item {
                        id: folderFlow

                        anchors.top: nameField.bottom
                        anchors.topMargin: Kirigami.Units.gridUnit * 1.5
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: folderView.cols * root.cellW
                        height: 2 * root.cellH

                        Repeater {
                            model: root.appsModel

                            delegate: LaunchpadTile {
                                id: folderApp
                                readonly property string key: model.favoriteId || model.display
                                // Place inside the shown folder, or -1.
                                readonly property int pos: folderView.current ? folderView.current.apps.indexOf(key) : -1
                                property real dragX: 0
                                property real dragY: 0

                                visible: pos >= 0 && (held || Math.floor(pos / 4) === root.folderPage)
                                x: held ? dragX : (pos % 2) * root.cellW
                                y: held ? dragY : Math.floor((pos % 4) / 2) * root.cellH
                                width: root.cellW
                                height: root.cellH
                                sourceModel: root.appsModel
                                iconSize: root.iconSize
                                extraActions: root.folderAppExtras(key)
                                focused: root.kbFolder >= 0 && root.folderTiles()[root.kbFolder] === folderApp
                                editing: root.editing
                                draggable: root.editing
                                holdable: true
                                removable: root.removable[key] === true
                                ink: root.ink
                                outline: root.outline

                                onHeldLong: root.editing = true
                                onDragged: (px, py) => root.folderDrag(folderApp, px, py)
                                onDropped: (px, py) => root.dropFromFolder(folderApp, key, px, py)
                                onDragCanceled: root.endDrag()
                                onUninstall: root.askUninstall(key, model.display)
                                onLaunched: {
                                    root.countUse(key);
                                    root.dismiss();
                                }
                                onExtraAction: (actionId, actionArgument) => root.appAction(key, actionId, actionArgument)
                            }
                        }
                    }

                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: Kirigami.Units.gridUnit
                        spacing: Kirigami.Units.gridUnit * 0.7
                        visible: folderView.pages > 1

                        Repeater {
                            model: folderView.pages

                            Rectangle {
                                id: folderDot
                                required property int index
                                width: Kirigami.Units.gridUnit * 0.6
                                height: width
                                radius: width / 2
                                color: root.ink
                                opacity: index === root.folderPage ? 0.95 : 0.35

                                MouseArea {
                                    anchors.fill: parent
                                    anchors.margins: -Kirigami.Units.smallSpacing
                                    onClicked: root.folderPage = folderDot.index
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
