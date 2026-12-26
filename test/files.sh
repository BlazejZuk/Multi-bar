#!/bin/bash
# The files with the settings on real bars: one that another program has at the start, a copy of everything and the way back,
# a design with a name that is taken, pictures from before 0.13. Same setup as run.sh; tests/files.rs has the formats themselves.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh
at() { p click $((1295+$1)) $((38+$2)); sleep ${3:-.6}; }   # in the window; it opens on the right monitor
has() { tr -d '\r' < "$CFG/$2" 2>/dev/null | grep -c "$1"; }
colour() { env DISPLAY=$DISPLAY import -window root -crop 1x1+640+797 -depth 8 txt:- | grep -o '#[0-9A-F]\{6\}' | head -1; }
start() { (w RustyBar.exe --quiet >/dev/null &); sleep ${1:-2.5}; }
open() { (w RustyBar.exe ${1:---settings} >/dev/null &); sleep 2.5; }
asks() { p list | grep -ac '#32770'; }
clean() { quit; rm -rf "$CFG"/{designs,pictures,icons}; rm -f "$CFG"/{settings,design,rules,monitors,icons,preview,language,log}.txt "$CFG"/*.{old,damaged,new}; }
pins() { { echo labels=0; echo seen=1; for n in 0 1; do monitor $n; printf 'pin=%s\t%s%s.exe\t\t\tC:\\t\n' $1 "$B" ${1,,}; done; } > "$CFG/settings.txt"; }
design() { printf 'rustybar design 1\nlabels=0\nmode=1\nback=%s\n' "$@" > "$CFG/design.txt"; }
p move 1900 420
# files that another program has when the bars start: a virus scanner, a backup
clean; pins Left; design '#FFFF0000'; cp "$CFG/settings.txt" $PFX/t_before
AD='C:\users\root\AppData\Roaming\RustyBar'
(w test/testapp.exe "hold=$AD\\settings.txt" >/dev/null &); (w test/testapp.exe "hold=$AD\\design.txt" >/dev/null &); sleep .6; start 1.8
check "the bars start while their files are in use" "$(bars)" 2
sleep 3; check "and take the settings once they are free" "$(colour) $(has '^pin=Left' settings.txt) $(has '^back=#FFFF0000' design.txt)" "#FF0000 2 1"
shot $PFX/i_free.png
# a damaged file: the version before the last change is used, the damaged one stays
quit; cp "$CFG/design.txt" "$CFG/design.txt.old"; head -c 200 /dev/zero > "$CFG/design.txt"; start
check "the version before a damaged one is used" "$(colour) $(grep -ac 'design.txt is damaged' "$CFG/log.txt")" "#FF0000 1"
# a copy of everything, and the way back
clean; pins Left; design '#FFFF0000' ; printf 'bar=1\n' > "$CFG/rules.txt"; rm -f $PFX/drive_c/t/all.rustybarset; start; open
at 470 22 1; at 1128 383 1.5; shot $PFX/i_save.png; key type 'C:\t\all.rustybarset'; key key Return; sleep 1; shot $PFX/i_saved.png
check "a copy is saved" "$(head -c 19 $PFX/drive_c/t/all.rustybarset)" "rustybar settings 2"
clean; pins Solo; design '#FF0000FF'; start; check "other settings" "$(colour)" "#0000FF"; open
at 470 22 1; at 1127 445 1.5; key type 'C:\t\all.rustybarset'; key key Return; sleep .5; shot $PFX/i_asks.png
check "it asks, because pins open programs" "$(asks)" 1; key key Return; sleep 1.5; shot $PFX/i_used.png
now() { echo "$(colour) $(has '^pin=Left' settings.txt) $(has '^pin=Solo' settings.txt) $(has '^bar=1' rules.txt)"; }
check "the copy brings the design, the pins and the rules" "$(now)" "#FF0000 2 0 1"
key key ctrl+z; sleep 1; shot $PFX/i_undone.png; check "undo takes all of it back" "$(now)" "#0000FF 0 2 0"
key key ctrl+y; sleep 1; check "and redo brings it again" "$(now)" "#FF0000 2 0 1"
echo nonsense > $PFX/drive_c/t/all.rustybarset; at 1127 445 1.5; key type 'C:\t\all.rustybarset'; key key Return; sleep .5; key key Return
check "a file that is no copy changes nothing" "$(now)" "#FF0000 2 0 1"
# a design of one's own with a name that is taken
at 390 22 1; mine() { at 280 378 .4; key type "$1"; at 443 378 1; }
mine Mine; check "a design is saved" "$(ls "$CFG/designs" | grep -c '^Mine')" 1; shot $PFX/i_own.png
f=$(ls "$CFG"/designs/Mine*); echo '# kept' >> "$f"; at 280 378 .3; key key ctrl+a; mine Mine; shot $PFX/i_taken.png
check "a name that is taken asks first, with Cancel as the default" "$(asks)" 1; key key Escape; check "Cancel keeps the one before" "$(grep -c '# kept' "$f")" 1
at 443 378 1; key key Left Return; check "OK replaces it" "$(asks) $(grep -c '# kept' "$f")" "0 0"
# pictures that a design of before 0.13 names by their place: brought in when they are on this PC
clean; convert -size 60x40 xc:lime $PFX/drive_c/t/old.png; pins Left; design '#FFFF0000'; printf 'image=C:\\t\\old.png\nstartImage=\\\\server\\share\\a.png\n' >> "$CFG/design.txt"; start 5
check "an old picture on this PC is brought in" "$(has '^image=:' design.txt) $(ls "$CFG/pictures" | grep -c mbpic)" "1 1"
check "one elsewhere is not" "$(grep -c server "$CFG/log.txt")" 0; shot $PFX/i_old.png
clean; finish
