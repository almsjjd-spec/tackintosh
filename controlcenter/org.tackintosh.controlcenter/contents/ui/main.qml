/*
    tackintosh Control Center: quick access to common desktop controls.
    It uses the same Plasma executable data engine already used by tackintosh menu.
    All commands are fixed system utilities; slider values are rounded and clamped.
    SPDX-License-Identifier: GPL-2.0-or-later
*/
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2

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
    property int brightness: 50
    property int volume: 50

    P5Support.DataSource {
        id: commands
        engine: "executable"
        connectedSources: []

        onNewData: (source, data) => {
            const output = String(data["stdout"] ?? "").trim();
            if (source === "nmcli -t -f TYPE device status") {
                root.wifiAvailable = output.split(/\\r?\\n/).some(type => type.trim() === "wifi");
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
                if (match) root.volume = Math.max(0, Math.min(100, Math.round(Number(match[1]) * 100)));
            } else if (source === "nmcli radio wifi on" || source === "nmcli radio wifi off"
                       || source === "bluetoothctl power on" || source === "bluetoothctl power off") {
                Qt.callLater(() => root.refresh());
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
    }

    function setBrightness(value) {
        const safeValue = Math.max(1, Math.min(100, Math.round(value)));
        run("brightnessctl set " + safeValue + "%");
    }

    function setVolume(value) {
        const safeValue = Math.max(0, Math.min(100, Math.round(value)));
        run("wpctl set-volume @DEFAULT_AUDIO_SINK@ " + safeValue + "%");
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
            width: Kirigami.Units.iconSizes.medium
            height: width
            source: "preferences-system"
            active: compactButton.containsMouse
        }
    }

    fullRepresentation: ColumnLayout {
        id: panel
        spacing: Kirigami.Units.largeSpacing
        Layout.minimumWidth: Kirigami.Units.gridUnit * 22
        Layout.preferredWidth: Kirigami.Units.gridUnit * 22
        Layout.minimumHeight: Kirigami.Units.gridUnit * 25
        Layout.preferredHeight: Kirigami.Units.gridUnit * 25

        RowLayout {
            Layout.fillWidth: true

            PlasmaComponents.Label {
                Layout.fillWidth: true
                text: "Control Center"
                font.bold: true
                font.pointSize: Kirigami.Theme.defaultFont.pointSize + 3
            }

            PlasmaComponents.Button {
                text: "Refresh"
                icon.name: "view-refresh"
                onClicked: root.refresh()
            }
        }

        GridLayout {
            Layout.fillWidth: true
            columns: 2
            columnSpacing: Kirigami.Units.smallSpacing
            rowSpacing: Kirigami.Units.smallSpacing

            PlasmaComponents.Button {
                Layout.fillWidth: true
                text: root.wifiEnabled ? "Wi-Fi: On" : "Wi-Fi: Off"
                icon.name: "network-wireless"
                enabled: root.wifiAvailable
                onClicked: root.run(root.wifiEnabled ? "nmcli radio wifi off" : "nmcli radio wifi on")
            }

            PlasmaComponents.Button {
                Layout.fillWidth: true
                text: root.bluetoothEnabled ? "Bluetooth: On" : "Bluetooth: Off"
                icon.name: "preferences-system-bluetooth"
                enabled: root.bluetoothAvailable
                onClicked: root.run(root.bluetoothEnabled ? "bluetoothctl power off" : "bluetoothctl power on")
            }
        }

        Kirigami.Separator { Layout.fillWidth: true }

        PlasmaComponents.Label {
            text: "Display brightness"
            font.bold: true
        }

        RowLayout {
            Layout.fillWidth: true
            PlasmaComponents.Label { text: "☼" }
            QQC2.Slider {
                Layout.fillWidth: true
                from: 1
                to: 100
                value: root.brightness
                enabled: root.brightnessAvailable
                onMoved: root.setBrightness(value)
            }
            PlasmaComponents.Label {
                text: root.brightnessAvailable ? root.brightness + "%" : "Unavailable"
                Layout.minimumWidth: Kirigami.Units.gridUnit * 3
                horizontalAlignment: Text.AlignRight
            }
        }

        PlasmaComponents.Label {
            text: "Sound"
            font.bold: true
        }

        RowLayout {
            Layout.fillWidth: true
            PlasmaComponents.Label { text: "♪" }
            QQC2.Slider {
                Layout.fillWidth: true
                from: 0
                to: 100
                value: root.volume
                enabled: root.volumeAvailable
                onMoved: root.setVolume(value)
            }
            PlasmaComponents.Label {
                text: root.volumeAvailable ? root.volume + "%" : "Unavailable"
                Layout.minimumWidth: Kirigami.Units.gridUnit * 3
                horizontalAlignment: Text.AlignRight
            }
        }

        PlasmaComponents.Button {
            Layout.fillWidth: true
            text: "Mute / Unmute"
            icon.name: "audio-volume-muted"
            enabled: root.volumeAvailable
            onClicked: root.run("wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle")
        }

        Kirigami.Separator { Layout.fillWidth: true }

        PlasmaComponents.Button {
            Layout.fillWidth: true
            text: "Open System Settings"
            icon.name: "preferences-system"
            onClicked: root.run("systemsettings")
        }

        PlasmaComponents.Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            opacity: 0.7
            text: "Wi-Fi and Bluetooth switches control their radios. Brightness and sound controls use the system's current devices. Missing hardware is shown as unavailable." 
            font.pointSize: 9
        }
    }
}
