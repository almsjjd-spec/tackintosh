#!/usr/bin/env node
// Self-check for the Launchpad's folder-name and sorting rules:  node scripts/test-arrange.js
const assert = require("assert");
const fs = require("fs");
const path = require("path");
const file = path.join(__dirname, "../launchpad/org.tackintosh.launchpad/contents/ui/arrange.js");
const A = new Function(fs.readFileSync(file, "utf8").replace(".pragma library", "")
    + "return { makeFolder, nameTaken, sortSlots };")();

const made = A.makeFolder({ a: 0, b: 1 }, { x: { name: "New Folder", apps: [] } }, ["a", "b"], "y", "New Folder");
assert.strictEqual(made.folders.y.name, "New Folder 2");
assert(A.nameTaken(made.folders, " new folder ", "y"));
assert(!A.nameTaken(made.folders, "New Folder 2", "y"));

const slots = { b: 0, "folder:f": 1, a: 2 };
const names = { a: "Alpha", b: "Beta", "folder:f": "Games" };
const order = (mode, uses) => {
    const r = A.sortSlots(slots, names, mode, uses || {});
    return Object.keys(r).sort((x, y) => r[x] - r[y]).join(" ");
};
assert.strictEqual(order(""), "b folder:f a");
assert.strictEqual(order("az"), "a b folder:f");
assert.strictEqual(order("za"), "folder:f b a");
assert.strictEqual(order("folders"), "folder:f a b");
assert.strictEqual(order("used", { b: 2 }), "b a folder:f");
console.log("arrange.js OK");
