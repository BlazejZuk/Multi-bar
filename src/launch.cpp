// Makes apps open on the monitor they were started from. Windows gives no
// dependable way to ask for that, so MultiBar watches for the new window and
// moves it if it turns up on the wrong monitor.
#include "design.h"
#include <commctrl.h>
#include <dwmapi.h>
#include <map>
#include <set>
#include <shobjidl.h>
#include <thread>
#include <tlhelp32.h>

struct Launch {
    unsigned id;
    App app;
    DWORD pid;
    HANDLE proc = nullptr;     // kept until the launch is forgotten
    ULONGLONG exitedAt = 0;
    HMONITOR from, mon;         // of the bar that was used, and where the window goes: null, it decides itself
    int size = 0;               // one of appPlaces()
    ULONGLONG started, deadline;
    std::set<HWND> before;      // windows that were already open
    HWND existing = nullptr;    // an old window the app brought forward instead
    ULONGLONG existingAt = 0;
    bool placed = false;
    DWORD owner = 0;            // the program of its first window
    HWND front = nullptr;       // what was in front when the user asked for the app
};
static std::vector<Launch> g_launches;
struct Started { unsigned id; DWORD error; bool ok; HANDLE proc; };   // what became of it

struct Hold { HMONITOR mon; ULONGLONG until; int how, again; ULONGLONG at; };   // how: as in place(); its size is checked again a few times
static std::map<HWND, Hold> g_holds;   // windows to keep in place while they finish starting

// After the Start menu was used on a monitor, the next new window belongs there.
static HMONITOR g_startMon;
static ULONGLONG g_startUntil;
static std::set<HWND> g_startBefore;
static ULONGLONG g_startIgnored;      // Windows can still report Start after we closed it: not a new use of it
static bool g_fromDesktop;             // it was the desktop, not Start
static HWND g_desktop;

// Windows that have been seen. An app's own monitor counts only for new ones: later a window
// is where the person put it, also after it was hidden or on another virtual desktop.
static std::set<HWND> g_known;
static bool g_knowing;
static HWND g_fronts[2];               // the windows in front, now and before

static HMONITOR ruled(const App& a, const std::wstring& monitor);
static std::set<HWND> appWindowsNow() {
    std::set<HWND> s;
    EnumWindows([](HWND h, LPARAM p) -> BOOL {
        if (isAppWindow(h, false)) ((std::set<HWND>*)p)->insert(h);
        return TRUE;
    }, (LPARAM)&s);
    return s;
}

static bool startedBy(DWORD pid, DWORD ancestor) {
    if (!ancestor) return false;
    std::map<DWORD, DWORD> parent;
    HANDLE s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if (s == INVALID_HANDLE_VALUE) return false;
    PROCESSENTRY32W e = {};
    e.dwSize = sizeof e;
    for (BOOL ok = Process32FirstW(s, &e); ok; ok = Process32NextW(s, &e)) parent[e.th32ProcessID] = e.th32ParentProcessID;
    CloseHandle(s);
    for (int i = 0; i < 8 && pid; i++) {
        if (pid == ancestor) return true;
        auto it = parent.find(pid);
        if (it == parent.end()) return false;
        pid = it->second;
    }
    return false;
}

// Store apps cannot be given files on a command line. This is how Explorer does it.
static void openInStoreApp(const std::wstring& id, const std::vector<std::wstring>& files) {
    CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    IApplicationActivationManager* am = nullptr;
    HRESULT hr = CoCreateInstance(CLSID_ApplicationActivationManager, nullptr, CLSCTX_LOCAL_SERVER, IID_PPV_ARGS(&am));
    if (SUCCEEDED(hr)) {
        CoAllowSetForegroundWindow(am, nullptr);
        for (auto& f : files) {
            IShellItem* si = nullptr;
            IShellItemArray* arr = nullptr;
            hr = SHCreateItemFromParsingName(f.c_str(), nullptr, IID_PPV_ARGS(&si));
            if (SUCCEEDED(hr)) hr = SHCreateShellItemArrayFromShellItem(si, IID_PPV_ARGS(&arr));
            DWORD pid = 0;
            if (SUCCEEDED(hr)) hr = am->ActivateForFile(id.c_str(), arr, nullptr, &pid);
            if (arr) arr->Release();
            if (si) si->Release();
        }
        am->Release();
    }
    logf(L"open files in store app: 0x%08lx", (unsigned long)hr);
    CoUninitialize();
}

