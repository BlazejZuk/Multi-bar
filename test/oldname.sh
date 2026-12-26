#!/bin/bash
# RustyBar takes over from MultiBar, its name up to 0.14. Same setup as run.sh, with the MultiBar.exe of 0.14: OLD=/path/MultiBar.exe test/oldname.sh
# (from the download of that release). Other tests may not use the same prefix meanwhile.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh; [ -f "$OLD" ] || { echo "no OLD"; exit 1; }
R=$PFX/drive_c/users/root/AppData/Roaming; O=$R/MultiBar; U='C:\users\root\AppData\Roaming\'; RUN='HKCU\Software\Microsoft\Windows\CurrentVersion\Run'
AP='HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
cp "$OLD" $PFX/drive_c/t/MultiBar.exe; mkdir -p /tmp/keep$$; mv "$CFG" /tmp/keep$$/; rm -rf "$O"; mkdir -p "$O"/{designs,pictures,icons}
{ echo seen=7; for n in 0 1; do monitor $n; printf 'pin=Left\t%sleft.exe\tLeft 100 100\t\tC:\\t\n' "$B"; done; } > "$O/settings.txt"
printf 'multi-bar design 1\nlabels=0\nnightDesign=Multi-bar\nappDesigns=left.exe=Multi-bar;solo.exe=Neon grid\n' > "$O/design.txt"
printf 'multi-bar design 1\nheight=60\n' > "$O/designs/Mine ą.multibar"; echo x > "$O/pictures/Cat 1.mbpic"; echo i > "$O/icons/5.png"
printf 'Left\tC:\\t\\left.exe\t\t\t\t%sMultiBar\\icons\\5.png\r\n' "$U" > "$O/icons.txt"; printf en > "$O/language.txt"
w reg add "$RUN" /v MultiBar /d '"C:\t\MultiBar.exe"' /f >/dev/null; w reg add "$AP" /v MultiBar /t REG_BINARY /d 030000000102030405060708 /f >/dev/null
(w 'C:\t\MultiBar.exe' --quiet >/dev/null &); sleep 3; check "the old one runs" "$(p list | grep -ac MultiBar.Bar)" 2
before=$(cd "$O"; find . -type f ! -name log.txt | sort | xargs -d '\n' md5sum)
(w RustyBar.exe --quiet >/dev/null &); sleep 5
check "the old one is closed" "$(p list | grep -ac 'MultiBar\.')" 0; check "the new bars are there" "$(bars)" 2
check "all files came along" "$(cd "$CFG"; find . -type f ! -name log.txt ! -name "*.old" | sort | tr '\n' ' ')" "./design.txt ./designs/Mine ą.rustybar ./icons.txt ./icons/5.png ./language.txt ./pictures/Cat 1.mbpic ./settings.txt "
check "the pins" "$(grep -c left.exe "$CFG/settings.txt")" 2
check "the design, with the new name of the standard one" "$(tr -d '\r' < "$CFG/design.txt" | sort | tr '\n' ' ')" "appDesigns=left.exe=RustyBar;solo.exe=Neon grid labels=0 nightDesign=RustyBar rustybar design 1 "
check "the chosen icon is the copy" "$(cut -f6 "$CFG/icons.txt" | tr -d '\r\n')" "${U}RustyBar\\icons\\5.png"
check "the old folder is as it was" "$(cd "$O"; find . -type f ! -name log.txt | sort | xargs -d '\n' md5sum)" "$before"
check "it starts with Windows instead of the old one" "$(w reg query "$RUN" | grep -c RustyBar.exe) $(w reg query "$RUN" | grep -c MultiBar)" "1 0"
check "and stays off if Task Manager had it off" "$(w reg query "$AP" | grep -a RustyBar | grep -c 0300000001)" 1
shot $PFX/o_new.png
(w 'C:\t\MultiBar.exe' --quiet >/dev/null &); sleep 3; check "an old one started later puts up no bars" "$(p list | grep -ac MultiBar.Bar) $(bars)" "0 2"
w taskkill /f /im MultiBar.exe >/dev/null; quit
# a second start changes nothing, also when the old folder has changed
echo seen=9 > "$O/settings.txt"; (w RustyBar.exe --quiet >/dev/null &); sleep 3; check "the old folder is read only once" "$(grep -c left.exe "$CFG/settings.txt")" 2; quit
# the settings window alone
rm -rf "$CFG"; (w RustyBar.exe --design >/dev/null &); sleep 3; check "the settings window brings the designs too" "$(ls "$CFG/designs")" "Mine ą.rustybar"; quit
cp "$CFG/log.txt" /tmp/oldname.log 2>/dev/null; w reg delete "$RUN" /v RustyBar /f >/dev/null; w reg delete "$AP" /v RustyBar /f >/dev/null; rm -rf "$O" "$CFG"; mv /tmp/keep$$/RustyBar "$CFG"; rmdir /tmp/keep$$
finish | grep -a passed
