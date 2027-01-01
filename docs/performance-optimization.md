# tackintosh Performance Optimization Specification

**Status:** The initial ZRAM and automatic mirror-refresh package is implemented in the repository. This document is the ongoing optimization plan; broader hardware benchmarking and release-matrix validation remain future work.  
**Scope:** Existing installations and future ISO images  
**Principle:** Optimize tackintosh across supported hardware. The maintainer's PC is a test machine, not the hardware specification.

## 1. Goals

- Improve responsiveness, memory-pressure behaviour, startup and resource efficiency without compromising stability.
- Preserve the tackintosh desktop experience: Plasma, KWin, WhiteSur, dock, Launchpad, top bar, animations and accessibility.
- Support a broad range of x86-64 systems, including HDDs and SSDs, low- and high-memory systems, Intel and AMD CPUs, and integrated and discrete graphics.
- Deliver changes to existing installations through the signed tackintosh package repository.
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
- Keep systemd, Plasma and application defaults close to upstream unless tackintosh has a demonstrated reason to differ.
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

**Implemented in the repository:** `packages/tackintosh-performance` depends on Arch's `zram-generator` and supplies a vendor configuration under `/usr/lib/systemd/zram-generator.conf.d/`.

The current configuration declares `[zram0]` and intentionally relies on zram-generator's upstream sizing default: half of usable RAM, capped at 4096 MiB. Compression algorithm selection is left to the kernel. This is a conservative baseline, not a claim that the setting is optimal for every workload or machine.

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

- Preserve the tackintosh appearance and core interactions.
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

Implemented package: `packages/tackintosh-performance/`.

- The package depends on `zram-generator` and `reflector`.
- `packages/tackintosh/PKGBUILD` includes `tackintosh-performance`, so installed systems receive it through the meta-package.
- `10-tackintosh.conf` enables a ZRAM device using zram-generator defaults.
- `reflector.conf` selects recently synchronized HTTPS mirrors, prefers IPv4, and ranks mirrors by measured rate. A systemd service drop-in runs Reflector with this vendor configuration; the package enables the weekly `reflector.timer` and attempts an initial refresh.
- Vendor configuration is installed under `/usr/lib`; Reflector writes the generated mirror list to `/etc/pacman.d/mirrorlist`.
- The install hooks handle package transactions in image-build environments where systemd is not running and log failures for later recovery.
- Package versions are generated from the number of Git commits affecting each package directory by `scripts/build-tackintosh-packages.sh`.
- Package archives continue to be signed by the existing publishing workflow. Do not weaken pacman signature verification.

Remaining work includes documenting a user-facing disable/rollback procedure and validating package removal and configuration cleanup on disposable installations.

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

The following are implemented in the repository:

- `packages/tackintosh-performance/PKGBUILD` depends on `zram-generator` and `reflector`.
- `10-tackintosh.conf` enables `zram0` and leaves sizing and compression selection to upstream defaults.
- `reflector.conf` defines the HTTPS/IPv4 mirror selection and measured-rate sorting policy.
- `10-tackintosh-reflector.conf` supplies a systemd service drop-in for the vendor Reflector configuration.
- `tackintosh-performance.install` activates ZRAM, enables the Reflector timer, and attempts an initial mirror refresh while handling image-build environments without a running systemd.
- `packages/tackintosh/PKGBUILD` depends on `tackintosh-performance`.
- `scripts/build-tackintosh-packages.sh` derives each package version from Git history for that package directory.
- `scripts/ci-build.sh` and the package publishing workflow build the repository's package directories.

The current implementation is a baseline, not proof of optimal performance across all supported hardware. The configuration and release process still need the benchmark and manual validation described below. NetworkManager and other core desktop services should not be changed solely to reduce service counts.

## 9. Remaining work

1. Validate ZRAM creation, sizing, swap priority and coexistence with existing swap on representative RAM profiles.
2. Validate the Reflector timer, initial refresh, mirrorlist preservation on failure and recovery after network connectivity returns.
3. Test fresh ISO installation, in-place package upgrade and package removal on disposable systems.
4. Confirm administrator overrides remain effective and package removal does not leave stale generated units or configuration.
5. Benchmark across the hardware matrix before changing storage, services, KDE or graphics.
6. Document a clear user-facing disable and rollback procedure.
7. Publish performance claims only with repeatable methodology and hardware details.

**Current status:** the initial package and its ZRAM/mirror-refresh configuration are present in the repository. Broader hardware benchmarking and the release gates above remain outstanding.
