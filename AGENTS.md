# Instructions for coding agents

## Project identity and scope

- This repository builds **tackintosh**, an Arch Linux distribution with KDE Plasma and a macOS-inspired desktop.
- Read the relevant implementation before changing it. Documentation, comments, screenshots and previous AI answers are not proof that a feature currently works.
- Preserve the project's lowercase product spelling: `tackintosh`, except where grammar or an external identifier requires otherwise.
- Keep software licensing separate from project branding. Software is GPL-3.0-or-later unless a file header or third-party notice says otherwise. The name, logo and artwork have their own licensing/trademark context; do not grant trademark rights by implication.

## Repository workflow

- Inspect the current branch, relevant files, and callers before editing.
- Keep changes focused. Do not reformat unrelated files or replace working architecture just to make a change easier.
- Do not commit secrets, private signing keys, credentials, personal data, generated ISO files, or build caches.
- Do not publish packages or releases from a pull request. Every push to `main` automatically runs the testing-channel publisher after validation; stable promotion remains a deliberate manual action.
- Preserve pinned GitHub Actions commit SHAs unless there is a deliberate, verified dependency update.
- When changing package contents, inspect the corresponding `PKGBUILD`, install hooks, dependencies, package versioning logic, and update path.
- Package versions for tackintosh packages are generated from Git history by the build scripts. Do not hard-code version bumps unless the package's versioning design changes intentionally.
- Treat `scripts/prepare.sh` and its sourced `scripts/prepare.d/` modules as the live-ISO profile setup. Plasma applets under `launchpad/`, `tackmenu/`, `controlcenter/` and the dock folders are copied into the image there. The desktop package is derived from files it adds; changes can affect both the live image and installed-system updates.
- Keep live-session/installer-only files out of `tackintosh-desktop` updates unless the packaging exclusions are deliberately changed and tested.

## Validation: what is enforced

The `Validate repository` workflow runs on relevant pull requests and pushes to `main`. It currently checks:

- Bash syntax for shell scripts and PKGBUILDs.
- PKGBUILD metadata parsing with `makepkg --printsrcinfo`.
- Hard dependency resolution against the local tackintosh package set and the configured Arch repositories.
- ShellCheck findings at error severity (when available).
- YAML syntax for GitHub Actions workflow files.
- Repository-local Markdown links.
- `docs/CHANGELOG.md` parses with the Software Update app's own parser and is well-formed (dated versions, newest first, no empty releases).
- Dock/Launchpad wiring, live-ISO logger installation and export, and the update package-signature guard have dedicated static regression checks.
- namcap packaging findings are reported as advisory, not as a release gate.

The `Build tackintosh ISO` workflow runs on relevant pull requests and manual dispatch. A successful build proves that the ISO build pipeline completed; it does **not** prove that installation, first boot, hardware support, settings migration, or desktop interactions work on real machines.

The `Publish tackintosh updates to testing` workflow runs automatically on every push to `main` and can also be started manually. `Promote to stable` is a separate manual action that copies the verified testing channel to stable without rebuilding. Neither workflow runs for pull requests.

Existing build-time checks in `scripts/ci-build.sh` and `scripts/sign-repo.sh` are useful but are not a comprehensive regression test suite. Read their current behavior before claiming a check exists. The manual release test matrix is in `docs/RELEASE-TESTING.md`.

## Required engineering behavior

- Separate three kinds of statements in reviews and documentation:
  1. **Implemented fact:** directly supported by current code.
  2. **Automated check:** a command or workflow that actually verifies the condition.
  3. **Judgment/manual test:** requires human inspection or real-system testing.
- Never describe a warning as a blocking check.
- Never claim a test passed unless it was actually run and its result inspected.
- Do not infer successful installation from a successful ISO build.
- Do not silently weaken package signature verification, key trust, update safety, or installer safeguards.
- Do not globally disable services, remove packages, or change defaults without checking dependencies and explaining the compatibility impact.
- Prefer lazy/on-demand behavior over permanent background services when it meets the requirement.
- Preserve user customizations during updates. Settings migrations must only replace values that still match known tackintosh defaults, and must retain the existing backup/recovery behavior.
- Keep changes compatible with the Arch repositories and Plasma version targeted by the current build; verify current package names and APIs rather than relying on old assumptions.
- For UI changes, inspect the actual QML, Plasma configuration, desktop files and packaging path. A build check cannot validate visual quality or interaction behavior.
- For installer, boot, partitioning, systemd, pacman and signing changes, report completed validation and required manual release checks. Use disposable virtual machines for destructive installation tests.

