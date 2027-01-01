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
### Added
- Live ISO sessions now collect a continuous diagnostic log with boot and kernel events, hardware information, service failures, package-manager activity and installer output. Run `sudo tackintosh-iso-test-log export` to save the log to the Desktop for troubleshooting.
- Arch mirrors are now refreshed automatically using recently synchronized HTTPS mirrors, ranked by measured download speed. Mirror checks prefer IPv4 and allow longer connection and download timeouts for slower international routes. The existing mirrorlist stays in place if a refresh cannot complete.
- **Dock:** right-click an app in Launchpad and pin it to the Dock. The existing Plasma task manager handles pinned launchers, running apps, drag reordering, app context menus and hover previews.
- **Launchpad:** drag an app to the bottom-edge **Add to Dock** shelf to pin it. The shelf appears with an animation while the grid lifts and neighboring tiles slide aside.
- **Finder:** an original blue Finder-style icon opens an inline browser for Recent Files, Recent Folders and Downloads, with file thumbnails and a larger preview for the selected item.
- **Dock layout:** the compact floating dock places Finder first, then Launchpad and the browser; a visible tackintosh divider separates the app side from the Downloads stack and Trash. The Downloads icon shows the newest file in the Downloads folder and opens a file stack; it is not an Archive Manager launcher. Existing installations receive the managed dock utilities through a one-time migration.
- **What's New** in Software Update: see what has changed in tackintosh, including changes that arrive as ordinary updates. It also works offline with the last copy it downloaded.
- **Control Center:** a core part of the tackintosh desktop, in the top panel. New installations include it by default; existing installations receive it automatically after the desktop update without resetting their panel.
- **About This tackintosh:** the first item in the tackintosh menu. It shows your computer's model, processor, graphics, memory, name and tackintosh version, with a **More Info** button for the full system details.

### Fixed
- Inter is now the default for generic sans-serif and system-ui font requests across apps, instead of being overridden by Arch's later Noto Sans aliases.

### Changed
- Vim is hidden from the application menu by default but stays installed. To show it again, run `sudo tackintosh-vim show` in a terminal.
- ISO builds now use a date-based filename (`tackintosh-x86_64-YYYY-MM-DD.iso`) instead of a version number.
- Developer, camera test and other unneeded tools are no longer listed as apps, and new installations leave out Vim, lftp and nvtop.
- Software Update no longer appears in Launchpad. Open it from the logo menu in the top bar.
- The Search magnifier is hidden from the top bar for now, which closes the gap next to Control Center.
- Control Center has a new sliders icon in the top bar, with less space around it.
- About This tackintosh shows the release version (v0.1.2-alpha), and its title is no longer cut off.
- Plasma's own windows now show a white thumbtack in the Dock instead of the KDE Plasma logo.
- **Control Center** now looks like the Mac one: Wi-Fi, Bluetooth and Dark Mode in one card, Focus (Do Not Disturb) with Overview and Displays shortcuts, Display and Sound sliders, a Now Playing card with play/pause and next, and a button for System Settings. Controls your computer doesn't have, such as Bluetooth or screen brightness on a desktop PC, stay in place but are greyed out. The popup has one fixed size and can no longer be resized by dragging.
- **Top bar** now follows the Mac more closely: the clipboard icon moves behind the tray arrow. Disks & Devices stays visible.
- System branding: KDE/Plasma and Arch distribution logos are replaced with the tackintosh logo in supported desktop icon locations and system information tools.
- New logo and wallpapers: a white tack on a diagonal blend, teal to coral by default and sage to blue for tackintosh alt. If you use your own wallpaper, it stays as it is.
- Splash screen updates now happen silently. If you chose another splash screen, or turned it off, your choice is kept.
- After an update, settings that you never changed are moved to the new tackintosh defaults quietly at login, with no popup. Settings you changed yourself are left alone, and backups are kept.
- Menu items no longer end with "…", and the tackintosh menu keeps a steady size.
- Launchpad: folders are no longer made by dragging one app onto another. Right-click an empty part of Launchpad and choose **New Folder**, tick the apps you want, then click **Done**. You can rename a folder at any time: right-click it, or click its name while it is open.
- The screen scale is now 100% by default. Existing accounts are switched to it once, at their next login.

### Fixed
- Existing dock migrations no longer remove the entire Icons-Only Task Manager when removing the obsolete Ark launcher; your other pinned apps and running-app area remain intact.
- The Downloads stack and Finder now handle paths containing spaces and other special characters, and the Downloads icon refreshes when files change.
- Software Update now accepts pacman's effective required-signature setting after the tackintosh keyring is installed, instead of rejecting a valid repository configuration.
- Package upgrades preserve a reflector timer that an administrator has deliberately disabled.
- Focus now reflects both manual Do Not Disturb and notification inhibition requested by applications.
- Updates no longer hide apps you installed yourself or remove wallpapers you added.
- Software Update no longer fails because tackintosh-performance tried to install a reflector configuration file already owned by Arch's reflector package. tackintosh now keeps its mirror settings in a separate vendor configuration and applies them through a systemd service drop-in.
- Pressing the Super (Windows) key now activates Launchpad through Plasma's application-launcher shortcut.
- Dragging an app in the dock no longer shows a second, floating copy of its icon.
- Updates no longer stop with a "hook ... invalid value Reinstall" error. The system logo restore step had one invalid setting that made the package manager refuse every update; it is removed.
- Launchpad: letting go of an app after dragging it no longer opens it.
- Software Update could fail to check for updates on computers that still had leftover data from an older update setup. This is fixed.

### Improved
- The start-up animation is smoother in both the light and dark versions.
- Launchpad: while you drag an app, the other icons glide aside to show where it will land, and the dragged app is lifted slightly.

### Security
- Software Update now stops without installing anything if package signature checking cannot be turned on.
- Software Update now sets up the tackintosh signing key by itself, so only correctly signed tackintosh packages are installed.
- Package signing credentials are kept out of the package-build environment, reducing the risk of exposing the signing key during updates.
