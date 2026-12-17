# Login animation

The custom Qt 6 SDDM theme lives in `sddm/tackintosh-login` and is copied into
`/usr/share/sddm/themes/tackintosh-login` by `scripts/prepare.sh`. The installed-system
post-install step selects it, and the desktop package migrates only the exact old
`[Theme]\nCurrent=breeze` configuration written by earlier tackintosh installers. Other SDDM
configuration is left alone.

The theme has a short entrance sequence: the tackintosh logo moves upward and scales down,
the boot-style line contracts, and the username/password controls and system controls appear.
It uses the existing system background and logo and does not fetch anything from the network.

## Important boundary

This is the SDDM greeter animation. It does **not** read Linux boot progress. Plymouth is not
currently installed or configured by tackintosh, and Plymouth and SDDM are separate processes.
A future Plymouth theme can be designed to end on a frame that visually matches the SDDM
intro, but a genuinely continuous hand-off needs separate bootloader, initramfs and real-machine
testing. Do not describe the SDDM intro as a live boot-progress transition until that work exists.

## Testing

Preview without changing the active display manager:

```sh
sddm-greeter-qt6 --test-mode --theme /usr/share/sddm/themes/tackintosh-login
```

Then test on a disposable VM before using it as the only login theme. Verify password login,
keyboard focus, user/session selection, shutdown/restart/suspend availability, multiple
resolutions, and recovery by switching back to Breeze if the greeter fails to load.
