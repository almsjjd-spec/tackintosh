# tackintosh Changelog

What has changed in tackintosh, in plain language. Software Update shows the newest entries
from this file in its **What's New** section, so a change you commit to `main` here appears on
installed computers without a new ISO or an update to Software Update itself.

<!--
HOW TO EDIT (this comment is not shown to users)

- Add every meaningful, user-facing change under "Unreleased" when it is merged.
- Write for ordinary desktop users: what they will notice, not how the code changed.
- Skip internal cleanups, routine dependency bumps and anything users cannot notice.
- To publish a release, rename "## Unreleased" to "## <version> - <Month YYYY>" (for example
  "## 1.0.1 - December 2026") and add a fresh, empty "## Unreleased" above it.
- Headings: "## " starts a release, "### " starts a category (Added, Changed, Fixed, Improved,
  Security, or any name you like), "- " is one change. Newest release first.
- In text, only **bold** and `code` are formatted. Links are shown as plain text.
- Lines that contain only "- ..." are ignored, so an empty template is harmless.
-->

## Unreleased

### Fixed
- Inter is now the default for generic sans-serif and system-ui font requests across apps, instead of being overridden by Arch's later Noto Sans aliases.

### Changed
- Vim is hidden from the application menu by default but stays installed. To show it again, run `sudo tackintosh-vim show` in a terminal.
- ISO builds now use a date-based filename (`tackintosh-x86_64-YYYY-MM-DD.iso`) instead of a version number.
- Developer, camera test and other unneeded tools are no longer listed as apps, and new installations leave out Vim, lftp and nvtop.

### Added
- Launchpad **Sort By**: Manual Order, Name (A to Z or Z to A), Folders First and Most Used. Your choice is ticked, remembered and applied as apps change. It is also on each app's right-click menu.
- Launchpad: hold an app outside an open folder and the folder closes, so you can drop the app anywhere on the grid.
- Arch mirrors are now refreshed automatically using recently synchronized HTTPS mirrors, ranked by measured download speed. Mirror checks prefer IPv4 and allow longer connection and download timeouts for slower international routes. The existing mirrorlist stays in place if a refresh cannot complete.

### Fixed
- Launchpad: other pages no longer flash while you drag an app.
- Launchpad: clicking the background while icons jiggle stops the jiggling instead of closing Launchpad.
- Launchpad: two folders can no longer have the same name.
- Launchpad: an open folder now dims the area around the Dock too, and apps behind it no longer light up under the pointer.
- Launchpad: **Uninstall** now appears in the live session.
- Updates no longer hide apps you installed yourself or remove wallpapers you added.
- Software Update no longer fails because tackintosh-performance tried to install a reflector configuration file already owned by Arch's reflector package. tackintosh now keeps its mirror settings in a separate vendor configuration and applies them through a systemd service drop-in.
- Pressing the Super (Windows) key now activates Launchpad through Plasma's application-launcher shortcut.
- Dragging an app in the dock no longer shows a second, floating copy of its icon.

### Security
- Software Update now stops without installing anything if package signature checking cannot be turned on.

### Added
- **What's New** in Software Update: see what has changed in tackintosh, including changes that
  arrive as ordinary updates. It also works offline with the last copy it downloaded.
- **Control Center:** a core part of the tackintosh desktop, in the top panel. New installations include it by default; existing installations receive it automatically after the desktop update without resetting their panel.
- **About This tackintosh:** the first item in the tackintosh menu. It shows your computer's model, processor, graphics, memory, name and tackintosh version, with a **More Info** button for the full system details.

### Changed
- Launchpad opens with a smoother zoom, now zooms out as it closes, and has a slightly softer dark background.
- Launchpad is always seven columns by five rows, shrinking icons to fit, and has a rounded search field.
- Drag one app onto another in Launchpad to make a folder; right-click > **New Folder** still works.
- Press and hold an icon, or hold Alt, to make Launchpad icons jiggle. Icons can only be moved while jiggling; click **Done** to stop.
- Uninstall apps from Launchpad with the **×** on a jiggling icon or from its right-click menu.
- Launchpad folders show four apps per page, can have apps dragged out of them, and dissolve when one app is left.
- Launchpad follows the light or dark theme, and shows a dot in the Dock while open.
- Launchpad now blurs the whole screen, with no gap around the Dock.
- Desktop icons keep their right-to-left columns when you switch between light and dark.
- The installer follows the light or dark theme and uses tackintosh colours.
- The wallpapers have a fine grain that reduces colour banding.
- Turn Launchpad pages by dragging sideways, move between apps with the arrow keys, and spread your fingers to close it on supported devices.
- Folders grow out of their icon when opened, and an app's icon pops as it starts.
- Launchpad icons press in when clicked, names sit on one line with a soft shadow, the grid blurs behind an open folder, and Tab and the arrow keys also work inside folders.
- The Dock stays visible and clickable while Launchpad is open.
- Software Update no longer appears in Launchpad. Open it from the logo menu in the top bar.
- The Search magnifier is hidden from the top bar for now, which closes the gap next to Control Center.
- Control Center has a new sliders icon in the top bar, with less space around it.
- About This tackintosh shows the release version (v0.1.2-alpha), and its title is no longer cut off.
- Plasma's own windows now show a white thumbtack in the Dock instead of the KDE Plasma logo.
- **Control Center** now looks like the Mac one: Wi-Fi, Bluetooth and Dark Mode in one card, Focus (Do Not Disturb) with Overview and Displays shortcuts, Display and Sound sliders, a Now Playing card with play/pause and next, and a button for System Settings. Controls your computer doesn't have, such as Bluetooth or screen brightness on a desktop PC, stay in place but are greyed out. The popup has one fixed size and can no longer be resized by dragging.
- **Top bar** now follows the Mac more closely: a search magnifier (opens search) sits next to the Control Center, and the clipboard icon moves behind the tray arrow. Disks & Devices stays visible.
- System branding: KDE/Plasma and Arch distribution logos are replaced with the tackintosh logo in supported desktop icon locations and system information tools.
- New logo and wallpapers: a white tack on a diagonal blend, teal to coral by default and sage to blue for tackintosh alt. If you use your own wallpaper, it stays as it is.
- Splash screen updates now happen silently. If you chose another splash screen, or turned it off, your choice is kept.
- After an update, settings that you never changed are moved to the new tackintosh defaults quietly at login, with no popup. Settings you changed yourself are left alone, and backups are kept.
- Menu items no longer end with "…", and the tackintosh menu keeps a steady size.
- Launchpad: folders are no longer made by dragging one app onto another. Right-click an empty part of Launchpad and choose **New Folder**, tick the apps you want, then click **Done**. You can rename a folder at any time: right-click it, or click its name while it is open.
- The screen scale is now 100% by default. Existing accounts are switched to it once, at their next login.

### Fixed
- Updates no longer stop with a "hook ... invalid value Reinstall" error. The system logo restore step had one invalid setting that made the package manager refuse every update; it is removed.
- Launchpad: letting go of an app after dragging it no longer opens it.
- Software Update could fail to check for updates on computers that still had leftover data from an older update setup. This is fixed.

### Improved
- The start-up animation is smoother in both the light and dark versions.
- Launchpad: while you drag an app, the other icons glide aside to show where it will land, and the dragged app is lifted slightly.

### Security
- Software Update now sets up the tackintosh signing key by itself, so only correctly signed tackintosh packages are installed.
- Package signing credentials are kept out of the package-build environment, reducing the risk of exposing the signing key during updates.