void launchApp(const App& a, HMONITOR mon, const App* owner, const std::vector<std::wstring>* files) {
    static unsigned nextId = 0;
    Launch l;
    l.id = ++nextId;
    l.app = owner ? *owner : a;
    l.from = mon;
    AppRule rule = ruleOf(l.app);
    HMONITOR own = rule.strict ? ruled(l.app, rule.monitor) : nullptr;
    l.mon = mon = own ? own : g_rules.bar ? nullptr : mon;
    l.size = rule.place;
    l.pid = 0;
    l.before = appWindowsNow();
    l.front = GetForegroundWindow();
    activateForget();           // an earlier button must not cover the new app
    l.started = GetTickCount64();
    l.deadline = l.started + 30000;

    // Shell apps with only an app ID are opened through the Apps folder.
    bool store = a.target.empty() || isStoreApp(a);
    if (store && files) {
        g_launches.push_back(l);
        std::thread(openInStoreApp, a.aumid, *files).detach();
        return;
    }
    // Registered first: a fast app can show its window before ShellExecute returns.
    g_launches.push_back(l);
    if (startIsOpen()) closeStart();   // it would keep the new window from coming to the front
    claimInput();
    // Windows can take a while to start something, and the bars should keep moving meanwhile.
    std::thread([id = l.id, mon, file = store ? L"shell:AppsFolder\\" + a.aumid : a.target, args = store ? L"" : a.args, dir = store ? L"" : a.dir] {
        CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        SHELLEXECUTEINFOW ei = {sizeof ei};
        ei.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | (mon ? SEE_MASK_HMONITOR : 0);
        ei.lpFile = file.c_str();
        ei.lpParameters = args.empty() ? nullptr : args.c_str();
        ei.lpDirectory = dir.empty() ? nullptr : dir.c_str();
        ei.nShow = SW_SHOWNORMAL;
        ei.hMonitor = mon;
        BOOL ok = ShellExecuteExW(&ei);
        auto* r = new Started{id, ok ? 0 : GetLastError(), !!ok, ei.hProcess};
        if (!PostMessageW(g_mainWnd, WM_STARTED, 0, (LPARAM)r)) { if (r->proc) CloseHandle(r->proc); delete r; }
        CoUninitialize();
    }).detach();
}
void launchStarted(LPARAM lp) {
    std::unique_ptr<Started> r((Started*)lp);
    auto it = std::find_if(g_launches.begin(), g_launches.end(), [&](const Launch& x) { return x.id == r->id; });
    if (it != g_launches.end()) {
        logf(L"launch %ls: %ls (error %lu)", it->app.name.c_str(), r->ok ? L"ok" : L"FAILED", r->error);
        if (!r->ok) { g_launches.erase(it); barsRepaint(); }
        else if (r->proc) {
            it->pid = GetProcessId(r->proc);
            it->proc = r->proc;
            r->proc = nullptr;
        }
    }
    if (r->proc) CloseHandle(r->proc);
}

void launchSettings(const wchar_t* page, HMONITOR mon) {
    App a, settings;
    a.name = settings.name = L"Settings";
    a.target = page;
    settings.aumid = L"windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";
    launchApp(a, mon, &settings);
}

