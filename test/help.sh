#!/bin/bash
# The "?" beside every setting: the short text under the mouse, the whole one by a click and by F1, and what a screen reader gets. Same setup as run.sh.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh; C=RustyBar.Designer
x() { p access $C | tr -d '\r'; }; k() { p keys "$@"; sleep .4; }; now() { local a n; a=$(x); n=$(head -1 <<<"$a" | sed 's/.*at //'); grep -a "^$n|" <<<"$a" | cut -d'|' -f4; }
where() { x | awk -F'|' -v n="$1" '$4==n {print $NF; exit}'; }   # left,top,width,height
to() { local r; IFS=, read -ra r <<<"$(where "$1")"; p ${2:-move} $((r[0]+r[2]/2)) $((r[1]+r[3]/2)); sleep .7; }
says() { x | awk -F'|' -v t="$1" '$2==41 && index($4,t)' | wc -l; }   # 41: words on the page
reach() { p reach $C 0 "$1" >/dev/null; sleep .5; }; file() { tr -d '\r' 2>/dev/null < "$CFG/design.txt" | grep -c "^$1"; }
part() { env DISPLAY=$DISPLAY import -window root -crop $1 -depth 8 rgb:- | md5sum; }
rm -f "$CFG"/{design,rules,monitors,preview,language,log}.txt; { echo labels=0; echo seen=1; monitor 0; monitor 1; } > "$CFG/settings.txt"
p move 1900 420; (w RustyBar.exe --settings >/dev/null &); sleep 3; x >/dev/null; p move 1900 60; sleep .5
Q='About “Show desktop clears only its own monitor”'; S='Show desktop clears only its own monitor'
check "the settings changed most often have it, and it is on" "$(x | awk -F'|' -v n="$S" '$2==44 && $4==n {print substr($3, length($3)-1)}')" 10
check "every switch on the page has a ?" "$(x | awk -F'|' '$2==44 {print $4}' | while read -r n; do x | grep -qF "About “$n”" || echo "$n"; done)" ""
reach "$S"; p move 1900 60; sleep .4; IFS=, read -ra r <<<"$(where "$Q")"; box=300x40+$((r[0]-20))+$((r[1]-60)); before=$(part $box)
to "$Q"; [ "$(part $box)" != "$before" ]; check "the mouse on it brings the short text" $? 0; shot $PFX/q_tip.png
p move 1900 60; sleep .6; check "and it goes with the mouse" "$(part $box)" "$before"
to "$Q" click; check "a click opens the whole text" "$(says 'A second click brings the same windows back')" 1; shot $PFX/q_help.png
a=$(part 1270x790+1290+10); sleep .5; [ "$(part 1270x790+1290+10)" != "$a" ]; check "its picture moves" $? 0
to Off click; check "the other choice can be looked at" "$(says 'All monitors are cleared, as Windows does it.')" 1
check "and changes nothing" "$(file desktopOne)" 0
k 27; check "Escape closes it" "$(says 'A second click brings')" 0
reach "$S"; k 112; check "F1 opens it for the setting with the keyboard" "$(now) $(says 'Only the monitor of that bar is cleared')" "Close 1"
k 9 37; check "Tab and an arrow choose the other picture" "$(now) $(says 'All monitors are cleared')" "Off 1"
k 112; check "F1 closes it, and the keyboard is back" "$(now)" "$S"
check "Tab does not stop at the ?" "$(k 9; now | grep -c About)" 0
p press $C 0 "$Q" >/dev/null; sleep .7; check "a screen reader can press the ?" "$(now)" Close; k 27
n='Click on an app with several windows'; key key ctrl+f; key type 'several windows'; p press $C 0 "About “$n”" >/dev/null; sleep .7
check "what rests now can be asked about too" "$(now) $(says 'What a click does when several windows share one button')" "Close 1"; shot $PFX/q_rests.png; k 27
finish
