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

    implicitWidth: Plasmoid.formFactor === PlasmaCore.Types.Vertical ? Kirigami.Units.gridUnit * 2 : Kirigami.Units.gridUnit * 1.5
    implicitHeight: Plasmoid.formFactor === PlasmaCore.Types.Vertical ? Kirigami.Units.gridUnit * 1.5 : Kirigami.Units.gridUnit * 2

    Plasmoid.backgroundHints: PlasmaCore.Types.NoBackground
    Plasmoid.constraintHints: PlasmaCore.Types.CanFillArea

    Rectangle {
        anchors.centerIn: parent
        width: Plasmoid.formFactor === PlasmaCore.Types.Vertical ? parent.width * 0.62 : 1
        height: Plasmoid.formFactor === PlasmaCore.Types.Vertical ? 1 : parent.height * 0.62
        radius: 1
        color: Kirigami.Theme.textColor
        opacity: 0.28
    }
}
