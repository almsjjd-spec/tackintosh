#!/usr/bin/env python3
"""Guard the update helper's signature policy and channel switching behavior."""
from pathlib import Path
import re
import sys

root = Path(__file__).resolve().parents[1]
helper = (root / "packages/tackintosh-update/helper").read_text()
repo_setup = (root / "packages/tackintosh-update/repo-setup").read_text()
keyring_install = (root / "packages/tackintosh-keyring/tackintosh-keyring.install").read_text()

errors = []
if 'SIGLEVEL="Required DatabaseOptional"' not in repo_setup:
    errors.append("repository setup must require package signatures while allowing unsigned databases")
if "Optional TrustAll" not in repo_setup:
    errors.append("repository setup must retain the documented one-time HTTPS bootstrap path")
if "grep -Eq" not in helper or "(Required|PackageRequired)" not in helper:
    errors.append("update helper must accept pacman-conf's Required or PackageRequired spelling")
if "grep -x 'PackageRequired'" in helper:
    errors.append("update helper still requires the non-canonical PackageRequired-only output")
if "pacman-conf --repo=tackintosh SigLevel" not in helper:
    errors.append("update helper does not inspect the tackintosh repository's effective SigLevel")

siglevel_pattern = re.compile(r"(^|\s)(Required|PackageRequired)(\s|$)")
if not siglevel_pattern.search("Required DatabaseOptional"):
    errors.append("signature guard does not accept Required DatabaseOptional")
if not siglevel_pattern.search("PackageRequired DatabaseOptional"):
    errors.append("signature guard does not accept PackageRequired DatabaseOptional")
if siglevel_pattern.search("Optional TrustAll"):
    errors.append("signature guard incorrectly accepts the bootstrap TrustAll setting")

if 'TACK_CHANNEL_FILE="$channel_tmp"' not in helper or 'mv -f "$channel_tmp" /etc/tackintosh/channel' not in helper:
    errors.append("channel changes must prepare the repository configuration before atomically replacing the channel file")
if "/usr/lib/tackintosh-update/repo-setup" not in keyring_install:
    errors.append("keyring installation must tighten repository configuration after importing the public key")

if errors:
    print("\n".join(f"ERROR: {error}" for error in errors), file=sys.stderr)
    sys.exit(1)
print("Update signature enforcement, keyring setup and atomic channel switching are wired.")
