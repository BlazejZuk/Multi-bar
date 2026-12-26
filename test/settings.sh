#!/bin/bash
# The window with the settings: its sections, and that a change there reaches the bars at once. Same setup as run.sh.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh
at() { p click $((1295+$1)) $((38+$2)); sleep ${3:-.6}; }   # in the window; it opens on the right monitor
file() { tr -d '\r' < "$CFG/${2:-design.txt}" 2>/dev/null | grep -c "^$1\$"; }
rm -f "$CFG"/{design,rules,monitors,log}.txt; { echo labels=0; echo seen=1; for n in 0 1; do monitor $n; printf 'pin=Left\t%sleft.exe\t\t\tC:\\t\n' "$B"; done; } > "$CFG/settings.txt"
p move 1900 420; (w RustyBar.exe --quiet >/dev/null &); sleep 2.5
p click 1900 776 r; sleep .6; shot $PFX/s_menu.png; p click 1960 575; sleep 2.5
check "the bar's menu opens the settings" "$(p list | grep -ac RustyBar.Designer)" 1; shot $PFX/s_home.png
at 290 22; shot $PFX/s_behaviour.png; at 547 153 1; check "a change in Behaviour counts at once" "$(file click=1)" 1
at 350 68; check "undo as well" "$(file click=1)" 0
# a design that is being tried out stays in the designer
at 390 22; at 300 460 1; check "a click on a design does not touch the bars" "$(file labels=0)" 1; at 700 460 1; shot $PFX/s_designer.png
at 290 22; at 547 153 1; check "and it stays there when another setting is saved" "$(file click=1) $(file centre=.*)" "1 0"
# one monitor
at 125 22; at 800 200; shot $PFX/s_monitor.png; at 765 487 1.2; check "a monitor gets a design of its own" "$(grep -ac '^monitor: ' "$CFG/design.txt") $(file show=.*)" "1 1"
shot $PFX/s_own.png; at 1120 374 1; check "and gives them to all of them" "$(grep -ac '^monitor: ' "$CFG/design.txt")" 0
# rules for apps
at 205 22; shot $PFX/s_apps.png; at 1000 173; at 1000 230 1; check "a rule for all apps is saved" "$(file bar=1 rules.txt)" 1
at 480 22; shot $PFX/s_general.png
# another language counts at once, in the window and on the bars
at 1000 283; at 1000 374 1.5; shot $PFX/s_polish.png; check "the window speaks Polish" "$(tr -d '\r' < "$CFG/language.txt") $(p list | grep -a RustyBar.Designer | grep -ac ustawienia)" "pl 1"
p click 1900 776 r; sleep .6; shot $PFX/s_menupl.png; key Escape; rm -f "$CFG/language.txt"
(w RustyBar.exe --design >/dev/null &); sleep 2; shot $PFX/s_again.png; check "a second copy only shows the first one" "$(p list | grep -ac RustyBar.Designer)" 1
rm -f "$CFG"/{design,rules}.txt
finish
