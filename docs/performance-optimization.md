# Tackintosh Performance Optimization Specification

**Status:** Draft v0.2 — initial ZRAM package implementation in PR; validation pending  
**Scope:** Existing installations and future ISO images  
**Principle:** Optimize Tackintosh across supported hardware. The maintainer's PC is a test machine, not the hardware specification.

## 1. Goals

- Improve responsiveness, memory-pressure behaviour, startup and resource efficiency without compromising stability.
- Preserve the Tackintosh desktop experience: Plasma, KWin, WhiteSur, dock, Launchpad, top bar, animations and accessibility.
- Support a broad range of x86-64 systems, including HDDs and SSDs, low- and high-memory systems, Intel and AMD CPUs, and integrated and discrete graphics.
- Deliver changes to existing installations through the signed Tackintosh package repository.
- Ship the same tested defaults in future ISO images.
- Measure changes with repeatable tests and retain a rollback path.

## 2. Non-goals

- Chasing lower idle-RAM numbers at the expense of features.
- Disabling services solely because they appear in a service list.
- Applying arbitrary kernel parameters, scheduler changes, swappiness values or filesystem flags without evidence.
- Assuming one CPU, GPU, storage device or RAM capacity represents all users.
- Promising higher gaming FPS from memory or boot optimizations.
- Replacing user preferences or overwriting customized configuration.

## 3. Optimization classes

### Universal defaults

Candidate areas:
- Remove duplicate or genuinely unused startup work after dependency analysis.
- Reduce unnecessary background polling and disk writes where a measurable benefit exists.
- Keep systemd, Plasma and application defaults close to upstream unless Tackintosh has a demonstrated reason to differ.
- Keep package and service configuration consistent between installed upgrades and new ISO installs.

A change is universal only if it is safe across the supported hardware matrix and does not remove expected functionality.

### Hardware-aware defaults

Candidate areas:
- ZRAM sizing based on detected physical memory.
- Storage-aware behaviour where HDD and SSD characteristics materially differ.
- CPU power policy that respects the hardware and desktop/laptop context.
- Graphics configuration based on the supported driver and session combination.

Hardware detection must fail safely: if hardware cannot be identified, retain conservative upstream defaults.

### Optional features

Optional or workload-specific components should not be enabled globally unless required by the normal desktop. Examples include virtualization integrations, specialized gaming services, optional peripheral daemons and extra indexing. Do not remove packages or disable daemons until their actual use and dependencies are understood.

## 4. Initial subsystem plan

### Memory and ZRAM

**Proposal:** Add a packages/tackintosh-performance package that depends on Arch's zram-generator and supplies a vendor configuration under /usr/lib/systemd/.

Initial candidate configuration:

    [zram0]
    zram-size = min(ram / 2, 4096)

This is a starting point for testing, not a claim that it is optimal. The upstream generator default is also half of usable RAM, capped at 4096 MiB. Leave compression algorithm selection to the kernel initially rather than hard-coding an algorithm that may be unavailable or suboptimal on some machines.

Test with at least 4, 8, 16 and 32 GiB RAM. Measure:
- Device creation and swap priority.
- Compression ratio and memory consumed by ZRAM.
- Responsiveness during controlled memory pressure.
- Application survival and recovery under pressure.
- CPU overhead on older and newer processors.
- Behaviour when an existing swap partition or swap file is present.
- Interaction with zswap, hibernation and virtual machines.

Do not overwrite administrator configuration in /etc. Package defaults belong in /usr/lib; local overrides in /etc must take precedence. Do not create a disk swap file or partition automatically. Do not claim ZRAM improves FPS.

### Storage and I/O

- Preserve upstream filesystem defaults until benchmark evidence supports a change.
- Do not force one I/O scheduler across all drives.
- Do not enable periodic trim or alter mount options blindly; inspect current defaults and device support first.
- Investigate background disk activity: package database work, journal writes, caches, thumbnailing and indexing.
- Ensure any HDD-specific mitigation is conditional and does not degrade SSDs.
- Do not automatically relocate, repartition or reformat user storage.

### CPU and power

- Retain kernel/systemd CPU frequency policy unless measurements show a problem.
- Do not force the performance governor globally.
- Evaluate laptop and desktop behaviour separately.
- Avoid custom kernel parameters without a reproducible, hardware-specific benefit.

### KDE, KWin and graphics

- Preserve the Tackintosh appearance and core interactions.
- Profile Plasma Shell, KWin, widgets and startup applications separately.
- Distinguish compositor/GPU bottlenecks from CPU, memory and storage bottlenecks.
- Do not globally disable blur, animations or effects as a shortcut. Consider an opt-in reduced-effects profile only if testing shows a clear benefit on constrained graphics hardware.
- Keep driver and session selection compatible with the actual hardware and current Plasma release.

### Services and networking

- Map each enabled service to the package or feature that requires it.
- Investigate the observed state where NetworkManager is active while systemd-networkd is enabled but inactive. ISO preparation attempts to remove releng networkd enablement; verify what happens through installation and first boot before changing defaults.
- Keep core desktop dependencies such as D-Bus, polkit, UDisks, logind, audio and NetworkManager intact unless a specific alternative is deliberately supported.
- Treat Bluetooth, printing, modem, virtualization and hardware-specific services according to whether they are required by the installed feature set. Do not disable them merely to reduce the service count.

