#!/usr/bin/env bash
# Signs every package in the repository with the Tackintosh signing key.
# The database is intentionally left unsigned (DatabaseOptional) so older installations can
# fetch tackintosh-keyring and migrate from the bootstrap trust setting. Package signatures
# are the security boundary and are always required after key bootstrap.
# Usage: sign-repo.sh <repo-out> <keyring folder>
set -euo pipefail

OUT="${1:?usage: sign-repo.sh <repo-out> <keyring folder>}"
KEYDIR="${2:?usage: sign-repo.sh <repo-out> <keyring folder>}"

say_error() { echo "::error::$*"; exit 1; }

[[ -s "$KEYDIR/tackintosh.gpg" ]] || say_error "packages/tackintosh-keyring/tackintosh.gpg is missing or empty."
[[ -s "$KEYDIR/tackintosh-trusted" ]] || say_error "packages/tackintosh-keyring/tackintosh-trusted is missing or empty."
[[ -n "${SIGNING_KEY:-}" ]] || say_error "TACKINTOSH_SIGNING_KEY is empty; refusing to publish unsigned packages."

want="$(awk -F: 'NF { print toupper($1); exit }' "$KEYDIR/tackintosh-trusted")"
public_fpr="$(gpg --batch --show-keys --with-colons "$KEYDIR/tackintosh.gpg" 2>/dev/null | awk -F: '$1 == "fpr" { print toupper($10); exit }')"
[[ "$want" =~ ^[A-F0-9]{40}$ ]] || say_error "The trusted fingerprint is invalid."
[[ "$public_fpr" == "$want" ]] || say_error "The public key fingerprint does not match tackintosh-trusted."

GNUPGHOME="$(mktemp -d)"
export GNUPGHOME
chmod 700 "$GNUPGHOME"
trap 'rm -rf "$GNUPGHOME"' EXIT

printf '%s\n' "$SIGNING_KEY" | gpg --batch --quiet --import 2>/dev/null \
    || say_error "TACKINTOSH_SIGNING_KEY is not a valid GnuPG private key."
fpr="$(gpg --batch --list-secret-keys --with-colons | awk -F: '$1 == "fpr" { print toupper($10); exit }')"
[[ -n "$fpr" ]] || say_error "No signing key was found in TACKINTOSH_SIGNING_KEY."
[[ "$fpr" == "$want" ]] || say_error "The private signing key does not match the public key fingerprint."

cd "$OUT"
shopt -s nullglob
packages=( *.pkg.tar.zst )
(( ${#packages[@]} > 0 )) || say_error "No package archives were found."
keyring_packages=( tackintosh-keyring-*.pkg.tar.zst )
(( ${#keyring_packages[@]} > 0 )) || say_error "The repository does not contain tackintosh-keyring; refusing to publish."

# Never leave stale signatures from a previous build.
rm -f -- *.pkg.tar.zst.sig tackintosh.db.tar.gz.sig tackintosh.files.tar.gz.sig tackintosh.db.sig tackintosh.files.sig
for f in "${packages[@]}"; do
    gpg --batch --yes --quiet --pinentry-mode loopback --passphrase '' \
        --local-user "$fpr" --detach-sign --no-armor --output "$f.sig" "$f"
    gpg --batch --quiet --verify "$f.sig" "$f" >/dev/null 2>&1 \
        || say_error "The signature of $f does not verify."
done

# Deliberately do not sign tackintosh.db or tackintosh.files. This is required for old clients
# to bootstrap the public key; all installable package archives above are signed and verified.
echo "Signed ${#packages[@]} packages with key $fpr; repository databases remain unsigned for bootstrap compatibility."