// Task Manager runs with administrator rights, so Windows does not let us move its window.
// It does remember where it was last, in a small file of its own. Correcting that place
// before it starts makes it open here. Anything unexpected in the file: leave it alone.
static void placeTaskManager(HMONITOR mon) {
    wchar_t dir[MAX_PATH] = L"";
    if (FAILED(SHGetFolderPathW(nullptr, CSIDL_LOCAL_APPDATA, nullptr, 0, dir))) return;
    std::wstring file = std::wstring(dir) + L"\\Microsoft\\Windows\\TaskManager\\settings.json";
    HANDLE f = CreateFileW(file.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING, 0, nullptr);
    if (f == INVALID_HANDLE_VALUE) return;
    DWORD size = GetFileSize(f, nullptr), got = 0;
    std::string s(size < 1024 * 1024 ? size : 0, 0);
    if (!s.empty()) ReadFile(f, &s[0], size, &got, nullptr);
    CloseHandle(f);
    size_t from = s.find("\"FullPosition\"");
    if (s.empty() || got != size || from == std::string::npos) return;
    from = s.find('{', from);
    size_t to = from == std::string::npos ? from : s.find('}', from);
    if (to == std::string::npos || to - from > 400) return;
    std::string part = s.substr(from, to - from);
    struct Number { size_t at = 0, len = 0; LONG v = 0; };
    auto number = [&](const char* key, Number& n) {
        size_t p = part.find(std::string("\"") + key + "\"");
        if (p == std::string::npos || (p = part.find(':', p)) == std::string::npos) return false;
        p = part.find_first_not_of(" \t\r\n", p + 1);
        if (p == std::string::npos) return false;
        size_t e = part.find_first_not_of("-0123456789", p);
        if (e == std::string::npos) e = part.size();
        n = {p, e - p, atol(part.c_str() + p)};
        return n.len > 0;
    };
    const char* keys[] = {"Left", "Top", "Right", "Bottom"};
    Number n[4];
    for (int i = 0; i < 4; i++) if (!number(keys[i], n[i])) return;
    RECT r = {n[0].v, n[1].v, n[2].v, n[3].v};
    HMONITOR was = MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST);
    MONITORINFO a = {sizeof a}, b = {sizeof b};
    if (r.right - r.left < 100 || r.bottom - r.top < 100 || was == mon || !GetMonitorInfoW(was, &a) || !GetMonitorInfoW(mon, &b)) return;
    r = placeOn(r, a.rcWork, b.rcWork, dpiOf(was), dpiOf(mon), true);
    LONG v[4] = {r.left, r.top, r.right, r.bottom};
    for (int done = 0; done < 4; done++) {   // from the back, so that earlier places stay right
        int last = -1;
        for (int i = 0; i < 4; i++) if (n[i].len && (last < 0 || n[i].at > n[last].at)) last = i;
        part.replace(n[last].at, n[last].len, std::to_string(v[last]));
        n[last].len = 0;
    }
    s.replace(from, to - from, part);
    std::wstring tmp = file + L".multibar";
    f = CreateFileW(tmp.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, 0, nullptr);
    if (f == INVALID_HANDLE_VALUE) return;
    BOOL ok = WriteFile(f, s.data(), (DWORD)s.size(), &got, nullptr) && got == s.size();
    CloseHandle(f);
    if (!ok || !MoveFileExW(tmp.c_str(), file.c_str(), MOVEFILE_REPLACE_EXISTING)) { DeleteFileW(tmp.c_str()); ok = FALSE; }
    logf(L"task manager will open here: %ls", ok ? L"ok" : L"FAILED");
}
void launchTaskManager(HMONITOR mon) {
    wchar_t dir[MAX_PATH] = L"";
    GetSystemDirectoryW(dir, MAX_PATH);
    App a;
    a.name = L"Task Manager";
    a.target = std::wstring(dir) + L"\\Taskmgr.exe";
    bool running = false;
    for (auto& w : g_windows) running |= sameApp(a, w.app);
    if (!running && !g_rules.bar) placeTaskManager(mon);
    launchApp(a, mon);
}

