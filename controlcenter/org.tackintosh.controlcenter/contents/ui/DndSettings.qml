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
        if (typeof settings.load === "function") settings.load();
        const until = settings.notificationsInhibitedUntil;
        dnd.inhibited = until instanceof Date && !isNaN(until.getTime()) && until.getTime() > Date.now();
    }

    function toggle() {
        if (dnd.inhibited) {
            settings.notificationsInhibitedUntil = undefined;
            if (typeof settings.revokeApplicationInhibitions === "function") settings.revokeApplicationInhibitions();
            settings.screensMirrored = false;
        } else {
            const until = new Date();
            until.setFullYear(until.getFullYear() + 1);
            settings.notificationsInhibitedUntil = until;
        }
        settings.save();
        reload();
    }

    Component.onCompleted: reload()
}
