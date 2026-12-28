#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"; OUT="${1:?output directory}"
command -v rsvg-convert >/dev/null; command -v xcursorgen >/dev/null
mkdir -p "$OUT/cursors"; T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
for f in "$ROOT"/svg/*.svg; do
 n="$(basename "$f" .svg)"; c="$T/$n.conf"; : > "$c"
 for s in 24 32 48 64 96; do
  rsvg-convert -w "$s" -h "$s" "$f" -o "$T/$n-$s.png"
  case "$n" in left_ptr|progress) x=17;y=9;; hand|grab) x=28;y=48;; ibeam) x=48;y=48;; *) x=48;y=48;; esac
  x=$((x*s/96)); y=$((y*s/96)); echo "$T/$n-$s.png $s $x $y" >> "$c"
 done
 xcursorgen "$c" "$OUT/cursors/$n"
done
cat > "$OUT/index.theme" <<'EOF'
[Icon Theme]
Name=tackintosh Cursors
Comment=Original vector cursor artwork
Inherits=Adwaita
EOF
cd "$OUT/cursors"
for p in default:left_ptr arrow:left_ptr top_left_arrow:left_ptr pointer:hand hand1:hand hand2:hand text:ibeam xterm:ibeam cross:crosshair crosshair:crosshair watch:wait wait:wait left_ptr_watch:progress progress:progress move:move fleur:move ew-resize:size_hor h-resize:size_hor col-resize:size_hor ns-resize:size_ver v-resize:size_ver row-resize:size_ver nwse-resize:size_fdiag se-resize:size_fdiag nesw-resize:size_bdiag sw-resize:size_bdiag not-allowed:not_allowed crossed_circle:not_allowed copy:copy dnd-copy:copy help:help question_arrow:help grab:grab openhand:grab grabbing:grabbing closedhand:grabbing zoom-in:zoom_in zoom-out:zoom_out; do
 a="${p%%:*}"; b="${p#*:}"; ln -sfn "$b" "$a"
done
