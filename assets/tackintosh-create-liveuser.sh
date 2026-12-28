#!/usr/bin/env bash
# Runs once per boot, before the login screen starts.
# Generates the English locale and creates the passwordless "liveuser".
set -u

if ! locale -a 2>/dev/null | grep -qiE '^en_US\.utf-?8$'; then
    locale-gen >/dev/null 2>&1 || true
fi

if ! id liveuser >/dev/null 2>&1; then
    groups=""
    for g in wheel audio video storage optical input lp scanner; do
        if getent group "$g" >/dev/null 2>&1; then
            groups="${groups:+$groups,}$g"
        fi
    done
    if [ -n "$groups" ]; then
        useradd -m -s /bin/bash -G "$groups" liveuser
    else
        useradd -m -s /bin/bash liveuser
    fi
    passwd -d liveuser >/dev/null 2>&1 || true
fi

# Live session only: let the live user use sudo without a password.
install -d -m 750 /etc/sudoers.d
printf '%%wheel ALL=(ALL:ALL) NOPASSWD: ALL\n' > /etc/sudoers.d/10-tackintosh-live
chmod 440 /etc/sudoers.d/10-tackintosh-live

# Live session only: put an "Install tackintosh" icon on the desktop.
# Plasma only lets you open a launcher from the Desktop folder if it is trusted: it must be
# executable, owned by you, and start with the "xdg-open" line. Without that you get a
# permission error when you click it, so all of it is set here.
if [ -f /usr/share/applications/tackintosh-installer.desktop ] && id liveuser >/dev/null 2>&1; then
    install -d -o liveuser -g liveuser /home/liveuser/Desktop
    ICON=/home/liveuser/Desktop/tackintosh-installer.desktop
    {
        printf '#!/usr/bin/env xdg-open\n'
        cat /usr/share/applications/tackintosh-installer.desktop
    } > "$ICON"
    chown liveuser:liveuser "$ICON"
    chmod 755 "$ICON"
    if command -v gio >/dev/null 2>&1; then
        runuser -u liveuser -- gio set "$ICON" metadata::trusted true >/dev/null 2>&1 || true
    fi
fi
