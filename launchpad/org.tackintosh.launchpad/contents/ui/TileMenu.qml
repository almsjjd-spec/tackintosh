/*
    A right-click menu built from a list of actions, the way Plasma's own app menus are.
    Each action is { text, icon, actionId, actionArgument } or { type: "separator" }, or
    { text, icon, subActions: [...] } for a submenu.
    Based on Plasma's applets/kicker/ActionMenu.qml.

    SPDX-FileCopyrightText: 2013 Aurélien Gâteau <agateau@kde.org>
    SPDX-FileCopyrightText: 2014-2015 Eike Hein <hein@kde.org>
    SPDX-FileCopyrightText: 2024 ivan tkachenko <me@ratijas.tk>
    SPDX-FileCopyrightText: 2026 tackintosh contributors
    SPDX-License-Identifier: GPL-2.0-or-later
*/
pragma ComponentBehavior: Bound

import QtQuick

import org.kde.plasma.extras as PlasmaExtras

QtObject {
    id: root

    property Item visualParent
    property var actionList: []

    property PlasmaExtras.Menu __menu

    signal actionClicked(string actionId, var actionArgument)

    function open(x: real, y: real): void {
        if (__menu) {
            __menu.destroy();
            __menu = null;
        }
        if (!actionList || actionList.length === 0) {
            return;
        }
        __menu = contextMenuComponent.createObject(root);
        __fillMenu(__menu, actionList);
        __menu.open(x, y);
    }

    function __fillMenu(menu: PlasmaExtras.Menu, actionItems: var): void {
        actionItems.forEach(actionItem => {
            if (actionItem.subActions) {
                const submenuItem = contextSubmenuItemComponent.createObject(menu, { actionItem });
                __fillMenu(submenuItem.submenu, actionItem.subActions);
            } else {
                contextMenuItemComponent.createObject(menu, { actionItem });
            }
        });
    }

    readonly property list<QtObject> __data: [
        Component {
            id: contextMenuComponent

            PlasmaExtras.Menu {
                visualParent: root.visualParent
            }
        },

        Component {
            id: contextSubmenuItemComponent

            PlasmaExtras.MenuItem {
                id: submenuItem

                required property var actionItem

                text: actionItem.text ?? ""
                icon: actionItem.icon ?? null

                readonly property PlasmaExtras.Menu submenu: PlasmaExtras.Menu {
                    visualParent: submenuItem.action
                }
            }
        },

        Component {
            id: contextMenuItemComponent

            PlasmaExtras.MenuItem {
                required property var actionItem

                text: actionItem.text ?? ""
                enabled: actionItem.type !== "title" && (actionItem.enabled ?? true)
                separator: actionItem.type === "separator"
                section: actionItem.type === "title"
                icon: actionItem.icon ?? null
                checkable: actionItem.checkable ?? false
                checked: actionItem.checked ?? false

                onClicked: {
                    root.actionClicked(actionItem.actionId ?? "", actionItem.actionArgument ?? null);
                }
            }
        }
    ]
}
