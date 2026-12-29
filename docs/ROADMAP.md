# tackintosh roadmap

This roadmap describes the intended direction of tackintosh. It is deliberately phased: reliability and a cohesive desktop come before a large collection of applications, and a desktop shell independent of KDE Plasma is a long-term project rather than a near-term release requirement.

The design inspiration is split between pearOS's practical distribution engineering and WacOS's broader ecosystem ambition. tackintosh should develop its own identity and software; it should not copy either project's branding or implementation.

## Guiding principles

- **Ship a dependable OS first.** A successful ISO build is not proof that installation, updates, hardware support or recovery work.
- **Build on KDE for now.** Plasma 6 is the current foundation. Avoid replacing working components before tackintosh has mature alternatives.
- **Make the experience coherent.** Prefer a small number of polished, integrated components over many disconnected theme tweaks.
- **Preserve user choice.** Updates must preserve user customisations, settings migrations must remain reversible, and services should be activated on demand where appropriate.
- **Keep a path to independence.** New tackintosh components should have clear boundaries so they can eventually be reused outside Plasma.

## Phase 1 — Reliability and release quality

**Priority: immediate**

- Complete the manual release matrix in [RELEASE-TESTING.md](RELEASE-TESTING.md): BIOS and UEFI boot, fresh installation, first boot, updates, settings migration and recovery.
- Test package signing, keyring bootstrap, update interruption and recovery on disposable installations.
- Test representative real hardware: networking, audio, graphics, suspend/resume and external displays.
- Continue refining Launchpad interactions, including app rearrangement, folder management, paging and saved-layout preservation. Keep the release checklist aligned with the behavior actually present on `main`; changes still under review belong in their pull request until merged.
- Keep CI honest: distinguish syntax/package checks and ISO build success from manual desktop and hardware validation.
- Keep the changelog current and document known limitations in each release.

**Exit condition:** a release candidate has documented results for the required manual tests, with untested cases explicitly identified.

## Phase 2 — A more complete desktop

**Priority: next**

- Refine the existing Control Center and its integration with notifications, calendar and native system settings as the desktop evolves.
- Improve the notification and calendar experience so they feel like parts of the same desktop.
- Refine panel, dock, Launchpad, menus, animations, scaling and accessibility together rather than as isolated visual changes.
- Make sure the controls behave sensibly when hardware is absent, unavailable or managed by another service.
- Keep existing KDE settings and system-tray tools available as fallbacks.

**Exit condition:** the core desktop controls work on supported hardware, degrade gracefully when a device is missing, and are tested in both light and dark themes.

## Phase 3 — tackintosh applications and services

**Priority: after the desktop foundation**

Develop original applications where they provide a clear improvement over the existing KDE tools:

- **tackintosh Settings:** a unified entry point for tackintosh-specific preferences, with links to native system configuration where appropriate.
- **Software Store:** discover, install and remove applications with clear package-source and trust information.
- Expand tackintosh-specific settings and diagnostics where they provide a clearer experience than the native KDE tools.
- **System Monitor:** a focused, approachable view of CPU, memory, storage, network and running applications.

Avoid building replacements just for the sake of having tackintosh-branded applications. Reuse mature KDE and Linux components when they already do the job well.

## Phase 4 — A distinctive first-run and startup experience

- A first-run setup assistant for account, network, appearance and basic preferences.
- A branded login experience with accessible defaults.
- A carefully tested boot-menu experience. Evaluate rEFInd or another maintained option against the existing boot path before replacing GRUB.
- Better recovery and troubleshooting entry points.

These changes must not compromise boot compatibility, dual-boot behaviour or the ability to recover a broken installation.

## Phase 5 — Long-term: a desktop shell independent of KDE Plasma

This is a strategic goal, not a near-term milestone.

- Define the shell's responsibilities and interfaces before choosing a replacement architecture.
- Separate tackintosh UI components and settings from Plasma-specific APIs wherever practical.
- Prototype individual components outside Plasma before attempting a complete shell.
- Keep the existing Plasma desktop available until the alternative can handle everyday workflows reliably.
- Evaluate window management, panels, notifications, session management, accessibility, display scaling, multi-monitor support and application integration as separate engineering problems.
- Consider retaining proven lower-level components such as KWin initially; independence from Plasma's shell does not require rewriting every part of the Linux desktop stack.

**Exit condition:** an alternative shell can be installed, started, updated and recovered independently, and passes a real hardware and usability test matrix before becoming the default.

## How priorities are decided

1. Fix data-loss, security, boot, installation and update risks first.
2. Fix broken interactions in existing features before adding more features.
3. Prefer improvements that benefit most users and work across hardware.
4. Keep new dependencies and background services to a minimum.
5. Put large architectural experiments behind prototypes until they demonstrate a clear advantage.

This roadmap is a direction, not a promise that every item will ship in the listed order. Release notes and the issue tracker remain the source of truth for what is implemented.
