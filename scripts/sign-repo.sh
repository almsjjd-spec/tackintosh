#!/usr/bin/env bash
# Signs the packages and the repository database in <repo-out> with the tackintosh signing key.
# Used by the "Publish tackintosh updates" workflow. The private key arrives in the
# SIGNING_KEY environment variable (the TACKINTOSH_SIGNING_KEY secret on GitHub).
#   - No key files in packages/tackintosh-keyring yet: nothing is signed, with a warning
#     (the situation before signing was set up).
#   - Key files there but no secret, or the secret is a different key: stop. Publishing then
#     would hand every installed computer an update it refuses.
# Usage: sign-repo.sh <repo-out> <keyring folder>
set -euo pipefail

OUT="${1:?usage: sign-repo.sh <repo-out> <keyring folder>}"
KEYDIR="${2:?usage: sign-repo.sh <repo-out> <keyring folder>}"

say_error() { echo "::error::$*"; exit 1; }

if [ ! -s "$KEYDIR/tackintosh.gpg" ] || [ ! -s "$KEYDIR/tackintosh-trusted" ]; then
    echo "::warning::The signing key has not been set up yet - the packages are NOT signed. See SECURITY.md."
    exit 0
fi
[ -n "${SIGNING_KEY:-}" ] || say_error "The tackintosh signing key files are in the repository, but the TACKINTOSH_SIGNING_KEY secret is empty. Add it under Settings > Secrets and variables > Actions (see SECURITY.md)."

GNUPGHOME="$(mktemp -d)"
export GNUPGHOME
chmod 700 "$GNUPGHOME"
trap 'rm -rf "$GNUPGHOME"' EXIT

printf '%s\n' "$SIGNING_KEY" | gpg --batch --quiet --import 2>/dev/null \
    || say_error "The TACKINTOSH_SIGNING_KEY secret is not a valid GnuPG private key."
fpr="$(gpg --batch --list-secret-keys --with-colons | awk -F: '$1 == "fpr" { print $10; exit }')"
want="$(cut -d: -f1 "$KEYDIR/tackintosh-trusted" | head -n1)"
[ -n "$fpr" ] || say_error "No signing key was found in the TACKINTOSH_SIGNING_KEY secret."
[ "${fpr^^}" = "${want^^}" ] || say_error "The TACKINTOSH_SIGNING_KEY secret is a different key from the one in packages/tackintosh-keyring."

cd "$OUT"
count=0
for f in *.pkg.tar.zst tackintosh.db.tar.gz tackintosh.files.tar.gz; do
    [ -f "$f" ] || continue
    rm -f "$f.sig"
    gpg --batch --yes --quiet --pinentry-mode loopback --passphrase '' \
        --local-user "$fpr" --detach-sign --no-armor --output "$f.sig" "$f"
    gpg --batch --quiet --verify "$f.sig" "$f" 2>/dev/null || say_error "The signature of $f does not verify."
    count=$((count + 1))
done
echo "Signed $count files with key $fpr"
