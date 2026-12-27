/*
    tackintosh Launchpad: a full-screen app grid in the style of macOS Launchpad.
    The panel button and the way the full-screen window is created follow Plasma's own
    Application Dashboard (kickerdash), which is GPL-2.0-or-later.

    SPDX-FileCopyrightText: 2014-2015 Eike Hein <hein@kde.org>
    SPDX-FileCopyrightText: 2026 tackintosh contributors
    SPDX-License-Identifier: GPL-2.0-or-later
*/
pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Window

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

    // Like Plasma's own Icon-only Task Manager: ask the panel to give this widget the full
    // thickness of the dock. Without this the panel shrinks the widget by the Plasma style's
    // own margins, and those differ between the light and dark styles, which is why the
    // Launchpad icon was smaller in dark.
    Plasmoid.constraintHints: Plasmoid.CanFillArea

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
            savedFolders: Plasmoid.configuration.folders
            savedHidden: Plasmoid.configuration.hidden
            onLayoutEdited: layout => Plasmoid.configuration.slots = layout
            onFoldersEdited: foldersJson => Plasmoid.configuration.folders = foldersJson
            onHiddenEdited: hiddenJson => Plasmoid.configuration.hidden = hiddenJson

            onInteractionConcluded: toggle()
        }
    }

    Component {
        id: buttonComponent

        Item {
            id: button

            readonly property bool vertical: Plasmoid.formFactor === PlasmaCore.Types.Vertical

            readonly property LaunchpadWindow window: windowComponent.status === Component.Ready
                ? windowComponent.createObject(button, { visualParent: button }) as LaunchpadWindow
                : null

            // A square cell, as thick as the dock.
            Layout.minimumWidth: vertical ? 0 : height
            Layout.minimumHeight: vertical ? width : 0

            // A Dock that is hiding from a window comes back while Launchpad is open.
            readonly property bool gridShown: window !== null && window.visible
            onGridShownChanged: Plasmoid.status = gridShown
                ? PlasmaCore.Types.NeedsAttentionStatus : PlasmaCore.Types.PassiveStatus

            function toggleGrid(): void {
                if (window) {
                    // The panel window's height is the space the Dock takes, floating gap included.
                    window.dockSpace = Plasmoid.location === PlasmaCore.Types.BottomEdge && button.Window.window
                        ? button.Window.window.height : 0;
                    window.toggleAnimated();
                }
            }

            // The frame Plasma's own task icons are drawn inside. Its margins come from the
            // active Plasma style (widgets/tasks). Using the same margins here makes the
            // Launchpad icon exactly as big as the other dock icons in any style.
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
                                 button.vertical ? button.width - taskFrame.margins.left - taskFrame.margins.right
                                                 : button.height - taskFrame.margins.top - taskFrame.margins.bottom)
                width: height
                source: Plasmoid.icon || "plasma"
                active: mouseArea.containsMouse
            }

            // Dragging a dock app shows two icons: the real one sliding along the dock and a
            // floating drag picture. Plasma's task manager has no setting for this, so find its
            // drag helper in this dock and clear the picture each time it is set.
            property Item dragHelper: null

            function hideDragPicture(item: Item): bool {
                if (item.Drag.dragType === Drag.Automatic) {
                    item.Drag.imageSourceChanged.connect(() => {
                        if (String(item.Drag.imageSource) !== "") {
                            item.Drag.imageSource = "";
                        }
                    });
                    dragHelper = item;
                    return true;
                }
                return Array.from(item.children).some(child => hideDragPicture(child));
            }

            // Retried because the task manager can load after this widget, or be added later.
            Timer {
                interval: 3000
                repeat: true
                running: button.dragHelper === null
                onTriggered: {
                    let top = button;
                    while (top.parent) {
                        top = top.parent;
                    }
                    button.hideDragPicture(top);
                }
            }

            Accessible.name: "Launchpad"
            Accessible.role: Accessible.Button

            MouseArea {
                id: mouseArea
                anchors.fill: parent
                hoverEnabled: !button.window || !button.window.visible
                onClicked: button.toggleGrid()
            }

            Connections {
                target: Plasmoid
                function onActivated() {
                    button.toggleGrid();
                }
            }

            // Written to the log so a wrongly sized icon can be diagnosed:
            //   journalctl --user -b | grep tackintosh-launchpad
            onHeightChanged: console.log("tackintosh-launchpad: dock cell", width, "x", height,
                "icon", launchIcon.height, "style margins", taskFrame.margins.top, taskFrame.margins.bottom)
        }
    }

    Component.onCompleted: findAllApps()
}
