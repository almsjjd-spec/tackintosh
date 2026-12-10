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

        MouseArea {
            id: button

            readonly property Kicker.DashboardWindow window: windowComponent.status === Component.Ready
                ? windowComponent.createObject(button, { visualParent: button }) as Kicker.DashboardWindow
                : null

            // A square exactly as thick as the dock, so the icon is as big as the other apps in
            // the dock. The size comes only from the dock's thickness (never from the button's
            // own size), so it can't drift when the theme, wallpaper or panel is redrawn.
            readonly property bool vertical: Plasmoid.formFactor === PlasmaCore.Types.Vertical
            readonly property real side: Math.max(Kirigami.Units.iconSizes.smallMedium,
                                                  vertical ? launchpad.width : launchpad.height)

            Layout.fillHeight: !vertical
            Layout.fillWidth: vertical
            Layout.minimumWidth: vertical ? -1 : side
            Layout.preferredWidth: vertical ? -1 : side
            Layout.maximumWidth: vertical ? -1 : side
            Layout.minimumHeight: vertical ? side : -1
            Layout.preferredHeight: vertical ? side : -1
            Layout.maximumHeight: vertical ? side : -1

            hoverEnabled: true
            onClicked: {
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

            // The name shown when you hover over the icon, like for the other dock apps.
            PlasmaCore.ToolTipArea {
                anchors.fill: parent
                mainText: "Launchpad"
                subText: ""
            }

            Kirigami.Icon {
                anchors.fill: parent
                anchors.margins: Kirigami.Units.smallSpacing
                source: Plasmoid.icon
                roundToIconSize: false
                active: button.containsMouse
            }
        }
    }

    Component.onCompleted: findAllApps()
}
