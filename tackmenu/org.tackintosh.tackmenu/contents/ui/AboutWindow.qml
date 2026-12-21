/*
    About This tackintosh: model, processor, graphics, memory, computer name and tackintosh
    version, in the same layout as "About This Mac". Everything is read when the window opens.
    SPDX-License-Identifier: GPL-2.0-or-later
*/
import QtQuick
import QtQuick.Layouts
import QtQuick.Window

import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.plasma5support as P5Support

Window {
    id: win

    readonly property real unit: Kirigami.Units.gridUnit

    property string model: "Computer"
    property string vendor: ""
    property bool laptop: false
    property string processor: ""
    property string graphics: ""
    property string memory: ""
    property string computerName: ""
    property string version: ""

    // The model line is built from three files; it is rebuilt whenever one of them arrives.
    property string dmiName: ""
    property string dmiVendor: ""
    property string dmiVersion: ""
    onDmiNameChanged: updateModel()
    onDmiVendorChanged: updateModel()
    onDmiVersionChanged: updateModel()

    title: "About This tackintosh"
    flags: Qt.Tool
    // One fixed size: the window cannot be resized or maximised.
    readonly property real fixedWidth: unit * 18
    readonly property real fixedHeight: content.implicitHeight + unit * 2.4
    width: fixedWidth
    height: fixedHeight
    minimumWidth: fixedWidth
    maximumWidth: fixedWidth
    minimumHeight: fixedHeight
    maximumHeight: fixedHeight
    visible: false

    // Firmware often leaves these factory placeholders in place of a real name.
    function real(text) {
        return text !== "" && !/^(to be filled by o\.e\.m\.|system product name|system manufacturer|default string|not specified|none|n\/a)$/i.test(text);
    }

    function updateModel() {
        const maker = real(dmiVendor) ? dmiVendor : "";
        // Lenovo keeps the name people know (ThinkPad X1...) in the version field.
        const friendly = /^lenovo$/i.test(maker) && real(dmiVersion) ? dmiVersion : dmiName;
        win.vendor = maker;
        win.model = real(friendly) ? friendly : "Computer";
    }

    function cleanProcessor(text) {
        return text.replace(/\((R|TM|tm)\)/g, "")
            .replace(/\s+CPU\b/, "")
            .replace(/\s*@.*$/, "")
            .replace(/\s+\d+-Core Processor/i, "")
            .replace(/\s+/g, " ").trim();
    }

    // shortcut: rounds up to the next common memory size; the exact module sizes need root.
    function formatMemory(kb) {
        const gb = kb / 1048576;
        if (!(gb > 0)) return "";
        if (gb < 1) return Math.round(kb / 1024) + " MB";
        const sizes = [1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 256, 384, 512, 1024];
        for (const size of sizes) {
            if (size >= gb) return size + " GB";
        }
        return Math.round(gb) + " GB";
    }

    function cleanVendor(text) {
        if (/Advanced Micro Devices/i.test(text)) return "AMD";
        return text.replace(/\s*\[[^\]]*\]/g, "").replace(/,?\s*(Inc\.?|Corporation|Corp\.?|Ltd\.?|GmbH)$/i, "").trim();
    }

    function readGraphics(output) {
        for (const line of output.split(/\r?\n/)) {
            const m = line.match(/^\S+\s+"([^"]*)"\s+"([^"]*)"\s+"([^"]*)"/);
            if (!m || !/^(VGA compatible controller|Display controller)$/i.test(m[1])) continue;
            const brackets = m[3].match(/\[([^\]]+)\]\s*$/);
            win.graphics = (cleanVendor(m[2]) + " " + (brackets ? brackets[1] : m[3])).trim();
            return;
        }
    }

    function refresh() {
        for (const command of [
            "cat /sys/class/dmi/id/product_name", "cat /sys/class/dmi/id/sys_vendor",
            "cat /sys/class/dmi/id/product_version", "cat /sys/class/dmi/id/chassis_type",
            "grep -m1 'model name' /proc/cpuinfo", "grep MemTotal /proc/meminfo",
            "lspci -mm", "hostname", "cat /usr/share/tackintosh/defaults/version"]) {
            info.connectSource(command);
        }
    }

    function open() {
        refresh();
        visible = true;
        raise();
        requestActivate();
    }

    P5Support.DataSource {
        id: info
        engine: "executable"
        connectedSources: []

        onNewData: (source, data) => {
            const output = String(data["stdout"] ?? "").trim();
            if (source === "cat /sys/class/dmi/id/product_name") win.dmiName = output;
            else if (source === "cat /sys/class/dmi/id/sys_vendor") win.dmiVendor = output;
            else if (source === "cat /sys/class/dmi/id/product_version") win.dmiVersion = output;
            else if (source === "cat /sys/class/dmi/id/chassis_type") win.laptop = [8, 9, 10, 14, 30, 31, 32].indexOf(Number(output)) !== -1;
            else if (source === "grep -m1 'model name' /proc/cpuinfo") win.processor = win.cleanProcessor(output.replace(/^[^:]*:\s*/, ""));
            else if (source === "grep MemTotal /proc/meminfo") win.memory = win.formatMemory(Number((output.match(/\d+/) || [0])[0]));
            else if (source === "lspci -mm") win.readGraphics(output);
            else if (source === "hostname") win.computerName = output;
            else if (source === "cat /usr/share/tackintosh/defaults/version") win.version = /^[0-9][0-9.]*$/.test(output) ? output : "";
            disconnectSource(source);
        }
    }

    P5Support.DataSource {
        id: launcher
        engine: "executable"
        connectedSources: []
        onNewData: (source, data) => disconnectSource(source)
    }

    Shortcut {
        sequence: "Escape"
        onActivated: win.close()
    }

    Rectangle {
        anchors.fill: parent
        color: Kirigami.Theme.backgroundColor

        ColumnLayout {
            id: content
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.topMargin: win.unit * 1.2
            spacing: 0

            Kirigami.Icon {
                Layout.alignment: Qt.AlignHCenter
                Layout.preferredWidth: win.unit * 7.5
                Layout.preferredHeight: win.unit * 6.1
                source: Qt.resolvedUrl("../icons/" + (win.laptop ? "computer-laptop" : "computer-desktop") + ".svg")
                isMask: true
                color: Kirigami.Theme.textColor
                opacity: 0.85
            }

            PlasmaComponents.Label {
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: win.unit * 1.1
                Layout.maximumWidth: win.width - win.unit * 2
                text: win.model
                horizontalAlignment: Text.AlignHCenter
                font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.8
                font.weight: Font.Bold
                elide: Text.ElideRight
            }
            PlasmaComponents.Label {
                Layout.alignment: Qt.AlignHCenter
                Layout.maximumWidth: win.width - win.unit * 2
                text: win.vendor
                visible: text !== ""
                opacity: 0.6
                elide: Text.ElideRight
            }

            GridLayout {
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: win.unit * 1.4
                Layout.maximumWidth: win.width - win.unit * 1.6
                columns: 2
                columnSpacing: win.unit * 0.6
                rowSpacing: win.unit * 0.15

                component Key: PlasmaComponents.Label {
                    Layout.alignment: Qt.AlignRight | Qt.AlignTop
                    horizontalAlignment: Text.AlignRight
                    font.weight: Font.Bold
                }
                component Value: PlasmaComponents.Label {
                    Layout.alignment: Qt.AlignLeft | Qt.AlignTop
                    Layout.maximumWidth: win.unit * 12
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
                }

                Key { text: "Processor"; visible: win.processor !== "" }
                Value { text: win.processor; visible: win.processor !== "" }
                Key { text: "Graphics"; visible: win.graphics !== "" }
                Value { text: win.graphics; visible: win.graphics !== "" }
                Key { text: "Memory"; visible: win.memory !== "" }
                Value { text: win.memory; visible: win.memory !== "" }
                Key { text: "Name"; visible: win.computerName !== "" }
                Value { text: win.computerName; visible: win.computerName !== "" }
                Key { text: "tackintosh"; visible: win.version !== "" }
                Value { text: win.version; visible: win.version !== "" }
            }

            Rectangle {
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: win.unit * 1.5
                Layout.preferredWidth: win.unit * 6.6
                Layout.preferredHeight: win.unit * 1.6
                radius: win.unit * 0.4
                color: Qt.alpha(Kirigami.Theme.textColor, moreArea.pressed ? 0.28 : 0.16)

                PlasmaComponents.Label {
                    anchors.centerIn: parent
                    text: "More Info…"
                }
                MouseArea {
                    id: moreArea
                    anchors.fill: parent
                    onClicked: launcher.connectSource("systemsettings kcm_about-distro")
                }
            }

            PlasmaComponents.Label {
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: win.unit * 1.2
                text: "Software License"
                font.underline: true
                opacity: licenseArea.containsMouse ? 0.9 : 0.6

                MouseArea {
                    id: licenseArea
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: launcher.connectSource("xdg-open https://github.com/almsjjd-spec/tackintosh/blob/main/LICENSE")
                }
            }

            PlasmaComponents.Label {
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: win.unit * 1.4
                text: "tackintosh is free software.\nReleased under the GNU General Public License."
                horizontalAlignment: Text.AlignHCenter
                font.pointSize: Kirigami.Theme.smallFont.pointSize * 0.9
                opacity: 0.5
            }
        }
    }
}
