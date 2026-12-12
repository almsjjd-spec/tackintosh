/*
    tackintosh Launchpad: a full-screen app grid in the style of macOS Launchpad.
    The panel button and the way the full-screen window is created follow Plasma's own
    Application Dashboard (kickerdash), which is GPL-2.0-or-later.
    SPDX-License-Identifier: GPL-2.0-or-later
*/
pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid
import org.kde.plasma.private.kicker as Kicker

PlasmoidItem {
    id: launchpad

    // Show the button directly in the panel instead of opening a popup
    // (the same trick the Application Dashboard uses).
    preferredRepresentation: fullRepresentation
    fullRepresentation: buttonComponent
    compactRepresentation: null
    switchWidth: 0
    switchHeight: 0

    Plasmoid.icon: Plasmoid.configuration.icon

    // The name shown when you hover over the icon, like for the other dock apps.
    toolTipMainText: "Launchpad"
    toolTipSubText: ""

    // The flat, sorted list of every installed application.
    property var allApps: null

    function findAllApps() {
        for (let i = 0; i < rootModelInstance.count; ++i) {
            const m = rootModelInstance.modelForRow(i);
            if (m && m.description === "KICKER_ALL_MODEL") {
                allApps = m;
                return;
            }
        }
    }

    Kicker.RootModel {
        id: rootModelInstance

        flat: true
        sorted: true
        showSeparators: false
        showAllApps: true
        showAllAppsCategorized: false
        showTopLevelItems: false
        showRecentApps: false
        showRecentDocs: false
        showRecentFolders: false
        highlightNewlyInstalledApps: false
        appletInterface: launchpad

        onRefreshed: launchpad.findAllApps()
        onCountChanged: launchpad.findAllApps()
    }

    Kicker.RunnerModel {
        id: runnerModelInstance

        appletInterface: launchpad
        runners: [
            "krunner_services",
            "krunner_systemsettings",
            "krunner_sessions",
            "krunner_powerdevil",
            "calculator",
            "unitconverter"
        ]
    }

    Component {
        id: windowComponent

        LaunchpadWindow {
            rootModel: rootModelInstance
            runnerModel: runnerModelInstance
            appsModel: launchpad.allApps
            savedLayout: Plasmoid.configuration.slots
            onLayoutEdited: layout => Plasmoid.configuration.slots = layout

            onInteractionConcluded: toggle()
        }
    }

    Component {
        id: buttonComponent

        // Plasma's own panel button, the same one the Application Dashboard (kickerdash) uses.
        // It draws the icon and sizes itself exactly like every other widget in the dock, with
        // any Plasma style, instead of a hand-made button that had to guess the size.
        Kicker.CompactRepresentation {
            id: button

            readonly property Kicker.DashboardWindow window: windowComponent.status === Component.Ready
                ? windowComponent.createObject(button, { visualParent: button }) as Kicker.DashboardWindow
                : null

            hoverEnabled: !window || !window.visible

            onClicked: mouse => {
                if (window) {
                    window.toggle();
                }
            }

            Connections {
                target: Plasmoid
                function onActivated() {
                    if (button.window) {
                        button.window.toggle();
                    }
                }
            }

            // Written to the log so a wrongly sized icon can be diagnosed:
            //   journalctl --user -b | grep tackintosh-launchpad
            onHeightChanged: console.log("tackintosh-launchpad: button size", width, "x", height)
        }
    }

    Component.onCompleted: findAllApps()
}
