#!/bin/bash
# What a click on an empty spot of the bar starts, and that everything else such a click does still works. Same setup as run.sh.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh
bar() { w taskkill /f /im MultiBar.exe >/dev/null; { echo seen=1; for n in 0 1; do monitor $n; done; } > "$CFG/settings.txt"
{ echo 'multi-bar design 1'; echo labels=0; echo time=0; echo date=0; printf '%s\n' "$@"; } > "$CFG/design.txt"; (w MultiBar.exe --quiet >/dev/null &); sleep 2.2; p move 900 300; sleep .5; }
strip() { shot $PFX/c_$1.png; convert $PFX/c_$1.png -crop 2560x48+0+752 +repage $PFX/c_$1.png; }
differ() { local n=$(compare -metric AE $PFX/c_$1.png $PFX/c_$2.png null: 2>&1); [ "${n%%[!0-9]*}" -gt ${3:-0} ] && echo yes || echo no; }
click() { env DISPLAY=$DISPLAY xdotool mousemove $1 776 click ${2:-1}; }
rm -f "$CFG"/{log,rules,monitors}.txt
mkdir -p $PFX/drive_c/o; check "every effect stays in its part and ends" "$(w test/clicks.exe 'C:\o' | tail -1 | tr -d '\r')" ok
check "and on a bar at the side" "$(w test/clicks.exe 'C:\o' 0 2 | tail -1 | tr -d '\r')" ok
i=0; for s in Ripple Sparks Confetti Wave Lightning Water Balls Pixels Hearts Ink Whirl Another; do i=$((i+1)); [ -n "$ONLY" ] && [ $ONLY != $i ] && continue
[ -z "$ALL$ONLY" ] && case $i in 1|6|12) ;; *) continue;; esac   # all of them with ALL=1
bar clickShow=$i; env DISPLAY=$DISPLAY xdotool mousemove 700 776; sleep .7; strip rest; click 700; sleep .1; strip $i; check "$s shows" "$(differ rest $i 100)" yes; sleep 3; strip after; check "$s is over and leaves nothing" "$(differ rest after)" no; done
bar clickShow=0; env DISPLAY=$DISPLAY xdotool mousemove 700 776; sleep .7; strip rest; click 700; sleep .1; strip none; check "nothing plays when it is off" "$(differ rest none)" no
bar clickShow=3 motion=4; env DISPLAY=$DISPLAY xdotool mousemove 700 776; sleep .7; strip rest; click 700; sleep .1; strip none; check "nor when nothing may move" "$(differ rest none)" no
bar clickShow=2 twice=4; click 700; click 700; sleep 2.5; check "a double click still does what it should" "$(p list | grep -ac MultiBar.Designer)" 1
click 700 3; sleep 1; check "a right click still opens the menu" "$(p list | grep -ac '#32768')" 1
finish
