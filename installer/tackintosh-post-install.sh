#!/usr/bin/env bash
# Runs INSIDE the freshly installed system (the installer calls it in a chroot).
#   prepare : the system was just copied from the live image. Remove everything that only
#             belongs to the live session and put back what a normal boot needs.
#   finish  : after the bootloader is installed. Lock root, remove the installer itself.
set -u
log() { echo "[tackintosh-post-install] $*"; }

prepare() {
    # --- Boot files. The live image has an empty /boot and a live-only initramfs setup.
    rm -f /etc/mkinitcpio.conf.d/archiso.conf
    cat > /etc/mkinitcpio.d/linux.preset <<'PRESET'
# mkinitcpio preset file for the 'linux' package
ALL_config="/etc/mkinitcpio.conf"
ALL_kver="/boot/vmlinuz-linux"

PRESETS=('default' 'fallback')

default_image="/boot/initramfs-linux.img"

fallback_image="/boot/initramfs-linux-fallback.img"
fallback_options="-S autodetect"
PRESET
    install -d /boot
    local d
    for d in /usr/lib/modules/*/; do
        if [ -f "${d}vmlinuz" ] && [ "$(cat "${d}pkgbase" 2>/dev/null)" = "linux" ]; then
            install -Dm644 "${d}vmlinuz" /boot/vmlinuz-linux
        fi
    done
    if [ ! -f /boot/vmlinuz-linux ]; then
        d="$(ls -1d /usr/lib/modules/*/vmlinuz 2>/dev/null | head -n1)"
        [ -n "$d" ] && install -Dm644 "$d" /boot/vmlinuz-linux
    fi
    if [ ! -f /boot/vmlinuz-linux ]; then
        log "ERROR: could not find the kernel, the system would not boot"
        exit 1
    fi

    # --- Login screen: no more automatic login as the live user.
    mkdir -p /etc/sddm.conf.d
    cat > /etc/sddm.conf.d/10-tackintosh.conf <<'SDDM'
[Theme]
Current=tackintosh-login
SDDM

    # --- Live user and live-only services.
    rm -f /etc/systemd/system/tackintosh-liveuser.service \
          /etc/systemd/system/multi-user.target.wants/tackintosh-liveuser.service \
          /usr/local/bin/tackintosh-create-liveuser \
          /etc/sudoers.d/10-tackintosh-live
    rm -f /etc/systemd/system/getty@tty1.service.d/autologin.conf
    rmdir /etc/systemd/system/getty@tty1.service.d 2>/dev/null || true
    rm -f /root/.zlogin /root/.automated_script.sh /etc/motd
    rm -f /etc/ssh/sshd_config.d/10-archiso.conf \
          /etc/systemd/system/multi-user.target.wants/sshd.service
    rm -f /etc/systemd/system/choose-mirror.service \
          /etc/systemd/system/livecd-talk.service \
          /etc/systemd/system/livecd-alsa-unmuter.service \
          /etc/systemd/system/pacman-init.service \
          /etc/systemd/system/etc-pacman.d-gnupg.mount \
          /etc/systemd/system/multi-user.target.wants/choose-mirror.service \
          /etc/systemd/system/multi-user.target.wants/livecd-talk.service \
          /etc/systemd/system/multi-user.target.wants/pacman-init.service \
          /etc/systemd/system/sound.target.wants/livecd-alsa-unmuter.service
    rm -rf /etc/systemd/system/cloud-init.target.wants
    rm -f /etc/systemd/system/multi-user.target.wants/hv_*.service
    rm -f /usr/local/bin/choose-mirror /usr/local/bin/Installation_guide /usr/local/bin/livecd-sound
    rm -rf /usr/local/share/livecd-sound

    # --- Live-only system settings (logs kept on disk, suspend allowed, normal disk handling).
    rm -f /etc/systemd/journald.conf.d/volatile-storage.conf \
          /etc/systemd/logind.conf.d/do-not-suspend.conf \
          /etc/systemd/system-generators/systemd-gpt-auto-generator \
          /etc/systemd/resolved.conf.d/archiso.conf \
          /etc/systemd/network/20-ethernet.network \
          /etc/systemd/network/20-wlan.network \
          /etc/systemd/network/20-wwan.network

    # --- First boot: set up the package keyring and pick fast download servers.
    install -d /var/lib/tackintosh
    systemctl enable tackintosh-firstboot.service >/dev/null 2>&1 \
        || ln -sfn /etc/systemd/system/tackintosh-firstboot.service \
                   /etc/systemd/system/multi-user.target.wants/tackintosh-firstboot.service
    # --- Keep tackintosh first in the UEFI boot list (some HP/Lenovo/Dell firmware and
    #     Windows updates put Windows Boot Manager back in front).
    systemctl enable tackintosh-bootorder.service >/dev/null 2>&1 \
        || ln -sfn /usr/lib/systemd/system/tackintosh-bootorder.service \
                   /etc/systemd/system/multi-user.target.wants/tackintosh-bootorder.service
    log "live-session leftovers removed"
}

finish() {
    # The root account has an empty password in the live image: lock it. The first user
    # you created has administrator rights (sudo).
    passwd -l root >/dev/null 2>&1 || true
    chsh -s /bin/bash root >/dev/null 2>&1 || true

    # The bootloader was just installed: make sure its entry exists and is first.
    TACK_BOOTORDER_NOW=1 /usr/lib/tackintosh-bootorder/bootorder || true

    # The installer is not needed on the installed system.
    pacman -Rdd --noconfirm calamares >/dev/null 2>&1 || true
    rm -rf /etc/calamares /usr/share/tackintosh/calamares \
           /usr/local/bin/tackintosh-installer \
           /usr/share/applications/tackintosh-installer.desktop
    rmdir /usr/share/tackintosh 2>/dev/null || true
    log "finished"
    rm -f /usr/local/bin/tackintosh-post-install
}

case "${1:-}" in
    prepare) prepare ;;
    finish)  finish ;;
    *) echo "usage: $0 prepare|finish" >&2; exit 2 ;;
esac
