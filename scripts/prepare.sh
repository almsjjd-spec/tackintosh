#!/usr/bin/env bash
# Assembles the tackintosh ISO profile on top of Arch's official "releng" profile.
# Runs inside the Arch Linux build container (see ci-build.sh).
# Usage: prepare.sh <profile-dir>
set -euo pipefail

# ------------------------------------------------------------------
# The one setting you may want to change: "light" or "dark".
VARIANT="light"
# "yes": the top-bar launcher is the Launchpad-style app grid (launchpad/ folder).
# "no": the standard full-screen Application Dashboard instead.
USE_LAUNCHPAD="yes"
# ------------------------------------------------------------------

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ASSETS="$REPO/assets"
REPORT="${REPORT:-$REPO/out/build-report.txt}"
LOGDIR="$REPO/out/logs"
H=/home/builder

log()  { echo "[tackintosh] $*" | tee -a "$REPORT"; }
warn() { echo "[tackintosh] WARNING: $*" | tee -a "$REPORT"; }

# Print "KEY=value" only when value is not empty.
emit_if() { if [ -n "$2" ]; then echo "$1$2"; fi; return 0; }

# pick <dir> <regex>...  -> prints the first entry of <dir> matching the earliest regex.
# Set EXCLUDE_RE to hide entries (for example cursor themes among icon themes).
pick() {
    local dir="$1"; shift
    [ -d "$dir" ] || return 0
    local re hit
    for re in "$@"; do
        # (theme folder names are plain, so listing them with ls is fine here)
        # shellcheck disable=SC2010
        hit="$(ls -1 "$dir" 2>/dev/null | grep -Eiv "${EXCLUDE_RE:-^\$}" | grep -Ei "$re" | head -n1 || true)"
        if [ -n "$hit" ]; then
            printf '%s' "$hit"
            return 0
        fi
    done
    return 0
}

