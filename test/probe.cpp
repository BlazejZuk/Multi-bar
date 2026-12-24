// probe list            every visible top-level window: class|title|rect|state|monitor
// probe click X Y [r|m] real mouse input;  probe drag X1 Y1 X2 Y2;  probe mons
#include <windows.h>
#include <cstdio>
#include <string>
static void to(int x, int y) { SetCursorPos(x, y); Sleep(60); }
int wmain(int c, wchar_t** v) {
    std::wstring m = v[1];
    if (m == L"list") EnumWindows([](HWND h, LPARAM) -> BOOL {
        if (!IsWindowVisible(h)) return 1;
        wchar_t k[99] = L"", t[99] = L""; RECT r; GetClassNameW(h, k, 99); GetWindowTextW(h, t, 99); GetWindowRect(h, &r);
        MONITORINFO mi = {sizeof mi}; GetMonitorInfoW(MonitorFromWindow(h, 2), &mi);
        printf("%ls|%ls|%ld,%ld,%ld,%ld|%s%s%s|mon@%ld\n", k, t, r.left, r.top, r.right, r.bottom, IsIconic(h) ? "min" : IsZoomed(h) ? "max" : "normal",
               GetForegroundWindow() == h ? " fg" : "", GetWindowLongW(h, GWL_EXSTYLE) & 8 ? " top" : "", mi.rcMonitor.left); return 1; }, 0);
    if (m == L"mons") EnumDisplayMonitors(0, 0, [](HMONITOR h, HDC, LPRECT, LPARAM) -> BOOL {
        MONITORINFO i = {sizeof i}; GetMonitorInfoW(h, &i);
        printf("%ld,%ld,%ld,%ld work bottom %ld\n", i.rcMonitor.left, i.rcMonitor.top, i.rcMonitor.right, i.rcMonitor.bottom, i.rcWork.bottom); return 1; }, 0);
    if (m == L"put") {   // put <title> <x> <y> <1 normal, 3 maximized, 6 minimized>: moves a window as Windows does when a monitor goes
        HWND h = FindWindowW(L"TestApp", v[2]);
        ShowWindow(h, SW_SHOWNOACTIVATE);
        SetWindowPos(h, 0, _wtoi(v[3]), _wtoi(v[4]), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        if (_wtoi(v[5]) != 1) ShowWindow(h, _wtoi(v[5]) == 3 ? SW_MAXIMIZE : SW_MINIMIZE);
    }
    if (m == L"move") { to(_wtoi(v[2]) - 3, _wtoi(v[3])); to(_wtoi(v[2]), _wtoi(v[3])); }
    if (m == L"click") { to(_wtoi(v[2]), _wtoi(v[3])); DWORD d = c > 4 && *v[4] == 'r' ? MOUSEEVENTF_RIGHTDOWN : c > 4 && *v[4] == 'm' ? MOUSEEVENTF_MIDDLEDOWN : MOUSEEVENTF_LEFTDOWN;
        mouse_event(d, 0, 0, 0, 0); Sleep(50); mouse_event(d * 2, 0, 0, 0, 0); Sleep(100); }

    if (m == L"drag") { int a = _wtoi(v[2]), b = _wtoi(v[3]), x = _wtoi(v[4]), y = _wtoi(v[5]); to(a, b); mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
        for (int i = 1; i <= 10; i++) to(a + (x - a) * i / 10, b + (y - b) * i / 10); mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0); Sleep(100); }

    return 0;
}
