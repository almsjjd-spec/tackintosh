# Security

## Reporting a problem

If you find a security problem in tackintosh, please **don't** post it in a public issue.
Open the **Security** tab of this repository and choose **Report a vulnerability**, which
sends it privately. Include what you saw and how to repeat it.

## How updates are protected

An installed tackintosh gets its own updates (theme, Launchpad, Software Update, ...) from the
`[tackintosh]` package repository on GitHub Pages, and installs them with administrator rights.
That makes the repository a very trusted place, so its packages are **signed**:

- Each package, and the repository's database, is signed by the **tackintosh signing key**
  when the *Publish tackintosh updates* workflow runs. The private half of the key is stored
  only as a GitHub secret (`TACKINTOSH_SIGNING_KEY`).
- The public half ships inside the OS, in the `tackintosh-keyring` package.
- Once that package is installed and pacman trusts the key, the update repository is switched
  from its old open setting (`Optional TrustAll`) to `Required DatabaseOptional`: pacman then
  refuses any `[tackintosh]` package that is unsigned or signed by a different key.
- Computers that have not received the key yet keep the old setting, so their next update can
  bring the key in. After that they check signatures.

## One-time setup (the repository owner)

Until this is done, packages are still published, but **unsigned** (the workflow shows a
yellow warning saying so).

1. On your own computer, run `bash scripts/make-signing-key.sh` (download it from the
   repository first). It makes a folder `~/tackintosh-signing` with three files and tells you
   what to do with each.
2. Upload the two **public** files (`tackintosh.gpg` and `tackintosh-trusted`) into
   `packages/tackintosh-keyring/` in the repository.
3. In GitHub: **Settings > Secrets and variables > Actions > New repository secret**. Name it
   `TACKINTOSH_SIGNING_KEY` and paste the whole contents of `PRIVATE-KEY-keep-secret.asc`.
4. Keep that private file safe (a password manager is ideal) and never put it in the repository.

Do step 3 **before or together with** step 2. If the key files are in the repository but the
secret is missing, the publish workflow stops with an error instead of publishing unsigned
packages, so installed computers can never receive an update they would refuse.

The next publish then signs everything. Installed computers receive the keyring with their next
update and start checking signatures from the update after that.

## If the key is lost or leaked

Make a new key with `scripts/make-signing-key.sh`, then replace the two public files in
`packages/tackintosh-keyring/` and the `TACKINTOSH_SIGNING_KEY` secret.

- **Lost (and not leaked):** computers that trust only the old key will refuse updates signed
  by the new one, so each needs one manual step in Konsole: run the `get-updates.sh` command from
  the README. It resets the update repository's setting, and the update that follows installs the
  new key. Keep a safe copy of the private key to avoid this.
- **Leaked:** treat it as an emergency. Do the same, and also put the old key's fingerprint
  (the long number before the first colon in the old `tackintosh-trusted` file) into a new file,
  `packages/tackintosh-keyring/tackintosh-revoked`, so computers stop trusting the old key when
  they receive the keyring update. Then tell users to run the `get-updates.sh` command.

## Protect the GitHub account

Whoever can push to this repository can change what runs as administrator on every
tackintosh computer. So:

- Turn on **two-factor sign-in** (a passkey or authenticator app) for the GitHub account.
- Under **Settings > Rules > Rulesets**, add a rule for the `main` branch that blocks force
  pushes and deletion. Requiring pull requests as well is stronger if others contribute.
- Never put keys, passwords or tokens in the repository.
- Review the *Publish tackintosh updates* run after a change to `packages/` or `scripts/`.
