# tackintosh

A Mac-style desktop on Arch Linux. It runs KDE Plasma with the WhiteSur theme, the Inter font, a menu-style top bar and a centered floating dock, and it boots from a USB stick.

> **Status: alpha.** tackintosh is a live image only. You boot it from a USB stick and try it out. There is no installer yet, and nothing you do in it is saved after shutdown. Expect bugs.

<img width="1920" height="1080" alt="VirtualBox_tackintosh 0 0 3_30_11_2026_15_00_01" src="https://github.com/user-attachments/assets/7ce7fb99-0652-49b8-a1eb-e02d88dd7d99" />

## Features

- KDE Plasma 6 on Arch Linux, built from Arch's own official live-ISO profile
- WhiteSur look: window theme, icons, cursors and colors
- A Launchpad-style launcher: click the logo in the top bar for a full-screen, blurred app grid with pages, swipe/scroll, search, and click-outside or Esc to close
- Two global themes in System Settings: **tackintosh** (light, with a light translucent top bar and dock) and **tackintosh Dark**. Stock KDE themes (Breeze and friends) are hidden in the other Settings pages too (Plasma Style, Icons, Pointers, Colors, Window Decorations, Login Screen)
- Top bar with a logo menu, window menus, system tray and clock
- Centered, floating dock
- Window buttons on the left, with rounded corners
- Inter as the system font, JetBrains Mono for code
- Apps included: Dolphin (files), Konsole (terminal), Firefox, Geany (text editor), Gwenview (images), Spectacle (screenshots), Ark (archives) and fastfetch (system info)
- Original logo and wallpaper made for this project
- A graphical installer (Calamares) to put tackintosh on a disk. Works on old BIOS computers and newer UEFI ones

## Download

Get the latest `.iso` from the [Releases](../../releases) page. Each release lists what works and what doesn't.

## Try it

**Requirements:** a 64-bit PC, 4 GB of RAM or more, and a USB stick of 4 GB or more. Everything on the stick will be erased.

1. **Write the ISO to the USB stick.** On Windows use [Rufus](https://rufus.ie) and choose **"Write in DD Image mode"** when it asks. [Balena Etcher](https://etcher.balena.io) also works.
2. **Boot from the stick.** Restart and tap the boot-menu key as the logo appears. It depends on the maker: F12 on Dell, Lenovo and Acer, F9 on HP, F8 or Esc on ASUS, F11 or F12 on MSI and Gigabyte.
3. **Pick "tackintosh live session"** in the menu and wait one to three minutes. It signs in automatically as `liveuser`, which has no password.

If it won't boot, turn **Secure Boot** off in the BIOS settings and try again.

### In VirtualBox

- Set Type to **Linux** and Version to **Arch Linux (64-bit)**
- Give it 4 GB of RAM, 2 or more CPUs, and no virtual hard disk
- Leave **Enable EFI** off for **BIOS** systems
- Virtualization (VT-x or AMD-V) must be switched on in your PC's BIOS, otherwise only 32-bit systems are offered

## Install it on a disk

Boot the ISO as before, then double-click **Install tackintosh** on the desktop (or open it from the app grid). The installer asks for your language, keyboard, where to install, and a name and password. Your first user can use `sudo`; the root account is locked.

> **The installer can erase a disk.** Choose carefully on the "Where to install" step, and unplug drives you want to keep safe. Try it in VirtualBox first if you can.

- **Dual boot:** if the disk already has Windows, choose "Install alongside". The boot menu (GRUB) lists both systems.
- **If the installer window does not open:** start Konsole and run `tackintosh-installer`. The log is in `/tmp/tackintosh-installer.log`.
- **After the first start:** a small background job sets up the package keys and picks fast download servers. It needs internet and runs once.

## Build it yourself

You don't need Linux. GitHub builds the ISO for you:

1. Copy this repo to your own GitHub account. Keep it **Public**, because free private repos don't have enough storage for the ISO.
2. Create a file named `.github/workflows/build.yml` and paste in the contents of `WORKFLOW-build.yml`.
3. Open the **Actions** tab, choose **Build tackintosh ISO**, and click **Run workflow**.
4. After 20 to 40 minutes, download the `tackintosh-iso` artifact from the finished run. It is kept for 7 days. A `build-report.txt` comes with it and lists anything that didn't install.
5. Building it yourself may be better as the main branch gets updated before a **release**.

### How it works

GitHub starts an Arch Linux container, takes Arch's official live-ISO template, adds KDE Plasma and the WhiteSur themes, applies the branding and desktop layout, and packs everything into an ISO with `mkarchiso`.

| Path | What it does |
| --- | --- |
| `WORKFLOW-build.yml` | The GitHub Actions workflow (goes in `.github/workflows/build.yml`) |
| `scripts/ci-build.sh` | Runs inside the Arch container and calls `mkarchiso` |
| `scripts/prepare.sh` | Brands the profile, picks packages, installs themes, writes desktop settings |
| `scripts/build-calamares.sh` | Builds the Calamares installer from the AUR into a small local package repo |
| `launchpad/` | The Launchpad-style launcher widget (QML) |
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
- The Launchpad launcher is new: no drag-to-rearrange, folders or right-click menus yet
- The installer is new and not yet tested on real hardware. Test it in VirtualBox first
- GTK apps (such as Firefox) may not follow a theme switch made while the system is running
- Plasma 6.8 is Wayland-only, so there is no X11 session
- No zoom-on-hover effect for the dock, because Plasma 6.8 has no supported way to add it
- Early alpha: some parts of the Mac look are still unconfirmed on real hardware

See the latest release for the current list.

## Roadmap

- Full-screen app grid (Application Dashboard) as the launcher
- App name shown next to the logo in the top bar
- WhiteSur login screen

## Credits

- [WhiteSur](https://github.com/vinceliuice) themes by Vince Liu (vinceliuice): WhiteSur-kde, WhiteSur-icon-theme, WhiteSur-gtk-theme and WhiteSur-cursors
- [KDE Plasma](https://kde.org/plasma-desktop/) and [Arch Linux](https://archlinux.org), including the `archiso` tooling
- [Inter](https://rsms.me/inter/) by Rasmus Andersson and [JetBrains Mono](https://www.jetbrains.com/lp/mono/)
- Build scripts written with help from Claude (Anthropic)

## License

The license for this repository's own files has not been chosen yet. Third-party themes, fonts and software included in the ISO keep their own licenses.

## Disclaimer

tackintosh is an independent hobby project. It is not affiliated with or endorsed by Apple, Arch Linux or KDE.
