#!/usr/bin/env python3
"""Ensure performance package upgrades preserve an administrator-disabled timer."""
from pathlib import Path
import re
import sys

root = Path(__file__).resolve().parents[1]
source = (root / "packages/tackintosh-performance/tackintosh-performance.install").read_text()

def body(name):
    match = re.search(rf"^{name}\(\) \{{(.*?)^\}}", source, re.M | re.S)
    return match.group(1) if match else None

errors = []
install = body("post_install")
upgrade = body("post_upgrade")
remove = body("post_remove")

if not install or "configure_reflector" not in install:
    errors.append("first install must enable and start the reflector timer")
if not upgrade or "configure_reflector" in upgrade:
    errors.append("package upgrades must not re-enable or start an administrator-disabled timer")
if not upgrade or "systemctl daemon-reload" not in upgrade:
    errors.append("package upgrades must reload changed systemd unit files")
if not remove or "disable --now reflector.timer" not in remove:
    errors.append("package removal must stop and disable the reflector timer")

if errors:
    print("\n".join(f"ERROR: {error}" for error in errors), file=sys.stderr)
    sys.exit(1)
print("Performance package install, upgrade and removal preserve timer intent.")
