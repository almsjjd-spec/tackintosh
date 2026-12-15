#!/usr/bin/env python3
"""Verify hard dependencies declared by Tackintosh PKGBUILDs resolve locally or in Arch repos."""
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
PKGBUILDS = sorted((ROOT / "packages").glob("*/PKGBUILD"))
PKGBUILDS += sorted((ROOT / "desktop-package").glob("PKGBUILD"))
if not PKGBUILDS:
    print("No PKGBUILDs found.", file=sys.stderr)
    sys.exit(1)

metadata = []
local_packages = set()
for path in PKGBUILDS:
    result = subprocess.run(
        ["runuser", "-u", "builder", "--", "makepkg", "--printsrcinfo"],
        cwd=path.parent,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    if result.returncode:
        print(f"{path.relative_to(ROOT)}: makepkg --printsrcinfo failed:\n{result.stderr}", file=sys.stderr)
        sys.exit(1)
    package_names = re.findall(r"^\s*pkgname\s*=\s*(\S+)\s*$", result.stdout, re.M)
    local_packages.update(package_names)
    metadata.append((path, result.stdout))

errors = []
checked = set()
for path, srcinfo in metadata:
    for kind, raw in re.findall(r"^\s*(depends|makedepends|checkdepends)\s*=\s*(\S+)\s*$", srcinfo, re.M):
        name = re.split(r"[<>=]", raw, maxsplit=1)[0]
        if not name or name in local_packages or name in checked:
            continue
        checked.add(name)
        result = subprocess.run(
            ["pacman", "-Sp", "--noconfirm", "--print-format", "%n", name],
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        if result.returncode:
            errors.append(f"{path.relative_to(ROOT)}: {kind} '{raw}' does not resolve in the configured Arch repositories or local Tackintosh packages")

if errors:
    print("\n".join(errors), file=sys.stderr)
    sys.exit(1)

print(f"Resolved {len(checked)} external hard-dependency name(s); {len(local_packages)} package name(s) are provided by this repository.")
