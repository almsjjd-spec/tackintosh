#!/usr/bin/env bash
# Runs once, in the background, on the first boot of an installed tackintosh.
FLAG=/var/lib/tackintosh/firstboot-done
[ -e "$FLAG" ] && exit 0

# Package signing keys (needed before pacman can install anything).
if [ ! -s /etc/pacman.d/gnupg/trustdb.gpg ]; then
    pacman-key --init >/dev/null 2>&1
    pacman-key --populate archlinux >/dev/null 2>&1
fi

# The key tackintosh's own update packages are signed with. With it trusted, the update
# repository is set to accept only signed packages.
if [ -s /usr/share/pacman/keyrings/tackintosh.gpg ]; then
    pacman-key --populate tackintosh >/dev/null 2>&1 || true
    if [ -x /usr/lib/tackintosh-update/repo-setup ]; then
        /usr/lib/tackintosh-update/repo-setup >/dev/null 2>&1 || true
    fi
fi

# Choose fast download servers. Needs internet; without it the default list stays.
for _ in $(seq 1 20); do
    ping -c1 -W1 archlinux.org >/dev/null 2>&1 && break
    sleep 2
done
if command -v reflector >/dev/null 2>&1; then
    if timeout 180 reflector --latest 20 --protocol https --sort rate --save /etc/pacman.d/mirrorlist.new >/dev/null 2>&1 \
       && [ -s /etc/pacman.d/mirrorlist.new ]; then
        mv -f /etc/pacman.d/mirrorlist.new /etc/pacman.d/mirrorlist
    else
        rm -f /etc/pacman.d/mirrorlist.new
    fi
fi

mkdir -p /var/lib/tackintosh
touch "$FLAG"
