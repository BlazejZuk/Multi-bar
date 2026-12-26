#!/bin/bash
# A design or a setting chosen for all monitors also counts for a monitor that has a design of its own. Same setup as run.sh.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh
at() { p click $((1295+$1)) $((38+$2)); sleep ${3:-.6}; }   # in the window; it opens on the right monitor
file() { tr -d '\r' < "$CFG/design.txt" 2>/dev/null | grep -c "^$1"; }
colour() { env DISPLAY=$DISPLAY import -window root -crop 1x1+$1+797 -depth 8 txt:- | grep -o '#[0-9A-F]\{6\}' | head -1; }
other() { [ "$(colour $1)" != "$2" ] && echo other || echo same; }
begin() { # what the right monitor has of its own, and how the window opens
w taskkill /f /im RustyBar.exe >/dev/null; quit; rm -f "$CFG"/{design,preview}.txt
{ printf 'rustybar design 1\nlabels=0\n'; monitor 1 | sed 's/^monitor=/monitor: /'; printf 'rustybar design 1\nlabels=0\nmode=1\nback=#FFFF0000\n'; printf "$1"; } > "$CFG/design.txt"
p move 1900 420; (w RustyBar.exe --quiet >/dev/null &); sleep 2.5; (w RustyBar.exe $2 >/dev/null &); sleep 2.5; }
rm -f "$CFG"/{rules,monitors,log,language}.txt
{ echo labels=0; echo seen=1; for n in 0 1; do monitor $n; printf 'pin=Left\t%sleft.exe\t\t\tC:\\t\n' "$B"; done; } > "$CFG/settings.txt"
# in the designer
begin '' --design; check "the right monitor has its own design" "$(colour 1920) $(other 640 '#FF0000')" "#FF0000 other"
at 1000 580 1; shot $PFX/e_pick.png; at 1047 72 1.5; check "a preview for all monitors shows on both" "$(other 1920 '#FF0000') $(file monitor:)" "other 1"
at 1163 72 1.5; shot $PFX/e_saved.png; check "a design for all monitors is on both" "$(other 1920 '#FF0000') $(file monitor:) $(file show=11)" "other 0 1"
at 345 72 1; at 1163 72 1.5; check "undo brings its own back" "$(colour 1920) $(file monitor:)" "#FF0000 1"
# from the page Monitors, where it counts at once
at 125 22 1; shot $PFX/e_monitors.png; at 765 487 1.5; check "the same from the page Monitors" "$(other 1920 '#FF0000') $(file monitor:)" "other 0"
at 345 72 1.5; check "undo there as well" "$(colour 1920) $(file monitor:)" "#FF0000 1"
# a single setting; and what clicks do stays when the look changes
begin 'volumeStep=2\nclick=1\n' --settings; at 290 22; at 1075 211 1; shot $PFX/e_step.png; check "a setting for all monitors counts for both, the look stays" "$(file volumeStep=1) $(file volumeStep=2) $(colour 1920)" "2 0 #FF0000"
at 390 22; at 1000 580 1; at 1163 72 1.5; check "a design leaves alone what clicks do there" "$(file click=1) $(other 1920 '#FF0000')" "1 other"
begin 'none=1\n' --design; at 1000 580 1; at 1163 72 1.5; check "a monitor without a bar stays without" "$(bars) $(file none=1) $(file back=#FFFF0000)" "1 1 0"
finish
