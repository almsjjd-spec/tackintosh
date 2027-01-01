# Maintainer: tackintosh maintainers
pkgname=tackintosh-shell
pkgver=0.1.0
pkgrel=1
pkgdesc="Tackintosh desktop shell (Launchpad, TackMenu, Dock, Spotlight, Settings) for KWin Wayland on Arch Linux"
arch=('x86_64')
url="https://github.com/tackintosh/tackintosh-shell"
license=('GPL-3.0-or-later')
makedepends=('rust' 'cargo')
# Standard Arch packages are used system-wide (gtk4 4.24.2, gtk4-layer-shell 1.3.0,
# wayland-client). No ~/.local overrides or custom environment variables needed.
depends=('gtk4' 'gtk4-layer-shell' 'dbus' 'wayland')
source=()
sha256sums=()

build() {
    # With source=() there is nothing extracted into $srcdir; the repo files
    # live in $startdir (the directory containing this PKGBUILD).
    cd "$startdir"
    cargo build --release
}

package() {
    cd "$startdir"

    # Binaries
    install -Dm755 target/release/tackintosh-shell   "$pkgdir/usr/bin/tackintosh-shell"
    install -Dm755 target/release/tackintosh-settings "$pkgdir/usr/bin/tackintosh-settings"

    # Stylesheet (loaded from assets/ at runtime, also installed for system use)
    install -Dm644 assets/style.css "$pkgdir/usr/share/tackintosh-shell/style.css"

    # Default wallpaper assets (Sonoma-style teal/orange gradient + fallback)
    install -Dm644 assets/wallpapers/tackintosh.jpg "$pkgdir/usr/share/tackintosh-shell/wallpapers/tackintosh.jpg"
    install -Dm644 assets/wallpapers/tackintosh-alt.jpg "$pkgdir/usr/share/tackintosh-shell/wallpapers/tackintosh-alt.jpg"
    install -Dm644 assets/wallpapers/golden-gate.svg "$pkgdir/usr/share/tackintosh-shell/wallpapers/golden-gate.svg"

    # Bundled macOS-style glyphs (menu bar status icons, Apple logo, Launchpad,
    # and macOS 27 app artwork for the smart dock)
    install -d "$pkgdir/usr/share/tackintosh-shell/icons"
    for icon in assets/icons/*.svg; do
        install -Dm644 "$icon" "$pkgdir/usr/share/tackintosh-shell/icons/$(basename "$icon")"
    done
    if [[ -d assets/icons/apps ]]; then
        install -d "$pkgdir/usr/share/tackintosh-shell/icons/apps"
        install -m644 assets/icons/apps/*.png "$pkgdir/usr/share/tackintosh-shell/icons/apps/"
    fi

    # Desktop entries
    install -Dm644 tackintosh-settings.desktop   "$pkgdir/usr/share/applications/tackintosh-settings.desktop"
    install -Dm644 tackintosh-shell.desktop      "$pkgdir/usr/share/applications/tackintosh-shell.desktop"
    # Sanitized desktop entry so Geany resolves reliably in the dock even when
    # upstream geany.desktop has localized keys without defaults.
    install -Dm644 assets/applications/tackintosh-geany.desktop "$pkgdir/usr/share/applications/tackintosh-geany.desktop"

    # Helper scripts
    install -Dm755 scripts/install-tackintosh-theme.sh "$pkgdir/usr/share/tackintosh-shell/scripts/install-tackintosh-theme.sh"
    install -Dm755 scripts/start-session.sh            "$pkgdir/usr/share/tackintosh-shell/scripts/start-session.sh"

    # KWin 6 chromatic glass shader effect package
    install -d "$pkgdir/usr/share/kwin/effects"
    cp -r kwin-effect-chromatic-glass "$pkgdir/usr/share/kwin/effects/chromatic-glass"

    # KWin 6 window bridge script (active window, running apps, global shortcuts)
    install -d "$pkgdir/usr/share/kwin/scripts"
    cp -r kwin-window-bridge "$pkgdir/usr/share/kwin/scripts/kwin-window-bridge"
}
