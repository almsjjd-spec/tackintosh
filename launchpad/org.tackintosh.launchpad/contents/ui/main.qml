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
import org.kde.ksvg as KSvg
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

    // Tell the panel how big this widget should be. Plasma's own Icon-only Task Manager does
    // this on its root item: it asks to fill the whole thickness of the dock. Without these on
    // the root, the panel can fall back to a default 32 px height, which makes the Launchpad
    // icon smaller than the other dock icons (it measured 32 px in the dark theme).
    readonly property bool isVertical: Plasmoid.formFactor === PlasmaCore.Types.Vertical
    readonly property real thickness: Math.max(Kirigami.Units.iconSizes.small, isVertical ? width : height)

    Layout.fillWidth: isVertical
    Layout.fillHeight: !isVertical
    Layout.minimumWidth: isVertical ? -1 : thickness
    Layout.preferredWidth: isVertical ? -1 : thickness
    Layout.maximumWidth: isVertical ? -1 : thickness
    Layout.minimumHeight: isVertical ? thickness : -1
    Layout.preferredHeight: isVertical ? thickness : -1
    Layout.maximumHeight: isVertical ? thickness : -1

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

            // The button is a square exactly as thick as the dock, and the icon inside it is
            // sized the same way Plasma's own task icons are (see the taskFrame below), so it
            // matches the other apps in the dock with any Plasma style the user picks.
            readonly property bool vertical: Plasmoid.formFactor === PlasmaCore.Types.Vertical
            readonly property real cell: vertical ? launchpad.width : launchpad.height
            readonly property real side: Math.max(Kirigami.Units.iconSizes.small, cell)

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

            // The frame Plasma's task icons are drawn inside. Its margins come from the active
            // Plasma style (widgets/tasks), so using them here keeps the Launchpad icon the same
            // size as the other dock icons whatever theme is active.
            KSvg.FrameSvgItem {
                id: taskFrame

                visible: false
                imagePath: "widgets/tasks"
                prefix: {
                    switch (Plasmoid.location) {
                    case PlasmaCore.Types.LeftEdge:
                        return ["west-normal", "normal"];
                    case PlasmaCore.Types.TopEdge:
                        return ["north-normal", "normal"];
                    case PlasmaCore.Types.RightEdge:
                        return ["east-normal", "normal"];
                    default:
                        return ["south-normal", "normal"];
                    }
                }
            }

            Kirigami.Icon {
                id: launchIcon
                anchors.centerIn: parent
                height: Math.max(Kirigami.Units.iconSizes.small,
                                 (button.vertical ? button.width : button.height)
                                 - (button.vertical ? taskFrame.margins.left + taskFrame.margins.right
                                                    : taskFrame.margins.top + taskFrame.margins.bottom))
                width: height
                source: Plasmoid.icon
                roundToIconSize: false
                active: button.containsMouse
                onHeightChanged: console.log("tackintosh-launchpad: icon height", height)
            }

            onHeightChanged: console.log("tackintosh-launchpad: button height", height, "applet height", launchpad.height)

            // Written to the log so a wrongly sized icon can be diagnosed:
            //   journalctl --user -b | grep tackintosh-launchpad
            Component.onCompleted: console.log("tackintosh-launchpad: cell", cell, "side", side,
                "margins", taskFrame.margins.top, taskFrame.margins.bottom, "style", Plasmoid.location)
        }
    }

    Component.onCompleted: findAllApps()
}
