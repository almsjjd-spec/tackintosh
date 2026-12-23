/*
    tackintosh Control Center: quick access to common desktop controls.
    It uses the same Plasma executable data engine already used by tackintosh menu.
    Commands are fixed system utilities; slider values are rounded and clamped, and media
    player names are checked before they are put into a command.
    SPDX-License-Identifier: GPL-2.0-or-later
*/
import QtQuick
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import org.kde.plasma.plasmoid
import org.kde.plasma.plasma5support as P5Support

PlasmoidItem {
    id: root

    Plasmoid.icon: "preferences-system"
    toolTipMainText: "Control Center"
    toolTipSubText: "Quick system controls"
    hideOnWindowDeactivate: true

    property bool wifiAvailable: false
    property bool wifiEnabled: false
    property string wifiName: ""
    property bool ethernetConnected: false
    property bool bluetoothAvailable: false
    property bool bluetoothEnabled: false
    property bool brightnessAvailable: false
    property bool volumeAvailable: false
    property bool muted: false
    property bool darkMode: true
    property int brightness: 50
    property int volume: 50

    property string player: ""
    property bool playing: false
    property string trackTitle: ""
    property string trackArtist: ""
    property string trackArt: ""
    property var playerStatus: ({})

    readonly property var dnd: dndLoader.status === Loader.Ready ? dndLoader.item : null
    readonly property string mprisPrefix: "org.mpris.MediaPlayer2."
    readonly property string playerPath: " /org/mpris/MediaPlayer2 org.mpris.MediaPlayer2.Player "

    Loader {
        id: dndLoader
        source: "DndSettings.qml"
    }

    // busctl wraps values in {"type", "data"} objects, sometimes inside arrays. These two
    // helpers read through that wrapping.
    function leaf(v) {
        if (typeof v === "string") return v;
        if (Array.isArray(v)) return v.length ? leaf(v[0]) : "";
        if (v && typeof v === "object") return "data" in v ? leaf(v.data) : "";
        return "";
    }

    function find(obj, key) {
        if (!obj || typeof obj !== "object") return undefined;
        if (!Array.isArray(obj) && key in obj) return obj[key];
        for (const k in obj) {
            const found = find(obj[k], key);
            if (found !== undefined) return found;
        }
        return undefined;
    }

    function parseJson(text) {
        try { return JSON.parse(text); } catch (e) { return undefined; }
    }

    function validPlayer(name) {
        return /^org\.mpris\.MediaPlayer2\.[A-Za-z0-9._-]+$/.test(name);
    }

    // Prefers a player that is playing, then one that is paused, then any other.
    function pickPlayer() {
        let best = "";
        let rank = -1;
        for (const name in root.playerStatus) {
            const status = root.playerStatus[name];
            const r = status === "Playing" ? 2 : status === "Paused" ? 1 : 0;
            if (r > rank) { rank = r; best = name; }
        }
        if (best !== root.player) {
            root.player = best;
            root.trackTitle = root.trackArtist = root.trackArt = "";
        }
        root.playing = best !== "" && root.playerStatus[best] === "Playing";
        if (best !== "") {
            run("busctl --user --json=short get-property " + best + root.playerPath + "Metadata");
        }
    }

    function readWifiAndEthernet(output) {
        let wifi = "";
        let ethernet = false;
        for (const line of output.split(/\r?\n/)) {
            const cut = line.lastIndexOf(":");
            if (cut < 0) continue;
            const type = line.slice(cut + 1);
            if (type === "802-11-wireless" || type === "wifi") wifi = line.slice(0, cut).replace(/\\:/g, ":");
            else if (type === "802-3-ethernet" || type === "ethernet") ethernet = true;
        }
        root.wifiName = wifi;
        root.ethernetConnected = ethernet;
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
            } else if (source === "nmcli -t -f NAME,TYPE connection show --active") {
                root.readWifiAndEthernet(output);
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
            } else if (source === "busctl --user --no-legend list") {
                const names = output.split(/\r?\n/).map(line => line.split(/\s+/)[0])
                    .filter(name => name.indexOf(root.mprisPrefix) === 0 && root.validPlayer(name));
                const known = {};
                for (const name of names) known[name] = root.playerStatus[name] ?? "";
                root.playerStatus = known;
                if (names.length === 0) root.pickPlayer();
                for (const name of names) {
                    root.run("busctl --user --json=short get-property " + name + root.playerPath + "PlaybackStatus");
                }
            } else if (source.indexOf("busctl --user --json=short get-property ") === 0) {
                const name = source.split(" ")[4];
                if (source.endsWith(" PlaybackStatus") && root.validPlayer(name)) {
                    const status = root.leaf(root.parseJson(output));
                    const next = Object.assign({}, root.playerStatus);
                    next[name] = status;
                    root.playerStatus = next;
                    root.pickPlayer();
                } else if (source.endsWith(" Metadata") && name === root.player) {
                    const meta = root.parseJson(output);
                    root.trackTitle = root.leaf(root.find(meta, "xesam:title"));
                    root.trackArtist = root.leaf(root.find(meta, "xesam:artist"));
                    const art = root.leaf(root.find(meta, "mpris:artUrl"));
                    root.trackArt = /^(file|https?):\/\//.test(art) ? art : "";
                }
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
        run("nmcli -t -f NAME,TYPE connection show --active");
        run("bluetoothctl show");
        run("brightnessctl -m");
        run("wpctl get-volume @DEFAULT_AUDIO_SINK@");
        run("kreadconfig6 --file kdeglobals --group KDE --key LookAndFeelPackage");
        run("busctl --user --no-legend list");
        if (dnd) dnd.reload();
    }

    function setBrightness(value) {
        root.brightness = Math.max(1, Math.min(100, Math.round(value)));
        run("brightnessctl set " + root.brightness + "%");
    }

    function setVolume(value) {
        root.volume = Math.max(0, Math.min(100, Math.round(value)));
        run("wpctl set-volume @DEFAULT_AUDIO_SINK@ " + root.volume + "%");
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

    function playPause() {
        if (!validPlayer(root.player)) return;
        root.playing = !root.playing;
        run("busctl --user call " + root.player + root.playerPath + "PlayPause");
    }

    function nextTrack() {
        if (validPlayer(root.player)) run("busctl --user call " + root.player + root.playerPath + "Next");
    }

    // Opens a settings page or tool after the popup has closed.
    function openLater(command) {
        root.expanded = false;
        launcher.command = command;
        launcher.restart();
    }

    Timer {
        id: launcher
        property string command: ""
        interval: 250
        onTriggered: root.run(command)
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
        Layout.minimumWidth: Kirigami.Units.iconSizes.smallMedium + Kirigami.Units.smallSpacing
        Layout.minimumHeight: Kirigami.Units.iconSizes.medium
        Layout.preferredWidth: Kirigami.Units.iconSizes.smallMedium + Kirigami.Units.smallSpacing
        Layout.preferredHeight: Kirigami.Units.iconSizes.medium
        Layout.maximumWidth: Kirigami.Units.iconSizes.smallMedium + Kirigami.Units.smallSpacing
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

    fullRepresentation: Panel {
        cc: root
    }
}
