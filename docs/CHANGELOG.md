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
- **Dock:** right-click an app in Launchpad and pin it to the Dock. The existing Plasma task manager handles pinned launchers, running apps, drag reordering, app context menus and hover previews.
- **Launchpad:** drag an app to the bottom-edge **Add to Dock** shelf to pin it. The shelf appears with an animation while the grid lifts and neighboring tiles slide aside.
- **Finder:** one folder icon in the Dock opens an inline browser for Recent Files, Recent Folders and Downloads, with file thumbnails and a larger preview for the selected item.
- **Dock utilities:** a visible tackintosh divider separates apps from file utilities, and the Trash applet sits on the utility side. The divider is also available as a widget so more sections can be added. Existing installations get the divider, Finder and Trash added to their dock once at the next login, without resetting it.
- **Dock reliability:** the existing-dock migration now waits until Plasma has registered the Finder, divider and Trash applets and confirms they were added before recording completion. Finder refreshes its thumbnail adapter on scrolling/theme changes and safely encodes Downloads paths containing special characters.
- **What's New** in Software Update: see what has changed in tackintosh, including changes that
  arrive as ordinary updates. It also works offline with the last copy it downloaded.
- **Control Center:** a core part of the tackintosh desktop, with Wi-Fi and Bluetooth radio switches, display brightness and sound controls in the top panel. New installations include it by default; existing installations receive it automatically after the desktop update without resetting their panel. Missing hardware is shown as unavailable.

### Changed
- System branding: KDE/Plasma and Arch distribution logos are replaced with the tackintosh logo in supported desktop icon locations and system information tools.
- New logo and wallpapers: a white tack on a diagonal blend, teal to coral by default and sage to
  blue for tackintosh alt. If you use your own wallpaper, it stays as it is.
- Splash screen updates now happen silently. If you chose another splash screen, or turned it
  off, your choice is kept.
- After an update, settings that you never changed are moved to the new tackintosh defaults
  quietly at login, with no popup. Settings you changed yourself are left alone, and backups are
  kept.
- Menu items no longer end with "…", and the tackintosh menu keeps a steady size.
- Launchpad: folders are no longer made by dragging one app onto another. Right-click an empty
  part of Launchpad and choose **New Folder**, tick the apps you want, then click **Done**. You can
  rename a folder at any time: right-click it, or click its name while it is open.

### Fixed
- Launchpad: letting go of an app after dragging it no longer opens it.
- Software Update could fail to check for updates on computers that still had leftover data from
  an older update setup. This is fixed.

### Improved
- The start-up animation is smoother in both the light and dark versions.
- Launchpad: while you drag an app, the other icons glide aside to show where it will land, and
  the dragged app is lifted slightly.

### Security
- Software Update now sets up the tackintosh signing key by itself, so only correctly signed
  tackintosh packages are installed.
