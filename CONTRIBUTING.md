# Contributing

Thanks for helping with tackintosh.

## Changing something

1. Make a branch and change the files (the GitHub web editor is fine).
2. Open a pull request and say what changed and why.
3. The **Validate repository** workflow runs lightweight checks on relevant pull requests: Bash syntax, PKGBUILD metadata parsing, hard dependency resolution, ShellCheck errors, workflow YAML syntax and local Markdown links. namcap findings are advisory.
4. Changes that affect the ISO build also run **Build tackintosh ISO** on the pull request. This takes longer than static validation.
5. The **Publish tackintosh updates** workflow does not run on pull requests. It publishes the package repository only from `main` or by manual dispatch.

A green CI result is not a substitute for testing a fresh installation, first boot, hardware compatibility, settings migration or package upgrades. Anything under `packages/`, `desktop-package/`, `assets/`, `launchpad/`, `tackmenu/` or `scripts/` can affect installed computers; test the relevant update path before release.

## Commit messages

Say what changed, in a short line. Good: `Launchpad: other apps slide aside while dragging`.
Avoid the default `Add files via upload` when you can: a clear message makes it much easier to find which change broke something later. If you upload several unrelated files, upload them in separate commits.

## Licenses

By contributing you agree that your contribution is licensed under the same license as the file you change (GPL-3.0, or the license named in the file's header; see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)). Keep existing copyright lines and license headers when you edit a file, and add your own line if you want credit.

Only submit code you wrote or that comes with a license that allows reuse. If you adapt code from another project, say where it came from in the file's header and in the notices. Don't copy code from projects that don't allow it (for example "all rights reserved" source-available projects); reading them for ideas and writing your own is fine.

## AI-assisted changes

Code written with help from an AI assistant is welcome under the same rules. Read it and test it before you submit it, and mention it in the pull request.

## Security

See [SECURITY.md](SECURITY.md) for reporting problems and for how updates are signed.