# ---------------------------------------------------------------- branding
step_branding() {
    log "Branding the profile"
    sed -i -E \
        -e 's|^iso_name=.*|iso_name="tackintosh"|' \
        -e 's|^iso_label=.*|iso_label="TACKINTOSH_$(date +%Y%m)"|' \
        -e 's|^iso_publisher=.*|iso_publisher="tackintosh"|' \
        -e 's|^iso_application=.*|iso_application="tackintosh live USB"|' \
        "$PROFILE/profiledef.sh"

    # Boot menu text (BIOS syslinux, UEFI systemd-boot / grub) and a bigger writable
    # RAM area for the live session.
    local f
    while IFS= read -r f; do
        sed -i -e 's/Arch Linux install medium/tackintosh live session/g' \
               -e 's/Arch Linux/tackintosh/g' \
               -e 's/archisosearchuuid=%ARCHISO_UUID%/& cow_spacesize=1G/' "$f"
    done < <(find "$PROFILE/syslinux" "$PROFILE/efiboot" "$PROFILE/grub" -type f \
                  \( -name '*.cfg' -o -name '*.conf' \) 2>/dev/null)

    if [ -f "$PROFILE/syslinux/splash.png" ]; then
        local IMC IMI dims
        if command -v magick >/dev/null 2>&1; then IMC=(magick); IMI=(magick identify); else IMC=(convert); IMI=(identify); fi
        dims="$("${IMI[@]}" -format '%wx%h' "$PROFILE/syslinux/splash.png")"
        "${IMC[@]}" "$ASSETS/splash.png" -resize "${dims}^" -gravity center -extent "$dims" \
            "$PROFILE/syslinux/splash.png" || warn "could not replace the boot menu picture"
    fi

    install -Dm644 "$ASSETS/tackintosh.jpg" "$AIR/usr/share/backgrounds/tackintosh/tackintosh.jpg"
    install -Dm644 "$ASSETS/tackintosh-alt.jpg" "$AIR/usr/share/backgrounds/tackintosh/tackintosh-alt.jpg"
    # The two wallpapers System Settings offers, as proper wallpaper packages.
    local wp wpname
    for wp in tackintosh:tackintosh tackintosh-alt:"tackintosh alt"; do
        wpname="${wp#*:}"; wp="${wp%%:*}"
        install -Dm644 "$ASSETS/$wp.jpg" "$AIR/usr/share/wallpapers/$wp/contents/images/2560x1440.jpg"
        cat > "$AIR/usr/share/wallpapers/$wp/metadata.json" <<EOF2
{
    "KPackageStructure": "Wallpaper/Images",
    "KPlugin": {
        "Authors": [ { "Name": "tackintosh" } ],
        "Id": "$wp",
        "License": "GPL-2.0+",
        "Name": "$wpname"
    }
}
EOF2
    done
    install -Dm644 "$ASSETS/tackintosh-logo.svg" "$AIR/usr/share/icons/hicolor/scalable/apps/tackintosh-logo.svg"
    install -Dm644 "$ASSETS/tackintosh-launchpad.svg" "$AIR/usr/share/icons/hicolor/scalable/apps/tackintosh-launchpad.svg"
    install -Dm644 "$ASSETS/tackintosh-logo.svg" "$AIR/usr/share/tackintosh/tackintosh-logo.svg"
    if command -v magick >/dev/null 2>&1; then
        magick "$ASSETS/tackintosh-logo.svg" -background none -resize 256x256 "$AIR/usr/share/tackintosh/tackintosh-logo.png"
    elif command -v convert >/dev/null 2>&1; then
        convert "$ASSETS/tackintosh-logo.svg" -background none -resize 256x256 "$AIR/usr/share/tackintosh/tackintosh-logo.png"
    else
        warn "ImageMagick is unavailable - legacy PNG logo overrides will be skipped"
    fi
    install -Dm755 "$ASSETS/tackintosh-brand-icons.sh" "$AIR/usr/local/bin/tackintosh-brand-icons"
    install -Dm644 "$ASSETS/tackintosh-brand-icons.hook" "$AIR/etc/pacman.d/hooks/54-tackintosh-brand-icons.hook"

    mkdir -p "$AIR/etc"
    echo "tackintosh" > "$AIR/etc/hostname"
    cat > "$AIR/etc/os-release" <<'EOF'
NAME="tackintosh"
PRETTY_NAME="tackintosh"
ID=tackintosh
ID_LIKE=arch
BUILD_ID=rolling
ANSI_COLOR="38;2;123;97;255"
LOGO=tackintosh-logo
EOF
    # NOTE: mkarchiso copies airootfs in BEFORE installing packages, so we must not ship
    # files that an Arch package also owns (/usr/lib/os-release, /etc/lsb-release): the
    # package install would abort with "conflicting files". /etc/os-release is safe and
    # takes priority over /usr/lib/os-release.
    echo "en_US.UTF-8 UTF-8" > "$AIR/etc/locale.gen"
    echo "LANG=en_US.UTF-8" > "$AIR/etc/locale.conf"

    # Firefox: use the desktop's window frame instead of drawing its own flat one.
    local ffdir
    for ffdir in "$AIR/usr/lib/firefox/defaults/pref" "$AIR/usr/lib/firefox/browser/defaults/preferences"; do
        mkdir -p "$ffdir"
        cat > "$ffdir/tackintosh.js" <<'EOF'
pref("browser.tabs.inTitlebar", 0);
pref("widget.use-xdg-desktop-portal.file-picker", 1);
EOF
    done

    # fastfetch: show our own thumbtack logo, and give it an entry in the app grid.
    mkdir -p "$AIR/usr/share/tackintosh" "$AIR/etc/skel/.config/fastfetch" "$AIR/usr/share/applications"
    cat > "$AIR/usr/share/tackintosh/logo.txt" <<'EOF'
$1   __________
$1  |__________|
$1     |    |
$1     |    |
$1   __|____|__
$1  |__________|
$1       ||
$1       ||
$1       \/
EOF
    cat > "$AIR/etc/skel/.config/fastfetch/config.jsonc" <<'EOF'
{
  "logo": {
    "type": "file",
    "source": "/usr/share/tackintosh/logo.txt",
    "color": { "1": "blue" },
    "padding": { "right": 3 }
  },
  "modules": [
    "title", "separator", "os", "host", "kernel", "uptime", "packages",
    "shell", "de", "wm", "terminal", "cpu", "gpu", "memory", "disk",
    "break", "colors"
  ]
}
EOF
    cat > "$AIR/usr/share/applications/tackintosh-fastfetch.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Fastfetch
GenericName=System Information
Comment=Show information about this computer in a terminal
Exec=konsole --hold -e fastfetch
Icon=utilities-terminal
Terminal=false
Categories=System;
EOF

    # Inter as the default sans-serif font everywhere (Firefox, GTK apps, ...).
    mkdir -p "$AIR/etc/fonts/conf.d"
    cat > "$AIR/etc/fonts/conf.d/60-tackintosh-inter.conf" <<'EOF'
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <alias><family>sans-serif</family><prefer><family>Inter</family></prefer></alias>
  <alias><family>system-ui</family><prefer><family>Inter</family></prefer></alias>
</fontconfig>
EOF
}

