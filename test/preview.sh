#!/bin/bash
# The designer's preview on the real bars. Same setup as run.sh.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh
at() { p click $((1295+$1)) $((38+$2)); sleep ${3:-.6}; }   # in the window; it opens on the right monitor
file() { tr -d '\r' < "$CFG/${2:-design.txt}" 2>/dev/null | grep -c "^$1\$"; }
colour() { env DISPLAY=$DISPLAY import -window root -crop 1x1+$1+$2 -depth 8 txt:- | grep -o '#[0-9A-F]\{6\}' | head -1; }
bar() { colour 640 797; }   # the left monitor's bar, where neither design has a button
leave() { key mousemove 2536 30 click 1; }   # the window manager's own button
open() { (w RustyBar.exe ${1:---design} >/dev/null &); sleep 2.5; }
is() { [ "$1" = "$2" ] && echo same || echo another; }
rm -f "$CFG"/{design,rules,monitors,log,preview,language}.txt; w reg delete 'HKCU\Software\Microsoft\Windows\CurrentVersion\Run' /v RustyBar /f >/dev/null
{ echo labels=0; echo seen=1; for n in 0 1; do monitor $n; printf 'pin=Left\t%sleft.exe\t\t\tC:\\t\n' "$B"; done; } > "$CFG/settings.txt"
printf 'rustybar design 1\nlabels=0\nmode=1\nback=#FFFF0000\n' > "$CFG/design.txt"
p move 1900 420; (w RustyBar.exe --quiet >/dev/null &); sleep 2.5; old=$(bar)
check "the bars have the saved design" "$old" "#FF0000"
open; at 1000 580 1; check "a click on a design leaves the bars alone" "$(bar)" "$old"   # Equalizer
at 1096 126 1; shot $PFX/v_before.png; at 1180 126 1; shot $PFX/v_new.png
at 1047 72 1.5; new=$(bar); shot $PFX/v_on.png
check "Preview shows it on the bars" "$(is "$new" "$old")" another
check "and saves nothing" "$(file back=#FFFF0000)" 1
at 1047 72 1.5; check "Preview again brings the design before it back" "$(bar)" "$old"
at 1047 72 1.5; check "and once more the new one" "$(is "$(bar)" "$old")" another
at 40 22 1; shot $PFX/v_home.png; at 290 22; at 547 153 1.2; check "a setting saved meanwhile leaves the design alone" "$(file click=1) $(file back=#FFFF0000) $(is "$(bar)" "$old")" "1 1 another"
# leaving
leave; shot $PFX/v_ask.png; check "leaving with a preview asks" "$(p list | grep -a '#32770' | wc -l)" 1
key key n; sleep 1; check "No brings the design before it back" "$(bar) $(file back=#FFFF0000) $(p list | grep -ac RustyBar.Designer)" "$old 1 0"
check "and the preview is gone" "$(ls "$CFG" | grep -c preview)" 0
open; at 1000 580 1; at 1047 72 1.5; leave; key key y; sleep 1
check "Yes keeps it" "$(is "$(bar)" "$old") $(file back=#FFFF0000) $(p list | grep -ac RustyBar.Designer)" "another 0 0"
# beside a window in use its bar moves on; once nobody can see it, it rests. Without badges, as a button that asks for you moves by itself
frames() { local i; for i in 1 2 3 4 5 6 7 8; do env DISPLAY=$DISPLAY import -window root -crop 700x45+1700+300 rgb:- | md5sum; done | sort -u | wc -l; }
open; at 1000 580; at 827 330 1; (w 'C:\t\solo.exe' Solo 100 100 >/dev/null &); sleep 1.5; p click 640 300; sleep 1
n=$(frames); check "it moves while another window is in use ($n of 8)" "$([ $n -ge 5 ] && echo yes)" yes
leave; key key n; w taskkill /f /im solo.exe >/dev/null
# a window that ends without a word
printf 'rustybar design 1\nlabels=0\nmode=1\nback=#FFFF0000\n' > "$CFG/design.txt"; w taskkill /f /im RustyBar.exe >/dev/null; quit; p move 1900 420; (w RustyBar.exe --quiet >/dev/null &); sleep 2.5
open; at 1000 580 1; at 1047 72 1.5; check "a preview once more" "$(is "$(bar)" "$old")" another
# ours, not that of a test that runs beside this one
pid=$(for q in $(pgrep -f 'RustyBar.exe --design'); do grep -qzx "WINEPREFIX=$PFX" /proc/$q/environ 2>/dev/null && echo $q; done | tail -1); kill -9 $pid; sleep 4.5; check "it ends when the window crashes" "$(bar)" "$old"
finish
