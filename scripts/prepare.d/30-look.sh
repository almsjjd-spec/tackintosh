# shellcheck shell=bash
# Part of scripts/prepare.sh, which sources this file.

# ---------------------------------------------------------------- light / dark lookup
# resolve_variant <light|dark>
# Works out which installed WhiteSur parts belong to the light or the dark look and sets
# COLORS PLASMA AUR ICONS CURSOR GTK KV KVSTYLE.
# NOTE: WhiteSur's plain "WhiteSur" Plasma style is a DARK style (dark panels, white text),
# even next to the light window theme. The light Plasma style is "WhiteSur-alt" (white
# panels, dark text), so the light look has to use that one.
resolve_variant() {
    local VW="$1" S="$AIR/usr/share"
    if [ "$VW" = "dark" ]; then
        COLORS="$(pick "$S/color-schemes" '^WhiteSurDark\.colors$' '^WhiteSur[-_ ]?dark\.colors$' '^WhiteSur')"
        PLASMA="$(pick "$S/plasma/desktoptheme" '^WhiteSur-dark$' '^WhiteSur[-_]?dark$' '^WhiteSur')"
        AUR="$(pick "$S/aurorae/themes" '^WhiteSur-dark$' '^WhiteSur[-_]?dark$' '^WhiteSur')"
        ICONS="$(EXCLUDE_RE='cursors|hicolor|default' pick "$S/icons" '^WhiteSur-dark$' '^WhiteSur[-_]?dark$' '^WhiteSur')"
        GTK="$(pick "$S/themes" '^WhiteSur-Dark$' '^WhiteSur[-_]?dark$' '^WhiteSur')"
        KVSTYLE="kvantum-dark"      # Kvantum then uses the "WhiteSurDark" theme that sits inside the WhiteSur folder
    else
        COLORS="$(pick "$S/color-schemes" '^WhiteSur\.colors$' '^WhiteSur[-_ ]?light\.colors$' '^WhiteSur')"
        PLASMA="$(pick "$S/plasma/desktoptheme" '^WhiteSur-alt$' '^WhiteSur$' '^WhiteSur')"
        AUR="$(pick "$S/aurorae/themes" '^WhiteSur$' '^WhiteSur[-_]?light$' '^WhiteSur')"
        ICONS="$(EXCLUDE_RE='cursors|hicolor|default' pick "$S/icons" '^WhiteSur-light$' '^WhiteSur$' '^WhiteSur')"
        GTK="$(pick "$S/themes" '^WhiteSur-Light$' '^WhiteSur[-_]?light$' '^WhiteSur')"
        KVSTYLE="kvantum"
    fi
    COLORS="${COLORS%.colors}"
    CURSOR="$(pick "$S/icons" '^WhiteSur-cursors
    KV="$(pick "$S/Kvantum" '^WhiteSur$' '^WhiteSur')"
}