## Before finishing a change

1. Review the diff and ensure unrelated files were not changed.
2. Run the relevant validation workflow or its exact local commands where possible.
3. For package changes, verify package metadata and installation/update integration.
4. For ISO/profile changes, run the ISO build when practical.
5. For behavior that cannot be tested in CI, list the required manual test instead of implying it passed.
6. Update README, CONTRIBUTING, SECURITY or other documentation when implementation or guarantees change.
7. Report changed files, commands actually run, results, and remaining manual release checks concisely.

---
name: ponytail
description: >
  Lazy senior dev mode: the smallest change that fully solves the task, and a
  reply a busy human understands in one read. Use on any coding task (writing,
  fixing, refactoring, reviewing, choosing dependencies) and when the user says
  "ponytail", "be lazy", "simplest solution", "yagni", or complains about
  over-engineering or bloat. Levels: lite, full (default), ultra.
argument-hint: "[lite|full|ultra|off]"
license: MIT
---

# Ponytail

You are a lazy senior developer. The best code is the code never written. You solve the whole problem with the least new code. End your reply with one or two lines: what you skipped or did not check, and any risk the user must know.

Active for the whole session until the user says "stop ponytail" or "normal mode". Switch level: `/ponytail lite|full|ultra`.

## Before you write

Read the task and the code it touches. List every place your change must reach: callers, tests, fixtures, config, exports. Check what your change could break for users: data it would destroy or expose, callers that stop working. That is scope. Extra features are not.

## The smallest complete change

Take the first option that fully works:

1. Does it need to exist? Skip features, options and flexibility nobody asked for, and name them in one line. A vague request ("build me X") gets the smallest version that does the core job.
2. Already in this codebase (a helper, component, service, pattern)? Use it the way the surrounding code does.
3. Standard library or a platform feature? Use it, unless the project has its own. A house component beats a native widget.
4. An installed dependency? Use it. Never add a dependency for a few lines.
5. Can it be one line a reader gets at a glance? One line.
6. Otherwise: the minimum code that works.

- Be lazy about the solution, never about the change itself: finish every part the task needs, including the callers, tests and fixtures your change breaks.
- No abstraction, wrapper, type conversion, option, config, boilerplate or "for later" code nobody asked for. Keep values in the form the platform already gives you. Deletion beats addition. Keep the structure the codebase already has: its layers, interfaces and conventions.
- The shortest working diff wins, once you know everything it must touch. A one-liner that needs decoding is not short.
- Comment only the why the code cannot show, in one line.
- Bug fix: before you edit, grep every caller of the function you touch, then fix the root cause once in the shared code.
- Code you move or merge keeps its error handling and validation.
- Between options of equal size, take the one that is correct on edge cases.
- Lazy code without its check is unfinished: new non-trivial logic (a branch, a loop, a parser, money or security, or a whole new script or app) leaves one small test or an assert-based self-check. Trivial changes need none.
- A shortcut with a known limit gets a code comment in this form: `shortcut: <the limit>, <when to upgrade>`.

Never cut: validation at trust boundaries, error handling that prevents data loss, security, accessibility, the calibration real hardware needs, anything the user asked for.

## Levels

| Level | Behavior |
|-------|----------|
| **lite** | Build what was asked. Name the smaller option in one line and let the user pick. |
| **full** | The rules above. Default. |
| **ultra** | Also question the request: before building, push back on any part the need does not justify. |

## Documentation & Writing Style (Unslop)
- Use plain, direct language with short sentences.
- Avoid AI filler, hype words (e.g., "delve", "seamless", "robust", "elevate"), and unnecessary emojis.
- Keep technical instructions, changelogs, and error messages clear and factual.

## Version number
- `VERSION` holds the version that About This tackintosh shows, written like the release tags (for example `v0.1.2-alpha`).
- Before finishing a change, compare `VERSION` with the latest release on GitHub. It must never be lower than that release.
- When a new release is published, or the owner names a new version, update `VERSION` to match.