// Gives a window one of appPlaces() on that monitor.
static void sized(HWND h, HMONITOR mon, int how) {
    RECT r, seen;
    LONG_PTR style = GetWindowLongPtrW(h, GWL_STYLE);
    MONITORINFO mi = {sizeof mi};
    if (!how || !GetMonitorInfoW(mon, &mi) || !GetWindowRect(h, &r) || IsIconic(h) || IsHungAppWindow(h)) return;
    if (how == 2 && style & WS_MAXIMIZEBOX) { if (!IsZoomed(h)) ShowWindow(h, SW_MAXIMIZE); return; }
    if (IsZoomed(h)) { ShowWindow(h, SW_RESTORE); GetWindowRect(h, &r); }
    RECT to = mi.rcWork, edge = {};
    bool stretched = GetDpiForWindow(h) != dpiOf(mon);   // an app without scaling of its own
    LONG w = to.right - to.left, tall = to.bottom - to.top;
    if (how == 3) to.right = to.left + w / 2;
    if (how == 4) to.left += w / 2;
    if (how == 5) to.bottom = to.top + tall / 2;
    if (how == 6) to.top += tall / 2;
    if (how > 1 && style & WS_THICKFRAME) {   // its frame has invisible edges, which may lie outside
        if (SUCCEEDED(DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &seen, sizeof seen)) && seen.right > seen.left)
            edge = {seen.left - r.left, seen.top - r.top, r.right - seen.right, r.bottom - seen.bottom};
        LONG most = 16 * (LONG)dpiOf(mon) / 96;   // more than that: the window is just being scaled for another monitor
        for (LONG e : {edge.left, edge.top, edge.right, edge.bottom}) if (e < 0 || e > most) { edge = {}; break; }
        if (stretched) {   // Windows goes by the monitor of its corner, so that must not be on another one
            auto other = [&](LONG x, LONG y) { HMONITOR m = MonitorFromPoint({x, y}, MONITOR_DEFAULTTONULL); return m && m != mon; };
            if (other(to.left - edge.left, to.top)) edge.left = 0;
            if (other(to.left, to.top - edge.top)) edge.top = 0;
        }
        to = {to.left - edge.left, to.top - edge.top, to.right + edge.right, to.bottom + edge.bottom};
    } else {                                  // in the middle of that part, not larger than it
        bool may = style & WS_THICKFRAME;
        LONG x = r.right - r.left, y = r.bottom - r.top;
        if (may) { x = min(x, to.right - to.left); y = min(y, to.bottom - to.top); }
        LONG left = max(to.left, to.left + (to.right - to.left - x) / 2), top = max(to.top, to.top + (to.bottom - to.top - y) / 2);
        to = {left, top, left + x, top + y};
    }
    auto near_ = [](LONG a, LONG b) { return abs(a - b) <= 2; };
    if (near_(r.left, to.left) && near_(r.top, to.top) && near_(r.right, to.right) && near_(r.bottom, to.bottom)) return;
    // For a window that Windows stretches it gets place and size wrong when both come at once.
    UINT f = SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    SetWindowPos(h, nullptr, to.left, to.top, to.right - to.left, to.bottom - to.top, f | (stretched ? SWP_NOSIZE : 0));
    if (stretched) SetWindowPos(h, nullptr, 0, 0, to.right - to.left, to.bottom - to.top, f | SWP_NOMOVE);
}

// mon: null, it stays where it is. how: one of appPlaces(), 0 for what counts for all apps, -1 to leave its size alone.
static void place(HWND h, HMONITOR mon, const wchar_t* why, int how = 0) {
    if (!mon && !how) return;
    if (!how && g_rules.size) how = g_rules.size;   // both begin with the middle and the whole monitor
    how = max(how, 0);
    logf(L"place %ls (%ls)", baseName(appOf(h).target).c_str(), why);
    // A window without a title bar that fills its monitor is most likely a game. Leave it.
    MONITORINFO mi = {sizeof mi};
    RECT r;
    GetWindowRect(h, &r);
    GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mi);
    if (sameRect(r, mi.rcMonitor) && (GetWindowLongPtrW(h, GWL_STYLE) & WS_CAPTION) != WS_CAPTION) return;
    if (mon) moveToMonitor(h, mon);
    else mon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
    sized(h, mon, how);
    ULONGLONG now = GetTickCount64();
    if (g_rules.insist != 2) g_holds[h] = {mon, now + (g_rules.insist ? 10000 : 2500), how, how ? 4 : 0, now + 150};
}

