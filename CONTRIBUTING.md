# Contributing

Thanks for helping with tackintosh.

## Changing something

1. Make a branch and change the files (the GitHub web editor is fine).
2. Open a pull request and say what changed and why.
3. The **Validate repository** workflow runs lightweight checks on relevant pull requests: Bash syntax, PKGBUILD metadata parsing, hard dependency resolution, ShellCheck errors, workflow YAML syntax, local Markdown links and the format of `docs/CHANGELOG.md`. namcap findings are advisory.
4. Changes that affect the ISO build also run **Build tackintosh ISO** on the pull request. This takes longer than static validation.
5. Pull requests never publish packages. Every push to `main` automatically runs **Publish tackintosh updates to testing** after repository validation; **Promote to stable** is started manually from `main` after the testing build is verified.

A green CI result is not a substitute for testing a fresh installation, first boot, hardware compatibility, settings migration or package upgrades. Anything under `packages/`, `desktop-package/`, `assets/`, `launchpad/`, `controlcenter/`, `tackmenu/` or `scripts/` can affect installed computers; test the relevant update path before release.

## Changelog

Anything users will notice (a new feature, a fix, a visual change, better speed or stability, a
security improvement, a compatibility change) gets one plain-language line under **Unreleased**
in [docs/CHANGELOG.md](docs/CHANGELOG.md), in the same pull request. Write what the user will
see, not what the code did, and skip internal cleanups and routine dependency updates. Software
Update shows the newest entries in its **What's New** section, fetched from `main`, so a merged
entry reaches installed computers without a new ISO. To publish a release, rename *Unreleased*
to the version and month and start a new empty *Unreleased* above it.

## Commit messages

Say what changed, in a short line. Good: `Launchpad: keep app targets steady while dragging`.
Avoid the default `Add files via upload` when you can: a clear message makes it much easier to find which change broke something later. If you upload several unrelated files, upload them in separate commits.

## Licenses

By contributing you agree that your contribution is licensed under the same license as the file you change (GPL-3.0, or the license named in the file's header; see [THIRD-PARTY-NOTICES.md](docs/THIRD-PARTY-NOTICES.md)). Keep existing copyright lines and license headers when you edit a file, and add your own line if you want credit.

Only submit code you wrote or that comes with a license that allows reuse. If you adapt code from another project, say where it came from in the file's header and in the notices. Don't copy code from projects that don't allow it (for example "all rights reserved" source-available projects); reading them for ideas and writing your own is fine.

## AI-assisted changes

Code written with help from an AI assistant is welcome under the same rules. Read it and test it before you submit it, and mention it in the pull request.

## Security

See [SECURITY.md](SECURITY.md) for reporting problems and for how updates are signed.
