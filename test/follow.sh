#!/bin/bash
# What follows the mouse on the real bar: it shows, it stays on its own bar, and it costs nothing afterwards. Same setup as run.sh.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh
bar() { quit; { echo seen=1; for n in 0 1; do monitor $n; printf 'pin=Left\t%sleft.exe\t\t\tC:\\t\n' "$B"; done; } > "$CFG/settings.txt"
{ echo 'rustybar design 1'; echo labels=0; echo roll=0; echo back=#FF101010; echo mode=1; printf '%s\n' "$@"; } > "$CFG/design.txt"; p move 900 300; (w RustyBar.exe --quiet >/dev/null &); sleep 2.2; }
strip() { import -window root -crop 800x48+$(($1+200))+752 +repage $PFX/f_$2.png; }
differ() { compare -metric AE $PFX/f_$1.png $PFX/f_$2.png null: 2>&1 | awk '{ print ($1 > 20) }'; }
sweep() { for x in $(seq 500 12 800); do echo mousemove $x $((764 + x % 24)) sleep .008; done | xargs env DISPLAY=$DISPLAY xdotool; }
ticks() { for q in $(pgrep -f 'RustyBar.exe --quiet'); do grep -qa "WINEPREFIX=$PFX" /proc/$q/environ && cat /proc/$q/stat; done 2>/dev/null | awk '{s+=$14+$15} END {print s}'; }
rm -f "$CFG"/{log,rules,monitors}.txt
for k in ${KINDS:-1 2 3 4 5 6 7 8 9 10 11 12 13 14}; do
    bar follow=$k; strip 0 none; strip 1280 other; sweep; strip 0 on$k; strip 1280 other2; key mousemove 900 300; sleep $([ $k -ge 13 ] && echo 10 || echo 3.5); strip 0 after   # a frog has more to do
    want="1 0 0"; [ $k -ge 12 ] && want="1 0 1"   # the animals stay
    check "effect $k shows, only on the bar with the mouse, and goes" "$(differ none on$k) $(differ other other2) $(differ none after)" "$want"
    a=$(ticks); sleep 3; b=$(ticks); check "and costs nothing afterwards ($((b-a)) ticks of 300)" "$((b-a < 9))" 1
done
bar follow=1 motion=4; strip 0 none; sweep; sleep .3; key mousemove 640 700; sleep .3; strip 0 off; check "nothing follows when nothing may move" "$(differ none off)" 0
for e in 1 2 3; do bar follow=5 edge=$e corner=16 away=8; key mousemove $([ $e = 1 ] && echo 600 30 || { [ $e = 2 ] && echo 30 400 || echo 1250 400; }); sleep .8; shot $PFX/f_edge$e.png; done
check "bars at the other edges survive it" "$(bars)" 2
rm -f "$CFG/design.txt"; finish
