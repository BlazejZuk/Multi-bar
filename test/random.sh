#!/bin/bash
# Another design each time the PC starts. Ending Wine is the end of a session, as shutting down is. Same setup as run.sh.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh
at() { p click $((1295+$1)) $((38+$2)); sleep ${3:-.6}; }
name() { cat "$CFG/random.txt" 2>/dev/null | tr -d '\r'; }
start() { (w RustyBar.exe --quiet >/dev/null &); sleep 2.5; }
is() { [ "$1" = "$2" ] && echo same || echo another; }
rm -f "$CFG"/{design,rules,monitors,log,preview,language,random}.txt; echo seen=1 > "$CFG/settings.txt"
printf 'rustybar design 1\nlabels=0\nmode=1\nback=#FFFF0000\ndaily=1\ndailyStart=1\n' > "$CFG/design.txt"
p move 1900 420; start; a=$(name); check "a design is picked" "$([ -n "$a" ] && echo yes)" yes; quit
start; check "it stays when RustyBar starts again" "$(name)" "$a"; quit
w wineboot -k; sleep 1; p move 1900 420; start; b=$(name); check "a new session has another ($a, $b)" "$(is "$a" "$b")" another
(w RustyBar.exe --settings >/dev/null &); sleep 2.5; at 290 22; shot $PFX/n_before.png; at 654 625 1.5; shot $PFX/n_after.png
check "Another one now ($(name))" "$(is "$b" "$(name)")" another
check "the bars show it" "$(is "$(convert $PFX/n_before.png -crop 1280x48+0+752 rgb:- | md5sum)" "$(convert $PFX/n_after.png -crop 1280x48+0+752 rgb:- | md5sum)")" another
check "the saved design stays" "$(tr -d '\r' < "$CFG/design.txt" | grep -c '^back=#FFFF0000$')" 1
finish