# ---------------------------------------------------------------- packages
step_packages() {
    log "Choosing packages"
    local PKGS=(
        # desktop
        plasma-desktop sddm sddm-kcm kscreen powerdevil plasma-nm plasma-pa bluedevil bluez bluez-utils
        kio-extras
        kde-gtk-config breeze-gtk xdg-desktop-portal-kde appmenu-gtk-module qt6-wayland qt6-tools
        # apps
        dolphin konsole geany ark gwenview spectacle firefox
        # networking / audio / sudo
        networkmanager wpa_supplicant pipewire pipewire-pulse pipewire-jack wireplumber brightnessctl sudo pciutils usbutils tesseract-data-eng
        # look
        kvantum inter-font ttf-jetbrains-mono noto-fonts noto-fonts-emoji imagemagick fastfetch
        # graphics (your Radeon HD 8490 uses the open-source radeon driver + firmware)
        mesa mesa-utils xorg-server xf86-video-ati xf86-input-libinput vulkan-radeon
        linux-firmware-radeon linux-firmware-amdgpu
    )
    printf '\n' >> "$PROFILE/packages.x86_64"
    local p
    for p in "${PKGS[@]}"; do
        if pacman -Si "$p" >/dev/null 2>&1; then
            echo "$p" >> "$PROFILE/packages.x86_64"
        else
            warn "package not found in the Arch repos, skipped: $p"
        fi
    done

    # Newer Plasma versions ship the X11 session in its own package. X11 is the safe
    # choice for an older Radeon, so use it whenever it exists.
    SESSION_FILE="plasma.desktop"      # Wayland session
    local owner=""
    owner="$(pacman -Fq usr/share/xsessions/plasmax11.desktop 2>/dev/null | head -n1 || true)"
    owner="${owner##*/}"
    if [ -n "$owner" ]; then
        echo "$owner" >> "$PROFILE/packages.x86_64"
        SESSION_FILE="plasmax11.desktop"
        log "X11 session available (package: $owner) - using it by default"
    else
        log "no X11 session exists in this Plasma version (Wayland only) - using the Wayland session"
    fi
    KVANTUM_AVAILABLE=0
    if pacman -Si kvantum >/dev/null 2>&1; then KVANTUM_AVAILABLE=1; fi

    # The full-screen "Application Dashboard" widget lives in kdeplasma-addons.
    LAUNCHER="org.kde.plasma.kickoff"
    if pacman -Si kdeplasma-addons >/dev/null 2>&1; then
        echo "kdeplasma-addons" >> "$PROFILE/packages.x86_64"
        LAUNCHER="org.kde.plasma.kickerdash"
        log "Using the full-screen Application Dashboard as the launcher"
    else
        warn "kdeplasma-addons not found - using the standard start menu instead"
    fi
}