### Packages and build footprint

- Audit direct package selections separately from transitive dependencies.
- Identify packages that are unused, duplicated or only needed for the live ISO.
- Distinguish installed disk footprint from runtime RAM and CPU overhead.
- Preserve compatibility packages until the supported graphics/session matrix is tested.
- Do not remove packages based only on their names or package count.

### Boot and startup

- Use systemd-analyze critical-chain and boot traces, not systemd-analyze blame alone.
- Separate firmware, bootloader, kernel, initramfs, system services, display manager and user-session startup.
- Avoid disabling time synchronization or other services that are not on the critical path.
- Compare cold boot and warm boot consistently.

## 5. Package and update architecture

Proposed package: packages/tackintosh-performance/.

- It should contain only Tackintosh-owned performance defaults and the dependency on zram-generator, plus later justified dependencies.
- Add tackintosh-performance to packages/tackintosh/PKGBUILD so existing installations receive it through the normal meta-package upgrade.
- The existing package publishing workflow watches packages/** and builds package directories under packages/.
- The ISO build already adds available Tackintosh packages from packages/; verify that the meta-package and performance package are both included in the resulting image.
- Keep package archives signed. Never weaken pacman signature verification.
- Put vendor defaults under /usr/lib; preserve administrator overrides under /etc.
- Use package install/remove hooks only when required, make them idempotent, and never restart or disrupt the desktop unexpectedly during an update.
- Document how to disable the feature and restore upstream defaults.
- Confirm package removal leaves no stale generated units or configuration owned by the package.

Do not modify the Software Update / What's New work as part of this project. Performance changes should have their own package and changelog entries.

## 6. Benchmark and test matrix

Use at least these representative profiles:

| Profile | RAM | Storage | CPU/GPU coverage |
|---|---:|---|---|
| Low-end | 4 GiB | HDD | Older supported x86-64 hardware |
| Entry-level | 8 GiB | HDD | Older Intel/AMD integrated or supported discrete graphics |
| Mainstream | 8–16 GiB | SATA SSD | Recent Intel/AMD |
| Modern | 16–32 GiB | NVMe SSD | Recent Intel/AMD and integrated/discrete graphics |
| Virtual machine | 4–8 GiB | Virtual disk | VirtualBox/QEMU/VMware where supported |

Record baseline and candidate results using the same image, kernel, desktop session, workload and test procedure.

Metrics:
- Cold boot to graphical login and usable desktop.
- Login to idle desktop readiness.
- Idle and workload memory use, available memory and PSI.
- ZRAM size, compression ratio, CPU cost and swap activity.
- Application launch latency for representative apps.
- Disk throughput and latency under a repeatable workload.
- CPU utilisation and power behaviour where measurable.
- Desktop responsiveness and functional regression checks.

Do not compare unrelated machines as if they were a controlled before/after test. Publish methodology and hardware details with benchmark claims.

## 7. Release gates

A performance change is ready only when:
1. Its purpose and expected benefit are documented.
2. It has been tested on more than the maintainer's machine.
3. It does not break boot, login, networking, audio, Bluetooth, storage mounting, suspend/resume or desktop interactions.
4. Fresh ISO installation and in-place package upgrade both work.
5. User overrides are preserved.
6. Package signing and repository publication remain intact.
7. There is a documented rollback path.
8. No material regression appears on a relevant hardware profile.

## 8. Current repository observations

Inspected paths:
- scripts/prepare.sh: defines the ISO package list, desktop configuration and service links.
- scripts/ci-build.sh: builds Tackintosh packages and includes available package directories in the ISO.
- scripts/build-tackintosh-packages.sh: builds every package directory under packages/.
- .github/workflows/packages.yml: publishes package changes and signs package archives.
- packages/tackintosh/PKGBUILD: meta-package dependency list.
- installer/tackintosh-firstboot.sh: keyring/repository bootstrap and mirror selection.
- installer/tackintosh-post-install.sh: removes live-session configuration and enables installed-system services.
- README.md: documents 4 GiB minimum RAM and the installed update mechanism.

Initial findings:
- The existing repository architecture supports a separate performance package without inventing a new updater.
- No Tackintosh-owned ZRAM configuration was found in the inspected files.
- The ISO package list explicitly includes NetworkManager; ISO preparation also attempts to remove releng's networkd and iwd enablement. The installed-system state must be traced before changing service defaults.
- The desktop and theme are central product features and must not be stripped for superficial resource savings.
- The README says Plasma 6.8 is Wayland-only; session and graphics package choices should be reviewed against the actual supported Plasma version rather than assuming X11 is available.
- A package count alone is not evidence of bloat.

## 9. Immediate implementation sequence

1. Initial repository audit completed; package/service lifecycle review remains in progress.
2. Initial `tackintosh-performance` package and ZRAM vendor configuration are implemented in the draft PR.
3. The meta-package dependency is updated so existing installations can receive the package through the normal signed repository update path.
4. Build, fresh-install, upgrade, reboot, existing-swap coexistence, override and removal tests are still required.
5. Verify the signed repository publication workflow and future ISO inclusion before release.
6. Benchmark across the hardware matrix before changing storage, services, KDE or graphics.
7. Publish only changes that pass the release gates.

**Current status:** implementation draft in PR #11; not merged, published or validated on physical hardware. No user system or default branch has been modified.
