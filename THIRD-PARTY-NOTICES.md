# tackintosh Third-Party Notices

tackintosh is built using open-source software, themes, fonts and other resources created by their respective authors and communities.

This document provides an initial attribution and license inventory for third-party projects used or distributed by tackintosh.

tackintosh does not claim ownership of these projects.

**Important:** This is an inventory, not a complete package-by-package license audit. The licenses named below were checked against each project's own repository (December 2026); the precise notices for each shipped version are in its upstream source and package metadata.

## 1. Arch Linux

Project: Arch Linux

Website: https://archlinux.org/

Source: https://gitlab.archlinux.org/archlinux

Arch Linux is the base distribution used by tackintosh.

Arch Linux consists of numerous independently licensed packages. Each package retains its respective copyright notices and license terms.

## 2. KDE Plasma

Project: KDE Plasma

Website: https://kde.org/plasma-desktop/

Source: https://invent.kde.org/plasma

KDE Plasma provides the desktop environment used by tackintosh.

KDE software contains components under different open-source licenses, including GPL and LGPL licenses.

Individual KDE components retain their original copyright notices and licenses.

## 3. WhiteSur Themes

Author: vinceliuice

Source: https://github.com/vinceliuice

tackintosh uses components from the WhiteSur theme ecosystem, including:

- WhiteSur KDE
- WhiteSur icon theme
- WhiteSur GTK theme
- WhiteSur cursors

These projects retain their respective upstream licenses and copyright notices:

| Component | License |
|---|---|
| WhiteSur KDE (Plasma theme, colors, window decorations) | GPL-3.0 |
| WhiteSur icon theme | GPL-3.0 |
| WhiteSur cursors | GPL-3.0 |
| WhiteSur GTK theme | MIT (Copyright (c) 2021 WhiteSur Developers) |

Consult the individual repositories and shipped files for the exact terms.

## 4. Calamares

Project: Calamares

Website: https://calamares.io/

Source: https://github.com/calamares/calamares

Calamares provides the graphical system installer used by tackintosh.

Calamares is mostly licensed GPL-3.0-or-later. Some of its files are under other open licenses (LGPL, MIT, BSD-2-Clause, CC0, CC-BY-4.0); see the `LICENSES` folder in its repository for the full set.

## 5. Mission Center

Project: Mission Center

Website: https://missioncenter.io/

Source: https://gitlab.com/mission-center-devs/mission-center

Mission Center provides system monitoring functionality. It is licensed GPL-3.0-or-later. tackintosh builds it from the Arch User Repository package `mission-center`.

Its original authors retain their copyright.

## 6. Firefox

Project: Mozilla Firefox

Website: https://www.mozilla.org/firefox/

Source: https://hg.mozilla.org/mozilla-central/

Firefox is included as a web browser.

Firefox is licensed under the Mozilla Public License 2.0 for covered source files, with additional notices where applicable. The Firefox name and logo are Mozilla trademarks.

## 7. Inter

Author: Rasmus Andersson

Website: https://rsms.me/inter/

Source: https://github.com/rsms/inter

Inter is used as a system font.

The font is licensed under the SIL Open Font License 1.1. Copyright (c) 2016 The Inter Project Authors.

## 8. JetBrains Mono

Author: JetBrains

Website: https://www.jetbrains.com/lp/mono/

Source: https://github.com/JetBrains/JetBrainsMono

JetBrains Mono is included as a coding and monospace font.

The font is licensed under the SIL Open Font License 1.1. Copyright 2020 The JetBrains Mono Project Authors.

## 9. Additional software

tackintosh also includes software from Arch Linux repositories, the Arch User Repository (AUR), and other upstream projects.

These may include:

- Linux kernel and drivers
- GNU utilities
- systemd
- GRUB
- Qt
- Python
- Other KDE applications and libraries
- Additional installer and desktop components

This list is illustrative, not exhaustive.

Every component retains its own applicable license and copyright notices.

## 10. KDE-derived parts of tackintosh itself

The tackintosh Launchpad (`launchpad/`) is built on Plasma's own Application Dashboard and its menu code (`applets/kicker` in KDE's `plasma-desktop`), which are GPL-2.0-or-later and copyright Eike Hein and other KDE contributors. The files that are based on that code (`main.qml`, `LaunchpadWindow.qml` and `TileMenu.qml`) keep those copyright lines and the GPL-2.0-or-later license. The files tackintosh wrote itself (`LaunchpadTile.qml`, `FolderTile.qml` and `arrange.js`) are GPL-3.0-or-later. "Or later" means the whole widget can be distributed together under GPL-3.0.

## 11. Source code and modifications

tackintosh's original GPL-covered files are licensed under GNU GPL-3.0 (or later, where a file's header says so).

Where GPL-covered third-party software has been modified or redistributed, the applicable GPL requirements must be followed.

For source-code access, consult the respective upstream projects and the tackintosh repository:

https://github.com/almsjjd-spec/tackintosh

For GPL-covered components distributed in tackintosh releases, corresponding source and applicable license information should be made available in accordance with the relevant license requirements.

**Written offer.** The software in a tackintosh ISO comes from Arch Linux's repositories, the AUR and this repository. The source of each Arch package is published at https://gitlab.archlinux.org/archlinux/packaging/packages, and the AUR packages' build files at https://aur.archlinux.org. If you want the source of any GPL-covered package in a tackintosh release and cannot find it there, open an issue at https://github.com/almsjjd-spec/tackintosh/issues and it will be provided for at least three years after that release.

## 12. No ownership claim

The inclusion of third-party software does not imply that tackintosh owns, controls or represents the upstream projects.

All third-party names, trademarks, copyrights and other intellectual property remain with their respective owners.

---

This document should be updated whenever new third-party components are introduced or existing components are replaced.
