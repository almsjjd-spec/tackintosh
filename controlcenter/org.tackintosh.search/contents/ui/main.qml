/*
    tackintosh Search Button: the magnifier in the top bar, like Spotlight on a Mac.
    It runs the fixed command "krunner", which shows KRunner (or hides it if it is already open).
    SPDX-License-Identifier: GPL-2.0-or-later
*/
import QtQuick
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid
import org.kde.plasma.plasma5support as P5Support

PlasmoidItem {
    id: root

    Plasmoid.icon: "system-search"
    // Hidden for now: the magnifier showed as an empty gap in the top bar. Super+Space still opens search.
    Plasmoid.status: PlasmaCore.Types.HiddenStatus
    toolTipMainText: "Search"
    toolTipSubText: "Find apps and files"
    preferredRepresentation: compactRepresentation

    P5Support.DataSource {
        id: commands
        engine: "executable"
        connectedSources: []
        onNewData: (source, data) => disconnectSource(source)
    }

    compactRepresentation: MouseArea {
        id: button
        hoverEnabled: true
        Layout.minimumWidth: 0
        Layout.minimumHeight: Kirigami.Units.iconSizes.medium
        Layout.preferredWidth: 0
        Layout.preferredHeight: Kirigami.Units.iconSizes.medium
        Layout.maximumWidth: 0
        Layout.maximumHeight: Kirigami.Units.iconSizes.medium
        onClicked: commands.connectSource("krunner")

        Kirigami.Icon {
            anchors.centerIn: parent
            width: Kirigami.Units.iconSizes.smallMedium
            height: width
            source: Qt.resolvedUrl("../icons/search.svg")
            isMask: true
            color: Kirigami.Theme.textColor
            active: button.containsMouse
        }
    }
}
