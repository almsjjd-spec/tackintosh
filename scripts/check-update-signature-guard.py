#!/usr/bin/env python3
"""Guard the update helper's package-signature enforcement against config spelling drift."""
from pathlib import Path
import re
import sys

root = Path(__file__).resolve().parents[1]
helper = (root / "packages/tackintosh-update/helper").read_text()
repo_setup = (root / "packages/tackintosh-update/repo-setup").read_text()

errors = []
if 'SIGLEVEL="Required DatabaseOptional"' not in repo_setup:
    errors.append("repository setup must require package signatures while allowing unsigned databases")
if "grep -Eq" not in helper or "(Required|PackageRequired)" not in helper:
    errors.append("update helper must accept pacman-conf's Required or PackageRequired spelling")
if "grep -x 'PackageRequired'" in helper:
    errors.append("update helper still requires the non-canonical PackageRequired-only output")
if "pacman-conf --repo=tackintosh SigLevel" not in helper:
    errors.append("update helper does not inspect the tackintosh repository's effective SigLevel")

if errors:
    print("\n".join(f"ERROR: {error}" for error in errors), file=sys.stderr)
    sys.exit(1)
print("Update helper accepts pacman's effective required-package-signature settings.")
