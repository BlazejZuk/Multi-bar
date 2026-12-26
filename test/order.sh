#!/bin/bash
# Dragging along a bar: apps that are not pinned between and before the pinned ones, and what is remembered of that. Same setup as run.sh.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh
bar() { (w RustyBar.exe --quiet >/dev/null &); sleep 3; }
app() { (w "$@" >/dev/null &); sleep 1.7; }
{ echo labels=0; echo seen=1; for n in 0 1; do monitor $n; printf 'pin=Left\t%sleft.exe\t\t\tC:\\t\n' "$B"; printf 'pin=Jumpy\t%sjumpy.exe\t\t\tC:\\t\n' "$B"; done; } > "$CFG/settings.txt"
rm -f "$CFG"/{design,log}.txt; cp test/testapp.exe "$PFX/drive_c/t/right.exe"; quit; bar
gone() { local i; for i in 1 2 3; do w taskkill /f /im $1.exe | grep -q terminated || break; done; sleep 1; }   # Wine ends only one at a time
# The apps from left to right, as a screen reader gets them, on the bar of the left monitor
row() { { p access RustyBar.Bar 0; p access RustyBar.Bar 1; } | tr -d '\r' | awk '/^Taskbar/{on=/left monitor/} on' | grep -aoE "Left|Jumpy|Uno|Due|Tre|2 windows" | tr '\n' ' ' | sed 's/ $//'; }
kept() { tr -d '\r' < "$CFG/settings.txt" | grep -aE '^(pin|placed)=' | sed 's/\.exe.*//; s/=.*\\/=/' | head -${1:-9} | tr '\n' ' ' | sed 's/ $//'; }
# buttons are 48 apart, the first at 74
app 'C:\t\solo.exe' Uno 100 100; app 'C:\t\right.exe' Due 300 150; check "at first the pins come first" "$(row)" "Left Jumpy Uno Due"
p drag 170 776 74 776; sleep .8; check "an app that is not pinned goes to the left of the pins" "$(row)" "Uno Left Jumpy Due"; shot $PFX/or_left.png
p drag 218 776 170 776; sleep .8; check "and between them" "$(row)" "Uno Left Due Jumpy"
check "the file has their places" "$(kept 4)" "placed=solo pin=left placed=right pin=jumpy"
app 'C:\t\solo.exe' Tre 400 200; check "another window of that app stands beside it" "$(row)" "Uno Tre Left Due Jumpy"
p drag 74 776 122 776; sleep .8; check "windows of one app change places" "$(row)" "Tre Uno Left Due Jumpy"
gone solo; check "without it the others close up" "$(row)" "Left Due Jumpy"
p drag 74 776 122 776; sleep .8; check "a pin goes past an app that is not pinned" "$(row)" "Due Left Jumpy"
app 'C:\t\solo.exe' Uno 100 100; check "an app that comes back gets its place" "$(row)" "Uno Due Left Jumpy"
quit; bar; check "also after a new start" "$(row)" "Uno Due Left Jumpy"
p drag 74 776 218 776; sleep .8; check "back behind the pins" "$(row)" "Due Left Jumpy Uno"
check "it is like any other again" "$(kept 3)" "placed=right pin=left pin=jumpy"
app 'C:\t\solo.exe' Tre 400 200; p drag 74 776 266 776; sleep .8; check "behind the pins the order counts as well" "$(row)" "Left Jumpy Uno Tre Due"
p drag 266 776 170 776; sleep .8; check "in both directions" "$(row)" "Left Jumpy Due Uno Tre"
p drag 122 776 170 776; sleep .8; check "a pin can go behind an app that is not pinned" "$(row)" "Left Due Jumpy Uno Tre"
check "the other bar keeps its own order" "$(kept 9 | cut -d' ' -f4-)" "pin=left pin=jumpy"
closeall; gone right; quit
# one button for all windows of an app
printf 'rustybar design 1\nlabels=0\ngroup=1\n' > "$CFG/design.txt"; { echo seen=1; monitor 0; printf 'pin=Left\t%sleft.exe\t\t\tC:\\t\n' "$B"; printf 'pin=Jumpy\t%sjumpy.exe\t\t\tC:\\t\n' "$B"; } > "$CFG/settings.txt"; bar
app 'C:\t\solo.exe' Uno 100 100; app 'C:\t\solo.exe' Tre 400 200; p drag 170 776 122 776; sleep .8
check "a group moves as one" "$(kept 3) $(row)" "pin=left placed=solo pin=jumpy Left 2 windows Jumpy"
finish
