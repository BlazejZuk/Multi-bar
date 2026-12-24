#!/bin/bash
# Three monitors in a row, or four in two rows: D=:10 PFX=/tmp/wp4 test/monitors.sh, D=:11 PFX=/tmp/wp5 test/monitors.sh
# with displays of 3840x800 and 2560x1600 (see setup.sh).
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh
read W H < <(env DISPLAY=$DISPLAY xdotool getdisplaygeometry); cols=$((W/1280)); N=$((cols*H/800))
X() { echo $(($1%cols*1280)); }; Y() { echo $(($1/cols*800)); }   # where a monitor starts
{ echo "labels=1"; for n in $(seq 0 $((N-1))); do monitor $n
printf 'pin=Left\t%sleft.exe\tLeft 100 100\t\tC:\\t\n' "$B"; printf 'pin=Solo\t%ssolo.exe\tSolo 150 250 single\t\tC:\\t\n' "$B"; done; } > "$CFG/settings.txt"
at() { p list | grep -a "TestApp|$1|" | sed 's/.*mon@//' | tr -d '\r' | sort -n | tr '\n' ' ' | sed 's/ $//'; }
rm -f "$CFG/log.txt" "$CFG/design.txt"; (w MultiBar.exe --quiet &); sleep 3
check "a bar on every monitor" "$(bars)" $N; shot $PFX/m_bars.png
last=$((N-1)); lx=$(X $last); ly=$(Y $last)
p click $((lx+122)) $((ly+776)); sleep 2; check "an app opens on the last monitor" "$(p list | grep -a 'TestApp|Solo|' | cut -d'|' -f3 | awk -F, -v x=$lx -v y=$ly '{print ($1>=x && $1<x+1280 && $2>=y && $2<y+800)}')" 1
p click $((lx+122)) $((ly+776)) r; sleep .8; shot $PFX/m_menu.png; key key Escape
p drag $((lx+122)) $((ly+776)) 700 776; sleep 1.2; check "dragging its button moves it to the first" "$(p list | grep -a 'TestApp|Solo|' | cut -d'|' -f3 | awk -F, '{print ($1<1280 && $2<800)}')" 1
# the second monitor without a bar: its windows are on the main one
{ echo "multi-bar design 1"; monitor 1 | sed 's/^monitor=/monitor: /'; echo "multi-bar design 1"; echo none=1; } > "$CFG/design.txt"
w taskkill /f /im MultiBar.exe >/dev/null; sleep .5; w taskkill /f /im MultiBar.exe >/dev/null; closeall; (w MultiBar.exe --quiet &); sleep 3
check "one monitor has no bar" "$(bars)" $((N-1))
(w 'C:\t\left.exe' Away 1500 100 >/dev/null &); sleep 1.8; shot $PFX/m_none.png
p click 1700 300; p click 74 776; sleep .8; check "a click on the main bar minimizes the window there" "$(st Away)" min
p click 74 776; sleep .8; check "and brings it back, on its own monitor" "$(st Away) $(at Away)" "normal fg 1280"
p click 1354 776; sleep 1.5; check "nothing starts where the bar would be" "$(p list | grep -ac TestApp)" 1
finish | head -40
