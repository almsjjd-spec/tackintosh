/*
    The rules for where apps and folders sit in the Launchpad grid. Plain functions with no
    window in them, so they can be tested on their own.
    SPDX-License-Identifier: GPL-2.0-or-later

    Words used here:
      key     an app's id, or "folder:<id>" for a folder
      slots   { key: slot number }. Slots run left to right, then down, then on to the next
              page. Empty slots are allowed.
      folders { id: { name: "...", apps: [app keys] } }
*/
.pragma library

function copyOf(value) {
    return JSON.parse(JSON.stringify(value));
}

function parse(text) {
    try {
        const value = JSON.parse(text || "{}");
        return (value && typeof value === "object" && !Array.isArray(value)) ? value : {};
    } catch (e) {
        return {};
    }
}

function newFolderId() {
    return "f" + Date.now().toString(36) + Math.floor(Math.random() * 46656).toString(36);
}

// Brings saved slots and folders in line with the apps that exist right now.
//   order: the ids of the installed apps, in their normal order.
// Returns { slots, folders, folderOf, folderIds }:
//   - apps that are gone are dropped from folders, and empty folders disappear
//   - apps inside a folder have no slot of their own; the folder has one
//   - anything without a free slot of its own goes in the first free slot
function settle(slotsIn, foldersIn, order) {
    const live = {};
    const apps = [];
    order.forEach(k => {
        if (live[k] === undefined) {
            live[k] = true;
            apps.push(k);
        }
    });

    const folders = {};
    const folderOf = {};
    const folderIds = [];
    for (const id in foldersIn) {
        const source = foldersIn[id];
        const inside = [];
        ((source && source.apps) || []).forEach(k => {
            if (live[k] === true && folderOf[k] === undefined) {
                inside.push(k);
                folderOf[k] = id;
            }
        });
        if (inside.length > 0) {
            folders[id] = { name: (source.name || "Folder"), apps: inside };
            folderIds.push(id);
        }
    }

    const items = apps.filter(k => folderOf[k] === undefined);
    folderIds.forEach(id => items.push("folder:" + id));

    const slots = {};
    const taken = {};
    const fresh = [];
    items.forEach(k => {
        const s = slotsIn[k];
        if (typeof s === "number" && s >= 0 && taken[s] === undefined) {
            slots[k] = s;
            taken[s] = true;
        } else {
            fresh.push(k);
        }
    });
    let next = 0;
    fresh.forEach(k => {
        while (taken[next] !== undefined) {
            ++next;
        }
        slots[k] = next;
        taken[next] = true;
    });

    return { slots: slots, folders: folders, folderOf: folderOf, folderIds: folderIds };
}

// Move an item to a slot. If another item is there, the two swap places.
function move(slots, key, slot) {
    const result = Object.assign({}, slots);
    const old = result[key];
    for (const k in result) {
        if (result[k] === slot && k !== key) {
            result[k] = old;
        }
    }
    result[key] = slot;
    return result;
}

// Which item sits in a slot (other than `except`), or "" if it is empty.
function occupant(slots, slot, except) {
    for (const k in slots) {
        if (slots[k] === slot && k !== except) {
            return k;
        }
    }
    return "";
}

// Drop one app on top of another app: a new folder with both, in the other app's slot.
function createFolder(slots, folders, key, other, id) {
    const f = copyOf(folders);
    const s = Object.assign({}, slots);
    f[id] = { name: "Folder", apps: [other, key] };
    s["folder:" + id] = s[other];
    delete s[key];
    delete s[other];
    return { slots: s, folders: f };
}

function addToFolder(slots, folders, key, id) {
    const f = copyOf(folders);
    const s = Object.assign({}, slots);
    f[id].apps.push(key);
    delete s[key];
    return { slots: s, folders: f };
}

// Takes an app out of its folder; settle() then gives it the first free slot.
function removeFromFolder(slots, folders, key) {
    const f = copyOf(folders);
    for (const id in f) {
        f[id].apps = f[id].apps.filter(k => k !== key);
    }
    return { slots: Object.assign({}, slots), folders: f };
}

// Deletes a folder; its apps go back to the grid.
function dissolveFolder(slots, folders, id) {
    const f = copyOf(folders);
    const s = Object.assign({}, slots);
    delete f[id];
    delete s["folder:" + id];
    return { slots: s, folders: f };
}

function renameFolder(folders, id, name) {
    const f = copyOf(folders);
    f[id].name = (name || "").trim() || "Folder";
    return f;
}
