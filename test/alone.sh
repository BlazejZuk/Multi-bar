#!/bin/bash
# With one monitor, what needs two rests and keeps what was chosen, also what was chosen for a monitor that is away.
# Runs on a display with one monitor (D), then on one with two (TWO), in the same prefix and with the same files.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh
at() { p click $((15+$1)) $((38+$2)); sleep ${3:-.6}; }   # in the window
file() { tr -d '\r' < "$CFG/${2:-design.txt}" 2>/dev/null | grep -c "^$1\$"; }
colour() { env DISPLAY=$DISPLAY import -window root -crop 1x1+$1+797 -depth 8 txt:- | grep -o '#[0-9A-F]\{6\}' | head -1; }
away=$(monitor 1 | cut -c9-)
own() { tr -d '\r' < "$CFG/design.txt" | M="monitor: $away" awk 'index($0,"monitor: ")==1{on=$0==ENVIRON["M"]} on' | grep -c '^back=#FFFF0000$'; }   # the design of the monitor that is away
rm -f "$CFG"/{design,rules,monitors,log,preview,language}.txt
{ echo labels=0; echo seen=1; for n in 0 1; do monitor $n; printf 'pin=Left\t%sleft.exe\t\t\tC:\\t\n' "$B"; done; printf 'pin=Jumpy\t%sjumpy.exe\t\t\tC:\\t\n' "$B"; } > "$CFG/settings.txt"
printf 'rustybar design 1\nlabels=0\ndesktopOne=0\nmonitor: %s\nrustybar design 1\nmode=1\nback=#FFFF0000\n' "$away" > "$CFG/design.txt"
printf 'bar=1\nstart=2\n' > "$CFG/rules.txt"; printf 'Left\t%sleft.exe\t\t\tC:\\t\t%s\r\n' "$B" "$away|place=1" > "$CFG/monitors.txt"
p move 640 420; (w RustyBar.exe --quiet >/dev/null &); sleep 2.5; (w RustyBar.exe --settings >/dev/null &); sleep 2.5; check "one monitor, one bar" "$(bars)" 1
at 290 22; at 1169 265 .4; shot $PFX/o_behaviour.png; check "a switch that needs two monitors rests" "$(file desktopOne=0)" 1
at 898 265; check "its ? works all the same" "$(p access RustyBar.Designer | grep -q '|A second click brings the same windows back' && echo yes)" yes; key key Escape
at 547 153 1; check "the others work" "$(file click=1) $(file desktopOne=0) $(own)" "2 1 1"
at 205 22; at 952 240; at 952 285; shot $PFX/o_apps.png; check "the rules for monitors rest as well" "$(file bar=1 rules.txt) $(file start=2 rules.txt)" "1 1"
at 767 607; at 753 462; check "the size of an app changes without losing its monitor" "$(grep -acF "$away|place=2" "$CFG/monitors.txt")" 1
at 385 22; at 1000 580 1; at 1163 72 1.5; shot $PFX/o_design.png; check "a new design leaves the one of the other monitor alone" "$(file 'show=.*') $(own)" "1 1"
w taskkill /f /im RustyBar.exe >/dev/null; quit
export DISPLAY=${TWO:-:8}; w wineboot -k; p list >/dev/null; sleep 1.5; p move 400 420; (w RustyBar.exe --quiet >/dev/null &); sleep 3; shot $PFX/o_back.png
check "back with two monitors, its own design is there" "$(bars) $(colour 1920)" "2 #FF0000"
check "and its buttons" "$(tr -d '\r' < "$CFG/settings.txt" | M="monitor=$away" awk 'index($0,"monitor=")==1{on=$0==ENVIRON["M"]} on' | grep -c ^pin=)" 2
finish
