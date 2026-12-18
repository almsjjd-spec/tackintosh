/*
    One app icon with its name underneath.

    SPDX-FileCopyrightText: 2026 tackintosh contributors
    SPDX-License-Identifier: GPL-3.0-or-later
*/
import QtQuick
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents

MouseArea {
    id: tile

    // Filled in by the view that uses this as a delegate.
    required property var model
    required property int index

    // The list model this tile belongs to (it knows how to start the entry).
    property var sourceModel: null
    property int iconSize: 64

    property bool draggable: false
    property bool held: false
    // Prevents the click emitted after a completed drag from launching the app.
    property bool dragOccurred: false
    property point start

    // Extra entries for the right-click menu (after Open and the app's own entries).
    property var extraActions: []

    // Picking apps for a new folder: a click ticks the app instead of opening it.
    property bool selectMode: false
    property bool selected: false

    signal toggled()
    signal launched()
    signal dragged(real px, real py)
    signal dropped(real px, real py)
    signal dragCanceled()
    signal extraAction(string actionId, var actionArgument)

    acceptedButtons: Qt.LeftButton | Qt.RightButton
    preventStealing: draggable
    onPressed: mouse => {
        if (mouse.button === Qt.LeftButton) {
            start = Qt.point(mouse.x, mouse.y);
            dragOccurred = false;
            held = false;
        }
    }
    onPositionChanged: mouse => {
        if (!draggable || !(pressedButtons & Qt.LeftButton)) return;
        if (!held && Math.abs(mouse.x - start.x) + Math.abs(mouse.y - start.y) < 12) return;
        held = true;
        dragOccurred = true;
        dragged(mouse.x, mouse.y);
    }
    onReleased: mouse => {
        if (!held) return;
        dropped(mouse.x, mouse.y);
        // Clear visual drag state now; dragOccurred remains set through the click event.
        held = false;
    }
    onCanceled: {
        held = false;
        dragCanceled();
    }

    hoverEnabled: true

    // Starts the app.
    function activate() {
        if (sourceModel && sourceModel.trigger(index, "", null)) {
            launched();
        }
    }

    // Open, the app's own entries (Add to Panel, Pin to Task Manager, ...), then the extras.
    function menuActions() {
        const list = [{ text: "Open", icon: "document-open", actionId: "_lp_open" }];
        const own = (model && model.hasActionList === true) ? model.actionList : null;
        if (own && own.length > 0) {
            list.push({ type: "separator" });
            Array.from(own).forEach(a => {
                // The Launchpad is paired with the dock, so use the same action Plasma
                // provides for pinning while presenting tackintosh's user-facing wording.
                const action = Object.assign({}, a);
                if (action.actionId === "addToTaskManager") {
                    action.text = "Pin to Dock";
                }
                list.push(action);
            });
        }
        if (extraActions && extraActions.length > 0) {
            list.push({ type: "separator" });
            Array.from(extraActions).forEach(a => list.push(a));
        }
        return list;
    }

    onClicked: mouse => {
        if (selectMode) {
            if (mouse.button === Qt.LeftButton) {
                toggled();
            }
            return;
        }
        if (mouse.button === Qt.RightButton) {
            menu.actionList = menuActions();
            menu.open(mouse.x, mouse.y);
            return;
        }
        if (dragOccurred) return;
        activate();
    }

    TileMenu {
        id: menu

        visualParent: tile

        onActionClicked: (actionId, actionArgument) => {
            if (actionId === "_lp_open") {
                tile.activate();
            } else if (actionId.startsWith("_lp_")) {
                tile.extraAction(actionId, actionArgument);
            } else if (tile.sourceModel && tile.sourceModel.trigger(tile.index, actionId, actionArgument) === true) {
                tile.launched();
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: Kirigami.Units.smallSpacing
        radius: 16
        color: "white"
        opacity: tile.pressed ? 0.22 : (tile.selected ? 0.2 : (tile.containsMouse ? 0.12 : 0))
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Kirigami.Units.smallSpacing
        spacing: Kirigami.Units.smallSpacing

        Item {
            Layout.fillHeight: true
            Layout.fillWidth: true

            Kirigami.Icon {
                anchors.centerIn: parent
                width: tile.iconSize
                height: tile.iconSize
                source: tile.model.decoration
                animated: false
            }

            // The tick circle shown while picking apps for a folder.
            Rectangle {
                visible: tile.selectMode
                x: parent.width / 2 + tile.iconSize / 2 - width * 0.7
                y: parent.height / 2 - tile.iconSize / 2 - height * 0.3
                width: Math.max(20, Math.round(tile.iconSize * 0.3))
                height: width
                radius: width / 2
                color: tile.selected ? Kirigami.Theme.highlightColor : Qt.rgba(0, 0, 0, 0.35)
                border.width: 2
                border.color: "white"

                Kirigami.Icon {
                    anchors.centerIn: parent
                    width: parent.width * 0.62
                    height: width
                    source: "checkmark"
                    visible: tile.selected
                    color: "white"
                    isMask: true
                    animated: false
                }
            }
        }

        PlasmaComponents.Label {
            Layout.fillWidth: true
            Layout.preferredHeight: Kirigami.Units.gridUnit * 2.4
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignTop
            maximumLineCount: 2
            wrapMode: Text.Wrap
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: tile.model.display ?? ""
        }
    }
}