# ---------------------------------------------------------------- desktop settings
step_config() {
    log "Writing desktop settings (variant: $VARIANT)"
    local VW="$VARIANT" S="$AIR/usr/share"
    [ "$VW" = "dark" ] || VW="light"
    LNF_ID="org.tackintosh.desktop"
    [ "$VW" = "dark" ] && LNF_ID="org.tackintosh.desktop-dark"

    resolve_variant "$VW"

    log "Detected: colors=${COLORS:-none} plasma=${PLASMA:-none} window=${AUR:-none} icons=${ICONS:-none} cursor=${CURSOR:-none} gtk=${GTK:-none} kvantum=${KV:-none}"
    local what
    for what in COLORS PLASMA AUR ICONS CURSOR GTK KV; do
        if [ -z "${!what}" ]; then warn "no WhiteSur $what found - that part of the look will fall back to KDE defaults"; fi
    done

    local C="$AIR/etc/skel/.config"
    mkdir -p "$C/gtk-3.0" "$C/gtk-4.0" "$C/Kvantum" "$AIR/etc/skel/.icons/default"
    local FONT="Inter,10,-1,5,400,0,0,0,0,0,0,0,0,0,0,1"
    local FONT_BOLD="Inter,10,-1,5,600,0,0,0,0,0,0,0,0,0,0,1"
    local FONT_SMALL="Inter,8,-1,5,400,0,0,0,0,0,0,0,0,0,0,1"
    local FONT_MONO="JetBrains Mono,10,-1,5,400,0,0,0,0,0,0,0,0,0,0,1"

    {
        echo "[General]"
        emit_if "ColorScheme=" "$COLORS"
        echo "font=$FONT"
        echo "menuFont=$FONT"
        echo "toolBarFont=$FONT"
        echo "smallestReadableFont=$FONT_SMALL"
        echo "fixed=$FONT_MONO"
        echo
        echo "[Icons]"
        emit_if "Theme=" "$ICONS"
        echo
        echo "[KDE]"
        echo "SingleClick=false"
        echo "LookAndFeelPackage=$LNF_ID"
        echo "DefaultLightLookAndFeel=org.tackintosh.desktop"
        echo "DefaultDarkLookAndFeel=org.tackintosh.desktop-dark"
        if [ -n "$KV" ] && [ "${KVANTUM_AVAILABLE:-1}" = 1 ]; then echo "widgetStyle=$KVSTYLE"; fi
        echo
        echo "[WM]"
        echo "activeFont=$FONT_BOLD"
        echo
        if [ -n "$COLORS" ] && [ -f "$S/color-schemes/$COLORS.colors" ]; then
            cat "$S/color-schemes/$COLORS.colors"
        fi
    } > "$C/kdeglobals"

    # System-wide fallback: if an account's own settings name no color scheme (or one that is
    # not installed), KDE falls back to "BreezeLight". This makes it use tackintosh's WhiteSur
    # instead. It sits below every account's own settings, so nobody's choice is changed.
    if [ -f "$S/color-schemes/WhiteSur.colors" ]; then
        mkdir -p "$AIR/etc/xdg"
        printf '[General]\nColorScheme=WhiteSur\n' > "$AIR/etc/xdg/kdeglobals"
    else
        warn "WhiteSur.colors not found - no system-wide color fallback written"
    fi

    {
        echo "[org.kde.kdecoration2]"
        echo "ButtonsOnLeft=XIA"
        echo "ButtonsOnRight="
        if [ -n "$AUR" ]; then
            echo "library=org.kde.kwin.aurorae"
            echo "theme=__aurorae__svg__$AUR"
        fi
        echo
        echo "[Plugins]"
        echo "blurEnabled=true"
        echo "contrastEnabled=true"
        echo "magiclampEnabled=true"
        echo "squashEnabled=false"
        echo
        # The desktop overview opens from the BOTTOM-left corner instead of the top-left one,
        # so reaching for the logo no longer triggers it. Corner numbers: 0 top, 1 top-right,
        # 2 right, 3 bottom-right, 4 bottom, 5 bottom-left, 6 left, 7 top-left.
        echo "[Effect-shakecursor]"
        echo "Magnification=3"
        echo "OverMagnification=0"
        echo
        echo "[Effect-overview]"
        echo "BorderActivate=5"
        echo
        echo "[Effect-windowview]"
        echo "BorderActivate=9"
        echo "BorderActivateAll=9"
        echo "BorderActivateClass=9"
    } > "$C/kwinrc"

    if [ -n "$PLASMA" ]; then printf '[Theme]\nname=%s\n' "$PLASMA" > "$C/plasmarc"; fi
    if [ -n "$KV" ]; then printf '[General]\ntheme=%s\n' "$KV" > "$C/Kvantum/kvantum.kvconfig"; fi

    {
        echo "[Mouse]"
        emit_if "cursorTheme=" "$CURSOR"
        echo "cursorSize=24"
    } > "$C/kcminputrc"

    printf '[Daemon]\nAutolock=false\nLockOnResume=false\n'           > "$C/kscreenlockerrc"

    # Screen scale: 100% on the first login (see the script for how it works).
    install -Dm755 "$ASSETS/tackintosh-default-scale.sh"      "$AIR/usr/local/bin/tackintosh-default-scale"
    install -Dm644 "$ASSETS/tackintosh-default-scale.desktop" "$AIR/etc/xdg/autostart/tackintosh-default-scale.desktop"
    printf '[Basic Settings]\nIndexing-Enabled=false\n'                > "$C/baloofilerc"
    # Splash screen: the pulsing pin from the tackintosh splash videos (light or dark, like the theme).
    printf '[KSplash]\nEngine=KSplashQML\nTheme=%s\n' "$LNF_ID"        > "$C/ksplashrc"
    printf '[Formats]\nLANG=en_US.UTF-8\n'                            > "$C/plasma-localerc"
    printf '[Wallet]\nEnabled=false\n'                                > "$C/kwalletrc"
    # Spotlight-style search on Super+Space, Super+Q closes a window.
    printf '[services][org.kde.krunner.desktop]\n_launch=Meta+Space\\tAlt+Space\\tAlt+F2\\tSearch\n\n[kwin]\nWindow Close=Alt+F4\\tMeta+Q,Alt+F4,Close Window\n' > "$C/kglobalshortcutsrc"

    local PREFER_DARK=0
    if [ "$VW" = "dark" ]; then PREFER_DARK=1; fi
    local gtkfile
    for gtkfile in "$C/gtk-3.0/settings.ini" "$C/gtk-4.0/settings.ini"; do
        {
            echo "[Settings]"
            emit_if "gtk-theme-name=" "$GTK"
            emit_if "gtk-icon-theme-name=" "$ICONS"
            emit_if "gtk-cursor-theme-name=" "$CURSOR"
            echo "gtk-cursor-theme-size=24"
            echo "gtk-font-name=Inter 10"
            echo "gtk-decoration-layout=close,minimize,maximize:"
            echo "gtk-application-prefer-dark-theme=$PREFER_DARK"
        } > "$gtkfile"
    done
    {
        if [ -n "$GTK" ];    then echo "gtk-theme-name=\"$GTK\""; fi
        if [ -n "$ICONS" ];  then echo "gtk-icon-theme-name=\"$ICONS\""; fi
        if [ -n "$CURSOR" ]; then echo "gtk-cursor-theme-name=\"$CURSOR\""; fi
        echo "gtk-font-name=\"Inter 10\""
    } > "$AIR/etc/skel/.gtkrc-2.0"
    if [ -n "$CURSOR" ]; then printf '[Icon Theme]\nInherits=%s\n' "$CURSOR" > "$AIR/etc/skel/.icons/default/index.theme"; fi
}

# ---------------------------------------------------------------- GTK4 / libadwaita apps
# Mission Center and other new GNOME-style apps ignore the normal GTK theme: they only read
# ~/.config/gtk-4.0/gtk.css. WhiteSur's installer can write that file (the "-l" option); it
# is also where the red/yellow/green window buttons for those apps come from.
step_gtk4() {
    if ! ls "$H"/.themes/WhiteSur-Light >/dev/null 2>&1; then
        warn "no WhiteSur GTK theme - skipping the styling of GTK4 apps"
        return 0
    fi
    log "Styling GTK4 / libadwaita apps (window buttons)"
    rm -rf "$H/.config/gtk-4.0"
    if ! runuser -u builder -- env HOME="$H" TERM=xterm bash -c "cd '$H/src/WhiteSur-gtk-theme' && bash ./install.sh -l" \
            </dev/null >"$LOGDIR/WhiteSur-gtk-libadwaita.log" 2>&1; then
        warn "the GTK4 styling reported a problem (see logs/WhiteSur-gtk-libadwaita.log)"
        tail -n 8 "$LOGDIR/WhiteSur-gtk-libadwaita.log" | sed 's/^/    /' | tee -a "$REPORT"
    fi
    local G="$H/.config/gtk-4.0" D="$AIR/etc/skel/.config/gtk-4.0"
    if [ -f "$G/gtk-Light.css" ] && [ -f "$G/gtk-Dark.css" ]; then
        mkdir -p "$D"
        cp -a "$G/gtk-Light.css" "$G/gtk-Dark.css" "$D/"
        [ -d "$G/assets" ]         && cp -a "$G/assets"         "$D/"
        [ -d "$G/windows-assets" ] && cp -a "$G/windows-assets" "$D/"
        # light by default, the dark file is added on top when a dark look is chosen
        ln -sfn gtk-Light.css "$D/gtk.css"
        ln -sfn gtk-Dark.css  "$D/gtk-dark.css"
        log "GTK4 apps now use the WhiteSur look with traffic-light buttons"
    else
        warn "the GTK4 styling files were not created - Mission Center keeps its default window buttons"
    fi
}

