#!/usr/bin/env python3
"""Check docs/CHANGELOG.md the way the Software Update app will read it.

Software Update shows the newest entries of this file in its "What's New" section and skips
what it cannot understand, so a typo never breaks updates but can silently hide an entry. This
check uses the app's own parser and fails on mistakes that would hide or misorder entries.
"""
from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
CHANGELOG = ROOT / "docs" / "CHANGELOG.md"
UPDATER = ROOT / "packages" / "tackintosh-update" / "tackintosh-update"

loader = SourceFileLoader("tackintosh_update", str(UPDATER))
updater = module_from_spec(spec_from_loader("tackintosh_update", loader))
loader.exec_module(updater)   # only defines functions; the window code runs on demand

errors = []

if not CHANGELOG.is_file():
    print(f"::error::{CHANGELOG.relative_to(ROOT)} is missing", file=sys.stderr)
    sys.exit(1)

raw = CHANGELOG.read_bytes()
if len(raw) > updater.CHANGELOG_MAX_BYTES:
    errors.append(f"file is {len(raw)} bytes; Software Update ignores a changelog over "
                  f"{updater.CHANGELOG_MAX_BYTES} bytes")
try:
    text = raw.decode("utf-8")
except UnicodeDecodeError:
    text = ""
    errors.append("file is not valid UTF-8")

releases = updater.parse_changelog(text)
if text and not releases:
    errors.append("Software Update would find no entries (needs a '## ' release heading, "
                  "a '### ' category and '- ' lines)")

# Accept stable and prerelease labels, with or without the conventional leading "v".
# The updater displays the version exactly as written, so preserve the original label.
VERSION = re.compile(r"v?\d+(?:\.\d+)+(?:-[0-9A-Za-z][0-9A-Za-z.+-]*)?")

# Every '## ' heading outside comments must be 'Unreleased' or a version with a date.
body = re.sub(r"<!--.*?-->", "", text, flags=re.S)
seen, versions, unreleased = set(), [], 0
for line in body.splitlines():
    m = re.match(r"^##(?!#)\s*(.+?)\s*$", line)
    if not m:
        continue
    title = m.group(1)
    parsed = updater._RELEASE.match(title)
    version = parsed.group(1) if parsed else title
    date = (parsed.group(2) or "").strip() if parsed else ""
    if version.lower() == "unreleased":
        unreleased += 1
        if unreleased > 1:
            errors.append("there is more than one 'Unreleased' section")
        continue
    if not VERSION.fullmatch(version):
        errors.append(f"heading '## {title}' is not 'Unreleased' or a version like "
                      "'v0.1.2-alpha - December 2026'")
        continue
    if not date:
        errors.append(f"release {version} has no date (write '## {version} - December 2026')")
    if version in seen:
        errors.append(f"release {version} appears twice")
    seen.add(version)
    numeric = tuple(int(p) for p in re.match(r"v?(\d+(?:\.\d+)+)", version).group(1).split("."))
    versions.append((numeric, version))
    if not any(r["version"] == version for r in releases):
        errors.append(f"release {version} has no entries under it")

for (older, _), (newer, newer_name) in zip(versions, versions[1:]):
    if newer > older:
        errors.append(f"release {newer_name} is listed after an older one; list the newest release first")
        break

if errors:
    for e in errors:
        print(f"::error file=docs/CHANGELOG.md::{e}", file=sys.stderr)
    print(f"Found {len(errors)} changelog problem(s).", file=sys.stderr)
    sys.exit(1)

entries = sum(len(items) for r in releases for _, items in r["groups"])
print(f"Changelog OK: {len(releases)} section(s), {entries} entr{'y' if entries == 1 else 'ies'}; "
      "Software Update can read all of them.")
