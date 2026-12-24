// What the panel for sound would show, without names, and whether choosing speakers works: it chooses the
// ones that are in use already, so nothing changes.
#include "../src/mixer.cpp"
#include <cstdio>
void logf(const wchar_t* f, ...) { va_list a; va_start(a, f); vwprintf(f, a); va_end(a); printf("\n"); }
int wmain() {
    CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    SoundState s;
    ULONGLONG t = GetTickCount64();
    bool ok = readSound(s, {});
    printf("read %d in %d ms: volume %d, muted %d, %d apps, %d speakers\n", ok, (int)(GetTickCount64() - t), s.volume, s.muted, (int)s.apps.size(), (int)s.outs.size());
    for (auto& a : s.apps) printf("app: volume %d, muted %d, playing %d\n", a.volume, a.muted, a.active);
    for (auto& o : s.outs) printf("speakers: in use %d, name of %d letters\n", o.on, (int)o.name.size());
    for (auto& o : s.outs) if (o.on) printf("choosing the same again: %s\n", readSound(s, {{SoundOrder::Output, o.id, 0}}) ? "done" : "no");
    fflush(stdout);
    ExitProcess(0);
}
