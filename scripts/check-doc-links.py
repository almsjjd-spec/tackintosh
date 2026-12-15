#!/usr/bin/env python3
"""Check repository-relative Markdown links without fetching external URLs."""
from pathlib import Path
import re
import sys
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
LINK = re.compile(r"!??\[[^\]]*\]\(([^)]+)\)")
errors = []
checked = 0

for markdown in sorted(ROOT.rglob("*.md")):
    if ".git" in markdown.parts:
        continue
    text = markdown.read_text(encoding="utf-8")
    for match in LINK.finditer(text):
        raw = match.group(1).strip()
        if raw.startswith("<"):
            raw = raw[1:].split(">", 1)[0]
        else:
            raw = raw.split()[0]
        raw = unquote(raw)
        parsed = urlsplit(raw)
        if parsed.scheme or parsed.netloc or raw.startswith("#"):
            continue
        target = parsed.path
        if not target:
            continue
        candidate = (markdown.parent / target).resolve()
        try:
            candidate.relative_to(ROOT)
        except ValueError:
            # GitHub-relative links such as ../../releases intentionally leave the tree.
            continue
        checked += 1
        if not candidate.exists():
            line = text.count("\n", 0, match.start()) + 1
            errors.append(f"{markdown.relative_to(ROOT)}:{line}: missing target {target!r}")

if errors:
    print("\n".join(errors), file=sys.stderr)
    print(f"Found {len(errors)} broken local Markdown link(s) ({checked} checked).", file=sys.stderr)
    sys.exit(1)

print(f"Checked {checked} repository-local Markdown link(s); none are broken.")