// The monitor that a rule means, for a window of this app. Null: none, or it is not there now.
static HMONITOR withMouse() {
    POINT p;
    GetCursorPos(&p);
    return MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
}
static HMONITOR mainMonitor() { return MonitorFromPoint({0, 0}, MONITOR_DEFAULTTOPRIMARY); }
static HMONITOR withOthers(const App& a, HWND h) {   // where its window is that was used last
    HMONITOR m = nullptr;
    ULONGLONG used = 0;
    for (auto& w : g_windows)
        if (w.hwnd != h && IsWindow(w.hwnd) && (!m || w.used > used) && sameApp(a, w.app)) { m = monitorOf(w.hwnd); used = w.used; }
    return m;
}
static HMONITOR ruled(const App& a, const std::wstring& monitor) {
    if (monitor == L"main") return mainMonitor();
    if (monitor == L"mouse") return withMouse();
    return monitorNamed(monitor == L"last" ? lastMonitorOf(a) : monitor);
}
static HMONITOR byItself(const App& a, HWND h) {   // a window that nobody opened from a bar, Start or the desktop
    switch (g_rules.other) {
    case 1: return withMouse();
    case 2: for (HWND f : g_fronts) if (f && f != h && IsWindow(f) && !IsIconic(f)) return MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST); return withMouse();
    case 3: return mainMonitor();
    case 4: return withOthers(a, h);
    case 5: return ruled(a, L"last");
    }
    return nullptr;
}

void launchOnShown(HWND h) {
    ULONGLONG now = GetTickCount64();
    bool startOpen = g_startMon && now < g_startUntil;
    if (g_holds.count(h) || !isAppWindow(h, false)) return;
    bool isNew = g_known.insert(h).second && g_knowing;
    if (g_launches.empty() && !startOpen && !isNew) return;
    App a = appOf(h);
    DWORD pid;
    GetWindowThreadProcessId(h, &pid);
    for (size_t i = g_launches.size(); i-- > 0;) {
        Launch& l = g_launches[i];
        if (now > l.deadline || l.before.count(h)) continue;
        // Once it is here, another copy of the same app that somebody else starts is not ours.
        bool ours = l.owner ? pid == l.owner || startedBy(pid, l.owner) : sameApp(l.app, a);
        if (!ours && !startedBy(pid, l.pid)) continue;
        l.placed = true;
        if (!l.owner) l.owner = pid;
        // Stay alert a little longer for a main window that follows a splash screen.
        l.deadline = min(l.deadline, now + 6000);
        l.before.insert(h);
        HMONITOR m = l.mon;
        HWND front = l.front, fg = GetForegroundWindow();
        place(h, m, L"started from taskbar", l.size);
        // Over a full-screen game the new window can end up behind it.
        if (fg && fg != h && (fg == front || isStartHost(fg)) && isAppWindow(h, true)) activateWindow(h);
        return;
    }
    // A window that comes with the mouse button down is being pulled out of another, like a browser tab.
    bool fresh = isNew && !(GetAsyncKeyState(VK_LBUTTON) & 0x8000);
    AppRule rule = fresh ? ruleOf(a) : AppRule();
    HMONITOR home = fresh ? ruled(a, rule.monitor) : nullptr;
    bool fromStart = startOpen && !g_startBefore.count(h);
    HMONITOR m = home;
    const wchar_t* why = L"always opens there";
    if (!m && fromStart) {
        int how = g_fromDesktop ? g_rules.desktop + (g_rules.desktop > 0) : g_rules.start;   // the desktop has no "with the mouse"
        m = how == 0 ? g_startMon : how == 1 ? withMouse() : how == 2 ? mainMonitor() : nullptr;
        why = g_fromDesktop ? L"opened from the desktop" : L"started from Start";
    } else if (!m && fresh) {
        m = byItself(a, h);
        why = m ? L"opened by itself" : L"has a place of its own";
    }
    if (fromStart) g_startMon = nullptr;
    if (m || rule.place) place(h, m, why, rule.place);
}

