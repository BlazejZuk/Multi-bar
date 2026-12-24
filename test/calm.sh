#!/bin/bash
# After some seconds without input Multi-bar looks around less often. Windows still have to show at once. Same setup as run.sh.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh; rm -f "$CFG"/log.txt; echo seen=1 > "$CFG/settings.txt"
bar() { w taskkill /f /im MultiBar.exe >/dev/null; { echo 'multi-bar design 1'; printf '%s\n' "$@"; } > "$CFG/design.txt"; (w MultiBar.exe --quiet >/dev/null &); sleep 2; }
strip() { shot $PFX/calm.png; convert $PFX/calm.png -crop 2560x46+0+754 -depth 8 rgb:- | md5sum; }
p move 900 300; bar labels=0 right= ; sleep 7; empty=$(strip)
(w 'C:\t\left.exe' Quiet 200 100 >/dev/null &); sleep 2; one=$(strip); check "a new window shows without anybody touching the PC" "$([ "$one" != "$empty" ] && echo yes)" yes
sleep 6; w taskkill /f /im left.exe >/dev/null; sleep 1; check "and leaves the bar when it closes" "$(strip)" "$empty"
bar labels=0 autoHide=1 hideWhen=0 hideDelay=200; sleep 7; check "a bar that hides is away" "$(bars)" 0
p move 900 799; sleep .7; check "and comes back at the edge right away" "$(bars)" 1; finish
