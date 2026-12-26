#!/bin/bash
# Things that went wrong when somebody used the program in ways the other tests did not. Same setup as run.sh.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh; x() { DISPLAY=$DISPLAY xdotool "$@"; }; s() { st "$1" | cut -d' ' -f1; }
app() { (w "$@" >/dev/null &); sleep 1.5; }
colour() { env DISPLAY=$DISPLAY import -window root -crop 1x1+$1+797 -depth 8 txt:- | grep -o '#[0-9A-F]\{6\}' | head -1; }
file() { tr -d '\r' < "$CFG/design.txt" | grep -c "^$1\$"; }
bar() { quit; rm -f "$CFG"/{design,preview,random,language}.txt; { printf '%s\n' labels=0 seen=1; for n in 0 1; do monitor $n; printf 'pin=Left\t%sleft.exe\tLeft 100 100\t\tC:\\t\n' "$B"; done; } > "$CFG/settings.txt"
printf '%s\n' 'rustybar design 1' labels=0 "$@" > "$CFG/design.txt"; (w ${EXE:-RustyBar.exe} --quiet >/dev/null &); sleep 3; }
closeall; : > "$CFG/log.txt"; rm -f "$CFG/off.txt"
# a monitor that is off for a while: Windows puts its maximized windows elsewhere, as normal ones
MBHOME='C:\users\root\AppData\Roaming\RustyBar'; bar; MBHOME=; app 'C:\t\left.exe' Big 1500 200; app 'C:\t\solo.exe' Main 200 200; p put Big 1500 200 3; p put Main 200 200 3; sleep 3
echo x > "$CFG/off.txt"; sleep 1; p put Big 200 150 1; p put Main 200 150 1; sleep 1; rm "$CFG/off.txt"; sleep 7
check "a maximized window comes back maximized with its monitor" "$(s Big) $(on Big)" "max 1280"; check "one on the other monitor stays as it was made meanwhile" "$(s Main)" normal; closeall
# show desktop
bar desktopOne=1 'appDesigns=left.exe=Neon grid'; app 'C:\t\solo.exe' One 1500 200
x mousemove 2554 776 mousedown 1; sleep .05; x mousemove 2549 776; sleep .05; x mouseup 1; sleep 1; check "a click that slips a little still counts" "$(s One)" min
p click 2559 776; sleep 1; x mousemove 2556 776 mousedown 1; (w 'C:\t\left.exe' Two 1500 400 >/dev/null &); sleep 2.5; x mouseup 1; sleep 1
check "so does one while the design changes" "$(s One) $(s Two)" "min min"; closeall
# quick clicks at every moment of such a change; about one of twenty used to be lost
app 'C:\t\solo.exe' One 1500 200; app 'C:\t\left.exe' Two 1500 400; clicks() { grep -ac 'show desktop on' "$CFG/log.txt"; }; n=$(clicks)
for i in $(seq 1 14); do [ $((i%2)) = 0 ] && t="One Two" || t="Two One"; p put One 1500 200 1; p put Two 1500 400 1; p during 640 300 ${t% *} 30 30; sleep .5; p during 2557 776 ${t#* } $((20+i*23)) 40; sleep .3; done
check "and quick ones around that moment" "$(($(clicks)-n))" 14; closeall
app 'C:\t\solo.exe' One 1500 200; app 'C:\t\jumpy.exe' Stays 1600 300 stays; p click 2559 776; sleep 1; check "a window that cannot be minimized stays" "$(s One) $(s Stays)" "min normal"
p click 2559 776; sleep 1; check "and does not keep the others from coming back" "$(s One)" normal; closeall
# all windows to the next monitor
bar twice=9; app 'C:\t\solo.exe' One 100 200; app 'C:\t\jumpy.exe' Low 200 300; p put Low 200 300 6; sleep .7; x mousemove 700 776 click --repeat 2 --delay 80 1; sleep 1.5
check "all windows go to the next monitor, minimized ones stay so" "$(on One) $(s One) $(s Low)" "1280 normal min"; closeall
# words in a text of one's own that mean something in the file
bar 'own1=Main monitor: {cpu}' mode=1 'back=#FFFF0000'; check "a text cannot cut off the settings after it" "$(colour 640)" "#FF0000"
# a random design from one's own, saved a moment ago
mkdir -p "$CFG/designs" /tmp/keep$$; mv "$CFG/designs" /tmp/keep$$/; w reg delete 'HKCU\Software\RustyBar.Session' /f >/dev/null; bar daily=2 dailyStart=1 mode=1 'back=#FF00FF00'
mkdir -p "$CFG/designs"; printf 'rustybar design 1\nmode=1\nback=#FF0000FF\n' > "$CFG/designs/Blue.rustybar"; sleep 5; check "a random design is there at once" "$(colour 640)" "#0000FF"
rm -rf "$CFG/designs"; mv /tmp/keep$$/designs "$CFG/"; rmdir /tmp/keep$$; w reg delete 'HKCU\Software\RustyBar.Session' /f >/dev/null
# default settings over a design that is only tried out, then back twice
at() { p click $((1295+$1)) $((38+$2)); sleep ${3:-1}; }   # in the window; it opens on the right monitor
bar mode=1 'back=#FFFF0000'; p move 1900 420; app ${EXE:-RustyBar.exe} --design; sleep 1; at 1000 580; at 470 22; at 1106 505; key key Return; check "the default settings are loaded" "$(file 'back=#FFFF0000')" 0
key key ctrl+z; check "undo brings the design back" "$(file 'back=#FFFF0000') $(colour 640)" "1 #FF0000"
key key ctrl+z; check "one more leaves the bars alone" "$(file 'back=#FFFF0000') $(colour 640)" "1 #FF0000"
closeall; finish
