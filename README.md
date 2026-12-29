# tackintosh

A Mac-style desktop on Arch Linux. It runs KDE Plasma with the WhiteSur theme, the Inter font, a menu-style top bar and a centered floating dock, and it boots from a USB stick.

> **Status: alpha.** tackintosh is a new project. Expect bugs.


<img width="1920" height="1080" alt="s" src="https://github.com/user-attachments/assets/dccf7ab8-c92e-4a01-858e-9819a1f12585" />


## Features

- KDE Plasma 6 on Arch Linux, built from Arch's own official live-ISO profile
- WhiteSur look: window theme, icons, cursors and colors
- A Launchpad-style launcher: click the launchpad icon in the dock, or press the Super (Windows) key, for a full-screen, blurred app grid with pages, swipe/scroll, search, and click-outside or Esc to close
- In Launchpad you can drag apps to rearrange them, create folders from the right-click menu, and use app context menus
- Two global themes in System Settings: **tackintosh** (light, with a light translucent top bar and dock) and **tackintosh Dark**. Stock KDE themes (Breeze and friends) are hidden in the other Settings pages too (Plasma Style, Icons, Pointers, Colors, Window Decorations, Login Screen)
- Splash screen: your own pulsing-pin start-up animation in light and dark versions, with a thin progress bar. Updates refresh the assets for users already using a tackintosh Light or tackintosh Dark splash screen. Other splash themes and an explicitly disabled splash screen are left unchanged; no update prompt appears. KDE's stock splash screens are hidden from Settings
- Top bar with a logo menu (including About This tackintosh), window menus, system tray and clock
- Control Center as a core part of the desktop: Wi-Fi, Bluetooth, Dark Mode, Focus, brightness, sound and Now Playing controls in the top bar. New installations include it by default; existing systems receive it automatically through Software Update while keeping their custom panel layout.
- Centered, floating dock
- Window buttons like traffic lights on the left
- Inter as the system font, JetBrains Mono for code
- Apps included: Dolphin (files), Konsole (terminal), Firefox, Geany (code or text editor), Gwenview (images), Spectacle (screenshots), Ark (archives), Mission Center (system monitor) and fastfetch (system info)
- Original logo and wallpaper made for this project
- Software Update: one app that installs system and tackintosh updates, with a daily check
- A graphical installer (Calamares) to put tackintosh on a disk. Works on old BIOS computers and newer UEFI ones

## Download

Get the latest `.iso` from the [Releases](../../releases) page. Each release lists what works and what doesn't.

## Try it

**Requirements:** a 64-bit PC, 4 GB of RAM or more, and a USB stick of 4 GB or more. Everything on the stick will be erased.

