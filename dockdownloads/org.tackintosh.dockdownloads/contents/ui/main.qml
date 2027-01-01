/*
 * macOS-style Downloads stack for the tackintosh dock.
 * The newest item supplies the compact dock icon; opening it shows the folder stack.
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.plasmoid
import org.kde.plasma.components as PlasmaComponents3
import org.kde.private.desktopcontainment.folder as Folder
import org.kde.plasma.plasma5support as P5Support

PlasmoidItem {
    id: root

    property string downloadsUrl: ""
    property string latestIcon: "folder-download"

    Plasmoid.title: "Downloads"
    toolTipMainText: "Downloads"
    toolTipSubText: latestItemView.count > 0
        ? latestItemView.count + (latestItemView.count === 1 ? " item" : " items")
        : "No downloaded files"

    P5Support.DataSource {
        id: commands
        engine: "executable"
        connectedSources: []
        onNewData: (source, data) => {
            if (source === "xdg-user-dir DOWNLOAD") {
                const path = String(data["stdout"] ?? "").trim();
                if (path.length > 0) {
                    root.downloadsUrl = "file://" + encodeURIComponent(path).replace(/%2F/g, "/");
                    downloadsModel.url = root.downloadsUrl;
                }
            }
            disconnectSource(source);
        }
    }

    Folder.FolderModel {
        id: downloadsModel
        url: root.downloadsUrl
        sortMode: 2
        sortDesc: true
        sortDirsFirst: false
        showHiddenFiles: false
        previews: true
    }

    Connections {
        target: downloadsModel
        function onRowsInserted() { Qt.callLater(root.refreshLatestIcon); }
        function onRowsRemoved() { Qt.callLater(root.refreshLatestIcon); }
        function onRowsMoved() { Qt.callLater(root.refreshLatestIcon); }
        function onLayoutChanged() { Qt.callLater(root.refreshLatestIcon); }
        function onModelReset() { Qt.callLater(root.refreshLatestIcon); }
        function onDataChanged() { Qt.callLater(root.refreshLatestIcon); }
    }

    function refreshLatestIcon() {
        if (latestItemView.currentIndex !== 0) latestItemView.currentIndex = 0;
        root.latestIcon = latestItemView.currentItem
            ? (latestItemView.currentItem.fileIcon || "folder-download")
            : "folder-download";
    }

    function openFile(index) {
        if (index >= 0 && index < filesGrid.count) {
            downloadsModel.run(index);
        }
    }

    Component.onCompleted: commands.connectSource("xdg-user-dir DOWNLOAD")

    // Keep the newest item instantiated so its real file icon can represent Downloads.
    ListView {
        id: latestItemView
        width: 1
        height: 1
        opacity: 0
        model: downloadsModel
        currentIndex: 0
        interactive: false
        delegate: Item {
            required property var decoration
            property var fileIcon: decoration
            width: 1
            height: 1
        }
        onCurrentItemChanged: root.refreshLatestIcon()
        onCountChanged: root.refreshLatestIcon()
    }

    compactRepresentation: MouseArea {
        id: compactButton
        hoverEnabled: true
        Layout.minimumWidth: Kirigami.Units.iconSizes.large
        Layout.minimumHeight: Kirigami.Units.iconSizes.large
        Layout.preferredWidth: Kirigami.Units.iconSizes.large
        Layout.preferredHeight: Kirigami.Units.iconSizes.large
        Layout.maximumWidth: Kirigami.Units.iconSizes.large
        Layout.maximumHeight: Kirigami.Units.iconSizes.large
        onClicked: {
            commands.connectSource("xdg-user-dir DOWNLOAD");
            root.expanded = !root.expanded;
        }

        Kirigami.Icon {
            anchors.fill: parent
            source: root.latestIcon
            active: compactButton.containsMouse
        }
    }

    fullRepresentation: Item {
        id: popup
        implicitWidth: Kirigami.Units.gridUnit * 25
        implicitHeight: Kirigami.Units.gridUnit * 22
        Layout.minimumWidth: implicitWidth
        Layout.preferredWidth: implicitWidth
        Layout.minimumHeight: implicitHeight
        Layout.preferredHeight: implicitHeight

        Rectangle {
            anchors.fill: parent
            radius: Kirigami.Units.largeSpacing
            color: Kirigami.Theme.backgroundColor
            opacity: 0.98
            border.width: 1
            border.color: Kirigami.Theme.textColor
            border.opacity: 0.14
        }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing

            RowLayout {
                Layout.fillWidth: true
                PlasmaComponents3.Label {
                    text: "Downloads"
                    font.bold: true
                    font.pixelSize: Kirigami.Theme.defaultFont.pixelSize * 1.15
                }
                Item { Layout.fillWidth: true }
                PlasmaComponents3.Button {
                    text: "Open in Finder"
                    icon.name: "folder-open"
                    onClicked: {
                        root.expanded = false;
                        if (root.downloadsUrl !== "") Qt.openUrlExternally(root.downloadsUrl);
                    }
                }
            }

            Kirigami.Separator { Layout.fillWidth: true }

            GridView {
                id: filesGrid
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                cellWidth: Math.max(104, Math.floor(width / 4))
                cellHeight: 112
                model: downloadsModel

                delegate: MouseArea {
                    required property int index
                    required property string display
                    required property var decoration

                    width: filesGrid.cellWidth
                    height: filesGrid.cellHeight
                    hoverEnabled: true
                    onDoubleClicked: root.openFile(index)

                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: 3
                        radius: Kirigami.Units.mediumSpacing
                        color: parent.containsMouse ? Kirigami.Theme.textColor : "transparent"
                        opacity: parent.containsMouse ? 0.07 : 0
                    }

                    Column {
                        anchors.fill: parent
                        anchors.margins: Kirigami.Units.smallSpacing
                        spacing: Kirigami.Units.smallSpacing

                        Kirigami.Icon {
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: 64
                            height: 64
                            source: decoration
                            smooth: true
                        }

                        PlasmaComponents3.Label {
                            width: parent.width
                            height: 32
                            text: display
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignTop
                            maximumLineCount: 2
                            wrapMode: Text.Wrap
                            elide: Text.ElideRight
                        }
                    }
                }

                PlasmaComponents3.Label {
                    anchors.centerIn: parent
                    visible: downloadsModel.status === Folder.FolderModel.Ready && filesGrid.count === 0
                    text: "Your downloads will appear here"
                    opacity: 0.6
                }
            }

            PlasmaComponents3.Label {
                Layout.fillWidth: true
                text: downloadsModel.status === Folder.FolderModel.Listing
                    ? "Loading…"
                    : (filesGrid.count + (filesGrid.count === 1 ? " item" : " items"))
                opacity: 0.55
                font: Kirigami.Theme.smallFont
            }
        }
    }
}
