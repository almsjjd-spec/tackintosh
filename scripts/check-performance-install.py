#!/usr/bin/env python3
"""Ensure performance package upgrades preserve an administrator-disabled timer."""
from pathlib import Path
import re
import sys

root = Path(__file__).resolve().parents[1]
source = (root / "packages/tackintosh-performance/tackintosh-performance.install").read_text()
update_source = (root / "packages/tackintosh-update/tackintosh-update.install").read_text()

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
update_post_install = re.search(r"^post_install\(\) \{(.*?)^\}", update_source, re.M | re.S)
update_post_upgrade = re.search(r"^post_upgrade\(\) \{(.*?)^\}", update_source, re.M | re.S)
update_pre_remove = re.search(r"^pre_remove\(\) \{(.*?)^\}", update_source, re.M | re.S)
if not update_post_install or "systemctl --global enable tackintosh-update-check.timer" not in update_post_install.group(1):
    errors.append("first install must enable the daily update-check timer")
if not update_post_upgrade or "post_install" in update_post_upgrade.group(1):
    errors.append("package upgrades must not re-enable an administrator-disabled update-check timer")
if not update_post_upgrade or "repo-setup" not in update_post_upgrade.group(1):
    errors.append("package upgrades must refresh repository configuration")
if not update_pre_remove or "systemctl --global disable tackintosh-update-check.timer" not in update_pre_remove.group(1):
    errors.append("package removal must disable the daily update-check timer")

if errors:
    print("\\n".join(f"ERROR: {error}" for error in errors), file=sys.stderr)
    sys.exit(1)
print("Performance and update-check package lifecycle preserve timer intent.")
