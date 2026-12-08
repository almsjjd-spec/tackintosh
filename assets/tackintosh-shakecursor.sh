#!/usr/bin/env bash
# Makes the big "shake to find the cursor" pointer go back to normal after 1 second instead
# of 2. KWin has no setting for this: the 2000 ms is a number inside KWin's own program code
# (the Shake Cursor effect is built into KWin, it is not a separate plugin file).
#
# KWin's source has exactly one "QTimer::start(2000)", the one of this effect. So this looks
# for the machine instruction that loads 2000 right before a call (or jump) to QTimer::start(int)
# and changes the 2000 into 1000. It only changes a file if it finds exactly one such spot, so
# it can never damage KWin. A pacman hook runs it again after KWin updates.
export LC_ALL=C
MARK=/usr/share/tackintosh/shakecursor.patched
NEW_MS=${NEW_MS:-1000}

# Files that could hold the effect: everything the kwin package installed that is a program or library.
files=""
if command -v pacman >/dev/null 2>&1; then
    files="$(pacman -Ql kwin 2>/dev/null | awk '{print $2}' | grep -E '(/usr/bin/[^/]+|\.so[^/]*)$' || true)"
fi
[ -z "$files" ] && files="$(ls /usr/lib/libkwin*.so* /usr/bin/kwin_* 2>/dev/null || true)"

if ! command -v objdump >/dev/null 2>&1 || ! command -v readelf >/dev/null 2>&1; then
    echo "[tackintosh] WARNING: objdump/readelf missing - pointer timing unchanged"
    exit 0
fi

hits=0
hitfile=""
hitoff=""
already=0
for f in $files; do
    [ -f "$f" ] && [ ! -L "$f" ] || continue
    head -c 4 "$f" 2>/dev/null | grep -q 'ELF' || continue
    # cheap pre-check: "mov esi, 2000" (be d0 07 00 00) must exist in the file
    if ! grep -qUaP '\xbe\xd0\x07\x00\x00' "$f"; then
        continue
    fi
    # addresses of "mov $0x7d0,%esi" that lead (within 4 instructions) into QTimer::start(int)
    addrs="$(objdump -d -C -w --insn-width=16 "$f" 2>/dev/null | awk '
        /mov +\$0x7d0,%esi/ { split($1, a, ":"); cand = a[1]; age = 0; next }
        cand != "" { age++ }
        cand != "" && /(call|jmp).*QTimer::start\(int\)/ { if (age <= 4) print cand; cand = ""; next }
        age > 4 { cand = "" }
    ' | sort -u)"
    [ -z "$addrs" ] && continue
    n="$(printf '%s\n' "$addrs" | grep -c .)"
    if [ "$n" -ne 1 ]; then
        echo "[tackintosh] WARNING: found $n possible spots in $f - pointer timing unchanged"
        continue
    fi
    # virtual address -> offset inside the file (from the program headers)
    va=$((16#$addrs))
    off=""
    while read -r kind o v _ fsz _; do
        [ "$kind" = "LOAD" ] || continue
        if [ "$va" -ge $((v)) ] && [ "$va" -lt $((v + fsz)) ]; then
            off=$((o + va - v))
            break
        fi
    done < <(readelf -lW "$f" 2>/dev/null)
    [ -n "$off" ] || continue
    hits=$((hits + 1)); hitfile="$f"; hitoff="$off"
done

if [ "$hits" -eq 0 ]; then
    if [ -e "$MARK" ]; then exit 0; fi   # already done on an earlier run
    echo "[tackintosh] WARNING: shake cursor timer not found in KWin - pointer timing unchanged"
    exit 0
fi
if [ "$hits" -ne 1 ]; then
    echo "[tackintosh] WARNING: found the timer in $hits files - pointer timing unchanged"
    exit 0
fi

lo=$(printf '\\x%02x' $((NEW_MS & 255)))
hi=$(printf '\\x%02x' $(((NEW_MS >> 8) & 255)))
printf "$lo$hi" | dd of="$hitfile" bs=1 seek=$((hitoff + 1)) conv=notrunc status=none || {
    echo "[tackintosh] WARNING: could not write to $hitfile - pointer timing unchanged"; exit 0; }
# check the result: the instruction must now load the new number
want="$(printf 'be %02x %02x 00 00' $((NEW_MS & 255)) $(((NEW_MS >> 8) & 255)))"
got="$(dd if="$hitfile" bs=1 skip=$hitoff count=5 status=none | od -An -tx1 | tr -s ' ' | sed 's/^ //; s/ $//')"
if [ "$got" = "$want" ]; then
    mkdir -p "$(dirname "$MARK")" && touch "$MARK"
    echo "[tackintosh] shake cursor: big pointer now lasts $((2000 - NEW_MS)) ms shorter (patched $hitfile)"
else
    echo "[tackintosh] WARNING: shake cursor patch check failed in $hitfile (got: $got)"
fi
exit 0
