#!/usr/bin/env bash
# Makes the big "shake to find the cursor" pointer go back to normal after 1 second instead
# of 2. KWin has no setting for this, so the number is changed inside its shake cursor plugin
# (the 2000 ms timer becomes 1000 ms). It only changes the file if it finds exactly one spot
# to change, so it can never damage the plugin. A pacman hook runs it again after KWin updates.
export LC_ALL=C
MARK=/usr/share/tackintosh/shakecursor.patched

f=$(find /usr/lib/qt6/plugins/kwin /usr/lib64/qt6/plugins/kwin -name 'shakecursor*.so' 2>/dev/null | head -n 1)
if [ -z "$f" ]; then
    echo "[tackintosh] WARNING: shake cursor plugin not found - pointer timing unchanged"
    exit 0
fi

# "mov esi, 2000" (be d0 07 00 00)  ->  "mov esi, 1000" (be e8 03 00 00)
offsets=$(grep -obUaP '\xbe\xd0\x07\x00\x00' "$f" | cut -d: -f1)
count=$(printf '%s\n' "$offsets" | grep -c .)
if [ "$count" -eq 0 ]; then
    if grep -qUaP '\xbe\xe8\x03\x00\x00' "$f" && [ -e "$MARK" ]; then
        exit 0   # already done
    fi
    echo "[tackintosh] WARNING: shake cursor timer not found in $f - pointer timing unchanged"
    rm -f "$MARK"
    exit 0
fi
if [ "$count" -ne 1 ]; then
    echo "[tackintosh] WARNING: found $count possible spots in $f - pointer timing unchanged"
    rm -f "$MARK"
    exit 0
fi

off=$(printf '%s' "$offsets" | head -n 1)
printf '\xe8\x03' | dd of="$f" bs=1 seek=$((off + 1)) conv=notrunc status=none \
    && mkdir -p "$(dirname "$MARK")" && touch "$MARK" \
    && echo "[tackintosh] shake cursor: big pointer now lasts 1 second shorter"
exit 0
