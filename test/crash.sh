#!/bin/bash
# What happens after a crash: the bars come back, but not again and again, and never after Exit. Same setup as run.sh.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh; rm -f "$CFG"/{log,design,language}.txt; echo seen=1 > "$CFG/settings.txt"
w reg add 'HKLM\Software\Microsoft\Windows NT\CurrentVersion\AeDebug' /v Debugger /d 'cmd /c exit' /f >/dev/null   # Wine's debugger would keep what crashed
copies() { local n=0 q; for q in $(pgrep -f "RustyBar.exe.*$1"); do grep -qzx "WINEPREFIX=$PFX" /proc/$q/environ 2>/dev/null && n=$((n+1)); done; echo $n; }
theirs() { p list | grep -ac Shell_Sec; }   # Windows' own taskbars
said() { grep -ac "$1" "$CFG/log.txt"; }
until_() { local i; for i in $(seq 24); do [ "$(bars)" = "$1" ] && break; sleep .25; done; sleep ${2:-.7}; }
crash() { p crash ${1:-RustyBar.Bar}; sleep .5; until_ ${2:-2}; }
(w test/testapp.exe Bar1 0 752 cls=Shell_SecondaryTrayWnd w=1280 h=48 &); (w test/testapp.exe Bar2 1280 752 cls=Shell_SecondaryTrayWnd w=1280 h=48 &); sleep 1
start() { (w RustyBar.exe $1 >/dev/null &); until_ 2; }
start --quiet; check "it runs with a second copy that waits" "$(bars) $(copies --watch) $(theirs)" "2 1 0"
# messages from strangers, with an address where nothing is
for m in "RustyBar.Bar 32772" "RustyBar.Main 32775" "RustyBar.Main 536 32787"; do set -- $m; p post $1 $2 ${3:-0} 66 >/dev/null; p post $1 $2 ${3:-1} 66 >/dev/null; done; sleep 1
start --settings; sleep 1; p post RustyBar.Designer 736 96 66 >/dev/null; sleep 1
check "messages from other programs do no harm" "$(bars) $(copies --settings) $(said 'ended by an error')" "2 1 0"
p post RustyBar.Designer 16 0 0 >/dev/null; sleep 1
start; sleep 1   # started once more it opens the settings, and must not pass for the bars
crash; check "after a crash the bars come back" "$(bars) $(theirs) $(copies --again) $(copies --watch) $(said 'starting it again')" "2 0 1 1 1"
pid=; for q in $(pgrep -f 'RustyBar.exe.*--watch'); do grep -qzx "WINEPREFIX=$PFX" /proc/$q/environ && kill -9 $q; done; sleep 2
check "a second copy that is gone is replaced" "$(copies --watch) $(said 'watchdog is gone') $(bars)" "1 1 2"
crash; crash; check "after more crashes they are back as well" "$(bars) $(theirs) $(said 'starting it again')" "2 0 3"
crash RustyBar.Bar 0; sleep 2; check "but not again and again: then Windows has its taskbar back" "$(bars) $(theirs) $(copies --again) $(said 'stays closed')" "0 2 0 1"
shot $PFX/x_closed.png; check "and it says so" "$(p list | grep -ac '^#32770|RustyBar')" 1
key key Return; sleep 1; w taskkill /f /im RustyBar.exe >/dev/null; sleep .5
: > "$CFG/log.txt"; start --quiet; p post RustyBar.Main 16 0 0 >/dev/null; sleep 4
check "after Exit it stays closed, and Windows has its taskbar back" "$(bars) $(copies) $(theirs) $(said 'starting it again')" "0 0 2 0"
start --quiet; pid=$(p pid RustyBar.Bar | tr -d '\r'); w taskkill /f /pid $pid >/dev/null; sleep 4
check "the same when Task Manager ends it" "$(bars) $(copies) $(theirs) $(said 'starting it again')" "0 0 2 0"
finish
