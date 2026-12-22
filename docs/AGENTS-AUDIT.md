# AGENTS.md claim audit

This audit separates repository facts from automated checks and human judgment. It reflects the current `main` implementation; re-check the referenced files when the implementation changes.

## Claim-by-claim classification

| Claim in `AGENTS.md` | Classification | Evidence / status |
|---|---|---|
| tackintosh is an Arch Linux distribution using KDE Plasma with a macOS-inspired desktop | Restates the project | README feature and build documentation; `scripts/prepare.sh` builds the desktop profile. |
| Package versions are generated from Git history | Restates code | `scripts/build-tackintosh-packages.sh` counts commits per package folder; `scripts/build-desktop-package.sh` derives the desktop package version from relevant paths. |
| `scripts/prepare.sh` supplies the live-ISO profile content used to derive `tackintosh-desktop` | Restates code | `scripts/ci-build.sh` calls `prepare.sh`; `scripts/build-desktop-package.sh` packages files added beyond Arch's releng profile. |
| Live-session and installer-only files are excluded from desktop updates | Restates code | `scripts/build-desktop-package.sh` explicitly excludes selected live-user, installer, service and configuration paths. |
| Bash syntax is checked for shell scripts and PKGBUILDs | Automated check | `scripts/ci-validate.sh` runs `bash -n` over both file types. |
| PKGBUILD metadata parses and hard dependencies resolve | Automated check | `scripts/check-package-deps.py` runs `makepkg --printsrcinfo` as an unprivileged builder and resolves external dependencies against configured Arch repositories. |
| ShellCheck errors, workflow YAML syntax and repository-local Markdown links are checked | Automated check | `scripts/ci-validate.sh` runs ShellCheck at error severity, Ruby YAML parsing and `scripts/check-doc-links.py`. |
| `docs/CHANGELOG.md` is readable by Software Update's What's New | Automated check | `scripts/ci-validate.sh` runs `scripts/check-changelog.py`, which loads the parser from `packages/tackintosh-update/tackintosh-update` and fails on unparsable, undated, duplicate, empty or misordered releases. It does not judge whether entries are accurate or well written. |
| namcap reports packaging findings | Automated advisory | The validation script runs namcap from each package directory. Its findings are intentionally non-blocking. |
| Relevant pull requests run the ISO build | Automated check | `.github/workflows/build.yml` has a `pull_request` trigger with paths covering ISO inputs. |
| The validation workflow runs on relevant pull requests and pushes to main | Automated check | `.github/workflows/validate.yml` defines both triggers and path filters. |
| The update repository is not published from pull requests | Automated policy | `.github/workflows/packages.yml` runs only by manual dispatch, on `main`; it has no `pull_request` or `push` trigger. |
| A successful ISO build does not prove a fresh install, first boot, hardware compatibility or settings migration | Judgment / test boundary | These require VM or physical-machine tests. The manual checklist is in [RELEASE-TESTING.md](RELEASE-TESTING.md). |
| Preserve user customizations and avoid destructive defaults | Judgment backed by implementation | README describes the settings migration behavior; verify each migration with the manual update checklist before release. |
| Do not globally disable services or remove packages without dependency review | Judgment call | Requires understanding the affected hardware, services and user expectations; no static check can decide this safely. |
| Keep the visual design cohesive and interactions usable | Judgment call | Requires visual and interactive testing on a running desktop. |

## Incorrect or stale claims found and corrected

1. **Contributor guide overstated pull-request CI.** It previously implied both build and publish workflows checked pull requests. The publisher does not run on PRs. `CONTRIBUTING.md` now describes the separate validation, ISO-build and publish behavior accurately.
2. **README named the wrong ISO artifact.** It referred to `tackintosh-iso`, but the workflow uploads a version-named artifact such as `tackintosh-x86-64-v0.1.0-alpha`. The README now matches the workflow.
3. **Update publishing omitted one build-script trigger.** `packages.yml` now also watches `scripts/build-mission-center.sh`, which it invokes.
4. **A successful ISO build was easy to overinterpret.** Agent and contributor guidance now explicitly distinguishes a green build from real installation and upgrade testing.

## What CI still does not prove

- Fresh installation and first boot on both BIOS and UEFI.
- Real hardware support, graphics, networking, audio, suspend/resume and external displays.
- Successful upgrade from an older installed release.
- Correct preservation and migration of user settings in every case.
- Correct visual appearance and interactive behavior of the Plasma desktop.
- Recovery from interrupted updates or bootloader problems.

These remain manual release checks. Do not mark them as passed based only on a green GitHub Actions run.
