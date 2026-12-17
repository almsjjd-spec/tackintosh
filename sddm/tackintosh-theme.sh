#!/usr/bin/env bash
set -euo pipefail
config=/etc/sddm.conf.d/10-tackintosh.conf
theme=/usr/share/sddm/themes/tackintosh
[ -d "$theme" ] || exit 0
[ -f "$config" ] || exit 0
# Only migrate the theme tackintosh itself previously selected. Respect user choices.
if grep -Eq '^Current=breeze$' "$config"; then
    sed -i 's/^Current=breeze$/Current=tackintosh/' "$config"
fi