# ---------------------------------------------------------------- global themes (light + dark)
# make_preview <output.png> <light|dark>: a small picture for the Global Theme list.
make_preview() {
    local out="$1" vw="$2" bar="#ffffff" IMC
    [ "$vw" = "dark" ] && bar="#2b2b2b"
    if command -v magick >/dev/null 2>&1; then IMC=(magick); else IMC=(convert); fi
    mkdir -p "$(dirname "$out")"
    "${IMC[@]}" "$ASSETS/tackintosh.jpg" -resize '640x360^' -gravity center -extent 640x360 \
        -fill "$bar" -draw "rectangle 0,0 639,15" \
        -fill "$bar" -draw "roundrectangle 200,318 440,350 10,10" "$out" \
        || warn "could not draw the preview picture for the $vw theme"
}

# make_lookandfeel <id> <name> <light|dark>
# Writes one global theme package: its settings (colors, icons, Plasma style, window theme,
# cursor, widget style) and the top bar + dock layout.
make_lookandfeel() {
    local id="$1" title="$2" vw="$3" opacity="translucent"   # translucent top bar and dock in both themes
    resolve_variant "$vw"
    local L="$AIR/usr/share/plasma/look-and-feel/$id"
    mkdir -p "$L/contents/layouts"
    cat > "$L/metadata.json" <<EOF
{
    "KPlugin": {
        "Authors": [{ "Name": "tackintosh" }],
        "Category": "Global Themes (Plasma 6)",
        "Description": "$title desktop: top bar and centered dock",
        "EnabledByDefault": true,
        "Id": "$id",
        "License": "GPL-3.0+",
        "Name": "$title",
        "Version": "1.0"
    },
    "KPackageStructure": "Plasma/LookAndFeel",
    "X-KDE-fallbackPackage": "org.kde.breeze.desktop",
    "X-Plasma-APIVersion": "2",
    "X-Plasma-MainScript": "defaults"
}
EOF
    {
        if [ -n "$COLORS" ]; then printf '[kdeglobals][General]\nColorScheme=%s\n' "$COLORS"; fi
        if [ -n "$ICONS" ];  then printf '[kdeglobals][Icons]\nTheme=%s\n' "$ICONS"; fi
        printf '[kdeglobals][KDE]\nDefaultLightLookAndFeel=org.tackintosh.desktop\nDefaultDarkLookAndFeel=org.tackintosh.desktop-dark\n'
        if [ -n "$KV" ] && [ "${KVANTUM_AVAILABLE:-1}" = 1 ]; then printf 'widgetStyle=%s\n' "$KVSTYLE"; fi
        if [ -n "$PLASMA" ]; then printf '[plasmarc][Theme]\nname=%s\n' "$PLASMA"; fi
        if [ -n "$CURSOR" ]; then printf '[kcminputrc][Mouse]\ncursorTheme=%s\n' "$CURSOR"; fi
        printf '[kwinrc][org.kde.kdecoration2]\nButtonsOnLeft=XIA\nButtonsOnRight=\n'
        if [ -n "$AUR" ]; then printf 'library=org.kde.kwin.aurorae\ntheme=__aurorae__svg__%s\n' "$AUR"; fi
    } > "$L/contents/defaults"
    cp "$ASSETS/layout.js" "$L/contents/layouts/org.kde.plasma.desktop-layout.js"
    sed -i -e "s|@LAUNCHER@|${LAUNCHER}|" -e "s|@TACKMENU@|${TACKMENU:-$LAUNCHER}|" -e "s|@PANEL_OPACITY@|${opacity}|g" \
        "$L/contents/layouts/org.kde.plasma.desktop-layout.js"
    make_preview "$L/contents/previews/preview.png" "$vw"
    install_splash "$L" "$vw"
    log "Global theme '$title' ($id): colors=${COLORS:-none} plasma=${PLASMA:-none} window=${AUR:-none} icons=${ICONS:-none} style=${KVSTYLE} panels=${opacity}"
}

# install_splash <look-and-feel dir> <light|dark>
# Puts the splash screen (from the splash videos) into a global theme: the pulsing pin as a sprite
# sheet, the QML that plays it with a progress bar, and the preview picture System Settings shows.
# The two videos themselves go to /usr/share/tackintosh/ksplash for reference.
install_splash() {
    local L="$1" vw="$2" SRC="$ASSETS/ksplash/$2"
    if [ ! -f "$SRC/Splash.qml" ] || [ ! -f "$SRC/pin.png" ]; then
        warn "splash files for the $vw theme not found in assets/ksplash - no splash screen for it"
        return 0
    fi
    install -Dm644 "$SRC/Splash.qml"  "$L/contents/splash/Splash.qml"
    install -Dm644 "$SRC/pin.png"     "$L/contents/splash/images/pin.png"
    install -Dm644 "$SRC/preview.png" "$L/contents/previews/splash.png"
    install -Dm644 "$SRC/preview.png" "$AIR/usr/share/tackintosh/ksplash/preview-$vw.png"
    [ -f "$SRC/splash.mp4" ] && install -Dm644 "$SRC/splash.mp4" "$AIR/usr/share/tackintosh/ksplash/splash-$vw.mp4"
    log "Splash screen for the $vw theme installed"
}

