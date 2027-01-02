/*
    The rules for where apps and folders sit in the Launchpad grid. Plain functions with no
    window in them, so they can be tested on their own.
    SPDX-FileCopyrightText: 2026 tackintosh contributors
    SPDX-License-Identifier: GPL-3.0-or-later

    Words used here:
      key     an app's id, or "folder:<id>" for a folder
      slots   { key: slot number }. Slots run left to right, then down, then on to the next
              page, with no gaps: items always sit next to each other from the first slot.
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

function parseList(text) {
    try {
        const value = JSON.parse(text || "[]");
        return Array.isArray(value) ? value.filter(k => typeof k === "string") : [];
    } catch (e) {
        return [];
    }
}

function newFolderId() {
    return "f" + Date.now().toString(36) + Math.floor(Math.random() * 46656).toString(36);
}

// Is another folder already called this? (case and outer spaces ignored)
function nameTaken(folders, name, exceptId) {
    const wanted = (name || "").trim().toLowerCase();
    return Object.keys(folders).some(id => id !== exceptId && String(folders[id].name).trim().toLowerCase() === wanted);
}

// "New Folder", then "New Folder 2", "New Folder 3", ...
function uniqueName(folders, name, exceptId) {
    const clean = (name || "").trim() || "Folder";
    let result = clean;
    for (let n = 2; nameTaken(folders, result, exceptId); ++n) result = clean + " " + n;
    return result;
}

// Brings saved slots and folders in line with the apps that exist right now.
//   order:  the ids of the installed apps, in their normal order.
//   hiddenIn: ids of apps hidden from the Launchpad (they get no slot and no folder).
// Returns { slots, folders, folderOf, folderIds }:
//   - apps that are gone are dropped from folders, and empty folders disappear
//   - apps inside a folder have no slot of their own; the folder has one
//   - anything without a slot of its own goes at the end
//   - gaps are closed, so everything is packed from the first slot with nothing in between
function settle(slotsIn, foldersIn, order, hiddenIn) {
    const hidden = {};
    (hiddenIn || []).forEach(k => { hidden[k] = true; });
    const live = {};
    const apps = [];
    order.forEach(k => {
        if (live[k] === undefined && hidden[k] === undefined) {
            live[k] = true;
            apps.push(k);
        }
    });

    slotsIn = Object.assign({}, slotsIn);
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
        if (inside.length === 1) {
            delete folderOf[inside[0]];
            slotsIn[inside[0]] = slotsIn["folder:" + id];
        } else if (inside.length > 1) {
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
    // New arrivals go after everything that already has a slot
    let next = 0;
    items.forEach(k => {
        if (slots[k] !== undefined) {
            next = Math.max(next, slots[k] + 1);
        }
    });
    fresh.forEach(k => {
        slots[k] = next;
        ++next;
    });

    return { slots: compact(slots), folders: folders, folderOf: folderOf, folderIds: folderIds };
}

// Closes the gaps: the items keep their order and take slots 0, 1, 2, ...
function compact(slots) {
    const keys = Object.keys(slots).sort((x, y) => (slots[x] - slots[y]) || (x < y ? -1 : (x > y ? 1 : 0)));
    const result = {};
    keys.forEach((k, i) => {
        result[k] = i;
    });
    return result;
}

// Move an item to a slot. The items from there on shift along by one to make room, and the
// slot it left closes up. A slot past the end puts it last.
function move(slots, key, slot) {
    const keys = Object.keys(slots).filter(k => k !== key)
        .sort((x, y) => (slots[x] - slots[y]) || (x < y ? -1 : (x > y ? 1 : 0)));
    keys.splice(Math.max(0, Math.min(slot, keys.length)), 0, key);
    const result = {};
    keys.forEach((k, i) => {
        result[k] = i;
    });
    return result;
}

// A new folder holding the chosen apps. It takes the slot of the first of them, and the apps
// are kept in the order they had in the grid.
function makeFolder(slots, folders, keys, id, name) {
    const f = copyOf(folders);
    const s = Object.assign({}, slots);
    const chosen = keys.filter(k => typeof s[k] === "number")
        .sort((x, y) => (s[x] - s[y]) || (x < y ? -1 : (x > y ? 1 : 0)));
    if (chosen.length === 0) {
        return { slots: s, folders: f };
    }
    f[id] = { name: uniqueName(f, name, id), apps: chosen };
    const at = s[chosen[0]];
    chosen.forEach(k => { delete s[k]; });
    s["folder:" + id] = at;
    return { slots: s, folders: f };
}

function addToFolder(slots, folders, key, id) {
    const f = copyOf(folders);
    const s = Object.assign({}, slots);
    f[id].apps.push(key);
    delete s[key];
    return { slots: s, folders: f };
}

// Takes an app out of its folder; settle() then puts it at the end of the grid.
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

// Puts every item in order of its name (case ignored). `names` is { key: name }.
function sortByName(slots, names, descending) {
    const name = k => String(names[k] === undefined ? k : names[k]).toLowerCase();
    const keys = Object.keys(slots).sort((x, y) => {
        const c = name(x).localeCompare(name(y)) || (x < y ? -1 : (x > y ? 1 : 0));
        return descending ? -c : c;
    });
    const result = {};
    keys.forEach((k, i) => {
        result[k] = i;
    });
    return result;
}

// The grid in the order the chosen sort asks for. mode "" keeps the hand-made order;
// "az", "za", "folders" (folders first) and "used" (most opened first) sort it.
function sortSlots(slots, names, mode, uses) {
    if (!mode) return slots;
    if (mode === "za") return sortByName(slots, names, true);
    const byName = sortByName(slots, names, false);
    if (mode !== "folders" && mode !== "used") return byName;
    const ranked = {};
    for (const k in byName) {
        const rank = mode === "used" ? -(uses[k] || 0) : (k.indexOf("folder:") === 0 ? 0 : 1);
        ranked[k] = rank * 100000 + byName[k];
    }
    return compact(ranked);
}
