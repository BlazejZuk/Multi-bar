#!/bin/bash
# After some seconds without input RustyBar looks around less often. Windows still have to show at once. Same setup as run.sh.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh; rm -f "$CFG"/log.txt; echo seen=1 > "$CFG/settings.txt"
bar() { w taskkill /f /im RustyBar.exe >/dev/null; { echo 'rustybar design 1'; printf '%s\n' "$@"; } > "$CFG/design.txt"; (w RustyBar.exe --quiet >/dev/null &); sleep 2; }
strip() { shot $PFX/calm.png; convert $PFX/calm.png -crop 2560x46+0+754 -depth 8 rgb:- | md5sum; }
p move 900 300; bar labels=0 right= ; sleep 7; empty=$(strip)
(w 'C:\t\left.exe' Quiet 200 100 >/dev/null &); sleep 2; one=$(strip); check "a new window shows without anybody touching the PC" "$([ "$one" != "$empty" ] && echo yes)" yes
sleep 6; w taskkill /f /im left.exe >/dev/null; sleep 1; check "and leaves the bar when it closes" "$(strip)" "$empty"
bar labels=0 autoHide=1 hideWhen=0 hideDelay=200; sleep 7; check "a bar that hides is away" "$(bars)" 0
p move 900 799; sleep .7; check "and comes back at the edge right away" "$(bars)" 1
mkdir -p $PFX/drive_c/o; r=$(w test/looks.exe rim 'C:\o' | tail -1 | tr -dc '0-9 '); set -- $r; check "the light along the edge is the same, drawn only where it moves" "$1" "${2:-none}"; rm -f $PFX/drive_c/o/rim.raw; finish
