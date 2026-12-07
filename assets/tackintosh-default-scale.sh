#!/usr/bin/env bash
# Sets the screen scale to 120% the first time a user logs in. After that it never touches
# the scale again, so anything you change in Display Configuration stays as you set it.
SCALE=1.2
MARK="${XDG_STATE_HOME:-$HOME/.local/state}/tackintosh/default-scale-done"

[ -e "$MARK" ] && exit 0
command -v kscreen-doctor >/dev/null 2>&1 || exit 0

# The screens can take a few seconds to show up after login.
outputs=""
for _ in $(seq 1 30); do
    outputs=$(kscreen-doctor -o 2>/dev/null | sed -r 's/\x1b\[[0-9;]*m//g' \
        | awk '$1=="Output:" {print $3}')
    [ -n "$outputs" ] && break
    sleep 1
done
[ -z "$outputs" ] && exit 0

args=()
for o in $outputs; do
    args+=("output.${o}.scale.${SCALE}")
done
kscreen-doctor "${args[@]}" >/dev/null 2>&1 || exit 0

mkdir -p "$(dirname "$MARK")"
touch "$MARK"
