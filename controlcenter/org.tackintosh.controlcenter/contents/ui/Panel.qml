/*
    The Control Center popup. All state and commands live in main.qml (cc); this file only
    lays the controls out. The popup has one fixed size, so it cannot be dragged larger or smaller.
    SPDX-License-Identifier: GPL-2.0-or-later
*/
import QtQuick
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents

ColumnLayout {
    id: panel

    required property var cc

    readonly property real unit: Kirigami.Units.gridUnit
    readonly property real gap: unit * 0.65
    readonly property real cardRadius: unit * 0.9
    readonly property real panelWidth: unit * 19
    readonly property real halfWidth: (panelWidth - gap) / 2
    readonly property bool dark: Kirigami.Theme.textColor.hslLightness > 0.5
    readonly property color cardColor: dark ? Qt.rgba(1, 1, 1, 0.09) : Qt.rgba(1, 1, 1, 0.6)
    readonly property color discColor: dark ? Qt.rgba(1, 1, 1, 0.18) : Qt.rgba(0, 0, 0, 0.12)
    readonly property color accentColor: "#14808a"
    readonly property color focusColor: "#ff7f62"

    function icon(name) {
        return Qt.resolvedUrl("../icons/" + name + ".svg");
    }

    spacing: gap
    Layout.minimumWidth: panelWidth
    Layout.preferredWidth: panelWidth
    Layout.maximumWidth: panelWidth
    Layout.minimumHeight: implicitHeight
    Layout.preferredHeight: implicitHeight
    Layout.maximumHeight: implicitHeight

    component Card: Rectangle {
        radius: panel.cardRadius
        color: panel.cardColor
    }

    // Round icon, grey when off and coloured when on.
    component Disc: Rectangle {
        property string name
        property bool active: false
        property color activeColor: panel.accentColor
        implicitWidth: panel.unit * 1.9
        implicitHeight: implicitWidth
        radius: width / 2
        color: active ? activeColor : panel.discColor

        Kirigami.Icon {
            anchors.centerIn: parent
            width: panel.unit * 1.0
            height: width
            source: panel.icon(parent.name)
            isMask: true
            color: parent.active ? "white" : Kirigami.Theme.textColor
        }
    }

    component Title: PlasmaComponents.Label {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        font.weight: Font.DemiBold
        elide: Text.ElideRight
    }

    component Subtitle: PlasmaComponents.Label {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        opacity: 0.65
        font.pointSize: Kirigami.Theme.smallFont.pointSize
        elide: Text.ElideRight
    }

    // One row of the connectivity card.
    component ConnRow: MouseArea {
        id: row
        property string name
        property string title
        property string subtitle
        property bool active: false
        property bool unavailable: false

        Layout.fillWidth: true
        Layout.fillHeight: true
        enabled: !unavailable
        opacity: unavailable ? 0.5 : (pressed ? 0.7 : 1)

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: panel.unit * 0.7
            anchors.rightMargin: panel.unit * 0.5
            spacing: panel.unit * 0.55

            Disc {
                name: row.name
                active: row.active
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0
                Title { text: row.title }
                Subtitle { text: row.subtitle }
            }
        }
    }

    // Square tile with the icon above its name.
    component SquareTile: Card {
        id: tile
        property string name
        property string title
        signal clicked()

        Layout.fillWidth: true
        Layout.fillHeight: true
        opacity: tileArea.pressed ? 0.7 : 1

        ColumnLayout {
            anchors.centerIn: parent
            width: parent.width - panel.unit * 0.6
            spacing: panel.unit * 0.35

            Kirigami.Icon {
                Layout.alignment: Qt.AlignHCenter
                Layout.preferredWidth: panel.unit * 1.4
                Layout.preferredHeight: Layout.preferredWidth
                source: panel.icon(tile.name)
                isMask: true
                color: Kirigami.Theme.textColor
            }
            PlasmaComponents.Label {
                Layout.fillWidth: true
                text: tile.title
                horizontalAlignment: Text.AlignHCenter
                font.weight: Font.DemiBold
                font.pointSize: Kirigami.Theme.smallFont.pointSize
                elide: Text.ElideRight
            }
        }

        MouseArea {
            id: tileArea
            anchors.fill: parent
            onClicked: tile.clicked()
        }
    }

    // Thick rounded slider with an icon inside its left end. The filled end follows the pointer.
    component MacSlider: Item {
        id: slider
        property string name
        property real from: 0
        property real to: 100
        property real value: 0
        property bool dimmed: false
        signal moved(real value)
        signal iconClicked()

        readonly property real shown: area.pressed ? area.dragValue : value
        readonly property real ratio: to > from ? Math.max(0, Math.min(1, (shown - from) / (to - from))) : 0

        Layout.fillWidth: true
        implicitHeight: panel.unit * 1.4

        Rectangle {
            anchors.fill: parent
            radius: height / 2
            color: panel.dark ? Qt.rgba(1, 1, 1, 0.18) : Qt.rgba(0, 0, 0, 0.12)
            clip: true

            Rectangle {
                width: parent.height + slider.ratio * (parent.width - parent.height)
                height: parent.height
                radius: height / 2
                color: !slider.dimmed ? "white" : panel.dark ? Qt.rgba(1, 1, 1, 0.45) : Qt.rgba(0, 0, 0, 0.22)
            }
        }

        Kirigami.Icon {
            x: (parent.height - width) / 2
            anchors.verticalCenter: parent.verticalCenter
            width: parent.height * 0.62
            height: width
            source: panel.icon(slider.name)
            isMask: true
            color: Qt.rgba(0.25, 0.25, 0.27, 1)
        }

        MouseArea {
            id: area
            anchors.fill: parent
            property real dragValue: slider.value
            property bool onIcon: false

            function update(mouseX) {
                const span = Math.max(1, width - height);
                const r = Math.max(0, Math.min(1, (mouseX - height / 2) / span));
                dragValue = slider.from + r * (slider.to - slider.from);
                slider.moved(dragValue);
            }
            onPressed: mouse => {
                onIcon = mouse.x < height && slider.name !== "";
                dragValue = slider.value;
                if (!onIcon) update(mouse.x);
            }
            onPositionChanged: mouse => {
                if (pressed && !onIcon) update(mouse.x);
            }
            onReleased: mouse => {
                if (onIcon && mouse.x < height) slider.iconClicked();
                onIcon = false;
            }
        }
    }

    // Round button with a plain icon, used for media controls.
    component GlyphButton: MouseArea {
        id: glyph
        property string name
        property real size: panel.unit * 1.3
        implicitWidth: size + panel.unit * 0.6
        implicitHeight: implicitWidth
        opacity: !enabled ? 0.35 : (pressed ? 0.6 : 0.85)

        Kirigami.Icon {
            anchors.centerIn: parent
            width: glyph.size
            height: width
            source: panel.icon(glyph.name)
            isMask: true
            color: Kirigami.Theme.textColor
        }
    }

    // Wi-Fi, Bluetooth and Dark Mode on the left; Focus and two shortcuts on the right.
    RowLayout {
        Layout.fillWidth: true
        spacing: panel.gap

        Card {
            Layout.preferredWidth: panel.halfWidth
            Layout.preferredHeight: panel.unit * 8.9

            ColumnLayout {
                anchors.fill: parent
                anchors.topMargin: panel.unit * 0.25
                anchors.bottomMargin: panel.unit * 0.25
                spacing: 0

                ConnRow {
                    name: "wifi"
                    title: "Wi-Fi"
                    subtitle: panel.cc.wifiAvailable
                        ? (!panel.cc.wifiEnabled ? "Off"
                            : panel.cc.wifiName !== "" ? panel.cc.wifiName
                            : panel.cc.ethernetConnected ? "Ethernet" : "Not Connected")
                        : (panel.cc.ethernetConnected ? "Ethernet" : "Not Connected")
                    active: panel.cc.wifiAvailable && panel.cc.wifiEnabled
                    onClicked: panel.cc.wifiAvailable ? panel.cc.toggleWifi() : panel.cc.openLater("systemsettings kcm_networkmanagement")
                }
                ConnRow {
                    name: "bluetooth"
                    title: "Bluetooth"
                    subtitle: !panel.cc.bluetoothAvailable ? "Unavailable" : (panel.cc.bluetoothEnabled ? "On" : "Off")
                    active: panel.cc.bluetoothAvailable && panel.cc.bluetoothEnabled
                    unavailable: !panel.cc.bluetoothAvailable
                    onClicked: panel.cc.toggleBluetooth()
                }
                ConnRow {
                    name: "darkmode"
                    title: "Dark Mode"
                    subtitle: panel.cc.darkMode ? "On" : "Off"
                    active: panel.cc.darkMode
                    onClicked: panel.cc.setDarkMode(!panel.cc.darkMode)
                }
            }
        }

        ColumnLayout {
            Layout.preferredWidth: panel.halfWidth
            Layout.preferredHeight: panel.unit * 8.9
            spacing: panel.gap

            Card {
                id: focusTile
                readonly property bool on: panel.cc.dnd !== null && panel.cc.dnd.inhibited

                Layout.fillWidth: true
                Layout.fillHeight: true
                opacity: panel.cc.dnd === null ? 0.5 : (focusArea.pressed ? 0.7 : 1)

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: panel.unit * 0.7
                    anchors.rightMargin: panel.unit * 0.5
                    spacing: panel.unit * 0.55

                    Disc {
                        name: "moon"
                        active: focusTile.on
                        activeColor: panel.focusColor
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 0
                        Title { text: "Focus" }
                        Subtitle {
                            text: "Do Not Disturb"
                            visible: focusTile.on
                        }
                    }
                }

                MouseArea {
                    id: focusArea
                    anchors.fill: parent
                    enabled: panel.cc.dnd !== null
                    onClicked: panel.cc.dnd.toggle()
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: panel.gap

                SquareTile {
                    name: "overview"
                    title: "Overview"
                    onClicked: panel.cc.openLater("busctl --user call org.kde.kglobalaccel /component/kwin org.kde.kglobalaccel.Component invokeShortcut s Overview")
                }
                SquareTile {
                    name: "displays"
                    title: "Displays"
                    onClicked: panel.cc.openLater("systemsettings kcm_kscreen")
                }
            }
        }
    }

    Card {
        Layout.fillWidth: true
        Layout.preferredHeight: panel.unit * 4.2
        opacity: panel.cc.brightnessAvailable ? 1 : 0.5

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: panel.unit * 0.6
            spacing: panel.unit * 0.35

            Title { text: "Display" }
            MacSlider {
                name: "sun"
                from: 1
                value: panel.cc.brightness
                enabled: panel.cc.brightnessAvailable
                onMoved: v => panel.cc.setBrightness(v)
            }
        }
    }

    Card {
        Layout.fillWidth: true
        Layout.preferredHeight: panel.unit * 4.2
        opacity: panel.cc.volumeAvailable ? 1 : 0.5

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: panel.unit * 0.6
            spacing: panel.unit * 0.35

            Title { text: "Sound" }
            RowLayout {
                Layout.fillWidth: true
                spacing: panel.unit * 0.55

                MacSlider {
                    name: panel.cc.muted || panel.cc.volume === 0 ? "speaker-mute"
                        : panel.cc.volume < 34 ? "speaker-low"
                        : panel.cc.volume < 67 ? "speaker-mid" : "speaker-high"
                    value: panel.cc.volume
                    dimmed: panel.cc.muted
                    enabled: panel.cc.volumeAvailable
                    onMoved: v => panel.cc.setVolume(v)
                    onIconClicked: panel.cc.toggleMute()
                }
                MouseArea {
                    Layout.preferredWidth: panel.unit * 1.5
                    Layout.preferredHeight: Layout.preferredWidth
                    opacity: pressed ? 0.7 : 1
                    onClicked: panel.cc.openLater("systemsettings kcm_pulseaudio")

                    Disc {
                        anchors.fill: parent
                        name: "output"
                    }
                }
            }
        }
    }

    Card {
        Layout.fillWidth: true
        Layout.preferredHeight: panel.unit * 3.6

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: panel.unit * 0.7
            anchors.rightMargin: panel.unit * 0.5
            spacing: panel.unit * 0.7

            Rectangle {
                Layout.preferredWidth: panel.unit * 2.6
                Layout.preferredHeight: Layout.preferredWidth
                radius: panel.unit * 0.4
                color: panel.dark ? Qt.rgba(1, 1, 1, 0.1) : Qt.rgba(0, 0, 0, 0.08)
                clip: true

                Kirigami.Icon {
                    anchors.centerIn: parent
                    width: panel.unit * 1.3
                    height: width
                    source: panel.icon("music")
                    isMask: true
                    color: panel.focusColor
                    visible: art.status !== Image.Ready
                }
                Image {
                    id: art
                    anchors.fill: parent
                    source: panel.cc.trackArt
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0
                Title { text: panel.cc.player !== "" && panel.cc.trackTitle !== "" ? panel.cc.trackTitle : "Nothing playing" }
                Subtitle {
                    text: panel.cc.trackArtist
                    visible: panel.cc.player !== "" && text !== ""
                }
            }

            GlyphButton {
                name: panel.cc.playing ? "pause" : "play"
                enabled: panel.cc.player !== ""
                onClicked: panel.cc.playPause()
            }
            GlyphButton {
                name: "next"
                enabled: panel.cc.player !== ""
                onClicked: panel.cc.nextTrack()
            }
        }
    }

    MouseArea {
        Layout.preferredWidth: panel.unit * 2.6
        Layout.preferredHeight: Layout.preferredWidth
        opacity: pressed ? 0.7 : 1
        onClicked: panel.cc.openLater("systemsettings")

        Card {
            anchors.fill: parent
            radius: panel.unit * 0.7

            Kirigami.Icon {
                anchors.centerIn: parent
                width: panel.unit * 1.3
                height: width
                source: panel.icon("sliders")
                isMask: true
                color: Kirigami.Theme.textColor
            }
        }
    }
}