# ---------------------------------------------------------------- themes
get_theme() {
    local name="$1" url="$2"
    if ! runuser -u builder -- env HOME="$H" git clone --depth 1 "$url" "$H/src/$name" \
            >"$LOGDIR/$name-clone.log" 2>&1; then
        warn "could not download $name from $url"
        return 0
    fi
    # TERM must be set: the WhiteSur GTK installer runs "setterm" for its spinner, and without a
    # terminal type (as in this build container) it stops silently right after its first message.
    if runuser -u builder -- env HOME="$H" TERM=xterm bash -c "cd '$H/src/$name' && bash ./install.sh" \
            </dev/null >"$LOGDIR/$name-install.log" 2>&1; then
        log "installed $name"
    else
        warn "the installer for $name reported a problem (last lines below)"
        tail -n 15 "$LOGDIR/$name-install.log" | sed 's/^/    /' | tee -a "$REPORT"
    fi
}

step_themes() {
    log "Installing WhiteSur themes"
    id builder >/dev/null 2>&1 || useradd -m builder
    rm -rf "$H/.local" "$H/.themes" "$H/.icons" "$H/.config" "$H/src"
    install -d -o builder -g builder "$H/src"

    get_theme WhiteSur-kde        https://github.com/vinceliuice/WhiteSur-kde
    get_theme WhiteSur-icon-theme https://github.com/vinceliuice/WhiteSur-icon-theme
    get_theme WhiteSur-gtk-theme  https://github.com/vinceliuice/WhiteSur-gtk-theme
    get_theme WhiteSur-cursors    https://github.com/vinceliuice/WhiteSur-cursors

    # Install system-wide inside the ISO (so nothing is copied into RAM at boot).
    mkdir -p "$AIR/usr/share/themes" "$AIR/usr/share/icons" "$AIR/usr/share/Kvantum"
    if [ -d "$H/.local/share" ]; then cp -a "$H/.local/share/." "$AIR/usr/share/"; fi
    if [ -d "$H/.themes" ];      then cp -a "$H/.themes/."      "$AIR/usr/share/themes/"; fi
    if [ -d "$H/.icons" ];       then cp -a "$H/.icons/."       "$AIR/usr/share/icons/"; fi
    if [ -d "$H/.config/Kvantum" ]; then
        cp -a "$H/.config/Kvantum/." "$AIR/usr/share/Kvantum/"
        rm -f "$AIR/usr/share/Kvantum/kvantum.kvconfig"
    fi

    # The WhiteSur widget style blurs a see-through background behind the WHOLE window, square
    # corners and the strip below the window included. That is the odd blur band at the bottom
    # of windows and the little blurry sharp corners at the top. Windows are solid instead
    # (menus and the top bar / dock keep their frosted look).
    local kv
    for kv in "$AIR"/usr/share/Kvantum/*/*.kvconfig; do
        [ -f "$kv" ] || continue
        sed -i -E 's/^(translucent_windows|blurring|blur_translucent)=.*/\1=false/' "$kv"
    done

    # The GTK theme gives GTK apps (Firefox, Mission Center, ...) the WhiteSur look and the
    # red/yellow/green window buttons. Without it they look like plain GNOME apps.
    if ! ls "$H"/.themes/WhiteSur-Light >/dev/null 2>&1; then
        warn "the WhiteSur GTK theme was not built - GTK apps will NOT have the traffic-light buttons"
    fi

    # Absolute links that point into the build user's home must point at /usr/share instead.
    local l t
    while IFS= read -r l; do
        t="$(readlink "$l")"
        case "$t" in
            "$H"/.local/share/*) ln -sfn "/usr/share/${t#"$H"/.local/share/}" "$l" ;;
            "$H"/.themes/*)      ln -sfn "/usr/share/themes/${t#"$H"/.themes/}" "$l" ;;
            "$H"/.icons/*)       ln -sfn "/usr/share/icons/${t#"$H"/.icons/}" "$l" ;;
        esac
    done < <(find "$AIR/usr/share" -type l 2>/dev/null)
    # Files copied from the builder user's home must belong to root so KDE treats them as system themes.
    chown -R root:root "$AIR/usr/share"
}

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
    CURSOR="$(pick "$S/icons" '^WhiteSur-cursors$' 'WhiteSur.*cursor' 'cursor')"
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

    # Screen scale: 120% on the first login (see the script for how it works).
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

# ---------------------------------------------------------------- Launchpad-style launcher
# The app grid that opens when you click the logo in the top bar. If the folder is missing, or
# USE_LAUNCHPAD is "no", the standard Application Dashboard stays.
step_launchpad() {
    if [ "$USE_LAUNCHPAD" != "yes" ]; then
        log "Launchpad launcher switched off - keeping $LAUNCHER"
        return 0
    fi
    local SRC="$REPO/launchpad/org.tackintosh.launchpad"
    if [ ! -d "$SRC" ]; then
        warn "launchpad folder not found - keeping $LAUNCHER as the launcher"
        return 0
    fi
    log "Adding the Launchpad-style launcher"
    local DST="$AIR/usr/share/plasma/plasmoids/org.tackintosh.launchpad"
    mkdir -p "$DST"
    cp -a "$SRC/." "$DST/"
    LAUNCHER="org.tackintosh.launchpad"
}

# ---------------------------------------------------------------- Dock divider
# A small visible separator for the app and file-utility sections of the dock.
step_dock_separator() {
    local SRC="$REPO/dockseparator/org.tackintosh.dockseparator"
    if [ ! -f "$SRC/metadata.json" ] || [ ! -f "$SRC/contents/ui/main.qml" ]; then
        warn "dock divider source is incomplete - skipping the custom divider"
        return 0
    fi
    log "Adding the tackintosh dock divider"
    local DST="$AIR/usr/share/plasma/plasmoids/org.tackintosh.dockseparator"
    mkdir -p "$DST"
    cp -a "$SRC/." "$DST/"
}

# ---------------------------------------------------------------- Finder dock entry
step_dock_finder() {
    local SRC="$REPO/dockfinder/org.tackintosh.dockfinder"
    if [ ! -f "$SRC/metadata.json" ] || [ ! -f "$SRC/contents/ui/main.qml" ]; then
        warn "Finder dock applet source is incomplete - skipping it"
        return 0
    fi
    log "Adding the unified Finder dock applet"
    local DST="$AIR/usr/share/plasma/plasmoids/org.tackintosh.dockfinder"
    mkdir -p "$DST"
    cp -a "$SRC/." "$DST/"
}

# ---------------------------------------------------------------- Control Center
# A small panel applet for Wi-Fi, Bluetooth, brightness and sound controls.
step_controlcenter() {
    local SRC="$REPO/controlcenter/org.tackintosh.controlcenter"
    if [ ! -d "$SRC" ]; then
        warn "Control Center source not found - skipping the panel applet"
        return 0
    fi
    log "Adding the tackintosh Control Center"
    local DST="$AIR/usr/share/plasma/plasmoids/org.tackintosh.controlcenter"
    mkdir -p "$DST"
    cp -a "$SRC/." "$DST/"
}

# ---------------------------------------------------------------- logo menu (power buttons)
# The tackintosh logo in the top-left corner opens a menu with Sleep / Restart / Shut Down /
# Lock Screen / Log Out, in the same place as the Apple menu. If the folder is missing, the
# logo keeps opening the launcher as before.
step_tackmenu() {
    TACKMENU=""
    local SRC="$REPO/tackmenu/org.tackintosh.tackmenu"
    if [ ! -d "$SRC" ]; then
        warn "tackmenu folder not found - the logo keeps opening the launcher (no power buttons)"
        return 0
    fi
    log "Adding the logo menu with the shut down and restart buttons"
    local DST="$AIR/usr/share/plasma/plasmoids/org.tackintosh.tackmenu"
    mkdir -p "$DST"
    cp -a "$SRC/." "$DST/"
    TACKMENU="org.tackintosh.tackmenu"
}

# ---------------------------------------------------------------- panels, login screen, services
step_desktop_and_services() {
    log "Installing panel layout, login screen and services"

    # System Settings > Appearance > Global Theme: only our own two themes are offered,
    # "tackintosh" (light) and "tackintosh Dark". Everything else is removed or hidden.
    local LFD="$AIR/usr/share/plasma/look-and-feel"
    mkdir -p "$LFD"
    find "$LFD" -mindepth 1 -maxdepth 1 ! -name 'org.tackintosh.*' -exec rm -rf {} + 2>/dev/null || true
    make_lookandfeel org.tackintosh.desktop      "tackintosh"      light
    make_lookandfeel org.tackintosh.desktop-dark "tackintosh Dark" dark

    # Belt and braces: the shell's own default layout follows the variant this ISO boots with.
    local BOOT_OPACITY="translucent"
    install -Dm644 "$ASSETS/layout.js" "$AIR/usr/share/plasma/shells/org.kde.plasma.desktop/contents/layout.js"
    sed -i -e "s|@LAUNCHER@|${LAUNCHER}|" -e "s|@TACKMENU@|${TACKMENU:-$LAUNCHER}|" -e "s|@PANEL_OPACITY@|${BOOT_OPACITY}|g" \
        "$AIR/usr/share/plasma/shells/org.kde.plasma.desktop/contents/layout.js"

    # Login screen
    mkdir -p "$AIR/etc/sddm.conf.d" "$AIR/usr/share/sddm/themes/breeze"
    cat > "$AIR/etc/sddm.conf.d/10-tackintosh.conf" <<EOF
[Autologin]
User=liveuser
Session=${SESSION_FILE}

[Theme]
Current=breeze
EOF
    cat > "$AIR/usr/share/sddm/themes/breeze/theme.conf.user" <<'EOF'
[General]
background=/usr/share/backgrounds/tackintosh/tackintosh.jpg
type=image
EOF

    # Live user + services
    install -Dm644 "$ASSETS/tackintosh-liveuser.service" "$AIR/etc/systemd/system/tackintosh-liveuser.service"
    install -Dm644 "$ASSETS/tackintosh-create-liveuser.sh" "$AIR/usr/local/bin/tackintosh-create-liveuser"

    local SYS="$AIR/etc/systemd/system"
    mkdir -p "$SYS/multi-user.target.wants" "$SYS/bluetooth.target.wants"
    # releng uses systemd-networkd + iwd; the desktop uses NetworkManager instead.
    find "$SYS" -maxdepth 2 \( -name 'systemd-networkd*' -o -name 'iwd.service' \) -exec rm -rf {} + 2>/dev/null || true
    ln -sfn /etc/systemd/system/tackintosh-liveuser.service "$SYS/multi-user.target.wants/tackintosh-liveuser.service"
    ln -sfn /usr/lib/systemd/system/NetworkManager.service  "$SYS/multi-user.target.wants/NetworkManager.service"
    ln -sfn /usr/lib/systemd/system/bluetooth.service       "$SYS/bluetooth.target.wants/bluetooth.service"
    ln -sfn /usr/lib/systemd/system/sddm.service            "$SYS/display-manager.service"
    ln -sfn /usr/lib/systemd/system/graphical.target        "$SYS/default.target"
}

# ---------------------------------------------------------------- installer (Calamares)
# Adds the task manager (Mission Center) if it was built; Ctrl+Shift+Esc opens it, like on Windows.
step_taskmanager() {
    local LOCAL_REPO="$REPO/build/localrepo"
    if ! ls "$LOCAL_REPO"/mission-center-*.pkg.tar.* >/dev/null 2>&1; then
        warn "Mission Center was not built - the ISO has no Windows-style task manager"
        return 0
    fi
    log "Adding the task manager (Mission Center)"
    if ! grep -q '^\[tackintosh-local\]' "$PROFILE/pacman.conf"; then
        printf '\n[tackintosh-local]\nSigLevel = Optional TrustAll\nServer = file://%s\n' "$LOCAL_REPO" >> "$PROFILE/pacman.conf"
    fi
    printf 'mission-center\n' >> "$PROFILE/packages.x86_64"
    mkdir -p "$AIR/etc/skel/.config"
    printf '\n[services][io.missioncenter.MissionCenter.desktop]\n_launch=Ctrl+Shift+Esc\n' \
        >> "$AIR/etc/skel/.config/kglobalshortcutsrc"
}

# Adds the graphical installer so the ISO can install tackintosh to a disk, not just run live.
# If the installer package could not be built, the ISO is still built as a live-only image.
step_installer() {
    local LOCAL_REPO="$REPO/build/localrepo"
    if ! ls "$LOCAL_REPO"/calamares-*.pkg.tar.* >/dev/null 2>&1; then
        warn "The installer (Calamares) was not built - this ISO is live-only and cannot install to a disk"
        return 0
    fi
    log "Adding the installer (Calamares)"

    # The package comes from a small local repository (unsigned, local only).
    cat >> "$PROFILE/pacman.conf" <<EOF

[tackintosh-local]
SigLevel = Optional TrustAll
Server = file://$LOCAL_REPO
EOF
    printf 'calamares\n' >> "$PROFILE/packages.x86_64"
    # os-prober lets the bootloader list other systems (for example Windows).
    if pacman -Si os-prober >/dev/null 2>&1; then printf 'os-prober\n' >> "$PROFILE/packages.x86_64"; fi

    # Installer settings and branding live in our own folder; the launcher copies them over
    # Calamares' example files when it starts (the package owns /etc/calamares).
    local D="$AIR/usr/share/tackintosh/calamares"
    mkdir -p "$D"
    cp -a "$REPO/installer/calamares/." "$D/"
    install -Dm644 "$ASSETS/tackintosh-logo.svg" "$D/branding/tackintosh/logo.svg"
    local IMC; if command -v magick >/dev/null 2>&1; then IMC=(magick); else IMC=(convert); fi
    "${IMC[@]}" "$ASSETS/tackintosh.jpg" -resize '1000x' -quality 85 "$D/branding/tackintosh/welcome.jpg" \
        || warn "could not make the installer welcome picture"

    install -Dm755 "$REPO/installer/tackintosh-installer"         "$AIR/usr/local/bin/tackintosh-installer"
    install -Dm755 "$REPO/installer/tackintosh-post-install.sh"   "$AIR/usr/local/bin/tackintosh-post-install"
    install -Dm755 "$REPO/installer/tackintosh-firstboot.sh"      "$AIR/usr/local/bin/tackintosh-firstboot"
    install -Dm644 "$REPO/installer/tackintosh-firstboot.service" "$AIR/etc/systemd/system/tackintosh-firstboot.service"
    install -Dm644 "$REPO/installer/tackintosh-installer.desktop" "$AIR/usr/share/applications/tackintosh-installer.desktop"
}

# mkarchiso copies airootfs without keeping file modes: everything ends up 644 unless it is
# listed in profiledef.sh. That is why the installer said "missing executable permissions".
step_permissions() {
    log "Setting executable permissions"
    local f n=0
    for f in "$AIR"/usr/local/bin/*; do
        [ -f "$f" ] || continue
        printf 'file_permissions+=(["/usr/local/bin/%s"]="0:0:755")\n' "$(basename "$f")" >> "$PROFILE/profiledef.sh"
        n=$((n + 1))
    done
    log "$n programs in /usr/local/bin are marked executable"
}

main() {
    PROFILE="${1:?usage: prepare.sh <profile-dir>}"
    AIR="$PROFILE/airootfs"
    mkdir -p "$LOGDIR" "$(dirname "$REPORT")" "$AIR"
    SESSION_FILE="plasma.desktop"
    KVANTUM_AVAILABLE=1
    LAUNCHER="org.kde.plasma.kickoff"
    LNF_ID="org.tackintosh.desktop"
    step_branding
    step_packages
    step_stock_themes
    step_launchpad
    step_dock_separator
    step_dock_finder
    step_controlcenter
    step_tackmenu
    step_themes
    step_prune_themes
    step_config
    step_desktop_and_services
    step_installer
    step_taskmanager
    step_gtk4
    step_permissions
    log "Profile ready"
}

if [ "${BASH_SOURCE[0]}" = "$0" ]; then
    main "$@"
fi
