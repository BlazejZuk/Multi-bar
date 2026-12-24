// Prints what the network, sound and battery icons would show. Changes nothing.
#include "../src/common.h"
#include <cstdio>
HWND g_mainWnd;
#ifndef _MSC_VER
extern "C"
#endif
int wmain() {
    CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    QuickStatus q = readQuickStatus(0);
    printf("net %d internet %d bars %d volume %d muted %d battery %d charging %d\n%ls\nglyphs", q.net, q.internet, q.bars, q.volume, q.muted,
           q.battery, q.charging, quickText(q).c_str());
    for (auto& g : quickGlyphs(q)) printf(" %04x/%04x", g.main, g.faint);
    printf("\n");
    fflush(stdout);
    ExitProcess(0);   // audio drivers can hold up a normal exit
}
