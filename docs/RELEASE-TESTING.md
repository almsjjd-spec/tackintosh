# Release testing checklist

CI validates source structure and builds the ISO. It does not replace the following manual tests. Record the tackintosh version, machine or VM configuration, test date, and result for each release candidate.

## Fresh installation

- [ ] Boot the ISO in a legacy BIOS virtual machine.
- [ ] Boot the ISO in a UEFI virtual machine.
- [ ] Confirm the live desktop starts and the display, keyboard, pointer and networking work.
- [ ] Open the installer from the desktop and from the application launcher.
- [ ] Install to a disposable empty virtual disk.
- [ ] Confirm the installed system boots without the USB attached.
- [ ] Confirm the first user can log in and use `sudo`.
- [ ] Confirm the first-boot repository/key setup completes with internet access.
- [ ] Confirm a system without internet remains usable and first-boot setup can recover when connectivity returns.

## Desktop behavior

- [ ] Check light and dark global themes.
- [ ] Check top bar, dock, Launchpad, logo menu, window buttons, system tray and Control Center.
- [ ] Create a folder by dragging one app onto another; confirm the target stays put until the folder is created.
- [ ] Add another app to an existing folder, remove an app, rename and dissolve the folder, then close and reopen Launchpad to confirm the saved layout persists.
- [ ] Check Control Center Wi-Fi and Bluetooth radio switches, brightness and volume sliders, mute, refresh and System Settings access.
- [ ] Check Control Center with missing Wi-Fi, Bluetooth, brightness or audio hardware; unavailable controls should be disabled rather than appearing to work.
- [ ] Check common applications, including GTK and Qt applications.
- [ ] Check display scaling, screen locking, logout, shutdown and restart.
- [ ] Confirm stock KDE entries intended to be hidden are not offered in System Settings.
- [ ] Confirm Mission Center and its keyboard shortcut work when Mission Center is installed.

## Updates and settings preservation

- [ ] Install an older supported Tackintosh build in a disposable VM.
- [ ] Confirm Software Update can bootstrap the Tackintosh keyring and repository.
- [ ] Confirm package signatures are accepted after the keyring is trusted.
- [ ] Confirm unsigned or incorrectly signed package archives are rejected.
- [ ] Apply a Tackintosh desktop update and confirm the desktop package installs cleanly.
- [ ] Confirm the Control Center applet and its runtime utilities arrive through the desktop package update and are added automatically to an existing top panel at login.
- [ ] Confirm this migration is idempotent (no duplicate applets) and preserves the user's existing panels, widgets, and panel configuration.
- [ ] Change a setting away from the Tackintosh default, update, and confirm the user's value is preserved.
- [ ] Leave a setting at its previous Tackintosh default, update, and confirm the new default is applied.
- [ ] Confirm migration backups appear under `~/.local/share/tackintosh/settings-backups/`.
- [ ] Confirm deleted files, custom files and the user's panel/dock layout are not overwritten.
- [ ] Confirm the manual Settings Update review still shows proposed changes and only applies selected items.
- [ ] Confirm the daily update check does not repeatedly notify when no updates are available.

## Hardware and recovery

- [ ] Test at least one real UEFI machine and one real legacy BIOS machine when available.
- [ ] Check Wi-Fi, Ethernet, audio, graphics acceleration, suspend/resume and external displays on representative hardware.
- [ ] Check the HP boot-order service on affected HP systems and confirm it can be disabled by the user.
- [ ] Verify recovery instructions for a failed update and a broken boot entry.

## Release decision

A release candidate is not fully validated merely because the ISO workflow is green. Record failures and known limitations in the release notes. If a test was not performed, mark it **not tested** rather than assuming it passed.