// A file on the desktop can open in a window that is already there, such as a PDF in the browser.
// That window comes to the front and is brought to the monitor of the file, unless it seems that
// the person went to it: with the mouse, Alt+Tab or the Windows key.
static bool openedFromDesktop(HWND h) {
    if (!g_fromDesktop || !g_startMon || GetTickCount64() > g_startUntil || !g_startBefore.count(h) || monitorOf(h) == g_startMon || !isAppWindow(h, false)) return false;
    for (int k : {VK_MENU, VK_LWIN, VK_RWIN}) if (GetAsyncKeyState(k) & 0x8000) return false;
    POINT p;
    GetCursorPos(&p);
    if (GetAncestor(WindowFromPoint(p), GA_ROOT) == h) return false;
    HWND view = FindWindowExW(g_desktop, nullptr, L"SHELLDLL_DefView", nullptr), list = view ? FindWindowExW(view, nullptr, L"SysListView32", nullptr) : nullptr;
    DWORD_PTR selected = 1;   // a click beside the icons selects none
    if (list) SendMessageTimeoutW(list, LVM_GETSELECTEDCOUNT, 0, 0, SMTO_ABORTIFHUNG, 100, &selected);
    MONITORINFOEXW mi;
    mi.cbSize = sizeof mi;
    return selected > 0 && g_rules.desktop != 2 && GetMonitorInfoW(g_startMon, &mi) && g_designs.of(stableId(mi.szDevice)).bring;
}

void launchOnForeground(HWND h) {
    ULONGLONG now = GetTickCount64();
    if (h != g_fronts[0] && isAppWindow(h, false)) { g_fronts[1] = g_fronts[0]; g_fronts[0] = h; }
    if (isStartHost(h)) {
        if (now < g_startIgnored) return;
        g_startMon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        g_startUntil = now + 120000;
        g_startBefore = appWindowsNow();
        g_fromDesktop = false;
    } else if (g_startMon && now < g_startUntil && g_startUntil - now > 8000 &&
               ((GetAsyncKeyState(VK_LBUTTON) | GetAsyncKeyState(VK_ESCAPE)) & 0x8000)) {
        // Escape, or a click beside Start, closes it while the key or button goes down. An app
        // is started when it comes up.
        g_startMon = nullptr;
    } else if (g_startMon) {
        g_startUntil = min(g_startUntil, now + 8000);
    }
    for (auto& l : g_launches)
        if (!l.placed && !l.existing && now < l.started + 5000 && l.before.count(h) && sameApp(l.app, appOf(h))) {
            l.existing = h;
            l.existingAt = now;
        }
}

void launchStartOpens() { g_startIgnored = 0; }
void launchStartClosed() {
    g_startMon = nullptr;
    g_startIgnored = GetTickCount64() + 1500;
}

// Apps opened from an icon or the menu of the desktop belong to that monitor too. There is no
// event for a click there, so this looks at the mouse buttons and at what is under the pointer.
void launchDesktopTick() {
    static bool was;
    static ULONGLONG last;
    // The lowest bit: pressed and let go again since the last look.
    short left = GetAsyncKeyState(VK_LBUTTON), right = GetAsyncKeyState(VK_RBUTTON);
    bool down = (left | right) & 0x8000, press = !was && (down || (left | right) & 1);
    was = down;
    if (!g_startMon) g_fromDesktop = false;
    if (g_fromDesktop)   // going to another window by keyboard
        for (int k : {VK_MENU, VK_LWIN, VK_RWIN}) if (GetAsyncKeyState(k) & 0x8000) g_fromDesktop = false;
    static HWND front;
    HWND fg = GetForegroundWindow();
    bool other = fg != front;
    front = fg;
    if (!press) {
        if (!other || !openedFromDesktop(fg)) return;
        HMONITOR m = g_rules.desktop == 1 ? mainMonitor() : g_startMon;
        g_startMon = nullptr;
        place(fg, m, L"shows something from the desktop", -1);
        return;
    }
    POINT p;
    GetCursorPos(&p);
    HWND h = WindowFromPoint(p);
    if (h) h = GetAncestor(h, GA_ROOT);
    std::wstring c = className(h);
    ULONGLONG now = GetTickCount64();
    if (c == L"Progman" || c == L"WorkerW") {
        if (!g_fromDesktop || now - last > GetDoubleClickTime()) g_startBefore = appWindowsNow();
        g_desktop = h;
        g_startMon = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        g_fromDesktop = true;
    } else if (!g_fromDesktop) return;
    else if (isAppWindow(h, false) || c.compare(0, 9, L"MultiBar.") == 0) { g_startMon = nullptr; g_fromDesktop = false; return; }
    // Anything else is the desktop's own menu.
    g_startUntil = now + 6000;
    last = now;
}

