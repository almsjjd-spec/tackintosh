/*
 * One Finder-style entry for the tackintosh dock.
 * Recent files, recent folders and Downloads share one inline browser.
 * FolderModel uses KDE's KIO-backed model and thumbnail pipeline.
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

    Plasmoid.icon: "tackintosh-finder"
    toolTipMainText: ""
    toolTipSubText: ""

    property string activeSection: "files"
    property string downloadsUrl: ""
    property int selectedIndex: -1

    function showSection(section) {
        activeSection = section;
        selectedIndex = -1;
        if (section === "files") {
            recentFiles.url = "recentlyused:/files";
        } else if (section === "folders") {
            recentFiles.url = "recentlyused:/locations";
        } else if (downloadsUrl !== "") {
            recentFiles.url = downloadsUrl;
        } else {
            commands.connectSource("xdg-user-dir DOWNLOAD");
        }
    }

    function openSelected() {
        if (selectedIndex >= 0) {
            recentFiles.run(selectedIndex);
        }
    }

    P5Support.DataSource {
        id: commands
        engine: "executable"
        connectedSources: []

        onNewData: (source, data) => {
            if (source === "xdg-user-dir DOWNLOAD") {
                const path = String(data["stdout"] ?? "").trim();
                if (path.length > 0) {
                    root.downloadsUrl = "file://" + encodeURIComponent(path).replace(/%2F/g, "/");
                    if (root.activeSection === "downloads") {
                        recentFiles.url = root.downloadsUrl;
                    }
                }
            }
            disconnectSource(source);
        }
    }

    Folder.FolderModel {
        id: recentFiles
        url: "recentlyused:/files"
        previews: true
        sortMode: -1
        sortDirsFirst: false
        showHiddenFiles: false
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
        onClicked: {
            if (root.expanded) {
                root.expanded = false;
            } else {
                root.showSection(root.activeSection);
                root.expanded = true;
            }
        }

        Kirigami.Icon {
            anchors.fill: parent
            source: Plasmoid.icon
            active: compactButton.containsMouse
        }
    }

    fullRepresentation: Item {
        id: popup

        Layout.minimumWidth: Kirigami.Units.gridUnit * 27
        Layout.preferredWidth: Kirigami.Units.gridUnit * 27
        Layout.minimumHeight: Kirigami.Units.gridUnit * 24
        Layout.preferredHeight: Kirigami.Units.gridUnit * 24
        implicitWidth: Kirigami.Units.gridUnit * 27
        implicitHeight: Kirigami.Units.gridUnit * 24
        opacity: 0
        scale: 0.97

        Component.onCompleted: {
            opacity = 1;
            scale = 1;
            root.showSection(root.activeSection);
        }

        Behavior on opacity {
            NumberAnimation { duration: 150; easing.type: Easing.OutCubic }
        }
        Behavior on scale {
            NumberAnimation { duration: 180; easing.type: Easing.OutCubic }
        }

        Rectangle {
            anchors.fill: parent
            radius: Kirigami.Units.largeSpacing
            color: Kirigami.Theme.backgroundColor
            opacity: 0.97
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
                    text: "Finder"
                    font.bold: true
                    font.pixelSize: Kirigami.Theme.defaultFont.pixelSize * 1.15
                }

                Item { Layout.fillWidth: true }

                PlasmaComponents3.Button {
                    text: "Open in Dolphin"
                    icon.name: "folder-open"
                    onClicked: {
                        root.expanded = false;
                        Qt.openUrlExternally(recentFiles.url);
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: Kirigami.Units.smallSpacing

                Repeater {
                    model: [
                        { key: "files", label: "Recent Files", icon: "document-open-recent" },
                        { key: "folders", label: "Recent Folders", icon: "folder-open-recent" },
                        { key: "downloads", label: "Downloads", icon: "folder-download" }
                    ]

                    delegate: PlasmaComponents3.ToolButton {
                        required property var modelData
                        Layout.fillWidth: true
                        text: modelData.label
                        icon.name: modelData.icon
                        checked: root.activeSection === modelData.key
                        checkable: true
                        onClicked: root.showSection(modelData.key)
                    }
                }
            }

            Kirigami.Separator { Layout.fillWidth: true }

            RowLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: Kirigami.Units.largeSpacing

                GridView {
                    id: grid
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.minimumWidth: Kirigami.Units.gridUnit * 15
                    clip: true
                    cellWidth: Math.max(112, Math.floor(width / 4))
                    cellHeight: 116
                    model: recentFiles
                    currentIndex: root.selectedIndex

                    Folder.ItemViewAdapter {
                        id: previewAdapter
                        adapterView: grid
                        adapterModel: recentFiles
                        adapterIconSize: 128
                        adapterVisibleArea: Qt.rect(grid.contentX, grid.contentY,
                                                     grid.contentWidth, grid.contentHeight)
                        Component.onCompleted: {
                            grid.movementStarted.connect(previewAdapter.viewScrolled);
                            Kirigami.Theme.colorsChanged.connect(previewAdapter.adapterPaletteChanged);
                            recentFiles.viewAdapter = previewAdapter;
                        }
                    }

                    delegate: MouseArea {
                        id: fileTile
                        required property int index
                        required property string display
                        required property var decoration
                        required property url url
                        required property bool isDir

                        width: grid.cellWidth
                        height: grid.cellHeight
                        hoverEnabled: true
                        onClicked: root.selectedIndex = index
                        onDoubleClicked: {
                            root.selectedIndex = index;
                            recentFiles.run(index);
                        }

                        Rectangle {
                            anchors.fill: parent
                            anchors.margins: 3
                            radius: Kirigami.Units.mediumSpacing
                            color: root.selectedIndex === fileTile.index
                                ? Kirigami.Theme.highlightColor
                                : (fileTile.containsMouse ? Kirigami.Theme.textColor : "transparent")
                            opacity: root.selectedIndex === fileTile.index ? 0.22
                                : (fileTile.containsMouse ? 0.07 : 0)
                        }

                        Column {
                            anchors.fill: parent
                            anchors.margins: Kirigami.Units.smallSpacing
                            spacing: Kirigami.Units.smallSpacing

                            Kirigami.Icon {
                                anchors.horizontalCenter: parent.horizontalCenter
                                width: 68
                                height: 68
                                source: fileTile.decoration
                                smooth: true
                            }

                            PlasmaComponents3.Label {
                                width: parent.width
                                height: 32
                                text: fileTile.display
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
                        visible: recentFiles.status === Folder.FolderModel.Ready && grid.count === 0
                        text: "This section is empty"
                        opacity: 0.6
                    }
                }

                Rectangle {
                    Layout.fillHeight: true
                    Layout.preferredWidth: Kirigami.Units.gridUnit * 9
                    radius: Kirigami.Units.mediumSpacing
                    color: Kirigami.Theme.textColor
                    opacity: 0.055
                    visible: true

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: Kirigami.Units.largeSpacing
                        spacing: Kirigami.Units.smallSpacing

                        Kirigami.Icon {
                            Layout.alignment: Qt.AlignHCenter
                            Layout.preferredWidth: 116
                            Layout.preferredHeight: 116
                            source: grid.currentItem ? grid.currentItem.decoration : "document-preview"
                            smooth: true
                        }

                        PlasmaComponents3.Label {
                            Layout.fillWidth: true
                            text: grid.currentItem ? grid.currentItem.display : "Select an item"
                            font.bold: true
                            horizontalAlignment: Text.AlignHCenter
                            wrapMode: Text.Wrap
                            maximumLineCount: 3
                        }

                        PlasmaComponents3.Label {
                            Layout.fillWidth: true
                            text: grid.currentItem
                                ? (grid.currentItem.isDir ? "Folder" : "File")
                                : "Choose a file to see its thumbnail preview."
                            opacity: 0.65
                            horizontalAlignment: Text.AlignHCenter
                        }

                        Item { Layout.fillHeight: true }

                        PlasmaComponents3.Button {
                            Layout.fillWidth: true
                            text: "Open"
                            enabled: root.selectedIndex >= 0
                            onClicked: root.openSelected()
                        }
                    }
                }
            }

            PlasmaComponents3.Label {
                Layout.fillWidth: true
                text: recentFiles.status === Folder.FolderModel.Listing
                    ? "Loading…"
                    : (grid.count + (grid.count === 1 ? " item" : " items"))
                opacity: 0.55
                font: Kirigami.Theme.smallFont
            }
        }
    }
}
