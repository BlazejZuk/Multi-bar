#!/bin/bash
# Everything without a mouse, and what a screen reader gets to know. Same setup as run.sh, with build/RustyBar-test.exe for its pretend sound.
# "reach" first wakes a bar: Wine tells the window manager about a bar only when it comes to the front, and that first time the front goes back.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh
settings() { rm -f "$CFG"/{design,rules,monitors,preview,language}.txt; { printf '%s\n' "labels=0" "seen=1" "$@"; for n in 0 1; do monitor $n
printf 'pin=Left\t%sleft.exe\tLeft 100 100\t\tC:\\t\n' "$B"; printf 'pin=Jumpy\t%sjumpy.exe\tJumpy 100 200\t\tC:\\t\n' "$B"; done; } > "$CFG/settings.txt"; }
app() { (w "$@" >/dev/null &); sleep 1.7; }
fg() { p list | grep -a ' fg' | cut -d'|' -f2 | tr -d '\r'; }
k() { p keys "$@"; sleep .3; }
at() { local c=RustyBar.${1:-Bar} a n; a=$(p access $c ${2:-0} | tr -d '\r'); n=$(head -1 <<<"$a" | sed 's/.*at //'); grep -a "^$n|" <<<"$a" | cut -d'|' -f${3:-4}; }   # the name of what has the keyboard
rest() { p list | grep -ac "RustyBar.$1"; }
no() { p access RustyBar.$1 ${2:-0} | tr -d '\r' | awk -F'|' 'NR>1 && $4=="" && $2!=21' | wc -l; }   # parts without a name; 21 is a line between buttons
start() { app build/RustyBar-test.exe --quiet; sleep 1; for i in 0 1; do p reach RustyBar.Bar $i Start >/dev/null; sleep .4; k 27; done; }
stop() { for i in 1 2 3; do w taskkill /f /im RustyBar-test.exe >/dev/null; sleep .5; done; }
rm -f "$CFG/log.txt"
if [ "${PARTS:-bars}" != settings ]; then
settings group=1; printf 'rustybar design 1\nlabels=0\ngroup=1\npanel=2\ncalendar=2\n' > "$CFG/design.txt"; start
app 'C:\t\left.exe' One 100 100; app 'C:\t\left.exe' Two 300 150; app 'C:\t\solo.exe' Trayed 500 100 tray; p click 400 300; p move 900 500
check "every button of the bars has a name" "$(no Bar 0) $(no Bar 1)" "0 0"
k w84; check "Windows key + T goes to the apps" "$(fg) $(at Bar 1)" "RustyBar left, 2 windows"; shot $PFX/k_bar.png
k w84; check "and again to the next one" "$(at Bar 1)" "Jumpy"
k 37 38; check "the arrow away from the edge opens the pictures" "$(rest Preview) $(at Preview)" "1 One"
sleep 1; check "they stay without the mouse" "$(rest Preview) $(no Preview)" "1 0"; shot $PFX/k_preview.png
k 39 13; check "Enter goes to that window" "$(fg) $(rest Preview)" "Two 0"
k w84 38 39 46; sleep 1; check "Delete closes one" "$(on Two) $(at Preview)" " One"
k 27; check "Escape goes back to the button" "$(rest Preview) $(at Bar 1)" "0 One"
k 27; check "and once more to the window from before" "$(rest Bar) $(fg | grep -c RustyBar)" "2 0"
k w84 13; check "Enter on an app brings it to the front" "$(fg)" One
k w66; check "Windows key + B goes to the tray" "$(at Bar 1)" "Show hidden tray icons"
k 13; check "Enter shows the hidden icons" "$(rest Tray) $(at Tray)" "1 Tray tip"; shot $PFX/k_tray.png
k 13; check "and presses one" "$(p list | grep -a '|Heard' | cut -d'|' -f2)" "Heard L S"
k 93; check "the menu key asks it for its menu" "$(p list | grep -a '|Heard' | cut -d'|' -f2)" "Heard L S R C"
k 27; k 9; check "Tab goes to the next part of the bar" "$(at Bar 1)" "Quick settings"
k 13; sleep .5; check "the sound opens with the keyboard in it" "$(rest Panel) $(at Panel) $(no Panel)" "1 Mute: Volume 0"
k 39 39 33; check "a slider answers to arrows and pages" "$(at Panel 0 4-5) $(grep -ac 'pretend sound: order 0' "$CFG/log.txt")" "Volume|72% 2"; shot $PFX/k_sound.png
k 27 39 13; check "the calendar starts at today" "$(at Panel 0 6) $(no Panel)" "today 0"
k 40; check "an arrow is a week" "$(at Panel 0 6)" "in 7 days"; shot $PFX/k_calendar.png
k 34; check "a page is a month" "$(at Panel 0 6 | grep -c ^in)" 1
k 27 117; check "F6 goes to the bar of the other monitor" "$(at Bar 1)$(at Bar 0 | grep -c .)" 1
k 27; check "Escape leaves from there as well" "$(at Bar 0)$(at Bar 1)" ""
k w84; k 93; sleep .4; shot $PFX/k_menu.png; k 13; sleep .8; check "the menu key opens the menu with its first entry chosen" "$(on One)" 1280
p click 1600 300; check "a click elsewhere takes the keyboard away" "$(at Bar 0)$(at Bar 1)" ""
check "no window title in the log" "$(grep -acE 'One|Two|Trayed' "$CFG/log.txt")" 0
closeall; stop
# a bar that hides itself, and one at the side
settings; printf 'rustybar design 1\nlabels=0\nautoHide=1\nhideDelay=300\n' > "$CFG/design.txt"; p move 600 300; start; app 'C:\t\left.exe' One 100 100; p move 600 300; sleep 1
out() { env DISPLAY=$DISPLAY import -window root -crop 1x1+640+780 -depth 8 txt:- | grep -o '#[0-9A-F]\{6\}' | head -1; }
check "it hides" "$(out)" "#000000"; k w84 w84; sleep .6; check "Windows key + T brings it out" "$([ "$(out)" != "#000000" ] && echo yes)" yes
k 27; sleep 1.5; check "and it hides again" "$(out)" "#000000"; closeall; stop
settings; printf 'rustybar design 1\nlabels=0\nedge=2\n' > "$CFG/design.txt"; start; app 'C:\t\left.exe' One 300 100; app 'C:\t\left.exe' Two 500 150
k w84 40; check "on a side bar down goes on" "$(at Bar 1)" Two; k 39; check "and right opens the picture" "$(at Preview)" Two; shot $PFX/k_side.png; k 27 27; closeall; stop
# high contrast
settings; printf 'rustybar design 1\nlabels=0\npanel=2\nshow=3\nback=#FF335577\n' > "$CFG/design.txt"; export RUSTYBAR_FAKE_CONTRAST=1; start; app 'C:\t\left.exe' One 100 100; p move 700 400
check "in high contrast the bar has Windows' colours" "$(out)" "#000000"; k w66 39 13; sleep .5; shot $PFX/k_contrast.png; k 27 27
app build/RustyBar-test.exe --settings; sleep 1; k 9 39; shot $PFX/k_contrast_settings.png; unset RUSTYBAR_FAKE_CONTRAST; closeall; stop
fi
if [ "${PARTS:-settings}" != bars ]; then
# the settings window. It opens on the monitor with the mouse, the right one; without bars, so nothing else has these names
settings; p move 1900 420; C=RustyBar.Designer
open() { (w RustyBar.exe --settings >/dev/null &); sleep 2.5; }; x() { p access $C | tr -d '\r'; }; has() { x | grep -c "|$1|"; }; val() { x | awk -F'|' -v n="$1" '$4==n {print $5; exit}'; }; now() { at Designer 0 "$1"; }
click() { p press $C 0 "$1" >/dev/null; sleep .7; }; reach() { p reach $C 0 "$1" >/dev/null; sleep .4; }; on() { x | awk -F'|' -v n="$1" '$4==n {print substr($3, length($3)-1, 1)=="1" ? "on" : "off"; exit}'; }
open; bad=
for s in Home Monitors Apps Behaviour General Designer Layout "Size and place" Background "App buttons" "App boxes" Effects Animation Clock "Start button" "Tray and extras" "Own pictures" "Own parts" "Text and colours" "Mouse and clicks"; do
click "$s"; [ "$(no Designer)" = 0 ] && [ $(x | wc -l) -gt 20 ] || bad="$bad $s"; done; check "every control on every page has a name" "$bad" ""
click Home; k 39 39; check "arrows go along the sections" "$(now)" Apps; k 13; check "and Enter opens one" "$(has 'Where apps open')" 1
k 9 9 9; check "Tab goes on to the page" "$(now)" "Opened from Start or search"; k 40; check "an arrow opens the list" "$(now)" "On the monitor where Start was open"
k 40 13; check "and Enter chooses from it" "$(now 4-5)" "Opened from Start or search|On the monitor with the mouse"
k 13 27; check "Escape closes a list" "$(now)" "Opened from Start or search"; k s9; check "Shift + Tab goes back" "$(now)" "Opened from a bar"
k c9; check "Ctrl + Tab opens the next section" "$(x | awk -F'|' '$2==37 && $3 ~ /2$|6$/ {print $4}')" Behaviour
# a switch, a slider and a number
click Monitors; reach "Only as long as its contents"; k 32; check "Space turns a switch on" "$(on 'Only as long as its contents')" on; k 32; check "and off" "$(on 'Only as long as its contents')" off
reach Thickness; k 39 39; check "arrows move a slider" "$(val Thickness)" "50 px"; k 33; v=$(val Thickness); check "Page Up moves it further" "$([ ${v% px} -gt 53 ] && echo yes)" yes
click Undo; check "a turn at the slider is one step for Undo" "$(val Thickness)" "50 px"
reach "Thickness as a number"; k 13 c65 54 48 13; check "a number can be typed" "$(val Thickness)" "60 px"
# the text field: select, copy, cut, paste
click Designer; click Designs; reach "Name for this design"; key type "alpha beta"; check "typing goes into the field with the keyboard" "$(val 'Name for this design')" "alpha beta"
k cs37 c67 35 c86; check "Ctrl + Shift + arrow selects a word, to copy and paste" "$(val 'Name for this design')" "alpha betabeta"; shot $PFX/k_text.png
k c65 c88; check "Ctrl + A and X empty it" "$(val 'Name for this design')" ""; k c86; check "and V brings it back" "$(val 'Name for this design')" "alpha betabeta"
k s36 46; check "Shift + Home selects to the beginning" "$(val 'Name for this design')" ""
# the layout and a colour
click Layout; reach Status; k c37; check "Ctrl + arrow moves a part of the bar" "$(x | grep -o '|Status|\||Tray icons|' | head -1)$(now)" "|Status|Status"
k 46; check "Delete takes it off" "$(x | grep '|Status|' | grep -c 'Not on the bar')" 1; reach Status; k 13; check "and Enter puts it back" "$(x | grep '|Status|' | grep -c 'Not on the bar')" 0
click "Text and colours"; reach Accent; k 13; shot $PFX/k_colour.png; k 9; k 40 40 39 39; k 27; check "a colour is chosen with keys, and Escape closes it" "$(now) $(val Accent | grep -c '#')" "Accent 1"; shot $PFX/k_colour2.png
fi
finish
