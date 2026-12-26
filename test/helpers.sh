# source me after env.sh: settings folder, reading the state of windows, counting results
mkdir -p $PFX/drive_c/users/root/AppData/Roaming/RustyBar; CFG=$PFX/drive_c/users/root/AppData/Roaming/RustyBar; B='C:\t\'
quit() { local i; for i in 1 2 3; do w taskkill /f /im RustyBar.exe | grep -q terminated || break; done; }   # Wine ends only one at a time
for f in rules monitors last; do : > "$CFG/$f.txt"; done   # another test can have left some
w wineboot -k; pass=0; fail=0; p list >/dev/null; sleep 1.5   # Wine remembers the monitors of the last display at first
check() { if [ "$2" = "$3" ]; then echo "ok    $1"; pass=$((pass+1)); else echo "FAIL  $1: got '$2', expected '$3'"; fail=$((fail+1)); fi; }
on() { p list | grep -a "TestApp|$1|" | sed 's/.*mon@//' | tr -d '\r' | tr '\n' ' ' | sed 's/ $//'; }
st() { p list | grep -a "TestApp|$1|" | cut -d'|' -f4 | tr -d '\r'; }
bars() { p list | grep -ac 'RustyBar.Bar'; }
# Until all are gone: with several copies running, one kill can miss some.
closeall() { for i in 1 2 3 4; do for e in left jumpy solo; do w taskkill /f /im $e.exe >/dev/null; done; sleep .5; p list | grep -aq 'TestApp|' || break; done; sleep .5; }
key() { env DISPLAY=$DISPLAY xdotool "$@"; sleep 1; }
monitor() { echo "monitor=\\\\?\\DISPLAY#Default_Monitor#000$1&0000#{E6F07B5F-EE97-4A90-B076-33F57BF4EAA7}"; }
finish() { check "no value that the program shares is used by two at once" "$(cat "$CFG/log.txt" 2>/dev/null | grep -ac 'shared data')" 0; w taskkill /f /im RustyBar.exe >/dev/null; w taskkill /f /im RustyBar-test.exe >/dev/null; w taskkill /f /im testapp.exe >/dev/null
echo "$pass passed, $fail failed"; cat "$CFG/log.txt"; }
