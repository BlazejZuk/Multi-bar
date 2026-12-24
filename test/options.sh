#!/bin/bash
# Choices for how a bar behaves: hiding from windows, opaque beside maximized ones, clicks and the wheel. Same setup as run.sh.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh
bar() { quit; { echo seen=1; for n in 0 1; do monitor $n; printf 'pin=Left\t%sleft.exe\t\t\tC:\\t\n' "$B"; done; } > "$CFG/settings.txt"
{ echo 'multi-bar design 1'; printf '%s\n' "$@"; } > "$CFG/design.txt"; (w MultiBar.exe --quiet >/dev/null &); sleep 2.2; }
app() { (w "$@" >/dev/null &); sleep 1.5; }
fg() { p list | grep -a ' fg' | cut -d'|' -f2 | tr -d '\r'; }
colour() { shot $PFX/o.png; convert $PFX/o.png -crop 1x1+$1+$2 -format '%[hex:u]' info: | cut -c1-6; }
rm -f "$CFG"/{log,rules,monitors}.txt; p move 900 300
bar labels=0 autoHide=1 hideWhen=1 hideDelay=200; check "bars stay while nothing is in their way" "$(bars)" 2
app 'C:\t\left.exe' Low 200 500 h=300; sleep .6; check "a window over a bar sends it away" "$(bars)" 1
key search --name '^Low$' windowmove 200 100; sleep .8; check "and it returns when the window leaves" "$(bars)" 2
closeall; bar labels=0 back=#FFFF0000 opacity=50 solid=1; a=$(colour 600 780); app 'C:\t\left.exe' Big 100 100 max; sleep 1
b=$(colour 600 780); check "a maximized window makes the bar opaque" "$b $([ "$a" != "$b" ] && echo changed)" "FF0000 changed"; closeall; sleep 1.2
check "and see-through again afterwards" "$(colour 600 780)" "$a"
bar labels=0 back=#FFFF0000 faint=40; sleep .5; a=$(colour 600 780); p move 600 776; sleep .8; check "a bar can be faint until the mouse comes" "$([ "$a" != FF0000 ] && echo faint) $(colour 600 780)" "faint FF0000"; p move 900 300
bar labels=0 group=1 groupClick=1 preview=0 emptyMiddle=4 lock=1 several=2; app 'C:\t\left.exe' One 100 100; app 'C:\t\left.exe' Two 300 150; app 'C:\t\left.exe' Three 500 200
a="$(fg)"; p click 74 776; sleep .6; b="$(fg)"; p click 74 776; sleep .6; c="$(fg)"; check "clicks go from one window of an app to the next" "$(printf '%s\n' "$a" "$b" "$c" | sort | tr '\n' ' ')" "One Three Two "
shot $PFX/o_number.png; p drag 74 776 1700 776; sleep 1; check "locked buttons cannot be dragged away" "$(on One) $(on Two)" "0 0"
key mousemove 700 776 click 2; sleep 2; check "a middle click on empty space opens the settings" "$(p list | grep -ac MultiBar.Designer)" 1
closeall; closeall; bar labels=1 labelsFor=1 middle=4 wheel=3 several=1 badges=1; app 'C:\t\left.exe' One 100 100; app 'C:\t\solo.exe' Two 300 150; shot $PFX/o_wide.png
key mousemove 74 776 click 4; check "the wheel shows the window under the mouse" "$(fg)" One; key mousemove 74 776 click 5; check "and minimizes it" "$(st One | cut -d" " -f1)" min
key mousemove 74 776 click 4; key mousemove 74 776 click 2; sleep 1; check "a middle click moves a window to the next monitor" "$(on One)" 1280
closeall; closeall; bar labels=0 desktopOne=1 'hidden=solo' preview=0 twice=9; app 'C:\t\left.exe' One 100 100; app 'C:\t\solo.exe' Two 300 150; app 'C:\t\jumpy.exe' Other 1500 150
check "a hidden app has no button" "$(colour 170 776)" 202020
p click 1277 776; sleep 1; check "show desktop clears only its monitor" "$(st One | cut -d' ' -f1) $(st Other | cut -d' ' -f1)" "min normal"
p click 1277 776; sleep 1; check "and brings the windows back" "$(st One | cut -d' ' -f1)" normal
key mousemove 700 776 click --repeat 2 --delay 80 1; sleep 1.5; check "all windows can go to the next monitor" "$(on One) $(on Two) $(on Other)" "1280 1280 1280"
closeall; closeall; h=$(date +%-H); bar labels=0 back=#FFFF0000 nightDesign=Neon nightFrom=$h nightTo=$(((h+2)%24)); check "another look at night" "$([ "$(colour 600 780)" = FF0000 ] && echo day || echo night)" night
bar labels=0 back=#FFFF0000 nightDesign=Neon nightFrom=$(((h+2)%24)) nightTo=$h; check "and not by day" "$(colour 600 780)" FF0000
bar labels=0 back=#FFFF0000 daily=1; check "another design every day" "$([ "$(colour 600 780)" = FF0000 ] && echo mine || echo another)" another
bar labels=0 back=#FFFF0000 daily=2; check "only when there are some" "$(colour 600 780)" FF0000
closeall; bar labels=0 back=#FFFF0000 'appDesigns=left.exe=Neon'; a="$(colour 600 780)"; app 'C:\t\left.exe' Mine 200 200; sleep .5; b="$(colour 600 780)"
check "an app brings its own design, only to its monitor" "$a $([ "$b" != FF0000 ] && echo other) $(colour 1900 780)" "FF0000 other FF0000"
closeall; sleep 2; check "and takes it away again" "$(colour 600 780)" FF0000
closeall; bar labels=0 appBox=1 boxShape=1 boxFill=100 boxColour=#FFFF0000 boxUsed=#FF00FF00; a="$(colour 60 762)"; app 'C:\t\left.exe' Mine 200 200; sleep .5
check "apps stand in boxes, the one in use in its own colour" "$a $(colour 60 762)" "FF0000 00FF00"; closeall
bar labels=0 key1=11 key2=4; app 'C:\t\left.exe' Mine 200 200; key key ctrl+alt+shift+1; sleep .5
check "a key of one's own moves the window in use" "$(on Mine)" 1280; key key ctrl+alt+shift+1; check "and back" "$(on Mine)" 0
key key ctrl+alt+shift+2; sleep 2; check "another opens the settings" "$(p list | grep -ac MultiBar.Designer)" 1; closeall
part() { shot $PFX/o.png; convert $PFX/o.png -crop 90x30+110+760 +repage $PFX/o_$1.png; }
bar labels=1 pins=0; app 'C:\t\left.exe' Title 200 200; p move 900 300; part a; bar labels=1 pins=0 labelText=1; part b
check "a button can show the name of the app instead" "$(compare -metric AE $PFX/o_a.png $PFX/o_b.png null: 2>&1 | awk '{ print ($1 > 20) }')" 1
rm -f "$CFG/design.txt"; finish
