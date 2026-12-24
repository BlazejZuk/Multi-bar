// Prints how many notifications, store badges and media players Multi-bar can see. Counts only, changes nothing.
#include "../src/common.h"
#include <cstdio>
HWND g_mainWnd;
void barsRepaint() {}
#ifndef _MSC_VER
extern "C"
#endif
int wmain() {
    CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    NotifyState s;
    std::vector<std::pair<std::wstring, std::wstring>> badges;
    bool ok = readNotifications(0, s, badges);
    int shown = 0;
    for (auto& b : badges) shown += !b.second.empty();
    printf("notifications readable %d, waiting %d, badges %d of %d shown\n", ok, s.fresh, shown, (int)badges.size());
    std::vector<MediaState> m;
    ok = readMedia(m, {});
    printf("media readable %d, players %d", ok, (int)m.size());
    for (auto& p : m) printf(" [playing %d previous %d toggle %d next %d]", p.playing, p.previous, p.toggle, p.next);
    printf("\n");
    fflush(stdout);
    ExitProcess(0);
}
