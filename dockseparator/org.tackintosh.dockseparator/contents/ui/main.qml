/*
 * A small, theme-aware divider for the tackintosh dock.
 * SPDX-License-Identifier: GPL-3.0-or-later
 */
import QtQuick
import org.kde.plasma.plasmoid
import org.kde.plasma.core as PlasmaCore
import org.kde.kirigami as Kirigami

PlasmoidItem {
    id: root

    readonly property bool verticalPanel: Plasmoid.formFactor === PlasmaCore.Types.Vertical

    implicitWidth: verticalPanel ? Kirigami.Units.gridUnit * 2 : Kirigami.Units.smallSpacing * 2
    implicitHeight: verticalPanel ? Kirigami.Units.smallSpacing * 2 : Kirigami.Units.gridUnit * 2

    Plasmoid.backgroundHints: PlasmaCore.Types.NoBackground

    Rectangle {
        anchors.centerIn: parent
        width: root.verticalPanel ? parent.width * 0.62 : 1
        height: root.verticalPanel ? 1 : parent.height * 0.62
        radius: 1
        color: Kirigami.Theme.textColor
        opacity: 0.28
    }
}
