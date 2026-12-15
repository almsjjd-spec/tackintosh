# Security

## Reporting a problem

If you find a security problem in tackintosh, please **don't** post it in a public issue.
Open the **Security** tab of this repository click on **Advisories** under **Reporting** and choose **Report a vulnerability** or the big green button, which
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