# KDE's own themes (Breeze, Breeze Dark, ...) come from Arch packages and would show up in
# System Settings next to ours; picking one of them wipes out the WhiteSur look. Each Settings
# page has its own way of listing things, so each gets its own way of hiding the stock entries:
#   - tell pacman not to unpack the stock files (global themes, colors, login themes, ...)
#   - mark themes that must stay installed as hidden (Plasma style fallback, icon and cursor themes)
step_stock_themes() {
    log "Hiding KDE's stock themes from System Settings"
    local LF="usr/share/plasma/look-and-feel" PC="$PROFILE/pacman.conf" RULES
    RULES="$(mktemp)"
    {
        # Global Theme page: a theme is only listed if it has a "defaults" or a "layouts" part.
        # Keep tackintosh's own themes (packaged in tackintosh-desktop) from being skipped.
        echo "NoExtract = $LF/*/contents/defaults"
        echo "NoExtract = $LF/*/contents/layouts"
        echo "NoExtract = $LF/*/contents/layouts/*"
        echo "NoExtract = !$LF/org.tackintosh.*/contents/defaults"
        echo "NoExtract = !$LF/org.tackintosh.*/contents/layouts"
        echo "NoExtract = !$LF/org.tackintosh.*/contents/layouts/*"
        # Colors page: every packaged color scheme, except tackintosh's WhiteSur ones.
        echo "NoExtract = usr/share/color-schemes/*"
        echo "NoExtract = !usr/share/color-schemes/"
        echo "NoExtract = !usr/share/color-schemes/WhiteSur*.colors"
        # Login Screen page: the other themes that ship with SDDM (we use Breeze, which stays).
        echo "NoExtract = usr/share/sddm/themes/elarun*"
        echo "NoExtract = usr/share/sddm/themes/maldives*"
        echo "NoExtract = usr/share/sddm/themes/maya*"
        # Plasma Style page: the two other Breeze styles. The "default" style (Breeze) has to stay
        # because Plasma falls back to it, so its metadata is swapped for a hidden one below.
        echo "NoExtract = usr/share/plasma/desktoptheme/breeze-dark*"
        echo "NoExtract = usr/share/plasma/desktoptheme/breeze-light*"
        echo "NoExtract = usr/share/plasma/desktoptheme/default/metadata.json"
        # Window Decorations page: the Breeze window decoration.
        echo "NoExtract = usr/lib/qt6/plugins/org.kde.kdecoration3/org.kde.breeze.so"
        echo "NoExtract = usr/lib/qt6/plugins/org.kde.kdecoration3.kcm/kcm_breezedecoration.so"
        # Menu entries of tools whose packages the system needs for other things.
        local a
        for a in assistant designer linguist qdbusviewer qv4l2 qvidcap lstopo stoken-gui stoken-gui-small; do
            echo "NoExtract = usr/share/applications/$a.desktop"
        done
    } > "$RULES"
    sed -i "/^\[options\]/r $RULES" "$PC"
    rm -f "$RULES"
    grep -q 'NoExtract = usr/share/plasma/look-and-feel' "$PC" \
        || warn "could not add the NoExtract rules to pacman.conf - the Breeze themes will show up in Settings"

    # Hidden entry for the Breeze Plasma style that has to stay installed.
    mkdir -p "$AIR/usr/share/plasma/desktoptheme/default"
    printf '[Desktop Entry]\nName=Breeze\nNoDisplay=true\n' > "$AIR/usr/share/plasma/desktoptheme/default/metadata.desktop"

    # Icon and cursor themes: marked "Hidden" when the build finishes installing packages.
    install -Dm755 "$ASSETS/tackintosh-hide-stock.sh"   "$AIR/usr/local/bin/tackintosh-hide-stock"
    install -Dm644 "$ASSETS/tackintosh-hide-stock.hook" "$AIR/etc/pacman.d/hooks/50-tackintosh-hide-stock.hook"
    # KDE's own splash screens (Breeze ...) are removed after every Plasma install or update, so
    # System Settings > Splash Screen only offers the two tackintosh ones.
    install -Dm755 "$ASSETS/tackintosh-hide-stock-splash.sh"   "$AIR/usr/local/bin/tackintosh-hide-stock-splash"
    install -Dm644 "$ASSETS/tackintosh-hide-stock-splash.hook" "$AIR/usr/share/libalpm/hooks/53-tackintosh-hide-stock-splash.hook"
    # Shorter "shake to find the pointer" (patched when KWin is installed, and after KWin updates).
    # It needs objdump and readelf (binutils) to find the right spot in KWin.
    printf 'binutils\n' >> "$PROFILE/packages.x86_64"
    install -Dm755 "$ASSETS/tackintosh-shakecursor.sh"   "$AIR/usr/local/bin/tackintosh-shakecursor"
    install -Dm644 "$ASSETS/tackintosh-shakecursor.hook" "$AIR/etc/pacman.d/hooks/51-tackintosh-shakecursor.hook"
    # "Refresh Desktop" in the right-click menu, with the icons flashing like Windows.
    install -Dm755 "$ASSETS/tackintosh-refresh-menu.sh"   "$AIR/usr/local/bin/tackintosh-refresh-menu"
    install -Dm644 "$ASSETS/tackintosh-refresh-menu.hook" "$AIR/etc/pacman.d/hooks/52-tackintosh-refresh-menu.hook"
}

