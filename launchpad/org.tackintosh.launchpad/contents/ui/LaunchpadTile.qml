/*
    One app icon with its name underneath.
    SPDX-License-Identifier: GPL-2.0-or-later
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
    property point start

    signal launched()
    signal dragged(real px, real py)
    signal dropped(real px, real py)

    preventStealing: draggable
    onPressed: mouse => start = Qt.point(mouse.x, mouse.y)
    onPositionChanged: mouse => {
        if (!draggable || !pressed) return;
        if (!held && Math.abs(mouse.x - start.x) + Math.abs(mouse.y - start.y) < 12) return;
        held = true;
        dragged(mouse.x, mouse.y);
    }
    onReleased: mouse => {
        if (!held) return;
        dropped(mouse.x, mouse.y);
        // cleared after the click event, so a drop never starts the app
        Qt.callLater(() => held = false);
    }
    onCanceled: held = false

    hoverEnabled: true

    onClicked: {
        if (!held && sourceModel && sourceModel.trigger(index, "", null)) {
            launched();
        }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: Kirigami.Units.smallSpacing
        radius: 16
        color: "white"
        opacity: tile.pressed ? 0.22 : (tile.containsMouse ? 0.12 : 0)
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
