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

Kicker.DashboardWindow {
    id: root

    required property Kicker.RootModel rootModel
    required property Kicker.RunnerModel runnerModel
    property var appsModel: null

    signal interactionConcluded()

    readonly property bool searching: searchField.text !== ""

    // Grid size: about 7 x 5 icons on a full HD screen, fewer on small ones.
    readonly property int columns: width >= 1700 ? 7 : (width >= 1250 ? 6 : (width >= 900 ? 5 : 4))
    readonly property int cellW: Math.floor(Math.min(width * 0.82, columns * 190) / columns)
    readonly property int iconSize: Math.max(48, Math.min(112, Math.round(cellW * 0.55)))
    readonly property int cellH: Math.round(iconSize + Kirigami.Units.gridUnit * 3.4)
    readonly property int rowCount: Math.max(2, Math.min(5, Math.floor((height - Kirigami.Units.gridUnit * 14) / cellH)))

    keyEventProxy: searchField
    backgroundColor: "transparent"

    onKeyEscapePressed: {
        if (searching) {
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

    onVisibleChanged: {
        searchField.clear();
        grid.contentX = grid.originX;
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

                GridView {
                    id: grid

                    anchors.fill: parent
                    clip: true
                    model: root.appsModel
                    cellWidth: root.cellW
                    cellHeight: root.cellH
                    flow: GridView.FlowTopToBottom
                    flickableDirection: Flickable.HorizontalFlick
                    boundsBehavior: Flickable.StopAtBounds
                    maximumFlickVelocity: 2500
                    flickDeceleration: 6000
                    interactive: pageCount > 1

                    readonly property int pageCount: Math.max(1, Math.ceil(count / (root.rowCount * root.columns)))
                    readonly property int currentPage: width > 0 ? Math.round((contentX - originX) / width) : 0

                    function snapTo(page) {
                        const p = Math.max(0, Math.min(pageCount - 1, page));
                        snapAnimation.to = originX + p * width;
                        snapAnimation.restart();
                    }

                    onMovementEnded: snapTo(currentPage)

                    NumberAnimation {
                        id: snapAnimation

                        target: grid
                        property: "contentX"
                        duration: 260
                        easing.type: Easing.OutCubic
                    }

                    delegate: LaunchpadTile {
                        width: grid.cellWidth
                        height: grid.cellHeight
                        sourceModel: root.appsModel
                        iconSize: root.iconSize

                        onLaunched: root.interactionConcluded()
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
        }
    }
}
