/*
    tackintosh menu: the logo in the top-left corner. Clicking it opens a small menu with
    About This tackintosh, System Settings, Software Update, Sleep, Restart, Shut Down, Lock Screen
    and Log Out, like the Apple menu.
    The power actions use Plasma's own session manager, so they show the normal
    "are you sure?" screen before anything happens.
    SPDX-License-Identifier: GPL-2.0-or-later
*/
import QtQuick
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import org.kde.plasma.plasmoid
import org.kde.plasma.components as PlasmaComponents3
import org.kde.plasma.plasma5support as P5Support
import org.kde.plasma.private.sessions as Sessions

PlasmoidItem {
    id: root

    Plasmoid.icon: Plasmoid.configuration.icon
    // No tooltip on hover: both texts are set to an empty string on purpose. (If the sub text
    // is left unset, Plasma shows the description from metadata.json instead.)
    toolTipMainText: ""
    toolTipSubText: ""

    Sessions.SessionManagement {
        id: session
    }

    // Runs a program (used for System Settings).
    P5Support.DataSource {
        id: runner
        engine: "executable"
        connectedSources: []
        onNewData: (source, data) => disconnectSource(source)
    }

    function run(cmd) {
        runner.connectSource(cmd);
    }

    // The About window is only loaded the first time it is opened.
    Loader {
        id: about
        active: false
        source: "AboutWindow.qml"
        function open() {
            active = true;
            if (item) item.open();
        }
    }

    function choose(action) {
        root.expanded = false;
        action();
    }

    compactRepresentation: MouseArea {
        id: button
        hoverEnabled: true
        // Keep the logo's compact representation at one fixed size in the top panel.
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
            active: button.containsMouse
        }
    }

    fullRepresentation: ColumnLayout {
        id: menu
        spacing: 0
        Layout.minimumWidth: Kirigami.Units.gridUnit * 13
        Layout.preferredWidth: Kirigami.Units.gridUnit * 13

        component Entry: PlasmaComponents3.ItemDelegate {
            Layout.fillWidth: true
        }
        component Divider: Kirigami.Separator {
            Layout.fillWidth: true
            Layout.topMargin: Kirigami.Units.smallSpacing
            Layout.bottomMargin: Kirigami.Units.smallSpacing
        }

        Entry {
            text: "About This tackintosh"
            icon.name: "help-about"
            onClicked: root.choose(() => about.open())
        }
        Divider {}
        Entry {
            text: "System Settings"
            icon.name: "preferences-system"
            onClicked: root.choose(() => root.run("systemsettings"))
        }
        Entry {
            text: "Software Update"
            icon.name: "system-software-update"
            onClicked: root.choose(() => root.run("tackintosh-update"))
        }
        Divider {}
        Entry {
            text: "Sleep"
            icon.name: "system-suspend"
            visible: session.canSuspend
            onClicked: root.choose(() => session.suspend())
        }
        Entry {
            text: "Restart"
            icon.name: "system-reboot"
            visible: session.canReboot
            onClicked: root.choose(() => session.requestReboot())
        }
        Entry {
            text: "Shut Down"
            icon.name: "system-shutdown"
            visible: session.canShutdown
            onClicked: root.choose(() => session.requestShutdown())
        }
        Divider {}
        Entry {
            text: "Lock Screen"
            icon.name: "system-lock-screen"
            visible: session.canLock
            onClicked: root.choose(() => session.lock())
        }
        Entry {
            text: "Log Out"
            icon.name: "system-log-out"
            visible: session.canLogout
            onClicked: root.choose(() => session.requestLogout())
        }
    }
}
