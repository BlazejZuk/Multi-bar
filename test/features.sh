#!/bin/bash
# Grouping, dropping, media buttons, number keys, bell, centring and hiding. Same setup as run.sh.
# SQLite for the bell comes with Windows but not with Wine: put any 64-bit sqlite3.dll at
# $PFX/drive_c/windows/system32/winsqlite3.dll, or those checks are skipped.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh
settings() { rm -f "$CFG/design.txt"; { printf '%s\n' "labels=0" "seen=1" "$@"; for n in 0 1; do monitor $n
printf 'pin=Left\t%sleft.exe\tLeft 100 100\t\tC:\\t\n' "$B"; printf 'pin=Jumpy\t%sjumpy.exe\tJumpy 100 200\t\tC:\\t\n' "$B"
printf 'pin=Solo\t%ssolo.exe\tSolo 150 250\t\tC:\\t\n' "$B"; printf 'pin=Mail\t\t\tMail_abc!App\t\n'; done; } > "$CFG/settings.txt"; }
app() { (w "$@" >/dev/null &); sleep 1.7; }
bar() { export RUSTYBAR_FAKE_MEDIA=left.exe; app build/RustyBar-test.exe --quiet; sleep 1.5; }
endbar() { for i in 1 2 3; do w taskkill /f /im RustyBar-test.exe >/dev/null; sleep .5; done; }   # one kill can miss a copy
fg() { p list | grep -a ' fg' | cut -d'|' -f2 | tr -d '\r'; }
pv() { p list | grep -a RustyBar.Preview | cut -d'|' -f3; }
rm -f "$CFG/log.txt" "$CFG/monitors.txt"; echo hello > $PFX/drive_c/t/note.txt; cp test/testapp.exe $PFX/drive_c/t/extra.exe
N=$PFX/drive_c/users/root/AppData/Local/Microsoft/Windows/Notifications; mkdir -p $N; python3 -I test/fakenotes.py $N/wpndatabase.db
settings group=1; bar
# several windows behind one button
app 'C:\t\left.exe' One 100 100; app 'C:\t\left.exe' Two 300 150; app 'C:\t\left.exe' Far 1500 100
p click 900 300; p move 74 776; sleep 1.2; shot $PFX/f_group.png
IFS=, read l t r b < <(pv); check "one preview holds both windows" "$((r-l > 300))" 1
p click $((l+(r-l)/4)) $((t+90)); sleep .8; check "clicking a picture switches to that window" "$(fg)" One
p click 74 776; sleep .5; check "clicking the button shows the windows at once" "$(pv | wc -l)" 1
IFS=, read l t r b < <(pv); p click $(((l+r)/2)) $((b-20)); sleep .6
check "the play button reaches the player" "$(grep -ac 'pretend player: button 0' "$CFG/log.txt")" 1
shot $PFX/f_media.png
x=$((l+(r-l)/2-19)); p move $((x-30)) $((t+18)); p click $x $((t+18)); sleep 1; check "X closes one window and the preview stays" "$(on One) $(pv | wc -l)" " 1"
p move 900 300; sleep 1; check "and it leaves with the mouse" "$(pv | wc -l)" 0
# number keys
app 'C:\t\left.exe' One 100 100; key key super+1; check "Win+1 goes to the next window of the app" "$(fg)" Two
key key super+1; check "and on to the other" "$(fg)" One
key key super+3; sleep 1.5; check "Win+3 starts the third pin" "$(on Solo)" 0
key key super+3; check "again minimizes it" "$(st Solo)" min
p click 1600 300; sleep .5; p list >/tmp/state; key key super+3; sleep 1.5; check "on the other monitor it starts there" "$(on Solo | tr ' ' '\n' | sort -n | tr '\n' ' ')" "0 1280 "
check "none of this opened Start" "$(grep -ac 'start on' "$CFG/log.txt")" 0
# with Start open, Windows refuses to change the front window, so Start has to go first
cp test/testapp.exe "$PFX/drive_c/t/SearchHost.exe"; app 'C:\t\SearchHost.exe' Start 700 300 cls=Windows.UI.Core.CoreWindow
check "the pretend Start menu is in front" "$(fg)" Start
p click 1454 776; sleep 1.2; check "a click on a button closes Start and shows the window" "$(fg) $(grep -ac 'closing start to show' "$CFG/log.txt")" "Solo 1"
w taskkill /f /im SearchHost.exe >/dev/null
# dragging a group to the other bar
p drag 74 776 1700 776; sleep 1.5; check "dragging a group moves all its windows" "$(on One) $(on Two)" "1280 1280"
closeall
# things from other programs
app test/testapp.exe Files 500 300 'file=C:\t\note.txt'; p drag 600 450 1450 776; sleep 2.5
check "a dropped file opens with that app, on that monitor" "$(on 'C:\\t\\note.txt')" 1280; closeall
w taskkill /f /im testapp.exe >/dev/null; app test/testapp.exe Files 500 300 'file=C:\t\extra.exe'; p drag 600 450 1402 776; sleep 1.5
check "a dropped app is pinned where it was dropped" "$(grep -a '^pin' "$CFG/settings.txt" | cut -c5-9 | tr '\t\n' '  ' | tr -s ' ')" "Left Jumpy Solo Mail Left extra Jumpy Solo Mail "
w taskkill /f /im testapp.exe >/dev/null; p move 900 300; sleep 1; shot $PFX/f_bell.png
[ -f $PFX/drive_c/windows/system32/winsqlite3.dll ] && check "notifications and badges are read" "$(w test/extras.exe | grep -ao 'readable 1, waiting 2, badges 2 of 3')" "readable 1, waiting 2, badges 2 of 3"
check "an icon with nothing in it counts as none" "$(w test/extras.exe | grep -ao 'empty icon.*' | tr -d '\r')" "empty icon 0, real icon 1"
check "the texts of a notification are read" "$(w test/extras.exe | grep -ac 'texts .Fish & chips l|two lines. .Fish & chips l|two lines.')" 1
p click 2532 776; sleep 1; shot $PFX/f_seen.png; [ -f $PFX/drive_c/windows/system32/winsqlite3.dll ] && check "opening the bell is remembered" "$(grep -ac '^seen=1.$' "$CFG/settings.txt")" 0
[ -f $PFX/drive_c/windows/system32/winsqlite3.dll ] && check "the second monitor's bell opens the notifications there" "$(p list | grep -a RustyBar.Panel | sed 's/.*mon@//' | tr -d '\r')" 1280
p click 2532 776; sleep .7; check "and closes them again" "$(p list | grep -ac RustyBar.Panel)" 0
# the bar's own menu goes by its monitor too; the remembered place of Task Manager is corrected
T=$PFX/drive_c/users/root/AppData/Local/Microsoft/Windows/TaskManager; mkdir -p $T
printf '{"A":{"Left":5},"FullPosition":{"Left":200,"Top":100,"Right":800,"Bottom":600},"Z":[1,2]}' > $T/settings.json
p click 1900 776 r; sleep .6; p click 1960 668; sleep 2
check "Task Manager opens on the bar's monitor" "$(p list | grep -ai 'task manager' | sed 's/.*mon@//' | tr -d '\r' | head -1)" 1280
check "and only its place in its file changed" "$(tr -d ' ' < $T/settings.json | grep -c '^{"A":{"Left":5},"FullPosition":{"Left":1[4-9][0-9][0-9],"Top":[0-9]*,"Right":[0-9]*,"Bottom":[0-9]*},"Z":\[1,2\]}$')" 1
w taskkill /f /im taskmgr.exe >/dev/null
# quick settings come to the bar that was clicked; the status icon is at 2418
closeall; p click 2418 776; app 'C:\t\left.exe' Quick 900 100 cls=ControlCenterWindow
check "quick settings open on the bar's monitor" "$(p list | grep -a ControlCenterWindow | sed 's/.*mon@//' | tr -d '\r')" 1280; shot $PFX/f_quick.png; w taskkill /f /im left.exe >/dev/null
endbar
check "live values in own texts" "$(w test/own.exe | tail -1 | tr -d '\r')" "own parts: 24 right, 0 wrong"
settings; printf 'rustybar design 1\nleft=own1 start apps\nown1=Open\nownOpen1=C:\\t\\left.exe Mine 100 100\n' > "$CFG/design.txt"; bar
p click 1300 776; sleep 2; check "an own part opens its program on its monitor" "$(on Mine)" 1280; shot $PFX/f_own.png; closeall; endbar
# icons on the desktop: what opens after a click there belongs to that monitor
settings; bar; app test/testapp.exe Desk 1500 100 cls=Progman; p click 1700 300; app 'C:\t\left.exe' Icon 100 100
check "an app from the desktop opens where the click was" "$(on Icon)" 1280
app 'C:\t\left.exe' Later 100 100; check "but only that one" "$(on Later)" 0
p click 1700 300; p click 300 250; app 'C:\t\left.exe' Other 100 100; check "and not after a click elsewhere" "$(on Other)" 0
# a file that opens in a window that is already there brings that window along
p click 1850 350; key search --name '^Later$' windowactivate --sync; sleep 1; check "an open window comes to the desktop that was used" "$(on Later) $(on Other)" "1280 0"
w taskkill /f /im testapp.exe >/dev/null
jumps() { grep -ac 'left.exe went to the right monitor, last input' "$CFG/log.txt"; }; j=$(jumps)
key search --name '^Other$' windowmove 1500 200; sleep .6; check "the log tells which app changed monitors by itself" "$(($(jumps)-j))" 1
closeall
# the desktop in front of a game that Windows cannot minimize: the bar is there again
tops() { p list | grep -a RustyBar.Bar | grep -ac ' top'; }
app 'C:\t\solo.exe' Game 0 0 w=1280 h=800; a=$(tops); app test/testapp.exe Raised 0 0 cls=Progman w=1280 h=800; sleep 1; check "a game behind the desktop does not hide the bar" "$a $(tops)" "1 2"
w taskkill /f /im testapp.exe >/dev/null; sleep 1.5; check "but in front of it" "$(tops)" 1; closeall
# our panel for sound and network, with the pretend speakers; it opens at 2216,377
endbar; settings; printf 'rustybar design 1\nlabels=0\npanel=2\n' > "$CFG/design.txt"; bar
panel() { p list | grep -a RustyBar.Panel | cut -d'|' -f3; }
orders() { grep -a 'pretend sound' "$CFG/log.txt" | tail -1 | tr -d '\r' | sed 's/.*order //'; }
p click 2418 776; sleep 1; check "the panel opens on the bar's monitor" "$(panel)" 2216,377,2556,742
p drag 2408 409 2330 409; sleep .8; check "its slider changes the volume" "$(orders)" "0, value 25"
p click 2245 456; sleep .5; check "an app's icon mutes it" "$(orders)" "3, value 1"
p click 2300 601; sleep .8; check "other speakers can be chosen" "$(orders)" "4, value 0"; shot $PFX/f_panel.png
p click 1700 300; sleep .5; check "a click elsewhere closes it" "$(panel)" ""
p click 2418 776; sleep .8; p click 2418 776; sleep .5; check "and so does its button" "$(panel)" ""
p click 2470 776; sleep .8; shot $PFX/f_calendar.png; check "the clock of the other monitor opens a calendar there" "$(panel | cut -d, -f1,3)" "2256,2556"
p click 2470 776; sleep .5; check "and closes it" "$(panel)" ""
# another design from the bar's menu, which keeps what clicks do and the own parts
endbar; settings; printf 'rustybar design 1\nlabels=0\nclick=1\nown1=Mine\n' > "$CFG/design.txt"; bar
p click 1900 776 r; sleep .6; shot $PFX/f_menu.png; p click 1960 611; sleep .8; shot $PFX/f_looks.png; r=$(p list | grep -a '^#32768' | cut -d'|' -f3 | sort -t, -n | tail -1); IFS=, read _ top _ bottom <<< "$r"
p click 2225 $((bottom - 3 - (bottom - top - 6) * 9 / 76)); sleep 1.5; shot $PFX/f_look.png   # Neon, the fifth from the end of 38
check "the bar's menu changes the design" "$(tr -d '\r' < "$CFG/design.txt" | grep -c '^click=1$\|^own1=Mine$\|^back=#FF0B1026$')" 3
endbar
# icons people chose; the middle of the first pin is at 74 and 1354
colour() { convert "$1" -crop 1x1+$2+$3 -format '%[hex:u]' info: | cut -c1-6; }
settings; rm -f "$CFG/design.txt"; convert -size 64x64 xc:'#FF3366' $PFX/drive_c/t/pic.png
bar; p click 74 776 r; sleep .6; shot $PFX/f_icon0.png; p click 120 741; sleep 3; key mousemove 200 723 click 1; env DISPLAY=$DISPLAY xdotool type 'C:\t\pic.png'; key key Return; sleep 1; app 'C:\t\left.exe' One 100 100; shot $PFX/f_icon.png
check "an app gets the chosen icon on both bars" "$(colour $PFX/f_icon.png 74 776) $(colour $PFX/f_icon.png 1354 776)" "FF3366 FF3366"
endbar; bar; sleep .5; shot $PFX/f_icon.png; check "and keeps it" "$(colour $PFX/f_icon.png 1354 776)" FF3366
check "in our own format" "$(ls "$CFG/icons" | grep -c 'mbpic$') $(tr -d '\r' < "$CFG/icons.txt" | grep -c 'mbpic$')" "1 1"
endbar; cp $PFX/drive_c/t/pic.png "$CFG/icons/7.png"; sed -i 's/[^\\]*mbpic/7.png/' "$CFG/icons.txt"; bar; sleep 1; shot $PFX/f_icon.png # as it was kept up to 0.15
check "an older one is taken over" "$(colour $PFX/f_icon.png 1354 776) $(ls "$CFG/icons" | grep -c 'mbpic$') $(ls "$CFG/icons" | grep -c png)" "FF3366 1 0"
closeall; endbar; rm -rf "$CFG/icons.txt" "$CFG/icons"
# a web app of a browser: its window comes with the icon of the browser. The test build gives webapp.exe an ID like Chrome's, whose picture is plain red.
cp test/testapp.exe $PFX/drive_c/t/webapp.exe; settings; printf 'pin=Music\t%swebapp.exe\t\tChrome._crx_test\tC:\\t\n' "$B" >> "$CFG/settings.txt"; bar; shot $PFX/f_web0.png
app 'C:\t\webapp.exe' Music 1500 200; p move 1546 776; sleep 1.2; shot $PFX/f_web.png; IFS=, read l t r b < <(pv)
check "a web app keeps its icon while it is open" "$(colour $PFX/f_web0.png 1546 776) $(colour $PFX/f_web.png 1546 776)" "FF0033 FF0033"
check "also in the preview" "$(convert $PFX/f_web.png -crop 60x40+$l+$t +repage txt: | grep -c '#FF0033')" 256
p move 900 300; for i in 1 2 3; do w taskkill /f /im webapp.exe >/dev/null; done; endbar
# apps with a monitor of their own
settings; rm -f "$CFG/design.txt" "$CFG/monitors.txt"; bar
app 'C:\t\left.exe' Old 100 400; p click 1354 776 r; sleep .8; p click 1440 693; sleep .5
app 'C:\t\left.exe' Home 100 100; check "an app always opens on its monitor" "$(on Home) $(on Old)" "1280 0"
sleep 2; key search --name '^Home$' windowmove 100 100; sleep 1; check "but may be moved" "$(on Home)" 0; closeall
p click 74 776; sleep 2; check "a click on a bar still counts" "$(on Left)" 0; closeall; sleep 6
p click 1354 776 r; sleep .8; shot $PFX/f_home.png; p click 1440 693; sleep .5
app 'C:\t\left.exe' Free 100 100; check "and it can be switched off" "$(on Free)" 0
closeall; endbar; rm -f "$CFG/monitors.txt"
# windows return with their monitor; with RUSTYBAR_HOME a file off.txt pretends that the last one is off
settings; rm -f "$CFG/design.txt"; MBHOME='C:\users\root\AppData\Roaming\RustyBar'; bar; MBHOME=; where() { p list | grep -a "TestApp|$1|" | cut -d'|' -f3; }
app 'C:\t\left.exe' Back 1500 200; app 'C:\t\jumpy.exe' Stay 100 300; a=$(where Back); sleep 3; echo x > "$CFG/off.txt"; sleep 1
p put Back 200 150 1; sleep 1; rm "$CFG/off.txt"; sleep 2; check "nothing moves at once" "$(on Back)" 0
sleep 4; check "windows return with their monitor" "$(where Back) $(on Stay)" "$a 0"
closeall; endbar
# what the mouse does can be changed in the design; pins end at 196, then windows, 44 wide every 48
closeall; settings; printf 'rustybar design 1\nlabels=0\npreview=0\nclick=1\nmiddle=1\nwheel=2\ntwice=3\n' > "$CFG/design.txt"; bar
app 'C:\t\left.exe' One 100 100; app 'C:\t\solo.exe' Two 300 150
p click 74 776; sleep .5; check "a click shows a window" "$(fg)" One
p click 74 776; sleep .5; check "a second click may leave it as it is" "$(fg)" One
sleep .8; check "previews can be off" "$(pv | wc -l)" 0
key mousemove 700 776 click 5; check "the wheel goes to the next window" "$(fg)" Two
key mousemove 170 776 click 2; check "a middle click closes a window" "$(on Two)" ""
key mousemove 700 776 click --repeat 2 --delay 80 1; sleep 2; check "a double click opens the designer" "$(p list | grep -ac RustyBar.Designer)" 1
closeall; endbar
# the clock on the designer's pretend desktop opens the real calendar, above it
settings; rm -f "$CFG/design.txt"; p move 1900 420; (w build/RustyBar-test.exe --design >/dev/null &); sleep 2.5; panel() { p list | grep -a RustyBar.Panel | cut -d'|' -f3; }
key mousemove 2458 323 click 1; shot $PFX/f_pretend.png; check "the preview opens our panels" "$(panel | cut -d, -f2,4)" "4,339"
# the calendar covers the clock there, so this hits its link "Notifications"
key mousemove 2458 323 click 1; check "and the link of the calendar our list" "$(panel | awk -F, '{print $3-$1}')" "$([ -f $PFX/drive_c/windows/system32/winsqlite3.dll ] && echo 360)"; endbar
# at the left and the right; the first pin is at 74, 48 further down is the next
settings; printf 'rustybar design 1\nedge=2\nlabels=0\n' > "$CFG/design.txt"; bar; shot $PFX/f_side.png
check "bars at the left" "$(p list | grep -a RustyBar.Bar | cut -d'|' -f3 | sort | tr '\n' ' ')" "0,0,48,800 1280,0,1328,800 "
p click 1304 74; sleep 2; check "their buttons open apps on their monitor" "$(on Left)" 1280
p drag 1304 74 24 500; sleep 1.5; check "and can be dragged to the other bar" "$(on Left)" 0
closeall; endbar; settings; printf 'rustybar design 1\nedge=3\nlabels=0\nautoHide=1\n' > "$CFG/design.txt"; p move 900 300; bar; sleep 1
check "bars at the right hide" "$(bars)" 0
p move 1279 400; sleep .8; check "and come to the mouse" "$(p list | grep -a RustyBar.Bar | cut -d'|' -f3)" "1232,0,1280,800"
closeall; endbar; rm -f "$CFG/design.txt"
# space at both ends of a bar: the edge of the screen still belongs to the outermost button
printf 'rustybar design 1\ninset=8\ncorner=18\nborder=1\nlabels=0\ndesktopOne=1\n' > "$CFG/design.txt"; p move 900 300; bar; app 'C:\t\left.exe' One 1500 100
p click 2559 776; sleep 1; check "show desktop answers at the very edge of the screen" "$(st One)" min
closeall; app 'C:\t\left.exe' Two 1500 100; p click 2559 799; sleep 1; check "and in the round corner" "$(st Two)" min
closeall; endbar; rm -f "$CFG/design.txt"
# centred, with all buttons, hiding itself
settings centre=1 search=1 taskview=1 widgets=1 autohide=1; p move 900 300; bar; sleep 1
check "bars hide" "$(bars)" 0
p move 1700 799; sleep .8; shot $PFX/f_hide.png; check "the bar at the mouse comes" "$(p list | grep -a RustyBar.Bar | cut -d'|' -f3)" "1280,752,2560,800"
p move 1700 400; sleep 1.5; check "and goes" "$(bars)" 0
p move 1700 799; sleep .8; p click 1944 776; sleep 2.2; check "centred buttons work" "$(on Left)" 1280
finish
