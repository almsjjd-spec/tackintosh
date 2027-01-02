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
    property bool holdable: false
    property bool removable: false
    signal uninstall()
    property bool held: false
    property color ink: "white"
    property color outline: Qt.rgba(0, 0, 0, 0.55)
    pressAndHoldInterval: 640
    property bool editing: false
    property bool focused: false
    property bool merging: false
    signal heldLong()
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
    onPressAndHold: mouse => {
        // Not a hold for this tile (search, open folder, picking apps): let it stay a click.
        if (mouse.button !== Qt.LeftButton || held || !holdable) {
            mouse.accepted = false;
            return;
        }
        dragOccurred = true;
        heldLong();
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
            launchFeedback.restart();
            launched();
        }
    }

    // Open, the app's own entries (Add to Panel, Pin to Task Manager, ...), then the extras.
    function menuActions() {
        const list = [{ text: "Open", icon: "document-open", actionId: "_lp_open" }];
        const own = (model && model.hasActionList === true) ? model.actionList : null;
        if (own && own.length > 0) {
            list.push({ type: "separator" });
            Array.from(own).forEach(a => list.push(a));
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
        if (dragOccurred || editing) return;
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
        color: tile.ink
        opacity: tile.pressed || tile.merging ? 0.22 : (tile.selected || tile.focused ? 0.2 : (tile.containsMouse ? 0.12 : 0))
    }

    ColumnLayout {
        id: face
        anchors.fill: parent
        anchors.margins: Kirigami.Units.smallSpacing
        spacing: Kirigami.Units.smallSpacing
        scale: tile.pressed && !tile.held ? 0.92 : 1
        opacity: tile.pressed && !tile.held ? 0.85 : 1
        Behavior on scale { NumberAnimation { duration: 90 } }

        // Jiggle while editing; each tile gets its own speed so they are out of step.
        SequentialAnimation on rotation {
            running: tile.editing && !tile.held && tile.visible
            loops: Animation.Infinite
            onRunningChanged: if (!running) face.rotation = 0
            PauseAnimation { duration: Math.floor(Math.random() * 90) }
            NumberAnimation { to: -1.6; duration: 67 }
            NumberAnimation { to: 1.6; duration: 133 }
            NumberAnimation { to: 0; duration: 67 }
        }

        Item {
            Layout.fillHeight: true
            Layout.fillWidth: true

            Rectangle {
                anchors.centerIn: parent
                width: tile.iconSize * 1.3
                height: width
                radius: width * 0.22
                color: Qt.rgba(1, 1, 1, 0.22)
                border.width: 1
                border.color: Qt.rgba(1, 1, 1, 0.35)
                opacity: tile.merging ? 1 : 0
                Behavior on opacity { NumberAnimation { duration: 140 } }
            }

            Kirigami.Icon {
                id: appIcon
                anchors.centerIn: parent
                width: tile.iconSize
                height: tile.iconSize
                source: tile.model.decoration
                animated: false
                scale: (tile.merging ? 1.15 : 1) * pop
                property real pop: 1

                // The icon pops as its app starts.
                SequentialAnimation {
                    id: launchFeedback
                    NumberAnimation { target: appIcon; property: "pop"; to: 1.3; duration: 140; easing.type: Easing.OutCubic }
                    NumberAnimation { target: appIcon; property: "pop"; to: 1; duration: 140 }
                }
            }

            // The remove badge at the icon's top-left corner while jiggling.
            Rectangle {
                visible: tile.editing && tile.removable
                x: Math.max(0, parent.width / 2 - tile.iconSize / 2 - width * 0.35)
                y: Math.max(0, parent.height / 2 - tile.iconSize / 2 - height * 0.35)
                width: Math.max(20, Math.round(tile.iconSize * 0.3))
                height: width
                radius: width / 2
                color: "#e8e8ed"

                PlasmaComponents.Label {
                    anchors.centerIn: parent
                    text: "\u00d7"
                    color: "#1d1d1f"
                    font.bold: true
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: tile.uninstall()
                }
            }

            // The tick circle shown while picking apps for a folder.
            Rectangle {
                visible: tile.selectMode
                x: parent.width / 2 + tile.iconSize / 2 - width * 0.7
                y: Math.max(0, parent.height / 2 - tile.iconSize / 2 - height * 0.3)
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
            Layout.preferredHeight: Kirigami.Units.gridUnit * 1.4
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignTop
            maximumLineCount: 1
            style: Text.Raised
            color: tile.ink
            styleColor: tile.outline
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: tile.model.display ?? ""
        }
    }
}
