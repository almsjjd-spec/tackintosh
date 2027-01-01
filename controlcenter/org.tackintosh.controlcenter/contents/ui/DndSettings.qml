/*
    Do Not Disturb switch for the tackintosh Control Center.
    Kept in its own file and loaded through a Loader, so that if the notification module is ever
    missing the Control Center still works and only the Do Not Disturb tile is hidden.
    SPDX-License-Identifier: GPL-2.0-or-later
*/
import QtQuick
import org.kde.notificationmanager as NotificationManager

Item {
    id: dnd
    property bool inhibited: false

    NotificationManager.Settings { id: settings }

    function reload() {
        const until = settings.notificationsInhibitedUntil;
        dnd.inhibited = settings.notificationsInhibitedByApplication
            || (until instanceof Date && !isNaN(until.getTime()) && until.getTime() > Date.now());
    }

    function toggle() {
        if (dnd.inhibited) {
            settings.notificationsInhibitedUntil = undefined;
            if (typeof settings.revokeApplicationInhibitions === "function") settings.revokeApplicationInhibitions();
            // Clear the current mirrored-screen inhibition; KDE recalculates it on the next screen change.
            settings.screensMirrored = false;
        } else {
            const until = new Date();
            until.setFullYear(until.getFullYear() + 1);
            settings.notificationsInhibitedUntil = until;
        }
        settings.save();
        reload();
    }

    Connections {
        target: settings
        function onSettingsChanged() { dnd.reload(); }
        function onNotificationsInhibitedByApplicationChanged() { dnd.reload(); }
    }

    Timer {
        interval: 1000
        repeat: true
        running: true
        onTriggered: dnd.reload()
    }

    Component.onCompleted: reload()
}