bool launchWaits(const App& a, HMONITOR mon) {   // it was started from that monitor and has not shown a window yet
    ULONGLONG now = GetTickCount64();
    for (auto& l : g_launches)
        if (l.from == mon && !l.placed && !l.existing && now - l.started < 12000 && !(l.exitedAt && now - l.exitedAt > 1500) && sameApp(a, l.app)) return true;
    return false;
}
void launchTick() {
    ULONGLONG now = GetTickCount64();
    if (!g_knowing) {
        g_knowing = true;
        EnumWindows([](HWND h, LPARAM) -> BOOL { if (IsWindowVisible(h)) g_known.insert(h); return TRUE; }, 0);   // cloaked ones too
    }
    HWND fg = GetForegroundWindow();
    for (auto& l : g_launches) {
        // Its window may have had the focus all along, which raises no event.
        // The started copy ending soon means it handed over to the one already running.
        if (l.proc && !l.exitedAt && WaitForSingleObject(l.proc, 0) == WAIT_OBJECT_0) l.exitedAt = now;
        bool settled = (l.exitedAt && now > l.exitedAt + 1000) || now > l.started + 4000;
        if (!l.placed && !l.existing && settled && now < l.started + 6000 && l.before.count(fg) && sameApp(l.app, appOf(fg))) {
            l.existing = fg;
            l.existingAt = now;
        }
        // Apps that allow one window only just bring it forward. Bring it over here too.
        if (l.existing && !l.placed && now > l.existingAt + 700) {
            l.placed = true;
            l.deadline = now;
            if (l.mon && IsWindow(l.existing) && monitorOf(l.existing) != l.mon)
                place(l.existing, l.mon, L"already open", -1);
        }
    }
    g_launches.erase(std::remove_if(g_launches.begin(), g_launches.end(),
                                    [&](const Launch& l) {
                                        if (now < l.deadline) return false;
                                        if (l.proc) CloseHandle(l.proc);
                                        return true;
                                    }), g_launches.end());
    // Some apps jump back to where they were last time. Undo that, unless the user is dragging.
    bool mouse = GetAsyncKeyState(VK_LBUTTON) & 0x8000;
    for (auto it = g_holds.begin(); it != g_holds.end();) {
        if (now > it->second.until || !IsWindow(it->first)) { it = g_holds.erase(it); continue; }
        if (!mouse && IsWindowVisible(it->first) && !IsIconic(it->first) &&
            MonitorFromWindow(it->first, MONITOR_DEFAULTTONEAREST) != it->second.mon)
            moveToMonitor(it->first, it->second.mon);
        // Its size too, worked out anew: on a monitor with other scaling Windows and the app change it once more.
        Hold& o = it->second;
        if (!mouse && o.again > 0 && now >= o.at) {
            o.again--;
            o.at = now + 300;
            sized(it->first, o.mon, o.how);
        }
        ++it;
    }
}

void launchGone(HWND h) { g_known.erase(h); }

void launchForget(HWND h) {
    g_holds.erase(h);
    App a = appOf(h);
    for (auto& l : g_launches)
        if (sameApp(l.app, a)) l.placed = true;
}

// ---- bringing a window to the front ----------------------------------------
// Windows only lets the program that had the last input do this, and otherwise just makes
// the button flash. Over a full-screen game that rule is easily missed: the game and a
// closing Start menu both claim the front at the same moment. So we make sure of the last
// input, look whether it worked, and try again for a second.
static HWND g_want, g_front;
static ULONGLONG g_wantUntil;
static int g_tries;

bool launchBusy() { return !g_launches.empty() || !g_holds.empty() || g_want; }

