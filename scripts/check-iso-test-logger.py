#!/usr/bin/env python3
"""Check that the live-ISO diagnostic logger is installed, enabled and documented."""
from pathlib import Path
import sys

root = Path(__file__).resolve().parents[1]
script = root / "assets/tackintosh-iso-test-log"
unit = root / "assets/tackintosh-iso-test-log.service"
prepare = root / "scripts/prepare.d/10-system.sh"
docs = root / "docs/RELEASE-TESTING.md"
package_builder = root / "scripts/build-desktop-package.sh"

errors = []
for path in (script, unit, prepare, docs, package_builder):
    if not path.is_file():
        errors.append(f"missing required file: {path.relative_to(root)}")

if not errors:
    script_text = script.read_text()
    unit_text = unit.read_text()
    prepare_text = prepare.read_text()
    docs_text = docs.read_text()
    package_builder_text = package_builder.read_text()

    for token in (
        "journalctl -b --no-pager -o short-iso",
        "journalctl -b -f -n 0 --no-pager -o short-iso",
        "tail -n 0 -F /var/log/pacman.log",
        "/tmp/tackintosh-installer.log",
        "/var/log/Calamares.log",
        "lspci -nnk",
        "lsusb",
        "tackintosh-iso-test-log {start|stop|status|export}",
        'install -D -m 600 "$LOG_FILE" "$destination"',
    ):
        if token not in script_text:
            errors.append(f"logger is missing expected behavior: {token}")

    for token in (
        "ExecStart=/usr/local/bin/tackintosh-iso-test-log daemon",
        "Restart=on-failure",
        "ConditionPathExists=/run/archiso",
        "WantedBy=multi-user.target",
    ):
        if token not in unit_text:
            errors.append(f"systemd service is missing expected setting: {token}")

    for token in (
        "$ASSETS/tackintosh-iso-test-log",
        "$ASSETS/tackintosh-iso-test-log.service",
        "multi-user.target.wants/tackintosh-iso-test-log.service",
    ):
        if token not in prepare_text:
            errors.append(f"ISO preparation does not install/enable logger: {token}")

    for token in (
        "usr/local/bin/tackintosh-iso-test-log",
        "usr/lib/systemd/system/tackintosh-iso-test-log\\.service",
    ):
        if token not in package_builder_text:
            errors.append(f"desktop package builder would absorb the live-only logger: {token}")

    if "sudo tackintosh-iso-test-log export" not in docs_text:
        errors.append("release testing instructions do not explain how to export the log")

if errors:
    print("\n".join(f"ERROR: {error}" for error in errors), file=sys.stderr)
    sys.exit(1)

print("Live ISO logger script, service, ISO enablement and export instructions are wired.")
