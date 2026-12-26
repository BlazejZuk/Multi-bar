#!/bin/bash
# A setting changed on one page of the settings, or in the bar's menu, shows on every other page; and the default settings. Same setup as run.sh.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh
at() { p click $((1295+$1)) $((38+$2)); sleep ${3:-.6}; }   # in the window; it opens on the right monitor
file() { tr -d '\r' < "$CFG/${2:-design.txt}" 2>/dev/null | grep -c "^$1\$"; }
colour() { env DISPLAY=$DISPLAY import -window root -crop 1x1+$((1295+$1))+$((38+$2)) -depth 8 txt:- | grep -o '#[0-9A-F]\{6\}' | head -1; }
rm -f "$CFG"/{design,rules,monitors,log,preview,language}.txt; w reg delete 'HKCU\Software\Microsoft\Windows\CurrentVersion\Run' /v MultiBar /f >/dev/null
{ echo labels=0; echo seen=1; for n in 0 1; do monitor $n; printf 'pin=Left\t%sleft.exe\t\t\tC:\\t\n' "$B"; done; } > "$CFG/settings.txt"
printf 'multi-bar design 1\nlabels=0\nmode=1\nback=#FFFF0000\n' > "$CFG/design.txt"; echo bar=1 > "$CFG/rules.txt"
p move 1900 420; (w MultiBar.exe --quiet >/dev/null &); sleep 2.5; (w MultiBar.exe --settings >/dev/null &); sleep 2.5; shot $PFX/p_home.png
off=$(colour 1155 668)   # "Start with Windows" on Home, then on General
at 480 22; at 1169 161 1; at 40 22 1; check "a change in General shows on Home" "$([ "$(colour 1155 668)" != "$off" ] && echo on)" on
at 1167 668 1; at 480 22 1; shot $PFX/p_general.png; check "and back" "$(colour 1155 161)" "$off"
# from the bar's menu, while the window is open
p click 640 776 r; sleep .6; p click 700 632; sleep 1; at 900 100 1; check "a change in the bar's menu as well" "$([ "$(colour 1155 161)" != "$off" ] && echo on)" on
p click 640 776 r; sleep .6; p click 700 616; sleep .8; p click 1014 621; sleep 1   # Buttons and layout > Show window titles
at 290 22; at 547 153 1; check "neither takes the other's change back" "$(file labels=0) $(file click=1) $(file back=#FFFF0000)" "0 1 1"
# everything as it came
at 480 22; at 1105 507 1; shot $PFX/p_ask.png; key key Return; sleep 1.5; shot $PFX/p_default.png
check "the default settings" "$(file 'back=.*') $(file click=1) $(file bar=1 rules.txt)" "0 0 0"
at 222 72 1.5; check "undo brings the design back" "$(file back=#FFFF0000)" 1
finish
