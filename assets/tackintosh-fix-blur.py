#!/usr/bin/env python3
"""Fixes two things in WhiteSur's window frame:
1. the light 12 px strip painted below every window (it looks like extra padding);
2. the blur masks, which show as pale sharp corners behind the rounded top corners.
"""
import sys
import xml.etree.ElementTree as ET

ET.register_namespace("", "http://www.w3.org/2000/svg")
ET.register_namespace("xlink", "http://www.w3.org/1999/xlink")

for path in sys.argv[1:]:
    tree = ET.parse(path)
    strips = masks = 0
    for parent in list(tree.getroot().iter()):
        for child in list(parent):
            if child.get("id", "").startswith("mask-"):
                parent.remove(child)
                masks += 1
    for group in tree.getroot().iter():
        gid = group.get("id", "")
        if not gid.startswith(("decoration-bottom", "decoration-inactive-bottom")):
            continue
        for shape in group.iter():
            if shape.get("fill", "").lower() == "#f5f5f5":
                shape.set("fill", "#000000")
                shape.set("opacity", ".10")
                strips += 1
            elif shape.get("fill") == "#000000" and shape.get("opacity") in (".15", ".08"):
                shape.set("opacity", "0")
    tree.write(path, encoding="utf-8", xml_declaration=True)
    print("%s: %d strips fixed, %d blur masks removed" % (path, strips, masks))
    if not strips:
        print("WARNING: bottom strip not found in " + path)
