# tackintosh login animation

The custom SDDM theme is installed at `/usr/share/sddm/themes/tackintosh`.

The theme uses a short intro animation: a centered logo and progress line appear first; the line fills; the logo moves above the credential area while the credential controls and system actions enter. The progress line is an SDDM theme intro, **not** the Linux boot progress indicator.

Plymouth and SDDM are separate processes. This implementation does not claim a frame-perfect handoff from Plymouth. A future Plymouth theme can be designed to end on a composition matching the SDDM intro, but the actual transition must be tested on real hardware because display-manager startup timing varies.

To test the theme manually:

1. Install the updated `tackintosh-desktop` package.
2. Set `Current=tackintosh` under `[Theme]` in `/etc/sddm.conf.d/10-tackintosh.conf`.
3. Restart SDDM from a text console or reboot (this ends the current graphical session).
4. Check login, failed-password feedback, session selection, switch-user behavior, sleep, restart and shutdown controls.

Keep a working TTY/recovery route available when testing display-manager themes.
