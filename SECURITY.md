# Security

## Reporting a problem

If you find a security problem in tackintosh, please **don't** post it in a public issue.
Open the **Security** tab of this repository, click on **Advisories** under **Reporting**, and choose **Report a vulnerability**. Include what you saw and how to repeat it.

## How updates are protected

An installed tackintosh gets its own updates (theme, Launchpad, Software Update, ...) from the
`[tackintosh]` package repository on GitHub Pages. Those packages are installed with
administrator rights, so every package archive is signed by the **tackintosh signing key**.

- The private half of the signing key is stored only as a GitHub Actions secret
  (`TACKINTOSH_SIGNING_KEY`).
- The public half and its trust record are shipped in `tackintosh-keyring`.
- After the keyring is installed and trusted, pacman uses
  `SigLevel = Required DatabaseOptional`: every package must have a valid signature from
  the trusted Tackintosh key.
- The repository database is intentionally **not signed**. This is necessary for older
  installations that do not yet have the Tackintosh public key: pacman can download the
  database, obtain the keyring package, and migrate without a manual terminal repair.
  Pacman still verifies each downloaded package archive. Database metadata itself is not
  cryptographically authenticated, so a tampered database could cause failed installs or
  misleading package metadata, but it cannot make pacman accept an unsigned or wrongly
  signed package once the keyring is trusted.
- An older installation starts in a temporary bootstrap state (`Optional TrustAll`) until
  the keyring package is installed. During this one-time transition it relies on HTTPS from
  GitHub Pages. Once the keyring's fingerprint is populated and trusted, repository setup
  switches package verification to `Required DatabaseOptional`.

The keyring build is also checked: the build fails if either public key file is absent, empty,
malformed, or has a fingerprint that does not match the trust record. The publishing workflow
fails rather than publishing unsigned package archives.
