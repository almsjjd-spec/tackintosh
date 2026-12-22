# shellcheck shell=bash
# Part of scripts/prepare.sh, which sources this file.

# ---------------------------------------------------------------- themes
get_theme() {
    local name="$1" url="$2" commit="$3"
    if ! runuser -u builder -- env HOME="$H" bash -c 'git init -q "$1" && git -C "$1" fetch -q --depth 1 "$2" "$3" && git -C "$1" checkout -q FETCH_HEAD' _ \
            "$H/src/$name" "$url" "$commit" >"$LOGDIR/$name-clone.log" 2>&1; then
        warn "could not download $name ($commit) from $url"
        return 1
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

    get_theme WhiteSur-kde        https://github.com/vinceliuice/WhiteSur-kde "$WHITESUR_KDE_COMMIT"
    get_theme WhiteSur-icon-theme https://github.com/vinceliuice/WhiteSur-icon-theme "$WHITESUR_ICON_THEME_COMMIT"
    get_theme WhiteSur-gtk-theme  https://github.com/vinceliuice/WhiteSur-gtk-theme "$WHITESUR_GTK_THEME_COMMIT"
    get_theme WhiteSur-cursors    https://github.com/vinceliuice/WhiteSur-cursors "$WHITESUR_CURSORS_COMMIT"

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
