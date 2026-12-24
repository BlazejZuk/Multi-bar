// Puts windows back when their monitor returns. When a monitor is switched off, falls asleep or
// loses its signal, Windows moves its windows to another one, and not all of them come back.
// So the place of every window is remembered for each arrangement of monitors.
#include "design.h"

struct Place { DWORD pid; RECT monitor, rc; WINDOWPLACEMENT wp; };
struct Arrangement { std::vector<RECT> monitors; std::map<HWND, Place> places; };
static std::vector<Arrangement> g_arrangements;

static std::vector<RECT> monitorsNow() {
    std::vector<RECT> v;
    EnumDisplayMonitors(nullptr, nullptr, [](HMONITOR, HDC, LPRECT r, LPARAM p) -> BOOL { ((std::vector<RECT>*)p)->push_back(*r); return TRUE; }, (LPARAM)&v);
    std::sort(v.begin(), v.end(), [](const RECT& a, const RECT& b) { return a.left != b.left ? a.left < b.left : a.top < b.top; });
    // For tests, which have a settings folder of their own: a file there pretends that the last monitor is off.
    static bool testing = GetEnvironmentVariableW(L"MULTIBAR_HOME", nullptr, 0) > 0;
    if (testing && v.size() > 1 && GetFileAttributesW((dataDir() + L"\\off.txt").c_str()) != INVALID_FILE_ATTRIBUTES) v.pop_back();
    return v;
}
static bool same(const std::vector<RECT>& a, const std::vector<RECT>& b) {
    return a.size() == b.size() && std::equal(a.begin(), a.end(), b.begin(), [](const RECT& x, const RECT& y) { return sameRect(x, y); });
}
static bool monitorInfo(HMONITOR m, MONITORINFOEXW& mi) {
    mi.cbSize = sizeof mi;
    return GetMonitorInfoW(m, &mi);
}

static void remember(Arrangement& a) {
    std::map<HWND, Place> now;
    for (auto& w : g_windows) {
        Place p = {};
        MONITORINFOEXW mi;
        p.wp.length = sizeof p.wp;
        if (!monitorInfo(monitorOf(w.hwnd), mi) || !GetWindowPlacement(w.hwnd, &p.wp) || !GetWindowRect(w.hwnd, &p.rc)) continue;
        GetWindowThreadProcessId(w.hwnd, &p.pid);
        p.monitor = mi.rcMonitor;
        now[w.hwnd] = p;
    }
    a.places.swap(now);
}

static void putBack(Arrangement& a) {
    int back = 0, stayed = 0;
    for (auto& x : a.places) {
        HWND h = x.first;
        const Place& p = x.second;
        DWORD pid = 0;
        MONITORINFOEXW is, was;
        if (!GetWindowThreadProcessId(h, &pid) || pid != p.pid || !isAppWindow(h, true) || IsHungAppWindow(h) || !monitorInfo(monitorOf(h), is) || sameRect(is.rcMonitor, p.monitor)) continue;
        HMONITOR to = MonitorFromRect(&p.monitor, MONITOR_DEFAULTTONULL);
        RECT rc;
        if (!to || !monitorInfo(to, was) || !g_designs.of(stableId(was.szDevice)).comeback || !GetWindowRect(h, &rc)) continue;
        // A game that fills the screen chose its monitor itself.
        if (sameRect(rc, is.rcMonitor) && (GetWindowLongPtrW(h, GWL_STYLE) & WS_CAPTION) != WS_CAPTION) continue;
        bool ok = true;
        if (IsIconic(h)) {   // stays minimized, but comes back in its old place
            WINDOWPLACEMENT wp = p.wp;
            wp.showCmd = SW_SHOWMINNOACTIVE;
            ok = SetWindowPlacement(h, &wp);
            if (Win* w = findWin(h)) w->moved = GetTickCount64();
        } else {
            ok = moveToMonitor(h, to);
            if (ok && !IsZoomed(h) && p.wp.showCmd == SW_SHOWNORMAL)
                SetWindowPos(h, nullptr, p.rc.left, p.rc.top, p.rc.right - p.rc.left, p.rc.bottom - p.rc.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
        (ok ? back : stayed)++;
    }
    logf(L"monitors are as before: %d windows put back, %d could not be moved", back, stayed);
}

void placesTick() {
    static std::vector<RECT> last;
    static ULONGLONG changed;
    std::vector<RECT> now = monitorsNow();
    if (!same(now, last)) {
        if (!last.empty()) { changed = GetTickCount64(); logf(L"monitors: %d now, %d before", (int)now.size(), (int)last.size()); }
        last = now;
    }
    // Windows and the programs themselves come first, so that only what they leave out is moved.
    if (now.empty() || (changed && GetTickCount64() - changed < 4000)) return;
    auto a = std::find_if(g_arrangements.begin(), g_arrangements.end(), [&](const Arrangement& x) { return same(x.monitors, now); });
    if (a == g_arrangements.end()) {
        if (g_arrangements.size() > 7) g_arrangements.erase(g_arrangements.begin());
        g_arrangements.push_back({now, {}});
        a = g_arrangements.end() - 1;
    } else if (changed) putBack(*a);
    static ULONGLONG noted;
    if (changed || GetTickCount64() - noted > 1900) { noted = GetTickCount64(); remember(*a); }
    changed = 0;
}
