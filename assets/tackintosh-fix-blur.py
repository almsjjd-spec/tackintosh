#!/usr/bin/env python3
"""Removes the blur from the empty margins around windows.

WhiteSur's window decoration asks KWin to blur 29 px beside the window and 12 px below it,
which shows up as a frosted band at the bottom of every window that can't be clicked or
used to resize the window. This keeps the blur only for the title bar (mask-top and its
corners) and empties the side and bottom masks. The invisible "bounds" shapes are left
alone, so the decoration keeps its layout.
"""
import re
import sys

EMPTY = ("mask-bottom", "mask-bottomleft", "mask-bottomright", "mask-left", "mask-right")


def degenerate(d):
    m = re.match(r"\s*([mM])\s*(-?[\d.]+)[\s,]+(-?[\d.]+)", d)
    return "%s%s %s z" % (m.group(1), m.group(2), m.group(3)) if m else d


def fix_group(text, gid):
    start = text.find('id="%s"' % gid)
    if start < 0:
        return text, 0
    g0 = text.rfind("<g", 0, start)
    g1 = text.find("</g>", start)
    block = text[g0:g1]
    changed = 0

    def repl(m):
        nonlocal changed
        tag = m.group(0)
        if 'fill="none"' in tag or " d=" not in tag:
            return tag
        new = re.sub(r'\bd="([^"]*)"', lambda x: 'd="%s"' % degenerate(x.group(1)), tag, count=1)
        if new != tag:
            changed += 1
        return new

    block = re.sub(r"<path\b[^>]*?/>", repl, block, flags=re.S)
    return text[:g0] + block + text[g1:], changed


total = 0
for path in sys.argv[1:]:
    text = open(path, encoding="utf-8").read()
    for gid in EMPTY:
        text, n = fix_group(text, gid)
        total += n
    open(path, "w", encoding="utf-8").write(text)
print("emptied %d blur shapes in %d file(s)" % (total, len(sys.argv) - 1))