# Our own WhiteSur copy ships variants we do not use (scaled and "Liquid" ones, a dark-looking
# "light" Plasma style, ...). Keep only what the two tackintosh themes need.
step_prune_themes() {
    log "Removing the WhiteSur variants that are not used"
    local S="$AIR/usr/share" d f n
    # Plasma Style: the light (WhiteSur-alt) and the dark style.
    for d in "$S"/plasma/desktoptheme/*/; do
        [ -d "$d" ] || continue
        n="$(basename "$d")"
        case "$n" in
            WhiteSur-alt|WhiteSur-dark) ;;
            WhiteSur*) rm -rf "$d" ;;
        esac
    done
    # Window Decorations: WhiteSur and WhiteSur-dark, no scaled or Liquid copies.
    for d in "$S"/aurorae/themes/*/; do
        [ -d "$d" ] || continue
        n="$(basename "$d")"
        case "$n" in WhiteSur|WhiteSur-dark) ;; *) rm -rf "$d" ;; esac
    done
    # Remove the frosted band that WhiteSur's window decoration blurs below and beside every
    # window (it can't be clicked, and resizing doesn't work from it). Title bar blur stays.
    if command -v python3 >/dev/null 2>&1 && ls "$S"/aurorae/themes/*/decoration.svg >/dev/null 2>&1; then
        python3 "$ASSETS/tackintosh-fix-blur.py" "$S"/aurorae/themes/*/decoration.svg \
            || warn "could not remove the blur band around windows"
    else
        warn "python3 not found - the blur band around windows stays"
    fi
    # Wallpapers: only tackintosh and tackintosh alt (no Hanabi, WhiteSur, Next, ...).
    for d in "$S"/wallpapers/*/; do
        [ -d "$d" ] || continue
        case "$(basename "$d")" in tackintosh|tackintosh-alt) ;; *) rm -rf "$d" ;; esac
    done
    # Colors: the light and the dark scheme.
    for f in "$S"/color-schemes/*.colors; do
        [ -f "$f" ] || continue
        n="$(basename "$f" .colors)"
        case "$n" in WhiteSur|WhiteSurDark) ;; *) rm -f "$f" ;; esac
    done
    # Icons: the plain "WhiteSur" set stays installed but is hidden; WhiteSur-light/-dark are offered.
    if [ -f "$S/icons/WhiteSur/index.theme" ] && ! grep -q '^Hidden=' "$S/icons/WhiteSur/index.theme"; then
        sed -i '0,/^\[Icon Theme\]/s//[Icon Theme]\nHidden=true/' "$S/icons/WhiteSur/index.theme"
    fi
}
 'WhiteSur.*cursor' 'cursor')"
    KV="$(pick "$S/Kvantum" '^WhiteSur$' '^WhiteSur')"
}

# ---------------------------------------------------------------- desktop settings
step_config() {
    log "Writing desktop settings (variant: $VARIANT)"
    local VW="$VARIANT" S="$AIR/usr/share"
    [ "$VW" = "dark" ] || VW="light"
    LNF_ID="org.tackintosh.desktop"
    [ "$VW" = "dark" ] && LNF_ID="org.tackintosh.desktop-dark"

    resolve_variant "$VW"

    log "Detected: colors=${COLORS:-none} plasma=${PLASMA:-none} window=${AUR:-none} icons=${ICONS:-none} cursor=${CURSOR:-none} gtk=${GTK:-none} kvantum=${KV:-none}"
    local what
    for what in COLORS PLASMA AUR ICONS CURSOR GTK KV; do
        if [ -z "${!what}" ]; then warn "no WhiteSur $what found - that part of the look will fall back to KDE defaults"; fi
    done

    local C="$AIR/etc/skel/.config"
    mkdir -p "$C/gtk-3.0" "$C/gtk-4.0" "$C/Kvantum" "$AIR/etc/skel/.icons/default"
    local FONT="Inter,10,-1,5,400,0,0,0,0,0,0,0,0,0,0,1"
    local FONT_BOLD="Inter,10,-1,5,600,0,0,0,0,0,0,0,0,0,0,1"
    local FONT_SMALL="Inter,8,-1,5,400,0,0,0,0,0,0,0,0,0,0,1"
    local FONT_MONO="JetBrains Mono,10,-1,5,400,0,0,0,0,0,0,0,0,0,0,1"

    {
        echo "[General]"
        emit_if "ColorScheme=" "$COLORS"
        echo "font=$FONT"
        echo "menuFont=$FONT"
        echo "toolBarFont=$FONT"
        echo "smallestReadableFont=$FONT_SMALL"
        echo "fixed=$FONT_MONO"
        echo
        echo "[Icons]"
        emit_if "Theme=" "$ICONS"
        echo
        echo "[KDE]"
        echo "SingleClick=false"
        echo "LookAndFeelPackage=$LNF_ID"
        echo "DefaultLightLookAndFeel=org.tackintosh.desktop"
        echo "DefaultDarkLookAndFeel=org.tackintosh.desktop-dark"
        if [ -n "$KV" ] && [ "${KVANTUM_AVAILABLE:-1}" = 1 ]; then echo "widgetStyle=$KVSTYLE"; fi
        echo
        echo "[WM]"
        echo "activeFont=$FONT_BOLD"
        echo
        if [ -n "$COLORS" ] && [ -f "$S/color-schemes/$COLORS.colors" ]; then
            cat "$S/color-schemes/$COLORS.colors"
        fi
    } > "$C/kdeglobals"

    # System-wide fallback: if an account's own settings name no color scheme (or one that is
    # not installed), KDE falls back to "BreezeLight". This makes it use tackintosh's WhiteSur
    # instead. It sits below every account's own settings, so nobody's choice is changed.
    if [ -f "$S/color-schemes/WhiteSur.colors" ]; then
        mkdir -p "$AIR/etc/xdg"
        printf '[General]\nColorScheme=WhiteSur\n' > "$AIR/etc/xdg/kdeglobals"
    else
        warn "WhiteSur.colors not found - no system-wide color fallback written"
    fi

    {
        echo "[org.kde.kdecoration2]"
        echo "ButtonsOnLeft=XIA"
        echo "ButtonsOnRight="
        if [ -n "$AUR" ]; then
            echo "library=org.kde.kwin.aurorae"
            echo "theme=__aurorae__svg__$AUR"
        fi
        echo
        echo "[Plugins]"
        echo "blurEnabled=true"
        echo "contrastEnabled=true"
        echo "magiclampEnabled=true"
        echo "squashEnabled=false"
        echo
        # The desktop overview opens from the BOTTOM-left corner instead of the top-left one,
        # so reaching for the logo no longer triggers it. Corner numbers: 0 top, 1 top-right,
        # 2 right, 3 bottom-right, 4 bottom, 5 bottom-left, 6 left, 7 top-left.
        echo "[Effect-shakecursor]"
        echo "Magnification=3"
        echo "OverMagnification=0"
        echo
        echo "[Effect-overview]"
        echo "BorderActivate=5"
        echo
        echo "[Effect-windowview]"
        echo "BorderActivate=9"
        echo "BorderActivateAll=9"
        echo "BorderActivateClass=9"
    } > "$C/kwinrc"

    if [ -n "$PLASMA" ]; then printf '[Theme]\nname=%s\n' "$PLASMA" > "$C/plasmarc"; fi
    if [ -n "$KV" ]; then printf '[General]\ntheme=%s\n' "$KV" > "$C/Kvantum/kvantum.kvconfig"; fi

    {
        echo "[Mouse]"
        emit_if "cursorTheme=" "$CURSOR"
        echo "cursorSize=24"
    } > "$C/kcminputrc"

    printf '[Daemon]\nAutolock=false\nLockOnResume=false\n'           > "$C/kscreenlockerrc"

    # Screen scale: 100% on the first login (see the script for how it works).
    install -Dm755 "$ASSETS/tackintosh-default-scale.sh"      "$AIR/usr/local/bin/tackintosh-default-scale"
    install -Dm644 "$ASSETS/tackintosh-default-scale.desktop" "$AIR/etc/xdg/autostart/tackintosh-default-scale.desktop"
    printf '[Basic Settings]\nIndexing-Enabled=false\n'                > "$C/baloofilerc"
    # Splash screen: the pulsing pin from the tackintosh splash videos (light or dark, like the theme).
    printf '[KSplash]\nEngine=KSplashQML\nTheme=%s\n' "$LNF_ID"        > "$C/ksplashrc"
    printf '[Formats]\nLANG=en_US.UTF-8\n'                            > "$C/plasma-localerc"
    printf '[Wallet]\nEnabled=false\n'                                > "$C/kwalletrc"
    # Spotlight-style search on Super+Space, Super+Q closes a window.
    printf '[services][org.kde.krunner.desktop]\n_launch=Meta+Space\\tAlt+Space\\tAlt+F2\\tSearch\n\n[kwin]\nWindow Close=Alt+F4\\tMeta+Q,Alt+F4,Close Window\n' > "$C/kglobalshortcutsrc"

    local PREFER_DARK=0
    if [ "$VW" = "dark" ]; then PREFER_DARK=1; fi
    local gtkfile
    for gtkfile in "$C/gtk-3.0/settings.ini" "$C/gtk-4.0/settings.ini"; do
        {
            echo "[Settings]"
            emit_if "gtk-theme-name=" "$GTK"
            emit_if "gtk-icon-theme-name=" "$ICONS"
            emit_if "gtk-cursor-theme-name=" "$CURSOR"
            echo "gtk-cursor-theme-size=24"
            echo "gtk-font-name=Inter 10"
            echo "gtk-decoration-layout=close,minimize,maximize:"
            echo "gtk-application-prefer-dark-theme=$PREFER_DARK"
        } > "$gtkfile"
    done
    {
        if [ -n "$GTK" ];    then echo "gtk-theme-name=\"$GTK\""; fi
        if [ -n "$ICONS" ];  then echo "gtk-icon-theme-name=\"$ICONS\""; fi
        if [ -n "$CURSOR" ]; then echo "gtk-cursor-theme-name=\"$CURSOR\""; fi
        echo "gtk-font-name=\"Inter 10\""
    } > "$AIR/etc/skel/.gtkrc-2.0"
    if [ -n "$CURSOR" ]; then printf '[Icon Theme]\nInherits=%s\n' "$CURSOR" > "$AIR/etc/skel/.icons/default/index.theme"; fi
}

# ---------------------------------------------------------------- GTK4 / libadwaita apps
# Mission Center and other new GNOME-style apps ignore the normal GTK theme: they only read
# ~/.config/gtk-4.0/gtk.css. WhiteSur's installer can write that file (the "-l" option); it
# is also where the red/yellow/green window buttons for those apps come from.
step_gtk4() {
    if ! ls "$H"/.themes/WhiteSur-Light >/dev/null 2>&1; then
        warn "no WhiteSur GTK theme - skipping the styling of GTK4 apps"
        return 0
    fi
    log "Styling GTK4 / libadwaita apps (window buttons)"
    rm -rf "$H/.config/gtk-4.0"
    if ! runuser -u builder -- env HOME="$H" TERM=xterm bash -c "cd '$H/src/WhiteSur-gtk-theme' && bash ./install.sh -l" \
            </dev/null >"$LOGDIR/WhiteSur-gtk-libadwaita.log" 2>&1; then
        warn "the GTK4 styling reported a problem (see logs/WhiteSur-gtk-libadwaita.log)"
        tail -n 8 "$LOGDIR/WhiteSur-gtk-libadwaita.log" | sed 's/^/    /' | tee -a "$REPORT"
    fi
    local G="$H/.config/gtk-4.0" D="$AIR/etc/skel/.config/gtk-4.0"
    if [ -f "$G/gtk-Light.css" ] && [ -f "$G/gtk-Dark.css" ]; then
        mkdir -p "$D"
        cp -a "$G/gtk-Light.css" "$G/gtk-Dark.css" "$D/"
        [ -d "$G/assets" ]         && cp -a "$G/assets"         "$D/"
        [ -d "$G/windows-assets" ] && cp -a "$G/windows-assets" "$D/"
        # light by default, the dark file is added on top when a dark look is chosen
        ln -sfn gtk-Light.css "$D/gtk.css"
        ln -sfn gtk-Dark.css  "$D/gtk-dark.css"
        log "GTK4 apps now use the WhiteSur look with traffic-light buttons"
    else
        warn "the GTK4 styling files were not created - Mission Center keeps its default window buttons"
    fi
}

# ---------------------------------------------------------------- global themes (light + dark)
# make_preview <output.png> <light|dark>: a small picture for the Global Theme list.
make_preview() {
    local out="$1" vw="$2" bar="#ffffff" IMC
    [ "$vw" = "dark" ] && bar="#2b2b2b"
    if command -v magick >/dev/null 2>&1; then IMC=(magick); else IMC=(convert); fi
    mkdir -p "$(dirname "$out")"
    "${IMC[@]}" "$ASSETS/tackintosh.jpg" -resize '640x360^' -gravity center -extent 640x360 \
        -fill "$bar" -draw "rectangle 0,0 639,15" \
        -fill "$bar" -draw "roundrectangle 200,318 440,350 10,10" "$out" \
        || warn "could not draw the preview picture for the $vw theme"
}

# make_lookandfeel <id> <name> <light|dark>
# Writes one global theme package: its settings (colors, icons, Plasma style, window theme,
# cursor, widget style) and the top bar + dock layout.
make_lookandfeel() {
    local id="$1" title="$2" vw="$3" opacity="translucent"   # translucent top bar and dock in both themes
    resolve_variant "$vw"
    local L="$AIR/usr/share/plasma/look-and-feel/$id"
    mkdir -p "$L/contents/layouts"
    cat > "$L/metadata.json" <<EOF
{
    "KPlugin": {
        "Authors": [{ "Name": "tackintosh" }],
        "Category": "Global Themes (Plasma 6)",
        "Description": "$title desktop: top bar and centered dock",
        "EnabledByDefault": true,
        "Id": "$id",
        "License": "GPL-3.0+",
        "Name": "$title",
        "Version": "1.0"
    },
    "KPackageStructure": "Plasma/LookAndFeel",
    "X-KDE-fallbackPackage": "org.kde.breeze.desktop",
    "X-Plasma-APIVersion": "2",
    "X-Plasma-MainScript": "defaults"
}
EOF
    {
        if [ -n "$COLORS" ]; then printf '[kdeglobals][General]\nColorScheme=%s\n' "$COLORS"; fi
        if [ -n "$ICONS" ];  then printf '[kdeglobals][Icons]\nTheme=%s\n' "$ICONS"; fi
        printf '[kdeglobals][KDE]\nDefaultLightLookAndFeel=org.tackintosh.desktop\nDefaultDarkLookAndFeel=org.tackintosh.desktop-dark\n'
        if [ -n "$KV" ] && [ "${KVANTUM_AVAILABLE:-1}" = 1 ]; then printf 'widgetStyle=%s\n' "$KVSTYLE"; fi
        if [ -n "$PLASMA" ]; then printf '[plasmarc][Theme]\nname=%s\n' "$PLASMA"; fi
        if [ -n "$CURSOR" ]; then printf '[kcminputrc][Mouse]\ncursorTheme=%s\n' "$CURSOR"; fi
        printf '[kwinrc][org.kde.kdecoration2]\nButtonsOnLeft=XIA\nButtonsOnRight=\n'
        if [ -n "$AUR" ]; then printf 'library=org.kde.kwin.aurorae\ntheme=__aurorae__svg__%s\n' "$AUR"; fi
    } > "$L/contents/defaults"
    cp "$ASSETS/layout.js" "$L/contents/layouts/org.kde.plasma.desktop-layout.js"
    sed -i -e "s|@LAUNCHER@|${LAUNCHER}|" -e "s|@TACKMENU@|${TACKMENU:-$LAUNCHER}|" -e "s|@PANEL_OPACITY@|${opacity}|g" \
        "$L/contents/layouts/org.kde.plasma.desktop-layout.js"
    make_preview "$L/contents/previews/preview.png" "$vw"
    install_splash "$L" "$vw"
    log "Global theme '$title' ($id): colors=${COLORS:-none} plasma=${PLASMA:-none} window=${AUR:-none} icons=${ICONS:-none} style=${KVSTYLE} panels=${opacity}"
}

# install_splash <look-and-feel dir> <light|dark>
# Puts the splash screen (from the splash videos) into a global theme: the pulsing pin as a sprite
# sheet, the QML that plays it with a progress bar, and the preview picture System Settings shows.
# The two videos themselves go to /usr/share/tackintosh/ksplash for reference.
install_splash() {
    local L="$1" vw="$2" SRC="$ASSETS/ksplash/$2"
    if [ ! -f "$SRC/Splash.qml" ] || [ ! -f "$SRC/pin.png" ]; then
        warn "splash files for the $vw theme not found in assets/ksplash - no splash screen for it"
        return 0
    fi
    install -Dm644 "$SRC/Splash.qml"  "$L/contents/splash/Splash.qml"
    install -Dm644 "$SRC/pin.png"     "$L/contents/splash/images/pin.png"
    install -Dm644 "$SRC/preview.png" "$L/contents/previews/splash.png"
    install -Dm644 "$SRC/preview.png" "$AIR/usr/share/tackintosh/ksplash/preview-$vw.png"
    [ -f "$SRC/splash.mp4" ] && install -Dm644 "$SRC/splash.mp4" "$AIR/usr/share/tackintosh/ksplash/splash-$vw.mp4"
    log "Splash screen for the $vw theme installed"
}

# KDE's own themes (Breeze, Breeze Dark, ...) come from Arch packages and would show up in
# System Settings next to ours; picking one of them wipes out the WhiteSur look. Each Settings
# page has its own way of listing things, so each gets its own way of hiding the stock entries:
#   - tell pacman not to unpack the stock files (global themes, colors, login themes, ...)
#   - mark themes that must stay installed as hidden (Plasma style fallback, icon and cursor themes)
step_stock_themes() {
    log "Hiding KDE's stock themes from System Settings"
    local LF="usr/share/plasma/look-and-feel" PC="$PROFILE/pacman.conf" RULES
    RULES="$(mktemp)"
    {
        # Global Theme page: a theme is only listed if it has a "defaults" or a "layouts" part.
        # Keep tackintosh's own themes (packaged in tackintosh-desktop) from being skipped.
        echo "NoExtract = $LF/*/contents/defaults"
        echo "NoExtract = $LF/*/contents/layouts"
        echo "NoExtract = $LF/*/contents/layouts/*"
        echo "NoExtract = !$LF/org.tackintosh.*/contents/defaults"
        echo "NoExtract = !$LF/org.tackintosh.*/contents/layouts"
        echo "NoExtract = !$LF/org.tackintosh.*/contents/layouts/*"
        # Colors page: every packaged color scheme, except tackintosh's WhiteSur ones.
        echo "NoExtract = usr/share/color-schemes/*"
        echo "NoExtract = !usr/share/color-schemes/"
        echo "NoExtract = !usr/share/color-schemes/WhiteSur*.colors"
        # Login Screen page: the other themes that ship with SDDM (we use Breeze, which stays).
        echo "NoExtract = usr/share/sddm/themes/elarun*"
        echo "NoExtract = usr/share/sddm/themes/maldives*"
        echo "NoExtract = usr/share/sddm/themes/maya*"
        # Plasma Style page: the two other Breeze styles. The "default" style (Breeze) has to stay
        # because Plasma falls back to it, so its metadata is swapped for a hidden one below.
        echo "NoExtract = usr/share/plasma/desktoptheme/breeze-dark*"
        echo "NoExtract = usr/share/plasma/desktoptheme/breeze-light*"
        echo "NoExtract = usr/share/plasma/desktoptheme/default/metadata.json"
        # Window Decorations page: the Breeze window decoration.
        echo "NoExtract = usr/lib/qt6/plugins/org.kde.kdecoration3/org.kde.breeze.so"
        echo "NoExtract = usr/lib/qt6/plugins/org.kde.kdecoration3.kcm/kcm_breezedecoration.so"
        # Menu entries of tools whose packages the system needs for other things.
        local a
        for a in assistant designer linguist qdbusviewer qv4l2 qvidcap lstopo stoken-gui stoken-gui-small; do
            echo "NoExtract = usr/share/applications/$a.desktop"
        done
    } > "$RULES"
    sed -i "/^\[options\]/r $RULES" "$PC"
    rm -f "$RULES"
    grep -q 'NoExtract = usr/share/plasma/look-and-feel' "$PC" \
        || warn "could not add the NoExtract rules to pacman.conf - the Breeze themes will show up in Settings"

    # Hidden entry for the Breeze Plasma style that has to stay installed.
    mkdir -p "$AIR/usr/share/plasma/desktoptheme/default"
    printf '[Desktop Entry]\nName=Breeze\nNoDisplay=true\n' > "$AIR/usr/share/plasma/desktoptheme/default/metadata.desktop"

    # Icon and cursor themes: marked "Hidden" when the build finishes installing packages.
    install -Dm755 "$ASSETS/tackintosh-hide-stock.sh"   "$AIR/usr/local/bin/tackintosh-hide-stock"
    install -Dm644 "$ASSETS/tackintosh-hide-stock.hook" "$AIR/etc/pacman.d/hooks/50-tackintosh-hide-stock.hook"
    # KDE's own splash screens (Breeze ...) are removed after every Plasma install or update, so
    # System Settings > Splash Screen only offers the two tackintosh ones.
    install -Dm755 "$ASSETS/tackintosh-hide-stock-splash.sh"   "$AIR/usr/local/bin/tackintosh-hide-stock-splash"
    install -Dm644 "$ASSETS/tackintosh-hide-stock-splash.hook" "$AIR/usr/share/libalpm/hooks/53-tackintosh-hide-stock-splash.hook"
    # Shorter "shake to find the pointer" (patched when KWin is installed, and after KWin updates).
    # It needs objdump and readelf (binutils) to find the right spot in KWin.
    printf 'binutils\n' >> "$PROFILE/packages.x86_64"
    install -Dm755 "$ASSETS/tackintosh-shakecursor.sh"   "$AIR/usr/local/bin/tackintosh-shakecursor"
    install -Dm644 "$ASSETS/tackintosh-shakecursor.hook" "$AIR/etc/pacman.d/hooks/51-tackintosh-shakecursor.hook"
    # "Refresh Desktop" in the right-click menu, with the icons flashing like Windows.
    install -Dm755 "$ASSETS/tackintosh-refresh-menu.sh"   "$AIR/usr/local/bin/tackintosh-refresh-menu"
    install -Dm644 "$ASSETS/tackintosh-refresh-menu.hook" "$AIR/etc/pacman.d/hooks/52-tackintosh-refresh-menu.hook"
}

