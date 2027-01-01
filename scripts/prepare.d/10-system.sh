# shellcheck shell=bash
# Part of scripts/prepare.sh, which sources this file.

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
    install -Dm644 "$ASSETS/tackintosh-finder.svg" "$AIR/usr/share/icons/hicolor/scalable/apps/tackintosh-finder.svg"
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

    # Start a continuous diagnostic log automatically in the live ISO session.
    install -Dm755 "$ASSETS/tackintosh-iso-test-log" "$AIR/usr/local/bin/tackintosh-iso-test-log"
    install -Dm644 "$ASSETS/tackintosh-iso-test-log.service" "$AIR/usr/lib/systemd/system/tackintosh-iso-test-log.service"
    mkdir -p "$AIR/etc/systemd/system/multi-user.target.wants"
    ln -sfn /usr/lib/systemd/system/tackintosh-iso-test-log.service \
        "$AIR/etc/systemd/system/multi-user.target.wants/tackintosh-iso-test-log.service"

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

    # Load after Arch's generic font aliases so Inter wins for sans-serif and system-ui.
    # The 99 prefix is intentional: earlier 60/66 aliases otherwise put Noto Sans first.
    mkdir -p "$AIR/etc/fonts/conf.d"
    cat > "$AIR/etc/fonts/conf.d/99-tackintosh-inter.conf" <<'EOF'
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
    # Rescue-disk tools from Arch's live profile that a desktop does not need.
    sed -i -E '/^(vim|lftp|nvtop|stoken)$/d' "$PROFILE/packages.x86_64"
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
