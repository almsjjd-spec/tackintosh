# Release testing checklist

CI validates source structure and builds the ISO. It does not replace the following manual tests. Record the tackintosh version, machine or VM configuration, test date, and result for each release candidate.

## Fresh installation

- [ ] Boot the ISO in a legacy BIOS virtual machine.
- [ ] Boot the ISO in a UEFI virtual machine.
- [ ] Confirm the live desktop starts and the display, keyboard, pointer and networking work.
- [ ] Confirm the ISO diagnostic logger is active (`tackintosh-iso-test-log status`); after testing, run `sudo tackintosh-iso-test-log export` to save one `tackintosh-iso-test-*.log` file to the Desktop. The log includes boot journal events, kernel messages, hardware inventory, service failures and pacman activity; it does not monitor keystrokes or collect personal documents. Review it for machine details before sharing.
- [ ] Open the installer from the desktop and from the application launcher.
- [ ] Install to a disposable empty virtual disk.
- [ ] Confirm the installed system boots without the USB attached.
- [ ] Confirm the first user can log in and use `sudo`.
- [ ] Confirm the first-boot repository/key setup completes with internet access.
- [ ] Confirm a system without internet remains usable and first-boot setup can recover when connectivity returns.

## Desktop behavior

- [ ] Check light and dark global themes.
- [ ] Check top bar, dock, Launchpad, logo menu, window buttons, system tray and Control Center.
- [ ] Drag an app across the Launchpad grid, also towards the edge to change page; confirm the other icons glide smoothly aside to open the spot where it will land, do not flicker along cell borders, and that letting go puts it there.
- [ ] Right-click an empty part of Launchpad; confirm New Folder and Sort By are listed. Choose New Folder, tick several apps, click Done; confirm the folder appears where the first ticked app was and opens with its name ready to type. Confirm Cancel and Esc change nothing, and that dragging one app onto another no longer makes a folder.
- [ ] Add another app to an existing folder (right-click an app > Add to Folder), remove an app, rename and dissolve the folder, then close and reopen Launchpad to confirm the saved layout persists.
- [ ] Check Control Center Wi-Fi and Bluetooth radio switches, brightness and volume sliders, mute, Focus, Overview, Displays, Now Playing (play/pause, next) and System Settings access. Confirm the popup cannot be resized by dragging its edges.
- [ ] Open **About This tackintosh** from the logo menu on a desktop and a laptop: model, vendor, processor, graphics, memory, name and version are correct, the window cannot be resized, and **More Info** opens System Settings.
- [ ] Check Control Center with missing Wi-Fi, Bluetooth, brightness or audio hardware; unavailable controls should be disabled rather than appearing to work.
- [ ] Check common applications, including GTK and Qt applications.
- [ ] Check display scaling, screen locking, logout, shutdown and restart.
- [ ] Confirm stock KDE entries intended to be hidden are not offered in System Settings.
- [ ] Confirm Mission Center and its keyboard shortcut work when Mission Center is installed.

## Updates and settings preservation

- [ ] Install an older supported tackintosh build in a disposable VM.
- [ ] Confirm Software Update can bootstrap the tackintosh keyring and repository.
- [ ] Confirm package signatures are accepted after the keyring is trusted.
- [ ] Confirm unsigned or incorrectly signed package archives are rejected.
- [ ] Apply a tackintosh desktop update and confirm the desktop package installs cleanly.
- [ ] Confirm the Control Center applet and its runtime utilities arrive through the desktop package update and are added automatically to an existing top panel at login.
- [ ] Confirm this migration is idempotent (no duplicate applets) and preserves the user's existing panels, widgets, and panel configuration.
- [ ] Confirm Finder, divider, the Downloads stack and Trash are added once to an existing dock at login; confirm the obsolete Ark-only launcher is removed without changing unrelated launchers or widgets.
- [ ] Confirm the dock migration retries when Plasma has not registered an applet yet or the dock is not available, then records completion only after all four managed applets are present.
- [ ] Confirm Finder thumbnails refresh after scrolling and theme changes, and Finder Downloads paths containing spaces, `#`, `?` or `%` open correctly.
- [ ] Confirm the Downloads dock icon uses the newest downloaded file's icon, changes after a new download, and falls back to the Downloads folder icon when the folder is empty.
- [ ] Open the Downloads stack; confirm files are newest-first, double-click opens a file, and **Open in Finder** opens the Downloads folder.
- [ ] Change a setting away from the tackintosh default, update, and confirm the user's value is preserved.
- [ ] Leave a setting at its previous tackintosh default, update, and confirm the new default is applied.
- [ ] Confirm migration backups appear under `~/.local/share/tackintosh/settings-backups/`.
- [ ] Confirm deleted files, custom files and the user's panel/dock layout are not overwritten.
- [ ] Confirm the manual Settings Update review still shows proposed changes and only applies selected items.
- [ ] Confirm the daily update check does not repeatedly notify when no updates are available.

## Performance defaults

- [ ] Confirm the `tackintosh-performance` package creates `/dev/zram0` with the expected upstream sizing default and an appropriate swap priority.
- [ ] Confirm an existing swap partition or swap file continues to work alongside ZRAM.
- [ ] Confirm the Reflector timer is enabled and scheduled, and that a successful refresh writes the configured HTTPS mirror list.
- [ ] Simulate an unavailable network or failed mirror refresh; confirm the existing mirrorlist is retained and a later scheduled refresh can recover.
- [ ] Confirm local administrator configuration under `/etc` takes precedence over vendor defaults under `/usr/lib`.

## Hardware and recovery

- [ ] Test at least one real UEFI machine and one real legacy BIOS machine when available.
- [ ] Check Wi-Fi, Ethernet, audio, graphics acceleration, suspend/resume and external displays on representative hardware.
- [ ] Check the HP boot-order service on affected HP systems and confirm it can be disabled by the user.
- [ ] Verify recovery instructions for a failed update and a broken boot entry.

## Release decision

A release candidate is not fully validated merely because the ISO workflow is green. Record failures and known limitations in the release notes. If a test was not performed, mark it **not tested** rather than assuming it passed.
