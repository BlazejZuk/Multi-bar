#!/bin/bash
# Builds the helpers and starts the fake displays that the tests use.
cd "$(dirname "$0")"
G="x86_64-w64-mingw32-g++-posix -std=c++17 -municode -static -s"
$G -mwindows testapp.cpp -o testapp.exe -lgdi32 -lole32 -lshell32 -luuid && $G probe.cpp -o probe.exe
make -s -C .. MultiBar.exe build/MultiBar-test.exe
L="-lshell32 -lgdiplus -ldwmapi -lcomctl32 -lshcore -lshlwapi -lole32 -loleaut32 -luuid -lgdi32 -lcomdlg32 -lmfuuid"
$G jumplists.cpp ../build/{jumplist,apps,util,config,lang}.o -o jumplists.exe $L &
$G extras.cpp ../build/{notify,media,jumplist,apps,util,config,lang}.o -o extras.exe $L &
$G own.cpp -o own.exe $L &
for t in looks pictures clicks; do $G $t.cpp $(ls ../build/*.o | grep -v 'build/main.o\|build/app.o') -o $t.exe $L & done; wait
mkdir -p /tmp/shim; gcc -shared -fPIC -o /tmp/shim/libXinerama.so.1 xinerama_shim.c -lX11
./displays.sh
