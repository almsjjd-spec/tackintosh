/*
    A folder in the grid: a rounded square showing up to four of its apps, with its name.

    SPDX-FileCopyrightText: 2026 tackintosh contributors
    SPDX-License-Identifier: GPL-3.0-or-later
*/
import QtQuick
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents

MouseArea {
    id: tile

    property string name: ""
    // Icons of the apps inside (the first four are shown).
    property var icons: []
    property int iconSize: 64

    property bool held: false
    property bool editing: false
    property bool focused: false
    property bool merging: false
    signal heldLong()
    // Prevents the click emitted after a completed drag from opening the folder.
    property bool dragOccurred: false
    property point start

    // Entries for the right-click menu (after Open).
    property var extraActions: []

    signal opened()
    signal dragged(real px, real py)
    signal dropped(real px, real py)
    signal dragCanceled()
    signal extraAction(string actionId, var actionArgument)

    acceptedButtons: Qt.LeftButton | Qt.RightButton
    preventStealing: true
    hoverEnabled: true

    onPressed: mouse => {
        if (mouse.button === Qt.LeftButton) {
            start = Qt.point(mouse.x, mouse.y);
            dragOccurred = false;
            held = false;
        }
    }
    onPressAndHold: mouse => {
        if (mouse.button !== Qt.LeftButton || held) {
            mouse.accepted = false;
            return;
        }
        dragOccurred = true;
        heldLong();
    }
    onPositionChanged: mouse => {
        if (!(pressedButtons & Qt.LeftButton)) return;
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

    onClicked: mouse => {
        if (mouse.button === Qt.RightButton) {
            const list = [{ text: "Open", icon: "document-open", actionId: "_lp_open" }];
            if (extraActions && extraActions.length > 0) {
                list.push({ type: "separator" });
                Array.from(extraActions).forEach(a => list.push(a));
            }
            menu.actionList = list;
            menu.open(mouse.x, mouse.y);
            return;
        }
        if (dragOccurred) return;
        opened();
    }

    TileMenu {
        id: menu

        visualParent: tile

        onActionClicked: (actionId, actionArgument) => {
            if (actionId === "_lp_open") {
                tile.opened();
            } else {
                tile.extraAction(actionId, actionArgument);
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: Kirigami.Units.smallSpacing
        radius: 16
        color: "white"
        opacity: tile.pressed || tile.merging ? 0.22 : (tile.focused ? 0.2 : (tile.containsMouse ? 0.12 : 0))
    }

    ColumnLayout {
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
            alwaysRunToEnd: true
            PauseAnimation { duration: Math.floor(Math.random() * 90) }
            NumberAnimation { to: -1.6; duration: 70 }
            NumberAnimation { to: 1.6; duration: 140 }
            NumberAnimation { to: 0; duration: 70 }
        }

        Item {
            Layout.fillHeight: true
            Layout.fillWidth: true

            Rectangle {
                anchors.centerIn: parent
                width: tile.iconSize
                height: tile.iconSize
                radius: width * 0.22
                color: Qt.rgba(1, 1, 1, 0.22)
                border.width: 1
                border.color: Qt.rgba(1, 1, 1, 0.3)

                Grid {
                    anchors.centerIn: parent
                    columns: 2
                    spacing: tile.iconSize * 0.06

                    Repeater {
                        model: tile.icons.slice(0, 4)

                        Kirigami.Icon {
                            required property var modelData

                            width: tile.iconSize * 0.38
                            height: width
                            source: modelData
                            animated: false
                        }
                    }
                }
            }
        }

        PlasmaComponents.Label {
            Layout.fillWidth: true
            Layout.preferredHeight: Kirigami.Units.gridUnit * 2.4
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignTop
            maximumLineCount: 1
            style: Text.Raised
            styleColor: Qt.rgba(0, 0, 0, 0.55)
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: tile.name
        }
    }
}
