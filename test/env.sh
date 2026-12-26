# source me: w <exe> [args] runs a Windows program on the two-monitor test display
export DISPLAY=${D:-:7}; PFX=${PFX:-/tmp/wp4}
w() { env -i HOME=/tmp USER=root LANG=C.UTF-8 PATH=/usr/bin:/bin LD_LIBRARY_PATH=/tmp/shim DISPLAY=$DISPLAY WINEPREFIX=$PFX WINEDEBUG=${WD:--all} RUSTYBAR_FAKE_MEDIA=$RUSTYBAR_FAKE_MEDIA RUSTYBAR_FAKE_CONTRAST=$RUSTYBAR_FAKE_CONTRAST ${MBHOME:+RUSTYBAR_HOME=$MBHOME} /usr/lib/wine/wine64 "$@" 2>&1 | grep -v wine32; }
p() { w test/probe.exe "$@"; }
shot() { import -window root "$1"; }
