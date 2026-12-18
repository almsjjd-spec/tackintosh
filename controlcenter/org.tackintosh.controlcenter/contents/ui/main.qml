/*
    tackintosh Control Center: quick access to common desktop controls.
    It uses the same Plasma executable data engine already used by tackintosh menu.
    All commands are fixed system utilities; slider values are rounded and clamped.
    SPDX-License-Identifier: GPL-2.0-or-later
*/
import QtQuick
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.plasmoid
import org.kde.plasma.plasma5support as P5Support

PlasmoidItem {
    id: root

    Plasmoid.icon: "preferences-system"
    toolTipMainText: "Control Center"
    toolTipSubText: "Quick system controls"

    property bool wifiAvailable: false
    property bool wifiEnabled: false
    property bool bluetoothAvailable: false
    property bool bluetoothEnabled: false
    property bool brightnessAvailable: false
    property bool volumeAvailable: false
    property bool muted: false
    property bool darkMode: true
    property int brightness: 50
    property int volume: 50
    readonly property var dnd: dndLoader.status === Loader.Ready ? dndLoader.item : null

    Loader {
        id: dndLoader
        source: "DndSettings.qml"
    }

    P5Support.DataSource {
        id: commands
        engine: "executable"
        connectedSources: []

        onNewData: (source, data) => {
            const output = String(data["stdout"] ?? "").trim();
            if (source === "nmcli -t -f TYPE device status") {
                root.wifiAvailable = output.split(/\r?\n/).some(type => type.trim() === "wifi");
            } else if (source === "nmcli radio wifi") {
                root.wifiEnabled = output === "enabled";
            } else if (source === "bluetoothctl show") {
                const powered = output.match(/Powered:\s+(yes|no)/i);
                root.bluetoothAvailable = powered !== null;
                root.bluetoothEnabled = powered !== null && powered[1].toLowerCase() === "yes";
            } else if (source === "brightnessctl -m") {
                const fields = output.split(",");
                root.brightnessAvailable = fields.length >= 5;
                if (fields.length >= 5) {
                    const parsed = Number.parseInt(fields[4], 10);
                    if (Number.isFinite(parsed)) root.brightness = Math.max(0, Math.min(100, parsed));
                    else root.brightnessAvailable = false;
                }
            } else if (source === "wpctl get-volume @DEFAULT_AUDIO_SINK@") {
                const match = output.match(/Volume:\s+([0-9.]+)/);
                root.volumeAvailable = match !== null;
                root.muted = output.indexOf("[MUTED]") !== -1;
                if (match) root.volume = Math.max(0, Math.min(100, Math.round(Number(match[1]) * 100)));
            } else if (source === "kreadconfig6 --file kdeglobals --group KDE --key LookAndFeelPackage") {
                root.darkMode = output.toLowerCase().indexOf("dark") !== -1;
            }
            disconnectSource(source);
        }
    }

    function run(command) {
        commands.connectSource(command);
    }

    function refresh() {
        run("nmcli -t -f TYPE device status");
        run("nmcli radio wifi");
        run("bluetoothctl show");
        run("brightnessctl -m");
        run("wpctl get-volume @DEFAULT_AUDIO_SINK@");
        run("kreadconfig6 --file kdeglobals --group KDE --key LookAndFeelPackage");
        if (dnd) dnd.reload();
    }

    function setBrightness(value) {
        run("brightnessctl set " + Math.max(1, Math.min(100, Math.round(value))) + "%");
    }

    function setVolume(value) {
        run("wpctl set-volume @DEFAULT_AUDIO_SINK@ " + Math.max(0, Math.min(100, Math.round(value))) + "%");
    }

    // The panel and the dock follow the look: the Dark Mode tile applies the matching tackintosh theme.
    function setDarkMode(dark) {
        root.darkMode = dark;
        run("plasma-apply-lookandfeel -a " + (dark ? "org.tackintosh.desktop-dark" : "org.tackintosh.desktop"));
    }

    function toggleWifi() {
        root.wifiEnabled = !root.wifiEnabled;
        run(root.wifiEnabled ? "nmcli radio wifi on" : "nmcli radio wifi off");
    }

    function toggleBluetooth() {
        root.bluetoothEnabled = !root.bluetoothEnabled;
        run(root.bluetoothEnabled ? "bluetoothctl power on" : "bluetoothctl power off");
    }

    function toggleMute() {
        root.muted = !root.muted;
        run("wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle");
    }

    // Keep the tiles honest while the panel is open (for example if Wi-Fi is switched elsewhere).
    Timer {
        interval: 2500
        repeat: true
        running: root.expanded
        onTriggered: root.refresh()
    }

    onExpandedChanged: {
        if (expanded) refresh();
    }

    Component.onCompleted: refresh()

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
            anchors.centerIn: parent
            width: Kirigami.Units.iconSizes.smallMedium
            height: width
            source: Qt.resolvedUrl("../icons/controlcenter.svg")
            isMask: true
            color: Kirigami.Theme.textColor
            active: compactButton.containsMouse
        }
    }

    // A round icon button plus two lines of text, like the tiles in the macOS Control Center.
    component Tile: Rectangle {
        id: tile
        property string iconName
        property string title
        property string subtitle
        property bool active: false
        signal clicked()

        Layout.fillWidth: true
        implicitHeight: Kirigami.Units.gridUnit * 3.4
        radius: Kirigami.Units.gridUnit * 0.8
        color: Qt.alpha(Kirigami.Theme.textColor, tileArea.containsMouse ? 0.14 : 0.08)

        RowLayout {
            anchors.fill: parent
            anchors.margins: Kirigami.Units.smallSpacing * 2
            spacing: Kirigami.Units.smallSpacing * 2

            Rectangle {
                Layout.preferredWidth: Kirigami.Units.gridUnit * 2.2
                Layout.preferredHeight: Layout.preferredWidth
                radius: width / 2
                color: tile.active ? Kirigami.Theme.highlightColor : Qt.alpha(Kirigami.Theme.textColor, 0.16)

                Kirigami.Icon {
                    anchors.centerIn: parent
                    width: Kirigami.Units.iconSizes.smallMedium
                    height: width
                    source: tile.iconName
                    isMask: true
                    color: tile.active ? Kirigami.Theme.highlightedTextColor : Kirigami.Theme.textColor
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0

                PlasmaComponents.Label {
                    Layout.fillWidth: true
                    text: tile.title
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                }
                PlasmaComponents.Label {
                    Layout.fillWidth: true
                    text: tile.subtitle
                    opacity: 0.7
                    font.pointSize: Kirigami.Theme.smallFont.pointSize
                    elide: Text.ElideRight
                }
            }
        }

        MouseArea {
            id: tileArea
            anchors.fill: parent
            hoverEnabled: true
            onClicked: tile.clicked()
        }
    }

    // A thick rounded slider with its icon inside. Tapping the icon emits iconClicked().
    component BigSlider: Item {
        id: slider
        property string iconName
        property real from: 0
        property real to: 100
        property real value: 0
        property bool dimmed: false
        signal moved(real value)
        signal iconClicked()

        readonly property real shown: area.pressed ? area.dragValue : slider.value

        Layout.fillWidth: true
        implicitHeight: Kirigami.Units.gridUnit * 2.4

        Rectangle {
            anchors.fill: parent
            radius: height / 2
            color: Qt.alpha(Kirigami.Theme.textColor, 0.14)
            clip: true

            Rectangle {
                width: Math.max(parent.height, parent.width * (slider.shown - slider.from) / (slider.to - slider.from))
                height: parent.height
                radius: height / 2
                color: slider.dimmed ? Qt.alpha(Kirigami.Theme.textColor, 0.35) : Kirigami.Theme.textColor
                opacity: slider.dimmed ? 1 : 0.9
            }
        }

        Kirigami.Icon {
            x: (parent.height - width) / 2
            anchors.verticalCenter: parent.verticalCenter
            width: Kirigami.Units.iconSizes.smallMedium
            height: width
            source: slider.iconName
            isMask: true
            color: Kirigami.Theme.backgroundColor
        }

        MouseArea {
            id: area
            anchors.fill: parent
            property real dragValue: slider.value
            property bool onIcon: false

            function update(mouseX) {
                const span = Math.max(1, width - height);
                const ratio = Math.max(0, Math.min(1, (mouseX - height / 2) / span));
                dragValue = slider.from + ratio * (slider.to - slider.from);
                slider.moved(dragValue);
            }
            onPressed: mouse => {
                onIcon = mouse.x < height && slider.iconName !== "";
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

    fullRepresentation: ColumnLayout {
        id: panel
        spacing: Kirigami.Units.smallSpacing * 2
        Layout.minimumWidth: Kirigami.Units.gridUnit * 19
        Layout.preferredWidth: Kirigami.Units.gridUnit * 19
        Layout.minimumHeight: implicitHeight
        Layout.preferredHeight: implicitHeight

        GridLayout {
            Layout.fillWidth: true
            columns: 2
            columnSpacing: Kirigami.Units.smallSpacing * 2
            rowSpacing: Kirigami.Units.smallSpacing * 2
            visible: root.wifiAvailable || root.bluetoothAvailable

            Tile {
                visible: root.wifiAvailable
                iconName: "network-wireless-symbolic"
                title: "Wi-Fi"
                subtitle: root.wifiEnabled ? "On" : "Off"
                active: root.wifiEnabled
                onClicked: root.toggleWifi()
            }
            Tile {
                visible: root.bluetoothAvailable
                iconName: "bluetooth-symbolic"
                title: "Bluetooth"
                subtitle: root.bluetoothEnabled ? "On" : "Off"
                active: root.bluetoothEnabled
                onClicked: root.toggleBluetooth()
            }
        }

        GridLayout {
            Layout.fillWidth: true
            columns: 2
            columnSpacing: Kirigami.Units.smallSpacing * 2
            rowSpacing: Kirigami.Units.smallSpacing * 2

            Tile {
                iconName: "weather-clear-night-symbolic"
                title: "Dark Mode"
                subtitle: root.darkMode ? "On" : "Off"
                active: root.darkMode
                onClicked: root.setDarkMode(!root.darkMode)
            }
            Tile {
                visible: root.dnd !== null
                iconName: "notifications-disabled-symbolic"
                title: "Do Not Disturb"
                subtitle: root.dnd && root.dnd.inhibited ? "On" : "Off"
                active: root.dnd !== null && root.dnd.inhibited
                onClicked: root.dnd.toggle()
            }
        }

        Rectangle {
            Layout.fillWidth: true
            visible: root.brightnessAvailable
            radius: Kirigami.Units.gridUnit * 0.8
            color: Qt.alpha(Kirigami.Theme.textColor, 0.08)
            implicitHeight: displayColumn.implicitHeight + Kirigami.Units.smallSpacing * 4

            ColumnLayout {
                id: displayColumn
                anchors.fill: parent
                anchors.margins: Kirigami.Units.smallSpacing * 2
                spacing: Kirigami.Units.smallSpacing

                PlasmaComponents.Label {
                    text: "Display"
                    font.weight: Font.DemiBold
                }
                BigSlider {
                    iconName: "display-brightness-symbolic"
                    from: 1
                    value: root.brightness
                    onMoved: v => root.setBrightness(v)
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            visible: root.volumeAvailable
            radius: Kirigami.Units.gridUnit * 0.8
            color: Qt.alpha(Kirigami.Theme.textColor, 0.08)
            implicitHeight: soundColumn.implicitHeight + Kirigami.Units.smallSpacing * 4

            ColumnLayout {
                id: soundColumn
                anchors.fill: parent
                anchors.margins: Kirigami.Units.smallSpacing * 2
                spacing: Kirigami.Units.smallSpacing

                PlasmaComponents.Label {
                    text: root.muted ? "Sound (muted)" : "Sound"
                    font.weight: Font.DemiBold
                }
                BigSlider {
                    iconName: root.muted || root.volume === 0 ? "audio-volume-muted-symbolic"
                            : root.volume < 34 ? "audio-volume-low-symbolic"
                            : root.volume < 67 ? "audio-volume-medium-symbolic" : "audio-volume-high-symbolic"
                    value: root.volume
                    dimmed: root.muted
                    onMoved: v => root.setVolume(v)
                    onIconClicked: root.toggleMute()
                }
            }
        }

        PlasmaComponents.ItemDelegate {
            Layout.fillWidth: true
            text: "System Settings…"
            icon.name: "preferences-system-symbolic"
            onClicked: {
                root.expanded = false;
                root.run("systemsettings");
            }
        }
    }
}
