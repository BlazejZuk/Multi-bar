#!/bin/bash
# Windows have to come back as they were: maximized stays maximized, on both monitors, also when the app is slow.
# And "show desktop" has to answer at the outermost pixel, also under another program's hidden strip.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh; x() { DISPLAY=$DISPLAY xdotool "$@"; }; s() { st "$1" | cut -d' ' -f1; }
bar() { quit; { printf '%s\n' labels=0 seen=1; for n in 0 1; do monitor $n; printf 'pin=Left\t%sleft.exe\tBig 200 100 max late=700\t\tC:\\t\n' "$B"; done; } > "$CFG/settings.txt"
printf '%s\n' 'rustybar design 1' labels=0 "$@" > "$CFG/design.txt"; (w ${EXE:-RustyBar.exe} --quiet >/dev/null &); sleep 3; }
app() { (w "$@" >/dev/null &); sleep 1.5; }
closeall; : > "$CFG/log.txt"; bar; app 'C:\t\solo.exe' Big 200 100 max lazy=1200   # it answers nothing for a while after it is minimized
p click 122 776; sleep .3; check "a click minimizes a maximized window" "$(s Big)" min
x mousemove 122 776 click 1; sleep .15; x click 1; sleep 2.5; check "two clicks while the app is busy bring it back maximized" "$(s Big)" max
for i in 1 2; do p click 122 776; sleep 2; done; check "and so does one click later" "$(s Big)" max
closeall; key mousemove 1354 776 click 1; sleep 1.2; check "an app started on the second bar opens there, maximized" "$(s Big) $(on Big)" "max 1280"
sleep 1.5; check "and stays so when it is late to answer the move" "$(s Big) $(on Big)" "max 1280"; check "which the log tells" "$(grep -c 'maximized left.exe again' "$CFG/log.txt")" 1
closeall; bar desktopOne=1; app 'C:\t\solo.exe' Small 300 200; app 'C:\t\jumpy.exe' Big 100 100 max; p click 1277 776; sleep 1; check "show desktop clears a monitor" "$(s Big) $(s Small)" "min min"
p click 1277 776; sleep 1; check "and maximized windows come back maximized" "$(s Big) $(s Small)" "max normal"
closeall; app 'C:\t\solo.exe' Small 1700 200; missed=0
for i in $(seq 16); do a=$(s Small); x mousemove $((2000 + RANDOM % 500)) $((300 + RANDOM % 400)); sleep .05; x mousemove 2559 $((754 + RANDOM % 46)) mousedown 1; sleep .04; x mouseup 1; sleep .5; [ "$a" = "$(s Small)" ] && missed=$((missed + 1)); done
check "16 clicks at the outermost pixel all count" $missed 0
app 'C:\t\jumpy.exe' Strip 2558 0 w=2 h=800 cls=EdgeStrip cover; for i in 1 2 3 4; do a="$a $(s Small)"; x mousemove 2300 400; sleep .2; x mousemove 2559 776 click 1; sleep 1; done
check "also with another program's strip over them" "$(echo $a | cut -d' ' -f2-)" "normal min normal min"; check "which the log tells" "$(grep -c 'over the bar on the right monitor.*EdgeStrip of jumpy.exe' "$CFG/log.txt")" 1
closeall; finish
