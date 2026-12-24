#!/bin/bash
# Behaviour tests on two fake 1280x800 monitors under Wine. Needs the display from test/env.sh.
cd "$(dirname "$0")/.."; . test/env.sh
. test/helpers.sh
{ echo "labels=1"; for n in 0 1; do monitor $n
printf 'pin=Left\t%sleft.exe\tLeft 100 100\t\tC:\\t\n' "$B"
printf 'pin=Jumpy\t%sjumpy.exe\tJumpy 100 200 delay=800 jump=900\t\tC:\\t\n' "$B"
printf 'pin=Solo\t%ssolo.exe\tSolo 150 250 single\t\tC:\\t\n' "$B"; done; } > "$CFG/settings.txt"
rm -f "$CFG/log.txt" "$CFG/design.txt"
[ -n "$WINBAR" ] && { (w test/testapp.exe Bar1 0 752 cls=Shell_SecondaryTrayWnd w=1280 h=48 &) ; (w test/testapp.exe Bar2 1280 752 cls=Shell_SecondaryTrayWnd w=1280 h=48 &); sleep 2; check "windows bars start visible" "$(p list | grep -ac Shell_Sec)" 2; }
(w 'C:\t\solo.exe' Early 100 100 tray &) ; sleep 1.5; (w MultiBar.exe --quiet &) ; sleep 3
check "one bar per monitor" "$(bars)" 2
[ -n "$WINBAR" ] && check "windows bars hidden" "$(p list | grep -ac Shell_Sec)" 0
grep -qa "tray icon added: solo.exe" "$CFG/log.txt"; check "icons of programs already running are collected" $? 0; closeall
# buttons: start 4-48, then 44 wide pins every 48 px; an open window is 160 wide
p click 1354 776; sleep 2.5
check "app that likes monitor 1 opens on monitor 2" "$(on Left)" 1280
p click 74 776; sleep 2.5
check "same app from bar 1 opens on monitor 1 too" "$(on Left | tr ' ' '\n' | sort -n | tr '\n' ' ')" "0 1280 "
closeall
p click 1402 776; sleep 5
check "slow app that jumps back ends on monitor 2" "$(on Jumpy)" 1280
closeall
p click 170 776; sleep 2.5; check "single-window app opens on monitor 1" "$(on Solo)" 0
p click 1450 776; sleep 3; check "and comes over when clicked on bar 2" "$(on Solo)" 1280
shot $PFX/t_open.png
p click 1470 776; sleep 1; check "click on the active window minimizes it" "$(st Solo)" min
p click 1470 776; sleep 1; check "another click restores it" "$(st Solo)" "normal fg"
# jump lists
w test/jumplists.exe self >/dev/null; check "jump list files are read, damaged ones refused" $(w test/jumplists.exe self | grep -c 'name ok, content ok (5 lines), damaged files accepted 0') 1
w test/jumplists.exe write 'C:\t\left.exe'
p click 1354 776 r; sleep 1; shot $PFX/t_jump.png
IFS=, read l t r b < <(p list | grep -a '#32768' | head -1 | cut -d'|' -f3)
p click $((l+50)) $((t+30)); sleep 3
check "a jump list entry opens on the monitor it was clicked on" "$(p list | grep -a '^Notepad|' | sed 's/.*mon@//' | tr -d '\r')" 1280
w taskkill /f /im notepad.exe >/dev/null; sleep .5
# the Windows key goes by the monitor in use; Win+letter is left alone
wk() { grep -a "windows key: start on" "$CFG/log.txt" | sed 's/.*DISPLAY//' | tr -d '\r' | tr '\n' ' '; }
(w 'C:\t\left.exe' Keys 1500 100 &); sleep 2; p click 1600 300; key key Super_L
p drag 1430 776 700 776; sleep .5; p click 300 300; key key Super_L; key key super+z
check "windows key picks the monitor in use" "$(wk)" "2 1 "
w taskkill /f /im left.exe >/dev/null; sleep .5
# badges and progress: the bar shows green where the progress is, and not past it
w 'C:\t\left.exe' Badge 1400 100 badge >/dev/null & sleep 2.5
shot $PFX/t_badge.png
px() { convert $PFX/t_badge.png -format "%[pixel:p{$1,794}]" info: | grep -c 'srgb(38,166,65)'; }
check "progress shows on the button" "$(px 1380) $(px 1480)" "1 0"
w taskkill /f /im left.exe >/dev/null; sleep 1
# previews
pv() { p list | grep -ac MultiBar.Preview; }
p click 1900 300; p move 1470 776; sleep 1.2; check "hovering a button shows a preview" "$(pv)" 1
shot $PFX/t_preview.png
p move 1900 300; sleep 1; check "and moving away hides it" "$(pv)" 0
w 'C:\t\left.exe' Cover 1500 100 >/dev/null & sleep 1.5   # its button pushes Solo to the right
p move 1600 776; sleep 1.2; IFS=, read l t r b < <(p list | grep -a MultiBar.Preview | cut -d'|' -f3)
p click $(((l+r)/2)) $(((t+b)/2+10)); sleep 1; check "clicking the preview switches to the window" "$(st Solo)" "normal fg"
p click 1900 600; p move 1420 776; sleep 1.2; IFS=, read l t r b < <(p list | grep -a MultiBar.Preview | cut -d'|' -f3)
p click $((r-20)) $((t+18)); sleep 1; check "the preview's X closes the window" "$(on Cover)" ""
p drag 1470 776 700 776; sleep 1; check "dragging the button to bar 1 moves the window" "$(on Solo)" 0
p click 170 776 r; sleep 1; shot $PFX/t_menu.png; w test/probe.exe click 210 560 >/dev/null; sleep 1
p click 600 300; closeall
(w 'C:\t\left.exe' Max 100 100 max &); sleep 2
p drag 130 776 1700 776; sleep 1.5
check "maximized window moves and stays maximized" "$(on Max) $(st Max | cut -c1-3)" "1280 max"
closeall
(w 'C:\t\left.exe' Full 1280 0 w=1280 h=800 &); sleep 2.5
check "fullscreen covers only its own bar" "$(p list | grep -a MultiBar.Bar | grep -a ' top' | cut -d'|' -f3)" "0,752,1280,800"
closeall; sleep 1; check "bar returns after fullscreen" "$(p list | grep -a MultiBar.Bar | grep -ac ' top')" 2
# tray icons: start two programs, one before and one after the bar knew about it
icon() { p list | grep -a "TestApp|Heard" | cut -d'|' -f2; }
(w 'C:\t\left.exe' Trayed 100 100 tray &); sleep 2
p click 2376 776; sleep 1; check "pop-up opens" "$(p list | grep -ac MultiBar.Tray)" 1
shot $PFX/t_tray.png
read x y < <(p list | grep -a MultiBar.Tray | cut -d'|' -f3 | awk -F, '{print $1+28, $2+28}')
p move $x $y; sleep .6; shot $PFX/t_tip.png
check "hovering a tray icon shows its name" "$(p list | grep -a '^tooltips_class32' | grep -c .)" 1
p click $x $y; sleep .7; check "left click reaches the program" "$(icon)" "Heard L S"
p click $x $y r; sleep .7; check "right click reaches the program" "$(icon)" "Heard L S R C"
p click 1700 300; sleep .7; check "clicking elsewhere closes the pop-up" "$(p list | grep -ac MultiBar.Tray)" 0
w reg add 'HKCU\Control Panel\NotifyIconSettings\1' /v ExecutablePath /d 'C:\t\left.exe' /f >/dev/null
w reg add 'HKCU\Control Panel\NotifyIconSettings\1' /v IsPromoted /t REG_DWORD /d 1 /f >/dev/null
sleep 4; shot $PFX/t_tray2.png
p click 1094 776; sleep .7; check "an icon kept visible is on bar 1" "$(icon)" "Heard L S R C L S"
p click 2376 776; sleep .7; check "and on bar 2" "$(icon)" "Heard L S R C L S L S"
w reg delete 'HKCU\Control Panel\NotifyIconSettings\1' /f >/dev/null
closeall
[ -n "$WINBAR" ] && { w taskkill /f /fi "WINDOWTITLE eq none" >/dev/null; for q in $(pgrep -f 'MultiBar.exe --quiet'); do grep -qa "WINEPREFIX=$PFX" /proc/$q/environ && kill -9 $q; done; sleep 2.5
check "after a crash the windows bars come back" "$(p list | grep -ac Shell_Sec)" 2; }
finish
