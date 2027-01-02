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
import org.kde.layershell as LayerShell
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasma5support as P5Support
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

    readonly property bool dark: Kirigami.Theme.textColor.hslLightness > 0.5

    // Ids of the apps that can be uninstalled, filled in each time Launchpad opens.
    property var removable: ({})
    readonly property string uninstaller: "bash '" + Qt.resolvedUrl("../scripts/uninstall.sh").toString().replace("file://", "") + "' "

    function desktopId(key) {
        const id = key.replace(/^applications:/, "");
        return /^[A-Za-z0-9._-]+\.desktop$/.test(id) ? id : "";
    }

    P5Support.DataSource {
        id: commands
        engine: "executable"
        connectedSources: []
        onNewData: (source, data) => {
            if (source === launchpad.uninstaller + "list") {
                const found = {};
                String(data["stdout"] ?? "").split("\n").filter(id => id !== "").forEach(id => {
                    found[id] = true;
                    found["applications:" + id] = true;
                });
                launchpad.removable = found;
            }
            disconnectSource(source);
        }
    }

    // A theme switch resets the desktop icon layout, so put tackintosh's back afterwards.
    function themeChanged() {
        const now = dark ? "dark" : "light";
        if (Plasmoid.configuration.lastTheme === now) return;
        if (Plasmoid.configuration.lastTheme !== "") {
            commands.connectSource("sleep 3; /usr/bin/tackintosh-desktop-icons --apply");
        }
        Plasmoid.configuration.lastTheme = now;
    }
    onDarkChanged: Qt.callLater(themeChanged)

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
            dark: launchpad.dark
            removable: launchpad.removable
            onUninstallRequested: key => {
                const id = launchpad.desktopId(key);
                if (id !== "") commands.connectSource(launchpad.uninstaller + "remove " + id);
            }
            savedLayout: Plasmoid.configuration.slots
            savedFolders: Plasmoid.configuration.folders
            savedHidden: Plasmoid.configuration.hidden
            sortMode: Plasmoid.configuration.sortMode
            savedUses: Plasmoid.configuration.uses
            onSortEdited: mode => Plasmoid.configuration.sortMode = mode
            onUsesEdited: usesJson => Plasmoid.configuration.uses = usesJson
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

            // While Launchpad is open the Dock moves one layer above it, so it stays sharp
            // and clickable, and then goes back to where it was.
            property var liftedDock: null
            property int dockLayer: 0

            function liftDock(up: bool): void {
                if (up) {
                    const dock = button.Window.window;
                    if (liftedDock || !dock || !button.window || !button.window.visible || button.window.dockSpace <= 0) return;
                    liftedDock = dock;
                    dockLayer = dock.LayerShell.Window.layer;
                    dock.LayerShell.Window.layer = LayerShell.Window.LayerOverlay;
                    // The new layer takes effect with the Dock's next frame.
                    dock.update();
                } else if (liftedDock) {
                    liftedDock.LayerShell.Window.layer = dockLayer;
                    liftedDock.update();
                    liftedDock = null;
                }
            }

            Connections {
                target: button.window
                function onVisibleChanged() {
                    if (button.window.visible) {
                        Qt.callLater(button.liftDock, true);
                    } else {
                        button.liftDock(false);
                    }
                }
            }
            Component.onDestruction: liftDock(false)

            function toggleGrid(): void {
                if (window) {
                    // The panel window's height is the space the Dock takes, floating gap included.
                    window.dockSpace = Plasmoid.location === PlasmaCore.Types.BottomEdge && button.Window.window
                        ? button.Window.window.height : 0;
                    if (!window.visible) {
                        commands.connectSource(launchpad.uninstaller + "list");
                    }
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

            // The open dot under the icon. A widget gets none from the task manager.
            Rectangle {
                visible: button.gridShown
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 1
                width: 5
                height: width
                radius: width / 2
                color: Kirigami.Theme.textColor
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

    Component.onCompleted: {
        findAllApps();
        Qt.callLater(themeChanged);
    }
}