# Our own WhiteSur copy ships variants we do not use (scaled and "Liquid" ones, a dark-looking
# "light" Plasma style, ...). Keep only what the two tackintosh themes need.
step_prune_themes() {
    log "Removing the WhiteSur variants that are not used"
    local S="$AIR/usr/share" d f n
    # Plasma Style: the light (WhiteSur-alt) and the dark style.
    for d in "$S"/plasma/desktoptheme/*/; do
        [ -d "$d" ] || continue
        n="$(basename "$d")"
        case "$n" in
            WhiteSur-alt|WhiteSur-dark) ;;
            WhiteSur*) rm -rf "$d" ;;
        esac
    done
    # Window Decorations: WhiteSur and WhiteSur-dark, no scaled or Liquid copies.
    for d in "$S"/aurorae/themes/*/; do
        [ -d "$d" ] || continue
        n="$(basename "$d")"
        case "$n" in WhiteSur|WhiteSur-dark) ;; *) rm -rf "$d" ;; esac
    done
    # Remove the frosted band that WhiteSur's window decoration blurs below and beside every
    # window (it can't be clicked, and resizing doesn't work from it). Title bar blur stays.
    if command -v python3 >/dev/null 2>&1 && ls "$S"/aurorae/themes/*/decoration.svg >/dev/null 2>&1; then
        python3 "$ASSETS/tackintosh-fix-blur.py" "$S"/aurorae/themes/*/decoration.svg \
            || warn "could not remove the blur band around windows"
    else
        warn "python3 not found - the blur band around windows stays"
    fi
    # Wallpapers: only tackintosh and tackintosh alt (no Hanabi, WhiteSur, Next, ...).
    for d in "$S"/wallpapers/*/; do
        [ -d "$d" ] || continue
        case "$(basename "$d")" in tackintosh|tackintosh-alt) ;; *) rm -rf "$d" ;; esac
    done
    # Colors: the light and the dark scheme.
    for f in "$S"/color-schemes/*.colors; do
        [ -f "$f" ] || continue
        n="$(basename "$f" .colors)"
        case "$n" in WhiteSur|WhiteSurDark) ;; *) rm -f "$f" ;; esac
    done
    # Icons: the plain "WhiteSur" set stays installed but is hidden; WhiteSur-light/-dark are offered.
    if [ -f "$S/icons/WhiteSur/index.theme" ] && ! grep -q '^Hidden=' "$S/icons/WhiteSur/index.theme"; then
        sed -i '0,/^\[Icon Theme\]/s//[Icon Theme]\nHidden=true/' "$S/icons/WhiteSur/index.theme"
    fi
}
