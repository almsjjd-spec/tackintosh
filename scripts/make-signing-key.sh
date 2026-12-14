#!/usr/bin/env bash
# One-time setup: makes the key that tackintosh's update packages are signed with.
# Run it on your own computer (any Linux with gpg, including tackintosh itself):
#     bash make-signing-key.sh
# It makes a folder (default ~/tackintosh-signing) with three files, and prints what to do
# with each. It never uploads anything.
set -euo pipefail

command -v gpg >/dev/null 2>&1 || { echo "gpg is not installed. On tackintosh: sudo pacman -S gnupg"; exit 1; }

OUT="${1:-$HOME/tackintosh-signing}"
if [ -e "$OUT" ]; then
    echo "$OUT already exists. Move it away first (or give another folder name), so an old key is never overwritten."
    exit 1
fi

# A throw-away key ring, so nothing touches your own GnuPG keys.
GNUPGHOME="$(mktemp -d)"
export GNUPGHOME
chmod 700 "$GNUPGHOME"
trap 'rm -rf "$GNUPGHOME"' EXIT

mkdir -p "$OUT"
chmod 700 "$OUT"

# A signing-only key with no passphrase (GitHub keeps it as an encrypted secret) and no expiry.
gpg --batch --quiet --pinentry-mode loopback --passphrase '' \
    --quick-generate-key "tackintosh package signing key" ed25519 sign never 2>/dev/null

fpr="$(gpg --batch --list-keys --with-colons | awk -F: '$1 == "fpr" { print $10; exit }')"
[ -n "$fpr" ] || { echo "The key could not be made."; exit 1; }

gpg --batch --export "$fpr" > "$OUT/tackintosh.gpg"
printf '%s:4:\n' "$fpr" > "$OUT/tackintosh-trusted"
gpg --batch --armor --export-secret-keys "$fpr" > "$OUT/PRIVATE-KEY-keep-secret.asc"
chmod 600 "$OUT/PRIVATE-KEY-keep-secret.asc"

cat <<DONE

The signing key is ready. Fingerprint: $fpr
The files are in: $OUT

Now do these two things, in this order:

1) Upload the two PUBLIC files to your repository, into the folder  packages/tackintosh-keyring/
       $OUT/tackintosh.gpg
       $OUT/tackintosh-trusted
   (Add file > Upload files, then commit to main.)

2) Give the PRIVATE key to GitHub as a secret, BEFORE the next publish:
   - Open the file  $OUT/PRIVATE-KEY-keep-secret.asc  in a text editor, select everything, copy it.
   - On GitHub open your repository > Settings > Secrets and variables > Actions >
     New repository secret.
   - Name:  TACKINTOSH_SIGNING_KEY
     Secret: paste the whole key, then Add secret.

Then keep the private file somewhere safe (a password manager is ideal) and never put it in
the repository. Anyone who has it can publish updates to every tackintosh computer. If it is
ever lost or leaked, make a new key with this script and replace the two public files.
DONE
