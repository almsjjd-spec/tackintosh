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

    property bool wifiEnabled: false
    property bool bluetoothEnabled: false
    property int brightness: 50
    property int volume: 50
    property bool refreshing: false

    P5Support.DataSource {
        id: commands
        engine: "executable"
        connectedSources: []

        onNewData: (source, data) => {
            const output = String(data["stdout"] ?? "").trim();
            if (source === "nmcli radio wifi") {
                root.wifiEnabled = output === "enabled";
            } else if (source === "bluetoothctl show") {
                root.bluetoothEnabled = /Powered:\s+yes/i.test(output);
            } else if (source === "brightnessctl -m") {
                const fields = output.split(",");
                if (fields.length >= 5) {
                    const parsed = Number.parseInt(fields[4], 10);
                    if (Number.isFinite(parsed)) root.brightness = Math.max(0, Math.min(100, parsed));
                }
            } else if (source === "wpctl get-volume @DEFAULT_AUDIO_SINK@") {
                const match = output.match(/Volume:\s+([0-9.]+)/);
                if (match) root.volume = Math.max(0, Math.min(100, Math.round(Number(match[1]) * 100)));
            } else if (source === "nmcli radio wifi on" || source === "nmcli radio wifi off"
                       || source === "bluetoothctl power on" || source === "bluetoothctl power off") {
                Qt.callLater(root.refresh);
            }
            disconnectSource(source);
        }
    }

    function run(command) {
        commands.connectSource(command);
    }

    function refresh() {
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

            PlasmaComponents.ToolButton {
                icon.name: "view-refresh"
                text: "Refresh"
                display: PlasmaComponents.ToolButton.IconOnly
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
                onClicked: root.run(root.wifiEnabled ? "nmcli radio wifi off" : "nmcli radio wifi on")
            }

            PlasmaComponents.Button {
                Layout.fillWidth: true
                text: root.bluetoothEnabled ? "Bluetooth: On" : "Bluetooth: Off"
                icon.name: "preferences-system-bluetooth"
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
                onMoved: root.setBrightness(value)
            }
            PlasmaComponents.Label {
                text: root.brightness + "%"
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
                onMoved: root.setVolume(value)
            }
            PlasmaComponents.Label {
                text: root.volume + "%"
                Layout.minimumWidth: Kirigami.Units.gridUnit * 3
                horizontalAlignment: Text.AlignRight
            }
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
            color: Kirigami.Theme.disabledTextColor
            text: "Wi-Fi and Bluetooth switches control their radios. Brightness and sound sliders use the system's current default devices."
            font: Kirigami.Theme.smallFont
        }
    }
}
