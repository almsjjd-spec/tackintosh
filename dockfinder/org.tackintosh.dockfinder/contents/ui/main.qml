/*
 * A single Finder-style entry for the tackintosh dock.
 * Keeps recent items and Downloads together instead of adding three separate icons.
 * SPDX-License-Identifier: GPL-2.0-or-later
 */
import QtQuick
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import org.kde.plasma.plasmoid
import org.kde.plasma.components as PlasmaComponents3
import org.kde.plasma.plasma5support as P5Support

PlasmoidItem {
    id: root

    Plasmoid.icon: "folder"
    toolTipMainText: ""
    toolTipSubText: ""

    P5Support.DataSource {
        id: commands
        engine: "executable"
        connectedSources: []

        onNewData: (source, data) => {
            if (source === "xdg-user-dir DOWNLOAD") {
                const path = String(data["stdout"] ?? "").trim();
                if (path.length > 0) {
                    Qt.openUrlExternally("file://" + encodeURI(path));
                }
            }
            disconnectSource(source);
        }
    }

    function openLocation(url) {
        root.expanded = false;
        Qt.openUrlExternally(url);
    }

    compactRepresentation: MouseArea {
        id: compactButton
        hoverEnabled: true
        Layout.minimumWidth: Kirigami.Units.iconSizes.medium
        Layout.minimumHeight: Kirigami.Units.iconSizes.medium
        Layout.preferredWidth: Kirigami.Units.iconSizes.medium
        Layout.preferredHeight: Kirigami.Units.iconSizes.medium
        Layout.maximumWidth: Kirigami.Units.iconSizes.medium
        Layout.maximumHeight: Kirigami.Units.iconSizes.medium
        onClicked: root.expanded = !root.expanded

        Kirigami.Icon {
            anchors.fill: parent
            source: Plasmoid.icon
            active: compactButton.containsMouse
        }
    }

    fullRepresentation: Item {
        id: popup

        Layout.minimumWidth: Kirigami.Units.gridUnit * 15
        Layout.preferredWidth: Kirigami.Units.gridUnit * 15
        implicitWidth: menu.implicitWidth
        implicitHeight: menu.implicitHeight
        opacity: 0
        scale: 0.96

        Component.onCompleted: {
            opacity = 1;
            scale = 1;
        }

        Behavior on opacity {
            NumberAnimation {
                duration: 160
                easing.type: Easing.OutCubic
            }
        }

        Behavior on scale {
            NumberAnimation {
                duration: 190
                easing.type: Easing.OutCubic
            }
        }

        Rectangle {
            anchors.fill: parent
            radius: Kirigami.Units.largeSpacing
            color: Kirigami.Theme.backgroundColor
            opacity: 0.94
            border.width: 1
            border.color: Kirigami.Theme.textColor
            border.opacity: 0.12
        }

        ColumnLayout {
            id: menu
            anchors.fill: parent
            spacing: 0

            PlasmaComponents3.Label {
                Layout.leftMargin: Kirigami.Units.largeSpacing
                Layout.rightMargin: Kirigami.Units.largeSpacing
                Layout.topMargin: Kirigami.Units.largeSpacing
                Layout.bottomMargin: Kirigami.Units.smallSpacing
                text: "Finder"
                font.bold: true
            }

            Kirigami.Separator {
                Layout.fillWidth: true
            }

            PlasmaComponents3.ItemDelegate {
                Layout.fillWidth: true
                text: "Recent Files"
                icon.name: "document-open-recent"
                onClicked: root.openLocation("recentlyused:/files/?limit=30")
            }

            PlasmaComponents3.ItemDelegate {
                Layout.fillWidth: true
                text: "Recent Folders"
                icon.name: "folder-open-recent"
                onClicked: root.openLocation("recentlyused:/locations/?limit=30")
            }

            PlasmaComponents3.ItemDelegate {
                Layout.fillWidth: true
                text: "Downloads"
                icon.name: "folder-download"
                onClicked: {
                    root.expanded = false;
                    commands.connectSource("xdg-user-dir DOWNLOAD");
                }
            }
        }
    }
}
