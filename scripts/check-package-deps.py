#!/usr/bin/env python3
"""Parse Tackintosh PKGBUILDs and verify their hard dependencies resolve."""
from pathlib import Path
import os
import pwd
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
PKGBUILDS = sorted((ROOT / "packages").glob("*/PKGBUILD"))
PKGBUILDS += sorted((ROOT / "desktop-package").glob("PKGBUILD"))
if not PKGBUILDS:
    print("No PKGBUILDs found.", file=sys.stderr)
    sys.exit(1)

builder = pwd.getpwnam("builder")
metadata = []
local_packages = set()

for path in PKGBUILDS:
    # makepkg refuses to run as root and requires a writable build directory.
    with tempfile.TemporaryDirectory(prefix="tackintosh-pkgcheck-") as tmp:
        tmp_root = Path(tmp)
        os.chmod(tmp_root, 0o755)
        package_dir = tmp_root / path.parent.name
        shutil.copytree(path.parent, package_dir)
        for entry in [package_dir, *package_dir.rglob("*")]:
            os.chown(entry, builder.pw_uid, builder.pw_gid)
        result = subprocess.run(
            ["runuser", "-u", "builder", "--", "env", "HOME=/home/builder", "makepkg", "--printsrcinfo"],
            cwd=package_dir,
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

print(f"Parsed {len(PKGBUILDS)} PKGBUILD(s); resolved {len(checked)} external hard-dependency name(s) and found {len(local_packages)} local package name(s).")