1. **Write the ISO to the USB stick.** On Windows use [Rufus](https://rufus.ie) and choose **"Write in DD Image mode"** when it asks. [Balena Etcher](https://etcher.balena.io) also works.
2. **Boot from the stick.** Restart and tap the boot-menu key as the logo appears. The key depends on the maker, see [Boot keys by maker](#boot-keys-by-maker).
3. **Pick "tackintosh live session"** in the menu and wait one to three minutes. It signs in automatically as `liveuser`, which has no password.

If it won't boot, turn **Secure Boot** off in the BIOS settings and try again.

### Boot keys by maker

Tap the key over and over right after pressing the power button. On many laptops the F-keys need **Fn** held too (for example Fn+F12). If Windows starts too fast to catch it, hold **Shift** while clicking **Restart** in Windows, then choose **Use a device** or **Troubleshoot → UEFI Firmware Settings**.

| Maker | Boot menu | BIOS / UEFI settings | Good to know |
|---|---|---|---|
| HP | Esc, then F9 | Esc, then F10 | Turn off **Fast Boot**. If tackintosh isn't listed, use **Customized Boot** and enter `\EFI\tackintosh\grubx64.efi` |
| Dell | F12 | F2 | **Boot Sequence → Add Boot Option** can add tackintosh by hand |
| Lenovo | F12 (Fn+F12) | F1 or F2 | Some IdeaPads have a small **Novo** pinhole button instead. Turn off **OS Optimized Defaults** if Secure Boot can't be switched off |
| Acer | F12 | F2 | Turn on **F12 Boot Menu** in the BIOS first. Set a **Supervisor Password** before Secure Boot can be changed (you can clear it again after) |
| ASUS | Esc (laptops), F8 (desktops) | F2 or Del | Secure Boot → set **OS Type** to **Other OS**. Turn off **Fast Boot** |
| MSI | F11 | Del | Turn off **Fast Boot** / **MSI Fast Boot** |
| Gigabyte / Aorus | F12 | Del | Secure Boot sits under **Boot → Windows 8/10 Features → Other OS** on many boards |
| ASRock | F11 | F2 or Del | Turn off **Fast Boot** |
| Toshiba / Dynabook | F12 | F2 | |
| Samsung | F10 or Esc | F2 | Turn off **Fast BIOS Mode** |
| Huawei / Honor | F12 | F2 | |
| Microsoft Surface | Hold **Volume Down**, press power | Hold **Volume Up**, press power | Set Secure Boot to **None** |
| Intel Mac | Hold **Option (⌥)** | (none) | Apple-silicon Macs (M1 and newer) can't run tackintosh |

### In VirtualBox

- Set Type to **Linux** and Version to **Arch Linux (64-bit)**
- Give it 4 GB of RAM, 2 or more CPUs, and a virtual hard disk with enough storage if you want to install the iso
- Leave **Enable EFI** off for **BIOS** systems
- Virtualization (VT-x or AMD-V) must be switched on in your PC's BIOS

## Install it on a disk

Boot the ISO as before, then double-click **Install tackintosh** on the desktop (or open it from the app grid). The installer asks for your language, keyboard, where to install, and a name and password. Your first user can use `sudo`; the root account is locked.

> **The installer can erase a disk.** Choose carefully on the "Where to install" step, and unplug drives you want to keep safe. Try it in VirtualBox first if you can.

- **Dual boot:** if the disk already has Windows, choose "Install alongside". The boot menu (GRUB) lists both systems.
- **Windows still starts after installing?** Some computers (HP laptops especially) put Windows back in first place. Tap the boot-menu key once (see [Boot keys by maker](#boot-keys-by-maker)) and pick **tackintosh**; from then on tackintosh puts itself back at the top of the boot list every time it starts. If tackintosh isn't in that menu, open the BIOS settings, turn **Secure Boot** and **Fast Boot** off, and check the "Good to know" column for your maker. In Windows, turning off **Fast Startup** (Power Options) also helps. Prefer Windows as the default? Run `sudo systemctl disable tackintosh-bootorder.service`.
- **If the installer window does not open:** start Konsole and run `tackintosh-installer`. The log is in `/tmp/tackintosh-installer.log`.
- **After the first start:** a small background job sets up the package keys and picks fast download servers. It needs internet and runs once.

## Updates

An installed tackintosh updates itself: open **Software Update** from the logo menu. It lists what's new, asks for your password and installs everything: Arch's packages and tackintosh's own. It also checks once a day and shows a notification when updates are ready. If the kernel or the desktop was updated, it offers to restart.

What updates bring:

| Part | Package |
|---|---|
| Theme (tackintosh light and dark, WhiteSur, colors, fonts, pointers), Launchpad, Control Center, logo menu, top bar and dock layout, wallpapers, logo, small fixes (Refresh menu, shake cursor, hidden stock themes), settings for new users | `tackintosh-desktop` |
| Software Update | `tackintosh-update` |
| Keeping tackintosh first in the boot list | `tackintosh-bootorder` |
| ZRAM and automatic Arch mirror refresh | `tackintosh-performance` |
| Mission Center (task manager) | `mission-center` |
| Everything from Arch (kernel, Plasma, Firefox, drivers, ...) | Arch's own repositories |

Only the live USB parts (live user, installer, first-boot setup) still need a new ISO.

**Your own settings:** after an update, tackintosh quietly migrates only settings that still match the previous tackintosh defaults. If you changed a setting yourself, that value is preserved. Custom files, deleted files and your panel/dock layout are not automatically replaced. Files changed by a migration are backed up to `~/.local/share/tackintosh/settings-backups/`. The **tackintosh Settings Update** app is still available from the app grid when you want to review and manually apply remaining default changes; it shows the current and proposed values, and only applies the settings you tick.

New parts of tackintosh arrive the same way: the `tackintosh` package lists them all (`packages/tackintosh/PKGBUILD`), and Software Update installs whatever is new.

tackintosh's own updates come from the `[tackintosh]` package repository at GitHub Pages, so it never shows up under Releases. Publishing is manual: after a change is merged and tested, run the **Publish tackintosh updates to testing** workflow on `main` (it runs the repository checks first). Computers with **Test updates** ticked in Software Update get it (**Ctrl+Shift+T** there shows or hides the box). When it works, run **Promote to stable** to give everyone else the same packages.

Updates are signed. Every package in the `[tackintosh]` repository carries a signature from the tackintosh signing key, and an installed tackintosh only accepts signed packages once it has the key (the `tackintosh-keyring` package). See [SECURITY.md](SECURITY.md).

**Installed tackintosh before Software Update existed?** Run this once in Konsole:

```
curl -fsSL https://raw.githubusercontent.com/almsjjd-spec/tackintosh/main/scripts/get-updates.sh | sudo bash
```
**What's New** in **Software Update** shows the latest entries of [docs/CHANGELOG.md](docs/CHANGELOG.md), fetched from GitHub when the window opens. It is informational only: if the download fails, the last copy is shown and updating is not affected.

## Build it yourself

You don't need Linux. GitHub builds the ISO for you:

1. Copy this repo to your own GitHub account (**Fork** it, or use **Use this template** if it is offered). Keep it **Public**, because free private repos don't have enough storage for the ISO. The build workflow, `.github/workflows/build.yml`, comes with the copy.
2. Open the **Actions** tab. If GitHub asks, click the button to enable workflows on your copy.
3. Choose **Build tackintosh ISO** and click **Run workflow**.
4. When the build finishes (this takes a while), download the date-named artifact (for example, `tackintosh-x86_64-2026-12-28.iso`) from the finished run. The ISO filename and artifact use the same UTC build date. The artifact is kept for 7 days. A `build-report.txt` comes with it and lists build warnings and detected desktop components.
5. Relevant pull requests also run the ISO build automatically; the **Validate repository** workflow runs faster static checks on relevant pull requests and pushes to `main`.
6. Building it yourself may be better as the main branch gets updated before a **release**.

### How it works

GitHub starts an Arch Linux container, takes Arch's official live-ISO template, adds KDE Plasma and the WhiteSur themes, applies the branding and desktop layout, and packs everything into an ISO with `mkarchiso`.

| Path | What it does |
| --- | --- |
| `.github/workflows/build.yml` | The GitHub Actions workflow that builds the ISO manually and for relevant pull requests |
| `.github/workflows/validate.yml` | Lightweight syntax, package-metadata, dependency, workflow-YAML and documentation-link checks |
| `AGENTS.md` | Development instructions and a clear record of what CI does and does not verify |
| `docs/RELEASE-TESTING.md` | Manual installation, desktop, update and hardware test checklist for release candidates |
| `docs/AGENTS-AUDIT.md` | Claim-by-claim audit separating implemented facts, automated checks and human judgment |
| `scripts/ci-build.sh` | Runs inside the Arch container and calls `mkarchiso` |
| `scripts/prepare.sh` | Brands the profile, picks packages, installs themes, writes desktop settings |
| `scripts/build-calamares.sh` | Builds the Calamares installer from the AUR into a small local package repo |
| `launchpad/` | The Launchpad-style launcher widget (QML) |
| `controlcenter/` | The Control Center panel applet (QML) |
| `installer/` | Installer settings and branding, the clean-up that runs on the installed system, and the first-boot job |
| `assets/layout.js` | The top bar and dock layout |
| `assets/` | Logo, wallpaper, boot-menu picture and the live-session setup files |

### Customizing

- **Light or dark:** both themes are always in the ISO and can be switched in System Settings > Appearance > Global Theme. To change which one it starts with, set `VARIANT` in `scripts/prepare.sh` to `"light"` or `"dark"`.
- **Launcher:** the Launchpad grid is the `launchpad/` folder. To go back to the standard full-screen Application Dashboard, set `USE_LAUNCHPAD="no"` in `scripts/prepare.sh`.
- **Apps:** edit the package list (`PKGS`) in `scripts/prepare.sh`.
- **Panels and dock:** edit `assets/layout.js`.

## Known limitations

- In the live session, changes are lost on shutdown. Install it to a disk to keep them
- GTK apps (such as Firefox) may not follow a theme switch made while the system is running
- Plasma 6.8 is Wayland-only, so there is no X11 session
- No zoom-on-hover effect for the dock, because Plasma 6.8 has no supported way to add it
- Early alpha: some parts of the Mac look still need refining.

See the latest release for the current list.

## Roadmap

The development plan is maintained in [docs/ROADMAP.md](docs/ROADMAP.md). The immediate priorities are release reliability, a cohesive desktop experience and the new Control Center. A desktop shell independent of KDE Plasma is a long-term goal, not a near-term replacement.

## Credits

- [WhiteSur](https://github.com/vinceliuice) themes by Vince Liu (vinceliuice): WhiteSur-kde, WhiteSur-icon-theme, WhiteSur-gtk-theme and WhiteSur-cursors
- [KDE Plasma](https://kde.org/plasma-desktop/) and [Arch Linux](https://archlinux.org), including the `archiso` tooling
- [Inter](https://rsms.me/inter/) by Rasmus Andersson and [JetBrains Mono](https://www.jetbrains.com/lp/mono/)
- Build scripts written with help from Claude (Anthropic)
- Code review, debugging and documentation assistance from ChatGPT (OpenAI)

## Licensing and Legal

tackintosh's original software is licensed under GNU GPL-3.0 (or later, where a file's header says so). The Launchpad widget is partly based on KDE's own code, and those files keep KDE's GPL-2.0-or-later license and copyright lines; see the notices.

The original tackintosh artwork (logo, wallpapers, boot and login pictures, Launchpad icon) is licensed under Creative Commons Attribution-ShareAlike 4.0 (CC BY-SA 4.0); see [assets/LICENSE.md](assets/LICENSE.md).

Third-party components retain their respective licenses and copyrights.

- [License](LICENSE) (software, GPL-3.0)
- [Artwork license](assets/LICENSE.md) (CC BY-SA 4.0)
- [Third-Party Notices](docs/THIRD-PARTY-NOTICES.md)
- [Trademark and Branding Policy](docs/TRADEMARKS.md)
- [Security and package signing](SECURITY.md)
- [Contributing](CONTRIBUTING.md)

## Disclaimer

tackintosh is an independent hobby project. It is not affiliated with or endorsed by Apple, Arch Linux or KDE.