static bool isInFront(HWND h) {
    HWND fg = GetForegroundWindow();
    return fg && (fg == h || GetAncestor(fg, GA_ROOTOWNER) == h);
}
void claimInput() {
    INPUT i = {};
    i.type = INPUT_MOUSE;   // a mouse event that moves nothing
    SendInput(1, &i, sizeof i);
}
// Windows ends a ban on changing the front window when Alt is pressed. The second key, which
// no keyboard has, keeps the Alt press from opening a menu.
static void pressAlt(bool down) {
    INPUT i[2] = {};
    i[0].type = i[1].type = INPUT_KEYBOARD;
    i[0].ki.wVk = down ? VK_MENU : 0xE8;
    i[1].ki.wVk = down ? 0xE8 : VK_MENU;
    if (!down) i[0].ki.dwFlags = i[1].ki.dwFlags = KEYEVENTF_KEYUP;
    SendInput(2, i, sizeof(INPUT));
}
static void bringForward(HWND h) {
    HWND top = GetLastActivePopup(h), fg = GetForegroundWindow();
    if (!top || !IsWindowVisible(top)) top = h;
    claimInput();
    if (SetForegroundWindow(top) && isInFront(h)) return;
    DWORD other = fg ? GetWindowThreadProcessId(fg, nullptr) : 0, me = GetCurrentThreadId();
    if (g_tries >= 2 && other && other != me && !IsHungAppWindow(fg) && AttachThreadInput(me, other, TRUE)) {
        SetForegroundWindow(top);   // sharing the front program's input lifts the rule
        AttachThreadInput(me, other, FALSE);
        if (isInFront(h)) return;
    }
    if (g_tries >= 1 && g_tries <= 4 && !(GetAsyncKeyState(VK_MENU) & 0x8000)) {
        pressAlt(true);
        SetForegroundWindow(top);
        pressAlt(false);
        if (isInFront(h)) return;
    }
    SwitchToThisWindow(top, TRUE);
}
static ULONGLONG g_startWait;   // Start was open: until when we wait for it to go away
static bool g_overStart;
void activateWindow(HWND h) {
    if (IsIconic(h)) ShowWindowAsync(h, SW_RESTORE);
    g_want = h;
    g_front = GetForegroundWindow();
    g_tries = 0;
    // While Start is open, Windows lets no program put a window in front. Windows' own
    // taskbar closes Start first, and so do we.
    ULONGLONG now = GetTickCount64();
    g_overStart = startIsOpen();
    g_startWait = g_overStart ? now + 700 : 0;
    g_wantUntil = now + (g_overStart ? 2500 : 1200);
    if (g_overStart) { logf(L"closing start to show %ls", baseName(appOf(h).target).c_str()); closeStart(); }
    else bringForward(h);
}
void activateForget() { g_want = nullptr; }
bool activating(HWND h) { return g_want && g_want == h; }
void activateTick() {
    if (!g_want) return;
    HWND fg = GetForegroundWindow();
    DWORD pid = 0;
    GetWindowThreadProcessId(fg, &pid);
    // A third window in front means the user has moved on. After Start closes, Windows itself
    // puts another window in front, so then only a click elsewhere counts.
    bool elsewhere = fg && fg != g_front && pid != GetCurrentProcessId() && !isStartHost(fg);
    if (g_overStart && elsewhere) {
        POINT p;
        GetCursorPos(&p);
        DWORD under = 0;
        GetWindowThreadProcessId(WindowFromPoint(p), &under);
        elsewhere = GetAsyncKeyState(VK_LBUTTON) & 0x8000 && under != GetCurrentProcessId();
    }
    if (g_startWait && !isInFront(g_want) && !elsewhere && GetTickCount64() < g_startWait && startIsOpen()) return;
    g_startWait = 0;
    if (!IsWindow(g_want) || isInFront(g_want) || elsewhere) {
        if ((g_tries || g_overStart) && isInFront(g_want)) logf(L"brought %ls to the front after %d more tries", baseName(appOf(g_want).target).c_str(), g_tries);
        g_want = nullptr;
    } else if (GetTickCount64() > g_wantUntil) {
        logf(L"could not bring %ls to the front of %ls", baseName(appOf(g_want).target).c_str(), baseName(appOf(fg).target).c_str());
        g_want = nullptr;
    } else {
        g_tries++;
        bringForward(g_want);
    }
}
