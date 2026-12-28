# tackintosh-cursors

Original, independently authored vector cursor artwork for tackintosh. The SVG files are rendered reproducibly into Xcursor files during package construction.

The artwork is not copied, traced, extracted or derived from Apple cursor files or third-party cursor packs.

## Build
Requires librsvg (`rsvg-convert`) and `xorg-xcursorgen`.

```sh
./build-cursors.sh ./out
```

The theme includes common cursor roles and aliases for KDE Plasma, X11 and XWayland.

## License
The original SVG artwork and build script are GPL-3.0-only. No Apple artwork or upstream macOS27-Cursors assets are included. tackintosh branding is governed separately.
