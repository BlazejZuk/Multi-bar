#!/bin/bash
# The rules for the monitor that windows open on: general ones, those of single apps, and the menu that sets them.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh
settings() { rm -f "$CFG/design.txt" "$CFG/monitors.txt" "$CFG/rules.txt" "$CFG/last.txt"; { printf '%s\n' "labels=0" "seen=1"; for n in 0 1; do monitor $n
printf 'pin=Left\t%sleft.exe\tLeft 100 100\t\tC:\\t\n' "$B"; printf 'pin=Jumpy\t%sjumpy.exe\tJumpy 100 200\t\tC:\\t\n' "$B"; done; } > "$CFG/settings.txt"; }
app() { (w "$@" >/dev/null &); sleep ${S:-1.7}; }
bar() { w taskkill /f /im MultiBar.exe >/dev/null; app MultiBar.exe --quiet; sleep 1; }
rules() { settings; printf '%s\n' "$@" > "$CFG/rules.txt"; bar; }
second=$(monitor 1 | cut -c9-); first=$(monitor 0 | cut -c9-)
rule() { printf 'Left\t%sleft.exe\tLeft 100 100\t\tC:\\t\t%s\r\n' "$B" "$1" > "$CFG/monitors.txt"; }
rect() { p list | grep -a "TestApp|$1|" | cut -d'|' -f3; }
rm -f "$CFG/log.txt"
# everything else: with the mouse, the main monitor, with the app's other windows
rules other=1; p move 1900 300; app 'C:\t\left.exe' One 100 100; check "a new window comes to the mouse" "$(on One)" 1280
p move 400 300; app 'C:\t\left.exe' Two 1500 100; check "wherever that is" "$(on Two)" 0; closeall
rules other=3; app 'C:\t\left.exe' One 1500 100; check "a new window goes to the main monitor" "$(on One)" 0; closeall
rules other=4; app 'C:\t\left.exe' One 1500 100; app 'C:\t\left.exe' Two 100 100; app 'C:\t\jumpy.exe' Other 100 200; check "a new window joins the others of its app" "$(on One) $(on Two) $(on Other)" "1280 1280 0"; closeall
rules other=5; app 'C:\t\left.exe' One 1500 100; sleep 1; closeall; app 'C:\t\left.exe' Two 100 100; check "an app returns to where it was last" "$(on Two)" 1280; closeall
# from a bar, and how large
rules bar=1; p click 1354 776; sleep 2.5; check "the app decides, although a bar was used" "$(on Left)" 0; closeall
rules size=1; p click 1354 776; sleep 2.5; check "a window goes to the middle" "$(rect Left)" "$(rect Left | awk -F, '{w=$3-$1; h=$4-$2; x=1280+int((1280-w)/2); y=int((800-h)/2); print x","y","x+w","y+h}')"; closeall
# rules of one app
settings; rule "$second|place=3"; bar; app 'C:\t\left.exe' One 100 100; sleep 1; r=$(rect One); check "the left half of its monitor" "$(echo $r | awk -F, '{print ($1>=1270 && $1<=1284 && $3>=1916 && $3<=1928 && $2<=2 && $4>=748)}')" 1; echo "      $r"; closeall
settings; rule "main|place=2"; bar; app 'C:\t\left.exe' One 1500 100; sleep 1; check "fills the main monitor" "$(on One) $(st One)" "0 max fg"; closeall
settings; rule "|place=1"; bar; app 'C:\t\left.exe' One 1500 100; sleep 1; check "in the middle of whichever monitor" "$(on One) $(rect One | awk -F, '{print ($1+$3)/2}')" "1280 1920"; closeall
settings; rule "$first|strict=1"; bar; p click 1354 776; sleep 2.5; check "also from the other bar" "$(on Left)" 0; closeall
settings; rule "$first"; bar; p click 1354 776; sleep 2.5; check "but only if that is wanted" "$(on Left)" 1280; closeall
settings; rule "gone"; bar; app 'C:\t\left.exe' One 1500 100; check "a monitor that is not there counts for nothing" "$(on One)" 1280; closeall
settings; echo "other=99
size=-3
nonsense" > "$CFG/rules.txt"; bar; app 'C:\t\left.exe' One 100 100; check "nonsense in the file does no harm" "$(bars)" 2; closeall
# the menu
settings; bar; p click 1354 776 r; sleep .8; p click 1440 709; sleep .8; shot $PFX/r_menu.png; p click 1580 661; sleep .5; check "the menu sets how an app opens" "$(grep -ac 'place=3' "$CFG/monitors.txt")" 1
app 'C:\t\left.exe' One 1500 100; sleep 1; check "and it counts at once" "$(rect One | awk -F, '{print ($1>=1270 && $1<=1284 && $3>=1916 && $3<=1928)}')" 1; closeall
settings; finish
