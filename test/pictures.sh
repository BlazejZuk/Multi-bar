#!/bin/bash
# Own pictures: brings files in, damages them, draws in the designer, and looks at the real bar. Same setup as run.sh.
# The video needs ffmpeg to make one, and gstreamer1.0-libav for Wine to read it.
cd "$(dirname "$0")/.."; . test/env.sh; . test/helpers.sh; T=$PFX/drive_c/t/pics; mkdir -p $T; export MBHOME='C:\t\pictures'; H=$PFX/drive_c/t/pictures; rm -rf $H; mkdir -p $H
convert -depth 8 -size 60x40 xc:red xc:lime xc:blue -set delay 20 -loop 0 $T/anim.gif; convert -size 900x600 plasma: $T/photo.jpg; head -c 300 $T/photo.jpg > $T/cut.jpg; echo no > $T/text.png; ffmpeg -loglevel error -y -f lavfi -i testsrc=size=640x360:rate=30 -t 2 -pix_fmt yuv420p $T/clip.mp4
convert -size 32x32 xc:red -bordercolor none \( -size 64x64 xc:none -fill lime -draw 'rectangle 16,16 47,47' \) $T/two.ico; convert -size 80x40 xc:blue $T/wide.png; head -c 60 $T/two.ico > $T/cut.ico
printf MZ > $T/cut.exe; cp RustyBar.exe $T/bar.exe
w test/pictures.exe 'C:\t' 'icon=C:\t\pics\two.ico' 'icon=C:\t\pics\wide.png' 'icon=C:\t\pics\bar.exe' 'icon=C:\t\pics\cut.ico' 'icon=C:\t\pics\cut.exe' 'icon=C:\t\pics\clip.mp4' 'icon=C:\t\pics\gone.png' 'C:\t\pics\anim.gif' 'C:\t\pics\photo.jpg' 'C:\t\pics\cut.jpg' 'C:\t\pics\text.png' 'C:\t\pics\clip.mp4' | tr -d '\r' > /tmp/pictures$DISPLAY
has() { check "$1" "$(grep -c "$2" /tmp/pictures$DISPLAY)" 1; }
has "an animation comes in with its frames and times" "^anim.gif: kept, 60 x 40, 3 frames, 600 ms"
has "a photo comes in" "^photo.jpg: kept, 900 x 600, 1 frames"
has "half a photo is no trouble" "^cut.jpg: "
has "a file that is no picture is refused" "^text.png: refused"
has "an icon comes in with its largest size" "^icon two.ico: kept, corner 00000000, middle FF00FF00"
has "a picture that is not square becomes an icon in the middle" "^icon wide.png: kept, corner 00000000, middle FF0000FF"
has "the icon of a program comes in" "^icon bar.exe: kept, corner 00"
check "what holds no picture does not become an icon" "$(grep -c '^icon .*: refused' /tmp/pictures$DISPLAY)" 4
check "damaged icons and programs do not crash it" "$(grep -c '^damaged .*: [0-9]* read' /tmp/pictures$DISPLAY)" 3
has "our own format gives back what it was given" "own format: the same comes back"
has "damaged files do not crash it" "^damaged files: "
has "names cannot lead to other folders" "elsewhere: 0"
has "a video comes in" "^clip.mp4: kept, .* [1-9][0-9]* frames"
has "a repeated picture slides along" "^sliding: 50 150 250 | 10 110 210 | 50 150 250 | in time"
has "a picture can be dark, grey and soft" "^changed colours: FF7F7F7F FF131313 soft"
has "a short preview shows both ends of a long drawing" "short preview: 4 of 4"
has "every drawing tool works, on both halves, and drawings move" "^drawing: 18 of 18 tools, 18 halves, 10 of 10 move"
has "a stroke on a moving drawing is on all its pictures" "^strokes on a moving drawing: 8 of 8 on all, 8 of 8 on one"
has "letters can be read on bright and dark pictures" "^letters: dark white dark white white white white white *$"
has "tray icons show on every picture, and films that start dark count as bright" "^tray icons: seen seen seen seen seen seen dark letters"
has "a design takes its pictures along" "comes back whole"
has "broken design files do no harm" "survived, 0 left"
check "outside pictures were read with low trust" "$(grep -ac 'does not start' $H/log.txt)" 0
# the bar shows the animation, and it moves
A=$(ls $H/pictures | grep '^anim' | head -1); A=":${A%.mbpic}"
printf 'rustybar design 1\r\nimage=%s\r\nimageFit=4\r\nleft=start\r\nright=\r\nlabels=0\r\n' "$A" > $H/design.txt; printf 'seen=1\r\n' > $H/settings.txt
(w RustyBar.exe --quiet >/dev/null &); sleep 4
seen=$(for i in 1 2 3 4 5 6 7 8 9 10 11 12; do import -window root -crop 1x1+700+776 -depth 8 txt:- | tail -1 | grep -o '#[0-9A-F]*' | head -1; sleep .07; done | sort -u | tr '\n' ' ')
check "the animation plays on the bar" "$seen" "#0000FF #00FF00 #FF0000 "
pids=$(for p in $(pgrep -f 'RustyBar.exe --quiet'); do grep -qzx "WINEPREFIX=$PFX" /proc/$p/environ 2>/dev/null && echo $p; done | tr '\n' ' ');   # not those of tests at the same time
cpu() { cat $(for p in $pids; do echo /proc/$p/stat; done) 2>/dev/null | awk '{s+=$14+$15} END {print s}'; }
a=$(cpu); sleep 4; b=$(cpu); check "and costs next to nothing ($((b-a)) ticks of 400)" "$((b-a < 24))" 1
# the same on the Start button
w taskkill /f /im RustyBar.exe >/dev/null; sleep .5; w taskkill /f /im RustyBar.exe >/dev/null
printf 'rustybar design 1\r\nstartStyle=5\r\nstartSize=40\r\nstartImage=%s\r\nleft=start\r\nright=\r\n' "$A" > $H/design.txt; (w RustyBar.exe --quiet >/dev/null &); sleep 3
seen=$(for i in 1 2 3 4 5 6 7 8 9 10 11 12; do import -window root -crop 1x1+25+776 -depth 8 txt:- | tail -1 | grep -o '#[0-9A-F]*' | head -1; sleep .07; done | sort -u | tr '\n' ' ')
check "an animation plays on the Start button" "$seen" "#0000FF #00FF00 #FF0000 "
CFG=$H; finish | head -2
