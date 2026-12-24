// Asks real Windows two questions that its documentation leaves open. Run it while Multi-bar runs
// with its standard design:   space <testapp.exe> [space] [quick]
//   space  how long a changed work area lasts, with and without telling other programs
//   quick  whether quick settings can be moved to the other monitor
// Everything is put back at the end; nothing is saved anywhere.
#define NOMINMAX
#include <windows.h>
#include <cstdio>
#include <string>
#include <vector>
static std::vector<HMONITOR> mons;
static MONITORINFO info(HMONITOR m) { MONITORINFO i = {sizeof i}; GetMonitorInfoW(m, &i); return i; }
static void print(const char* what, const RECT& r) { printf("%s %ld,%ld to %ld,%ld\n", what, r.left, r.top, r.right, r.bottom); fflush(stdout); }
static void watch(HMONITOR m, int ms) {   // every change, with its time
    RECT last = info(m).rcWork;
    printf("    at once: "); print("", last);
    DWORD t = GetTickCount();
    while ((int)(GetTickCount() - t) < ms) {
        Sleep(5);
        RECT r = info(m).rcWork;
        if (!EqualRect(&r, &last)) { printf("    after %lu ms: ", GetTickCount() - t); print("", r); last = r; }
    }
}
static HWND maximized(const std::wstring& app, const RECT& mon, const wchar_t* name) {
    std::wstring c = L"\"" + app + L"\" " + name + L" " + std::to_wstring(mon.left + 200) + L" " + std::to_wstring(mon.top + 200) + L" aware max";
    STARTUPINFOW si = {sizeof si}; PROCESS_INFORMATION pi = {};
    if (!CreateProcessW(nullptr, &c[0], nullptr, nullptr, FALSE, 0, nullptr, nullptr, &si, &pi)) return nullptr;
    CloseHandle(pi.hThread); CloseHandle(pi.hProcess);
    HWND h = nullptr;
    for (int i = 0; i < 60 && !h; i++) { Sleep(50); h = FindWindowW(L"TestApp", name); }
    Sleep(500);
    return h;
}
static void space(const std::wstring& app) {
    for (HMONITOR m : mons) {
        MONITORINFO was = info(m);
        print("monitor", was.rcMonitor); print("  work area", was.rcWork);
        RECT top = was.rcMonitor, thick = was.rcMonitor;
        top.top += 60; thick.bottom -= 140;
        HWND before = maximized(app, was.rcMonitor, L"Before");
        for (UINT flags : {0u, (UINT)SPIF_SENDCHANGE}) {
            int n = 0;
            for (RECT r : {top, thick}) {
                printf("  %s, %s\n", n++ ? "thick bar" : "top bar", flags ? "telling everyone" : "quietly");
                RECT x = r;
                printf("    ok %d\n", SystemParametersInfoW(SPI_SETWORKAREA, 0, &x, flags));
                watch(m, 2500);
                RECT w = {};
                GetWindowRect(before, &w); print("    a window that was maximized already:", w);
                HWND h = maximized(app, was.rcMonitor, L"After");
                GetWindowRect(h, &w); print("    a window maximized now:", w);
                if (h) PostMessageW(h, WM_CLOSE, 0, 0);
                Sleep(400);
                printf("    then: "); print("", info(m).rcWork);
            }
        }
        RECT x = was.rcWork;
        SystemParametersInfoW(SPI_SETWORKAREA, 0, &x, SPIF_SENDCHANGE);
        Sleep(800);
        print("  put back", info(m).rcWork);
        if (before) PostMessageW(before, WM_CLOSE, 0, 0);
        Sleep(500);
    }
}
static void press(WORD a, WORD b) {
    INPUT i[4] = {};
    int n = 0;
    auto add = [&](WORD k, DWORD f) { if (!k) return; i[n].type = INPUT_KEYBOARD; i[n].ki.wVk = k; i[n++].ki.dwFlags = f; };
    add(a, 0); add(b, 0); add(b, KEYEVENTF_KEYUP); add(a, KEYEVENTF_KEYUP);
    SendInput(n, i, sizeof(INPUT));
}
static HWND centre() {
    HWND h = GetForegroundWindow();
    wchar_t c[80] = L"";
    GetClassNameW(h, c, 80);
    return !lstrcmpW(c, L"ControlCenterWindow") ? h : nullptr;
}
static void quick() {
    if (mons.size() < 2) return;
    press(VK_LWIN, 'A');
    HWND h = nullptr;
    for (int i = 0; i < 60 && !h; i++) { Sleep(50); h = centre(); }
    if (!h) { printf("quick settings did not come to the front\n"); return; }
    Sleep(600);
    RECT r;
    GetWindowRect(h, &r);
    print("quick settings", r);
    printf("  style %08lx, more %08lx, dpi %u\n", GetWindowLongW(h, GWL_STYLE), GetWindowLongW(h, GWL_EXSTYLE), GetDpiForWindow(h));
    HMONITOR now = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), to = mons[0] == now ? mons[1] : mons[0];
    MONITORINFO a = info(now), b = info(to);
    int x = b.rcMonitor.right - (a.rcMonitor.right - r.left), y = b.rcMonitor.bottom - (a.rcMonitor.bottom - r.top);
    BOOL ok = SetWindowPos(h, nullptr, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    printf("  moving it to %d,%d: ok %d, error %lu\n", x, y, ok, ok ? 0 : GetLastError());
    RECT last = {};
    for (DWORD t = GetTickCount(); GetTickCount() - t < 2000; Sleep(5)) {
        GetWindowRect(h, &r);
        if (!EqualRect(&r, &last)) { printf("  after %lu ms: ", GetTickCount() - t); print("", r); last = r; }
    }
    printf("  still open %d, dpi %u. LOOK AT THE SCREEN NOW: is it drawn there, whole?\n", centre() == h, GetDpiForWindow(h));
    fflush(stdout);
    Sleep(4000);   // time for a picture
    press(VK_ESCAPE, 0);
    Sleep(800);
    press(VK_LWIN, 'A');   // does it come back to where it was?
    Sleep(1500);
    if ((h = centre())) { GetWindowRect(h, &r); print("  opened again:", r); press(VK_ESCAPE, 0); }
}
int wmain(int c, wchar_t** v) {
    if (c < 3) { printf("space <testapp.exe> [space] [quick]\n"); return 1; }
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    EnumDisplayMonitors(nullptr, nullptr, [](HMONITOR h, HDC, LPRECT, LPARAM) -> BOOL { mons.push_back(h); return TRUE; }, 0);
    for (int i = 2; i < c; i++) {
        if (!lstrcmpW(v[i], L"space")) space(v[1]);
        if (!lstrcmpW(v[i], L"quick")) quick();
    }
    return 0;
}
