// The big test for a real PC with two monitors. It works only with its own copies of testapp and a
// settings folder of its own (MULTIBAR_HOME), and stops when a file named "stop" appears in the work folder.
//   pctest <MultiBar.exe> <testapp.exe> <work folder> [part ...]     parts: see kParts; none is all
// It never prints window titles of other programs.
#define NOMINMAX
#include <windows.h>
#include <windowsx.h>
#include <dwmapi.h>
#include <shellapi.h>
#include <shobjidl.h>
#include <algorithm>
#include <cstdio>
#include <functional>
#include <string>
#include <vector>
using std::max;
using std::min;
typedef std::wstring S;
enum { Start_ = 1, Search_, TaskView_, Widgets_, Apps_, Pin_, Window_, Tray_, Quick_, Clock_, Bell_, Desktop_, Icon_, Space_, Line_, Music_, Load_ };
struct Item { RECT rc; int kind; S exe; int windows; };
struct Bar { RECT rc; int dpi; bool away; std::vector<Item> items; };
struct Mon { HMONITOR h; RECT rc, work; UINT dpi; };
static S exe, app, home;
static std::vector<Mon> mons;
static int passed, failed;
static POINT expected = {-1, -1};
static PROCESS_INFORMATION bars;

// ---- results
static void check(const char* what, bool ok, const S& more = L"") {
    printf("%s  %s%s%ls\n", ok ? "ok  " : "FAIL", what, more.empty() ? "" : ": ", more.c_str());
    fflush(stdout);
    ok ? passed++ : failed++;
}
static void info(const char* what, const S& more) { printf("info  %s: %ls\n", what, more.c_str()); fflush(stdout); }
static void cleanUp();
static void stop(const char* why) { expected.x = -1; printf("STOPPED: %s\n", why); cleanUp(); printf("%d passed, %d failed\n", passed, failed); fflush(stdout); ExitProcess(2); }

// ---- input
static S cls(HWND h) { wchar_t b[128] = L""; GetClassNameW(h, b, 128); return b; }
static S title(HWND h) { wchar_t b[128] = L""; GetWindowTextW(h, b, 128); return b; }
static S exeOf(HWND h) {
    DWORD pid = 0; GetWindowThreadProcessId(h, &pid);
    HANDLE p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
    wchar_t b[MAX_PATH] = L""; DWORD n = MAX_PATH;
    if (p) { QueryFullProcessImageNameW(p, 0, b, &n); CloseHandle(p); }
    S s = b; s = s.substr(s.find_last_of(L'\\') + 1);
    for (auto& c : s) c = (wchar_t)towlower(c);
    return s;
}
// Only our own windows may be clicked, and only they and Windows' own Start and quick settings may get keys.
static bool ours(HWND h) {
    h = h ? GetAncestor(h, GA_ROOT) : nullptr;
    if (!h) return false;
    S c = cls(h), e = exeOf(h);
    return c == L"TestApp" || (e == L"solo.exe" && c == L"WorkerW") || (e == L"multibar.exe" && (c.compare(0, 9, L"MultiBar.") == 0 || c == L"#32768"));
}
static bool shell(HWND h) {
    S c = cls(h), e = exeOf(h);
    return e == L"startmenuexperiencehost.exe" || e == L"searchhost.exe" || e == L"searchapp.exe" || e == L"shellexperiencehost.exe" || e == L"shellhost.exe" ||
           (e == L"explorer.exe" && c != L"CabinetWClass");
}
static int bumps;
static bool astray() { POINT p; return GetCursorPos(&p) && expected.x >= 0 && (abs(p.x - expected.x) > 3 || abs(p.y - expected.y) > 3); }
static void watch() {   // a file named "stop" in the work folder ends the test and puts everything back
    POINT p;
    if (!GetCursorPos(&p)) stop("no access to the desktop (locked?)");
    if (GetFileAttributesW((home + L"\\stop").c_str()) != INVALID_FILE_ATTRIBUTES) stop("asked to");
}
static S spot(POINT p) { return std::to_wstring(p.x) + L"," + std::to_wstring(p.y); }
static bool hold() {   // a bumped desk or a mouse tool must not make a click miss; false: the pointer will not stay
    for (int i = 0; i < 15; i++) {
        if (!astray()) { Sleep(20); if (!astray()) return true; }
        POINT p; GetCursorPos(&p);
        RECT c; GetClipCursor(&c);
        printf("info  the mouse was at %ls instead of %ls, put back (%d); allowed area %ld,%ld to %ld,%ld\n", spot(p).c_str(), spot(expected).c_str(), ++bumps, c.left, c.top, c.right, c.bottom);
        ClipCursor(nullptr);   // some mouse tools keep the pointer on one monitor for a moment
        SetCursorPos(expected.x, expected.y); Sleep(40);
    }
    return !astray();
}
static void moveTo(int x, int y) { ClipCursor(nullptr); SetCursorPos(x, y); expected = {x, y}; Sleep(40); }
static void glide(int x, int y) { watch(); moveTo(x - 6, y); moveTo(x - 2, y); moveTo(x, y); }
static void button(DWORD f) { INPUT i = {}; i.type = INPUT_MOUSE; i.mi.dwFlags = f; SendInput(1, &i, sizeof i); }
static bool mayClick() {   // looks at where the pointer really is, right before the press
    if (!hold()) { POINT p; GetCursorPos(&p); check("not clicked, the pointer does not stay", false, spot(p) + L" instead of " + spot(expected)); return false; }
    POINT p; GetCursorPos(&p);
    HWND h = WindowFromPoint(p);
    if (ours(h)) return true;
    HWND r = h ? GetAncestor(h, GA_ROOT) : nullptr;
    check("not clicked, another window is there", false, r ? exeOf(r) + L" (" + cls(r) + L") at " + spot(p) : L"nothing");
    return false;
}
static void click(int x, int y, bool right = false) {
    glide(x, y);
    if (!mayClick()) return;
    button(right ? MOUSEEVENTF_RIGHTDOWN : MOUSEEVENTF_LEFTDOWN); Sleep(50);
    button(right ? MOUSEEVENTF_RIGHTUP : MOUSEEVENTF_LEFTUP); Sleep(80);
    if (astray()) hold();
}
static POINT mid(const RECT& r) { return {(r.left + r.right) / 2, (r.top + r.bottom) / 2}; }
static void click(const RECT& r, bool right = false) { POINT p = mid(r); click(p.x, p.y, right); }
static void drag(POINT a, POINT b) {
    glide(a.x, a.y);
    hold();
    if (!mayClick()) return;
    button(MOUSEEVENTF_LEFTDOWN); Sleep(80);
    for (int i = 1; i <= 14; i++) { moveTo(a.x + (b.x - a.x) * i / 14, a.y + (b.y - a.y) * i / 14); }
    Sleep(150); button(MOUSEEVENTF_LEFTUP); Sleep(150);
}
static void keys(std::vector<WORD> v) {   // held down together
    watch();
    HWND f = GetForegroundWindow();
    // Not even Windows' own desktop gets Ctrl keys: Ctrl+Z there would undo a file operation.
    if (v[0] != VK_LWIN && !ours(f) && (v[0] == VK_CONTROL || !shell(f))) { check("not typed, another window is in front", false, f ? exeOf(f) + L" (" + cls(f) + L")" : L"nothing"); return; }
    auto one = [](WORD k, bool up) {
        INPUT i = {}; i.type = INPUT_KEYBOARD; i.ki.wVk = k;
        i.ki.wScan = (WORD)MapVirtualKeyW(k, MAPVK_VK_TO_VSC);
        i.ki.dwFlags = (up ? KEYEVENTF_KEYUP : 0) | (k == VK_LWIN ? KEYEVENTF_EXTENDEDKEY : 0);
        SendInput(1, &i, sizeof i); Sleep(k == VK_ESCAPE ? 60 : 25);
    };
    for (WORD k : v) one(k, false);
    std::reverse(v.begin(), v.end());
    for (WORD k : v) one(k, true);
}
static bool until(int ms, const std::function<bool()>& f) { for (int t = 0; t <= ms; t += 50) { if (f()) return true; Sleep(50); if (t % 500 == 0) watch(); } return false; }

// ---- looking around
static int monOf(HWND h) { if (!h) return -1; HMONITOR m = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST); for (size_t i = 0; i < mons.size(); i++) if (mons[i].h == m) return (int)i; return -1; }
static bool cloaked(HWND h) { DWORD c = 0; DwmGetWindowAttribute(h, 14, &c, sizeof c); return c != 0; }
static HWND mine(const S& name) {   // a testapp window by its title
    struct Q { S n; HWND h; } q = {name, 0};
    EnumWindows([](HWND h, LPARAM p) -> BOOL { Q& q = *(Q*)p; if (IsWindowVisible(h) && cls(h) == L"TestApp" && title(h) == q.n) { q.h = h; return FALSE; } return TRUE; }, (LPARAM)&q);
    return q.h;
}
static int count(const S& name) {
    struct Q { S n; int c; } q = {name, 0};
    EnumWindows([](HWND h, LPARAM p) -> BOOL { Q& q = *(Q*)p; if (IsWindowVisible(h) && cls(h) == L"TestApp" && (q.n.empty() || title(h) == q.n)) q.c++; return TRUE; }, (LPARAM)&q);
    return q.c;
}
static bool front(const S& name) { HWND f = GetForegroundWindow(); return f && cls(f) == L"TestApp" && title(f) == name; }
static S where(HWND h) { return h ? exeOf(h) + L" (" + cls(h) + L") on monitor " + std::to_wstring(monOf(h) + 1) : L"nothing"; }
static int startOn() {   // the monitor Start or Search is open on, or -1
    HWND f = GetForegroundWindow();
    if (!f || cls(f) != L"Windows.UI.Core.CoreWindow" || cloaked(f)) return -1;
    S e = exeOf(f);
    return e == L"startmenuexperiencehost.exe" || e == L"searchhost.exe" || e == L"searchapp.exe" ? monOf(f) : -1;
}
static bool launcherOpen() {
    static IAppVisibility* v = nullptr;
    if (!v) CoCreateInstance(CLSID_AppVisibility, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&v));
    BOOL b = FALSE;
    return (v && SUCCEEDED(v->IsLauncherVisible(&b)) && b) || startOn() >= 0;
}
static void closeStart() { if (launcherOpen()) { keys({VK_ESCAPE}); if (!until(800, [] { return !launcherOpen(); })) { keys({VK_ESCAPE}); Sleep(500); } } }
static HWND explorerBar(bool second) {   // Windows' own taskbar, not the hidden one Multi-bar makes for tray icons
    for (HWND h = nullptr; (h = FindWindowExW(nullptr, h, second ? L"Shell_SecondaryTrayWnd" : L"Shell_TrayWnd", nullptr));) if (exeOf(h) == L"explorer.exe") return h;
    return nullptr;
}

// ---- Multi-bar
static void write(const S& name, const S& text) {
    HANDLE f = CreateFileW((home + L"\\" + name).c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, 0, nullptr);
    std::string u(text.size() * 3 + 1, 0);
    int n = WideCharToMultiByte(CP_UTF8, 0, text.c_str(), (int)text.size(), &u[0], (int)u.size(), nullptr, nullptr);
    DWORD got; WriteFile(f, u.data(), n, &got, nullptr); CloseHandle(f);
}
static S read(const S& name) {
    HANDLE f = CreateFileW((home + L"\\" + name).c_str(), GENERIC_READ, 7, nullptr, OPEN_EXISTING, 0, nullptr);
    if (f == INVALID_HANDLE_VALUE) return L"";
    std::string u(GetFileSize(f, nullptr), 0); DWORD got = 0;
    if (!u.empty()) ReadFile(f, &u[0], (DWORD)u.size(), &got, nullptr);
    CloseHandle(f);
    S w(u.size(), 0); w.resize(MultiByteToWideChar(CP_UTF8, 0, u.data(), (int)u.size(), &w[0], (int)w.size()));
    return w;
}
static HWND barsMain() { return FindWindowW(L"MultiBar.Main", nullptr); }
static std::vector<Bar> look() {
    DeleteFileW((home + L"\\report.txt").c_str());
    SendMessageTimeoutW(barsMain(), RegisterWindowMessageW(L"MultiBar.Report"), 0, 0, SMTO_ABORTIFHUNG, 3000, nullptr);
    S t = read(L"report.txt");
    std::vector<Bar> v;
    size_t a = 0, b;
    while ((b = t.find(L'\n', a)) != S::npos) {
        std::vector<S> f(1);
        for (size_t i = a; i < b; i++) { if (t[i] == L'\r') continue; if (t[i] == L'\t') f.emplace_back(); else f.back() += t[i]; }
        a = b + 1;
        if (f.size() < 7) continue;
        RECT r = {_wtoi(f[1].c_str()), _wtoi(f[2].c_str()), _wtoi(f[3].c_str()), _wtoi(f[4].c_str())};
        if (f[0] == L"bar") v.push_back({r, _wtoi(f[5].c_str()), f[6] == L"away", {}});
        else if (!v.empty() && f.size() > 7) v.back().items.push_back({r, _wtoi(f[5].c_str()), f[6], _wtoi(f[7].c_str())});
    }
    std::vector<Bar> sorted(mons.size());   // in the order of the monitors
    for (auto& x : v) for (size_t m = 0; m < mons.size(); m++) { RECT q; if (IntersectRect(&q, &x.rc, &mons[m].rc)) sorted[m] = x; }
    return sorted;
}
static bool item(int mon, int kind, Item& out, const S& name = L"", int nth = 0) {
    auto v = look();   // named, so that it outlives the loop
    for (auto& i : v[mon].items) if (i.kind == kind && (name.empty() || !lstrcmpiW(i.exe.c_str(), name.c_str())) && nth-- == 0) { out = i; return true; }
    return false;
}
static bool clickItem(int mon, int kind, const S& name = L"", bool right = false) {
    Item i;
    if (!item(mon, kind, i, name)) { S have; auto v = look(); for (auto& x : v[mon].items) have += L" " + std::to_wstring(x.kind) + (x.exe.empty() ? L"" : L":" + x.exe);
        info("not on the bar", std::to_wstring(kind) + L" " + name + L", there is" + have); return false; }
    click(i.rc, right);
    return true;
}
static void startBars() {
    SetEnvironmentVariableW(L"MULTIBAR_HOME", home.c_str());
    STARTUPINFOW si = {sizeof si};
    S c = L"\"" + exe + L"\" --quiet";
    CreateProcessW(exe.c_str(), &c[0], nullptr, nullptr, FALSE, 0, nullptr, nullptr, &si, &bars);
    until(8000, [] { return barsMain() && look()[0].dpi; });
    Sleep(1500);
}
static bool endBars() {
    HWND w = barsMain();
    if (!w) return true;
    PostMessageW(w, WM_CLOSE, 0, 0);
    return until(6000, [] { return !barsMain(); });
}
static void design(const S& text) {
    write(L"design.txt", text.empty() ? L"" : L"multi-bar design 1\n" + text);
    PostMessageW(barsMain(), RegisterWindowMessageW(L"MultiBar.DesignChanged"), 0, 0);
    Sleep(1200);
}
static S folder() { return home + L"\\apps\\"; }
static void run(const S& name, const S& args) {
    S c = L"\"" + folder() + name + L".exe\" " + args;
    STARTUPINFOW si = {sizeof si}; PROCESS_INFORMATION pi = {};
    if (CreateProcessW(nullptr, &c[0], nullptr, nullptr, FALSE, 0, nullptr, folder().c_str(), &si, &pi)) { CloseHandle(pi.hThread); CloseHandle(pi.hProcess); }
}
static HWND open(const S& name, const S& t, int mon, int x, int y, const S& more = L"") {   // x and y inside the monitor
    AllowSetForegroundWindow(ASFW_ANY);
    run(name, t + L" " + std::to_wstring(mons[mon].rc.left + x) + L" " + std::to_wstring(mons[mon].rc.top + y) + L" aware " + more);
    until(4000, [&] { return mine(t) != nullptr; });
    Sleep(600);
    return mine(t);
}
static void closeApps() {   // only our own test windows
    for (int go = 0; go < 3; go++) {
        EnumWindows([](HWND h, LPARAM) -> BOOL { if (cls(h) == L"TestApp") PostMessageW(h, WM_CLOSE, 0, 0); return TRUE; }, 0);
        if (until(1500, [] { return count(L"") == 0; })) break;
    }
    Sleep(300);
}
static S gameExe;   // a full-screen program that is running; out of the way in every part but its own
static HWND gameWindow() {
    struct Q { S e; HWND h; } q = {gameExe, nullptr};
    if (!gameExe.empty()) EnumWindows([](HWND h, LPARAM p) -> BOOL { Q& q = *(Q*)p; if (IsWindowVisible(h) && !GetWindow(h, GW_OWNER) && exeOf(h) == q.e) { q.h = h; return FALSE; } return TRUE; }, (LPARAM)&q);
    return q.h;
}
static void showGame(bool show) {
    HWND g = gameWindow();
    if (!g || !IsIconic(g) == show) return;
    ShowWindowAsync(g, show ? SW_RESTORE : SW_MINIMIZE);
    for (int i = 0; i < 40 && !IsIconic(g) != show; i++) Sleep(100);
    Sleep(1000);
}
static void cleanUp() {
    DeleteFileW((home + L"\\stop").c_str());   // or the waiting below would stop again
    button(MOUSEEVENTF_LEFTUP);
    HWND d = FindWindowW(L"MultiBar.Designer", nullptr);
    if (d && exeOf(d) == L"multibar.exe") { DWORD pid; GetWindowThreadProcessId(d, &pid); HANDLE p = OpenProcess(PROCESS_TERMINATE, FALSE, pid); if (p) { TerminateProcess(p, 0); CloseHandle(p); } }
    closeApps();
    endBars();
    showGame(true);
}
static bool popup(const wchar_t* c) { HWND h = FindWindowW(c, nullptr); return h && IsWindowVisible(h); }

// ---- the parts
static void tBars() {
    auto v = look();
    for (size_t m = 0; m < mons.size(); m++) {
        const RECT &r = v[m].rc, &q = mons[m].rc;
        check("a bar lies along the bottom of the monitor", r.left == q.left && r.right == q.right && r.bottom == q.bottom, L"monitor " + std::to_wstring(m + 1) + L", height " + std::to_wstring(r.bottom - r.top));
        check("it has the size for the monitor's scaling", v[m].dpi == (int)mons[m].dpi && r.bottom - r.top == MulDiv(48, mons[m].dpi, 96));
    }
    HWND a = explorerBar(false), b = explorerBar(true);
    check("Windows' own taskbars are hidden", a && !IsWindowVisible(a) && (!b || !IsWindowVisible(b)));
    for (size_t m = 0; m < mons.size(); m++) {
        HWND h = open(L"left", L"Full", (int)m, 200, 200, L"max");
        RECT r = {}; GetWindowRect(h, &r);
        check("a maximized window stops at the bar", h && abs(r.bottom - v[m].rc.top) <= 16, std::to_wstring(r.bottom) + L" against " + std::to_wstring(v[m].rc.top));
        closeApps();
    }
}
static void launchOn(int m) {
    clickItem(m, Pin_, L"left.exe");
    bool up = until(5000, [] { return mine(L"Left"); });
    Sleep(700);
    check("a pinned app opens on the monitor of its bar", up && monOf(mine(L"Left")) == m, where(mine(L"Left")));
    check("and it is in front", front(L"Left"), where(GetForegroundWindow()));
    closeApps();
    clickItem(m, Pin_, L"jumpy.exe");
    until(5000, [] { return mine(L"Jumpy"); });
    Sleep(2500);
    check("also an app that moves itself back to the main monitor", monOf(mine(L"Jumpy")) == m, where(mine(L"Jumpy")));
    closeApps();
}
static void tLaunch() { for (int m = 0; m < (int)mons.size(); m++) launchOn(m); }
static void tRight() { for (int i = 0; i < 4; i++) launchOn(1); }   // clicks on the right monitor only
static void tWindows() {
    Sleep(6500);   // for a few seconds, Multi-bar still places new windows of an app that was started from a bar
    for (int m = 0; m < (int)mons.size(); m++) {
        open(L"left", L"One", m, 200, 200); open(L"solo", L"Two", m, 900, 300);
        clickItem(m, Window_, L"left.exe");
        check("a click brings a window to the front", until(1500, [] { return front(L"One"); }), where(GetForegroundWindow()));
        clickItem(m, Window_, L"left.exe");
        check("a second click minimizes it", until(1500, [] { return IsIconic(mine(L"One")); }));
        { WINDOWPLACEMENT wp = {sizeof wp}; GetWindowPlacement(mine(L"One"), &wp); info("place while minimized", std::to_wstring(wp.rcNormalPosition.left)); Sleep(700); }
        clickItem(m, Window_, L"left.exe");
        check("a third brings it back", until(1500, [] { return !IsIconic(mine(L"One")) && front(L"One"); }), where(GetForegroundWindow()));
        int other = (m + 1) % (int)mons.size();
        Item i; Bar to = look()[other];
        if (item(m, Window_, i, L"left.exe")) {
            RECT gap = to.rc; for (auto& x : to.items) if (x.kind == Pin_ || x.kind == Window_) gap.left = max<LONG>(gap.left, x.rc.right);
            drag(mid(i.rc), {gap.left + 60, mid(to.rc).y});
            check("dragging a button to the other bar moves the window", until(2500, [&] { return monOf(mine(L"One")) == other; }), where(mine(L"One")));
        }
        closeApps();
    }
    open(L"left", L"One", 0, 200, 200);
    Item i;
    if (item(0, Window_, i, L"left.exe")) {
        glide(900, 700); POINT p = mid(i.rc); glide(p.x, p.y);
        check("resting on a button shows a preview", until(2500, [] { return popup(L"MultiBar.Preview"); }));
        HWND h = FindWindowW(L"MultiBar.Preview", nullptr); RECT r = {}; GetWindowRect(h, &r);
        info("preview size", std::to_wstring(r.right - r.left) + L" x " + std::to_wstring(r.bottom - r.top));
        glide(p.x, mons[0].rc.top + 60);
        check("and it goes away again", until(2500, [] { return !popup(L"MultiBar.Preview"); }));
    }
    closeApps();
}
static void tStart() {
    closeStart();
    for (int m = 0; m < (int)mons.size(); m++) {
        clickItem(m, Start_);
        bool up = until(2500, [&] { return startOn() == m; });
        check("the Start button opens Start on its monitor", up, where(GetForegroundWindow()));
        Sleep(500);
        clickItem(m, Start_);
        check("and closes it", until(2000, [] { return !launcherOpen(); }), where(GetForegroundWindow()));
        closeStart();
    }
    for (int m = 0; m < (int)mons.size(); m++) {
        open(L"left", L"One", m, 300, 300);
        int first = 0, right = 0, closed = 0, tries = 10; S slow;
        for (int k = 0; k < tries; k++) {
            HWND one = mine(L"One"); RECT r; GetWindowRect(one, &r);
            click(r.left + 200, r.top + 150);
            Sleep(250 + k * 60);
            DWORD t = GetTickCount();
            keys({VK_LWIN});
            if (until(2000, [] { return launcherOpen(); })) { first++; slow += std::to_wstring(GetTickCount() - t) + L" "; }
            until(600, [&] { return startOn() == m; });
            if (startOn() == m) right++;
            Sleep(300);
            keys({VK_LWIN});
            if (until(2000, [] { return !launcherOpen(); })) closed++;
            closeStart();
        }
        S n = L" of " + std::to_wstring(tries) + L" on monitor " + std::to_wstring(m + 1);
        check("the Windows key opens Start with the first press", first == tries, std::to_wstring(first) + n);
        info("milliseconds until Start is open", slow);
        check("on the monitor in use", right == tries, std::to_wstring(right) + n);
        check("and the next press closes it", closed == tries, std::to_wstring(closed) + n);
        closeApps();
    }
    for (int m = 0; m < (int)mons.size(); m++) {
        open(L"left", L"One", m, 200, 200); open(L"solo", L"Two", m, 900, 300);
        int good = 0; S got;
        for (int k = 0; k < 6; k++) {
            keys({VK_LWIN}); until(2000, [] { return launcherOpen(); }); Sleep(k * 150);
            S want = k % 2 ? L"Two" : L"One";
            clickItem(m, Window_, k % 2 ? L"solo.exe" : L"left.exe");
            bool ok = until(3000, [&] { return front(want) && !launcherOpen(); });
            good += ok; if (!ok) got += where(GetForegroundWindow()) + L"; ";
            closeStart();
        }
        check("with Start open, a click on a button shows that app", good == 6, std::to_wstring(good) + L" of 6 " + got);
        keys({VK_LWIN}); until(2000, [] { return launcherOpen(); }); Sleep(300);
        clickItem(m, Pin_, L"jumpy.exe");
        check("and a click on a pin starts that app in front", until(5000, [] { return front(L"Jumpy"); }), where(GetForegroundWindow()));
        closeStart(); closeApps();
    }
}
static void tNumbers() {
    for (int m = 0; m < (int)mons.size(); m++) {
        HWND base = open(L"solo", L"Base", m, 300, 300); RECT r; GetWindowRect(base, &r); click(r.left + 200, r.top + 150);
        keys({VK_LWIN, '1'});
        check("Win+1 starts the first pin on the monitor in use", until(5000, [&] { return mine(L"Left") && monOf(mine(L"Left")) == m; }), where(mine(L"Left")));
        Sleep(600); check("Start stays closed", !launcherOpen());
        keys({VK_LWIN, '1'});
        check("Win+1 again minimizes it", until(2000, [] { return IsIconic(mine(L"Left")); }));
        closeApps();
    }
}
static void tFull() {
    for (int m = 0; m < (int)mons.size(); m++) {
        const RECT& q = mons[m].rc;
        open(L"left", L"One", m, 200, 200);
        HWND g = open(L"solo", L"Game", m, 0, 0, L"w=" + std::to_wstring(q.right - q.left) + L" h=" + std::to_wstring(q.bottom - q.top));
        SetForegroundWindow(g);
        auto barThere = [&] { RECT r = look()[m].rc; POINT p = {r.left + 5, mid(r).y}; HWND w = WindowFromPoint(p); return w && cls(w) == L"MultiBar.Bar"; };
        check("a full-screen window covers the bar", until(3000, [&] { return !barThere(); }));
        check("the other monitor keeps its bar", [&] { RECT r = look()[(m + 1) % mons.size()].rc; HWND w = WindowFromPoint({r.left + 5, mid(r).y}); return w && cls(w) == L"MultiBar.Bar"; }());
        int good = 0; S got;
        for (int k = 0; k < 4; k++) {
            click(q.right - 300, q.top + 500); until(1500, [] { return front(L"Game"); }); Sleep(400);
            keys({VK_LWIN}); until(2500, [&] { return launcherOpen() && barThere(); }); Sleep(200);
            clickItem(m, Window_, L"left.exe");
            bool ok = until(3500, [] { return front(L"One") && !launcherOpen(); });
            good += ok; if (!ok) got += where(GetForegroundWindow()) + L"; ";
            closeStart();
        }
        check("over it, the Windows key and a click on a button show that app", good == 4, std::to_wstring(good) + L" of 4 " + got);
        closeApps();
        check("without it the bar is back", until(3000, barThere));
    }
}
static void tTray() {
    open(L"solo", L"Tray", 0, 400, 300, L"realtray realbadge");
    Sleep(1500);
    S log = read(L"log.txt");
    check("a tray icon made the normal way arrives", log.find(L"tray icon added: solo.exe") != S::npos);
    for (int m = 0; m < (int)mons.size(); m++) {
        clickItem(m, Tray_);
        HWND h = nullptr; bool up = until(2000, [&] { h = FindWindowW(L"MultiBar.Tray", nullptr); return h && IsWindowVisible(h); });
        check("the arrow opens the hidden icons on its monitor", up && monOf(h) == m, h ? where(h) : L"no window");
        clickItem(m, Tray_); Sleep(600);
        check("and closes them", !(h && IsWindow(h) && IsWindowVisible(h)));
    }
    auto opens = [&](int kind, const char* what) {
        for (int m = 0; m < (int)mons.size(); m++) {
            HWND before = GetForegroundWindow();
            UINT mainDpi = 96;
            for (auto& x : mons) if (x.h == MonitorFromPoint({0, 0}, MONITOR_DEFAULTTOPRIMARY)) mainDpi = x.dpi;
            if (!clickItem(m, kind)) continue;
            if (mons[m].dpi != mainDpi) {   // Windows' own would be cut off here, so it is our panel
                HWND h = nullptr; RECT r = {};
                check("the status icons open the panel for sound on their monitor", until(2500, [&] { h = FindWindowW(L"MultiBar.Panel", nullptr); return h && IsWindowVisible(h); }) && monOf(h) == m, h ? where(h) : L"no window");
                Sleep(800); GetWindowRect(h, &r); info("the panel is at", spot({r.left, r.top}) + L" to " + spot({r.right, r.bottom}));
                clickItem(m, kind); Sleep(500);
                check("and close it", !popup(L"MultiBar.Panel"));
                continue;
            }
            until(2500, [&] { HWND f = GetForegroundWindow(); return f && f != before && cls(f) != L"MultiBar.Bar"; });
            Sleep(500);
            HWND f = GetForegroundWindow(); RECT r = {}; GetWindowRect(f, &r);
            check(what, f != before && monOf(f) == m, where(f) + L", " + spot({r.left, r.top}) + L" to " + spot({r.right, r.bottom}));
            keys({VK_ESCAPE}); Sleep(700);
        }
    };
    opens(Quick_, "the status icons open quick settings on their monitor");
    // On the main monitor the clock, and everywhere the bell, would show private notifications.
    for (int m = 0; m < (int)mons.size(); m++) {
        if (mons[m].h == MonitorFromPoint({0, 0}, MONITOR_DEFAULTTOPRIMARY) || !clickItem(m, Clock_)) continue;
        HWND h = nullptr;
        check("the clock of the other monitor opens a calendar there", until(2500, [&] { h = FindWindowW(L"MultiBar.Panel", nullptr); return h && IsWindowVisible(h); }) && monOf(h) == m, h ? where(h) : L"no window");
        Sleep(800); clickItem(m, Clock_); Sleep(500);
        check("and closes it", !popup(L"MultiBar.Panel"));
    }
    closeApps();
}
static void tDesktop() {   // a window of ours with the class of the desktop stands in for it, so no icon of anybody is touched
    HWND real = FindWindowW(L"Progman", nullptr), icons = real ? FindWindowExW(real, nullptr, L"SHELLDLL_DefView", nullptr) : nullptr;
    info("the icons of the real desktop are in", icons ? L"Progman" : L"another window");
    Sleep(6500);
    for (int m = 0; m < (int)mons.size(); m++) {
        int other = (m + 1) % (int)mons.size();
        run(L"solo", L"Desk " + std::to_wstring(mons[m].rc.left + 300) + L" " + std::to_wstring(mons[m].rc.top + 300) + L" aware cls=WorkerW");
        HWND desk = nullptr;
        until(4000, [&] { desk = FindWindowW(L"WorkerW", L"Desk"); return desk != nullptr; });
        Sleep(800);
        RECT r = {}; GetWindowRect(desk, &r);
        click(r); click(r);
        HWND h = open(L"left", L"Icon", other, 200, 200);
        check("an app from the desktop opens on that monitor", until(2000, [&] { return monOf(mine(L"Icon")) == m; }), where(h));
        h = open(L"left", L"Later", other, 260, 260);
        check("and only that one", !until(1500, [&] { return monOf(mine(L"Later")) == m; }), where(h));
        h = open(L"jumpy", L"Once", other, 320, 320, L"single");
        open(L"solo", L"Front", other, 380, 380);
        if (HWND i = mine(L"Icon")) PostMessageW(i, WM_CLOSE, 0, 0);   // it covers the desktop
        Sleep(6500);
        bool there = monOf(h) == other;
        click(r); click(r);
        run(L"jumpy", L"Once " + std::to_wstring(mons[other].rc.left + 320) + L" " + std::to_wstring(mons[other].rc.top + 320) + L" aware single");
        check("a window that was open comes to the desktop that was used", there && until(4000, [&] { return monOf(h) == m; }), where(h));
        if (desk) PostMessageW(desk, WM_CLOSE, 0, 0);
        closeApps();
    }
}
static int entry(HMENU h, const wchar_t* text) {
    for (int i = 0; i < GetMenuItemCount(h); i++) { wchar_t t[80] = L""; GetMenuStringW(h, i, t, 80, MF_BYPOSITION); if (!lstrcmpW(t, text)) return i; }
    return -1;
}
static bool choose(const S& text) {   // from the menu that is open
    HWND menu = nullptr;
    until(2000, [&] { menu = FindWindowW(L"#32768", nullptr); return menu && IsWindowVisible(menu); });
    HMENU h = menu ? (HMENU)SendMessageW(menu, 0x01E1 /* MN_GETHMENU */, 0, 0) : nullptr;
    int at = h ? entry(h, text.c_str()) : -1;
    RECT r = {};
    if (at < 0 || !GetMenuItemRect(nullptr, h, at, &r)) { if (menu) keys({VK_ESCAPE}); return false; }
    click(r);
    Sleep(500);
    return true;
}
static void tHome() {   // an app with a monitor of its own
    Sleep(6500);
    for (int m = 0; m < (int)mons.size(); m++) {
        int other = (m + 1) % (int)mons.size();
        clickItem(m, Pin_, L"left.exe", true);
        check("an app gets a monitor", choose(L"Always open on this monitor"));
        HWND h = open(L"left", L"Home", other, 200, 200);
        check("it opens there", until(2000, [&] { return monOf(mine(L"Home")) == m; }), where(h));
        h = open(L"left", L"Big", other, 200, 200, L"max");
        check("also maximized", until(2000, [&] { return monOf(mine(L"Big")) == m && IsZoomed(mine(L"Big")); }), where(h));
        h = open(L"solo", L"Else", other, 300, 300);
        check("other apps do not", monOf(h) == other, where(h));
        closeApps();
        clickItem(other, Pin_, L"left.exe");
        check("a click on the other bar opens it on that monitor", until(5000, [&] { return mine(L"Left") && monOf(mine(L"Left")) == other; }), where(mine(L"Left")));
        closeApps();
        Sleep(6500);
        clickItem(m, Pin_, L"left.exe", true);
        choose(L"Always open on this monitor");
        h = open(L"left", L"Free", other, 200, 200);
        check("and it can be switched off", monOf(h) == other, where(h));
        closeApps();
    }
}
static void tComeback() {   // Multi-bar pretends that the last monitor is off while a file off.txt exists; we move the windows as Windows would
    int last = 0, first = 0;
    for (int m = 0; m < (int)mons.size(); m++) { if (mons[m].rc.left > mons[last].rc.left) last = m; if (mons[m].rc.left < mons[first].rc.left) first = m; }
    if (last == first) return;
    const wchar_t* names[] = {L"Plain", L"Big", L"Small"};
    HWND w[3]; RECT was[3], now[3];
    for (int i = 0; i < 3; i++) w[i] = open(L"left", names[i], last, 200 + 80 * i, 200 + 60 * i, i == 1 ? L"max" : L"");
    ShowWindow(w[2], SW_MINIMIZE);
    Sleep(1500);
    for (int i = 0; i < 3; i++) { WINDOWPLACEMENT p = {sizeof p}; GetWindowPlacement(w[i], &p); GetWindowRect(w[i], &was[i]); if (i == 2) was[i] = p.rcNormalPosition; }
    S file = home + L"\\off.txt";
    CloseHandle(CreateFileW(file.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, 0, nullptr));
    Sleep(1200);
    for (int i = 0; i < 3; i++) {
        ShowWindow(w[i], SW_SHOWNOACTIVATE);
        SetWindowPos(w[i], nullptr, mons[first].rc.left + 300 + 50 * i, mons[first].rc.top + 300, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        if (i) ShowWindow(w[i], i == 1 ? SW_MAXIMIZE : SW_MINIMIZE);
    }
    Sleep(1500);
    check("the windows are on the other monitor now", monOf(w[0]) == first && monOf(w[1]) == first);
    DeleteFileW(file.c_str());
    Sleep(7000);
    for (int i = 0; i < 3; i++) { WINDOWPLACEMENT p = {sizeof p}; GetWindowPlacement(w[i], &p); GetWindowRect(w[i], &now[i]); if (i == 2) now[i] = p.rcNormalPosition; }
    auto text = [](const RECT& r) { return std::to_wstring(r.left) + L"," + std::to_wstring(r.top) + L" to " + std::to_wstring(r.right) + L"," + std::to_wstring(r.bottom); };
    check("a window returns with its monitor", EqualRect(&was[0], &now[0]), text(now[0]) + L", was " + text(was[0]));
    check("a maximized one too", IsZoomed(w[1]) && EqualRect(&was[1], &now[1]), text(now[1]) + L", was " + text(was[1]));
    check("a minimized one stays minimized", IsIconic(w[2]) != 0);
    ShowWindow(w[2], SW_RESTORE); Sleep(600);
    check("and opens in its old place", monOf(w[2]) == last && EqualRect(&was[2], &now[2]), text(now[2]) + L", was " + text(was[2]));
    closeApps();
}
static void tMenu() {   // display settings from the bar's own menu, found by its keyboard letter order is fragile, so by text
    for (int m = 0; m < (int)mons.size(); m++) {
        Bar b = look()[m]; int right = b.rc.left;
        for (auto& i : b.items) if (i.kind == Pin_ || i.kind == Window_) right = max<int>(right, i.rc.right);
        click(right + 120, mid(b.rc).y, true);
        HWND menu = nullptr;
        if (!until(2000, [&] { menu = FindWindowW(L"#32768", nullptr); return menu && IsWindowVisible(menu); })) { check("the bar's menu opens", false); continue; }
        HMENU h = (HMENU)SendMessageW(menu, 0x01E1 /* MN_GETHMENU */, 0, 0);
        int n = GetMenuItemCount(h), at = entry(h, L"Windows display settings");
        RECT r = {};
        check("the bar's menu opens", at >= 0 && GetMenuItemRect(nullptr, h, at, &r), std::to_wstring(n) + L" entries");
        if (at < 0) { keys({VK_ESCAPE}); continue; }
        bool was = false;
        EnumWindows([](HWND w, LPARAM p) -> BOOL { if (IsWindowVisible(w) && !cloaked(w) && cls(w) == L"ApplicationFrameWindow") *(bool*)p = true; return TRUE; }, (LPARAM)&was);
        if (was) { info("display settings", L"skipped, a store app is already open"); keys({VK_ESCAPE}); Sleep(300); continue; }
        click(r);
        HWND s = nullptr;
        until(6000, [&] { HWND f = GetForegroundWindow(); s = f && cls(f) == L"ApplicationFrameWindow" ? f : nullptr; return s != nullptr; });
        Sleep(1200);
        check("display settings open on that monitor", s && monOf(s) == m, where(s ? s : GetForegroundWindow()));
        if (s) PostMessageW(s, WM_CLOSE, 0, 0);
        Sleep(1200);
    }
    Bar b = look()[0]; int right = b.rc.left;
    for (auto& i : b.items) if (i.kind == Pin_ || i.kind == Window_) right = max<int>(right, i.rc.right);
    click(right + 120, mid(b.rc).y, true);
    HWND menu = nullptr;
    until(2000, [&] { menu = FindWindowW(L"#32768", nullptr); return menu && IsWindowVisible(menu); });
    HMENU h = menu ? (HMENU)SendMessageW(menu, 0x01E1, 0, 0) : nullptr, looks = nullptr;
    int at = h ? entry(h, L"Use another design") : -1;
    RECT r = {};
    if (at >= 0 && GetMenuItemRect(nullptr, h, at, &r)) {
        click(r); Sleep(700);
        looks = GetSubMenu(h, at);
        at = entry(looks, L"Neon");
        if (at >= 0 && GetMenuItemRect(nullptr, looks, at, &r)) click(r);
    }
    check("another design from the menu", until(2500, [] { return read(L"design.txt").find(L"back=#FF0B1026") != S::npos; }));
    if (FindWindowW(L"#32768", nullptr)) keys({VK_ESCAPE});
    design(L"");
}
static void tDesigns() {
    // Where a maximized window ends against where the bar begins, on the side the bar is on.
    auto meets = [](const S& t, const RECT& w, const RECT& r, S& more) {
        size_t e = t.find(L"edge=");
        int side = e == S::npos ? 0 : t[e + 5] - L'0';
        LONG a = side == 0 ? w.bottom : side == 1 ? w.top : side == 2 ? w.left : w.right, b = side == 0 ? r.top : side == 1 ? r.bottom : side == 2 ? r.right : r.left;
        more = std::to_wstring(a) + L" against " + std::to_wstring(b);
        return abs(a - b) <= 30;
    };
    auto there = [](const S& t, const RECT& r, const RECT& q) {
        size_t e = t.find(L"edge=");
        int side = e == S::npos ? 0 : t[e + 5] - L'0';
        int gap = side == 0 ? q.bottom - r.bottom : side == 1 ? r.top - q.top : side == 2 ? r.left - q.left : q.right - r.right;
        return gap >= 0 && gap < 40 && (side < 2 ? r.right - r.left > r.bottom - r.top : r.bottom - r.top > r.right - r.left);
    };
    S more;
    struct { const char* name; S text; } d[] = {
        {"top bar", L"edge=1\nheight=30\nicon=16\nbutton=32\nlabels=0\ncentre=clock\nright=tray status bell\n"},
        {"floating dock", L"left=\ncentre=start line apps line tray status clock\nright=\nfit=1\naway=8\nheight=64\nicon=40\nbutton=52\ncorner=20\nborder=1\nlabels=0\ngroup=1\nopacity=80\nblur=1\nhoverStyle=1\n"},
        {"bar at the left", L"edge=2\nlabels=0\nright=load tray status clock bell desktop\n"},
        {"floating bar at the right", L"edge=3\naway=8\ninset=8\ncorner=14\nheight=64\nicon=32\nlabels=0\n"},
        {"thick see-through bar", L"height=72\nicon=32\nopacity=50\nblur=1\nright=music load tray status clock bell desktop\nloadStyle=2\n"},
    };
    for (auto& x : d) {
        design(L"");
        for (size_t m = 0; m < mons.size(); m++) open(L"solo", L"Old" + std::to_wstring(m), (int)m, 200, 200, L"max");
        design(x.text);
        auto v = look();
        Sleep(1500);
        for (size_t m = 0; m < mons.size(); m++) {
            RECT w = {}, r = v[m].rc; GetWindowRect(mine(L"Old" + std::to_wstring(m)), &w);
            bool ok = meets(x.text, w, r, more);
            check("a window that was maximized already makes room", ok, more);
        }
        closeApps();
        for (size_t m = 0; m < mons.size(); m++) {
            const RECT &r = v[m].rc, &q = mons[m].rc;
            printf("%s  %s on monitor %d: %ld,%ld to %ld,%ld\n", "info", x.name, (int)m + 1, r.left, r.top, r.right, r.bottom);
            check("the bar is where the design puts it", there(x.text, r, q));
            HWND h = open(L"left", L"Full", (int)m, 200, 200, L"max");
            RECT w = {}; GetWindowRect(h, &w);
            bool ok = meets(x.text, w, r, more);
            check("a maximized window stops at it", ok, more);
            closeApps();
            clickItem((int)m, Pin_, L"left.exe");
            check("its buttons work", until(5000, [&] { return mine(L"Left") && monOf(mine(L"Left")) == (int)m; }), where(mine(L"Left")));
            closeApps();
        }
    }
    design(L"autoHide=1\n");
    for (int m = 0; m < (int)mons.size(); m++) {
        const RECT& q = mons[m].rc;
        glide(q.left + 900, q.top + 700);
        check("a bar that hides itself goes", until(4000, [&] { return look()[m].away; }));
        HWND h = open(L"left", L"Full", m, 200, 200, L"max"); RECT w = {}; GetWindowRect(h, &w);
        check("and maximized windows get its space", h && w.bottom >= q.bottom - 2, std::to_wstring(w.bottom) + L" of " + std::to_wstring(q.bottom));
        glide(q.left + 900, q.bottom - 1);
        check("the mouse at the edge brings it", until(3000, [&] { return !look()[m].away; }));
        glide(q.left + 900, q.top + 700);
        closeApps();
    }
    design(L"");
    Sleep(1000);
    for (size_t m = 0; m < mons.size(); m++) {
        MONITORINFO i = {sizeof i}; GetMonitorInfoW(mons[m].h, &i);
        check("afterwards the space for windows is as before", EqualRect(&i.rcWork, &mons[m].work), std::to_wstring(i.rcWork.bottom) + L" was " + std::to_wstring(mons[m].work.bottom));
    }
}
static void tDesigner() {
    for (int m = 0; m < (int)mons.size(); m++) {
        design(L"");
        glide(mons[m].rc.left + 900, mons[m].rc.top + 700);
        STARTUPINFOW si = {sizeof si}; PROCESS_INFORMATION pi = {};
        S c = L"\"" + exe + L"\" --design";
        CreateProcessW(exe.c_str(), &c[0], nullptr, nullptr, FALSE, 0, nullptr, nullptr, &si, &pi);
        HWND w = nullptr;
        until(6000, [&] { w = FindWindowW(L"MultiBar.Designer", nullptr); return w && IsWindowVisible(w); });
        Sleep(1500);
        check("the designer opens", w && monOf(w) == m, where(w));
        if (!w) continue;
        SetForegroundWindow(w);
        double u = GetDpiForWindow(w) / 96.0;
        RECT cr; GetClientRect(w, &cr);
        POINT o = {0, 0}; ClientToScreen(w, &o);
        double W = cr.right / u, H = cr.bottom / u;
        auto at = [&](double x, double y) { return POINT{(LONG)(o.x + x * u), (LONG)(o.y + y * u)}; };
        auto press = [&](double x, double y) { POINT p = at(x, y); click(p.x, p.y); Sleep(250); };
        LARGE_INTEGER a, b, f; QueryPerformanceFrequency(&f); QueryPerformanceCounter(&a);
        for (int i = 0; i < 20; i++) SendMessageW(w, WM_TIMER, 1, 0);
        QueryPerformanceCounter(&b);
        int ms = (int)((b.QuadPart - a.QuadPart) * 1000 / f.QuadPart / 20);
        check("it draws quickly enough", ms < 50, std::to_wstring(ms) + L" ms a picture at " + std::to_wstring(cr.right) + L" x " + std::to_wstring(cr.bottom));
        // Where things are; see frame() in designer.cpp
        double top = 98, lower = max(max(270.0, H * 0.45), min(16 * 24 + 12.0, H - top - 44 - 190)), areaBottom = H - lower - 44, pages = areaBottom + 44, row = min(34.0, (H - pages - 6) / 16), px0 = 14 + 168 + 4;
        auto page = [&](int n) { press(60, pages + 6 + (n + 1) * row + row / 2);   // the search box is above them
        };
        page(1);
        double seg = px0 + min(420.0, W - px0 - 20);
        press(seg - 60, pages + 10 + 21);   // Start and apps: in the middle
        press(W - 60, 70);                  // Use on my bars
        Sleep(1200);
        S t = read(L"design.txt");
        check("Start and apps move to the middle of the real bars", t.find(L"centre=start apps") != S::npos);
        Item s;
        if (item(m, Start_, s)) check("Start is no longer at the left end", s.rc.left > mons[m].rc.left + (mons[m].rc.right - mons[m].rc.left) / 5, std::to_wstring(s.rc.left - mons[m].rc.left));
        page(2);
        press(px0 + 100, pages + 10 + 23);   // nothing there, only focus
        page(0);
        (void)top;
        keys({VK_CONTROL, 'Z'}); Sleep(400);
        keys({VK_CONTROL, 'S'}); Sleep(1200);
        check("undo and save bring them back", read(L"design.txt").find(L"centre=start") == S::npos);
        PostMessageW(w, WM_CLOSE, 0, 0);
        check("it closes without a question when all is saved", until(3000, [&] { return !IsWindow(w); }));
        if (IsWindow(w)) { TerminateProcess(pi.hProcess, 0); Sleep(500); }
        CloseHandle(pi.hThread); CloseHandle(pi.hProcess);
    }
}
// The same things many times over: nothing may pile up in a program that runs all day.
struct Used { DWORD gdi, user, handles; double cpu; };
static Used used() {
    DWORD pid = 0; GetWindowThreadProcessId(barsMain(), &pid);
    HANDLE p = OpenProcess(PROCESS_QUERY_INFORMATION, FALSE, pid);
    Used u = {};
    if (!p) { info("process", std::to_wstring(pid) + L", error " + std::to_wstring(GetLastError())); return u; }
    u.gdi = GetGuiResources(p, GR_GDIOBJECTS); u.user = GetGuiResources(p, GR_USEROBJECTS); GetProcessHandleCount(p, &u.handles);
    FILETIME a, b, k, n;
    if (GetProcessTimes(p, &a, &b, &k, &n)) u.cpu = ((((ULONGLONG)k.dwHighDateTime + n.dwHighDateTime) << 32) + k.dwLowDateTime + n.dwLowDateTime) / 1e7;
    CloseHandle(p);
    return u;
}
static void tSoak() {
    auto round = [](int i) {
        for (int m = 0; m < (int)mons.size(); m++) {
            open(L"left", L"Soak", m, 200 + i % 5 * 30, 200, L"realbadge");
            Item it;
            if (item(m, Window_, it, L"left.exe")) { POINT p = mid(it.rc); glide(p.x, p.y); until(1500, [] { return popup(L"MultiBar.Preview"); }); glide(p.x, mons[m].rc.top + 60); }
            clickItem(m, Tray_); Sleep(150); clickItem(m, Tray_); Sleep(100);
            if (mons[m].h != MonitorFromPoint({0, 0}, MONITOR_DEFAULTTOPRIMARY)) { clickItem(m, Clock_); Sleep(300); clickItem(m, Clock_); Sleep(100); }
            closeApps();
        }
        design(i % 2 ? L"" : L"height=60\ncorner=12\nlabels=0\n");
    };
    for (int i = 0; i < 4; i++) round(i);   // whatever is made once and kept is there now
    Sleep(1500);
    Used a = used();
    for (int i = 0; i < 16; i++) round(i);
    Sleep(1500);
    Used b = used();
    if (!a.handles || !b.handles) { check("Multi-bar still runs and can be measured", false, std::to_wstring(GetLastError())); return; }
    auto text = [](const char*, DWORD x, DWORD y) { return std::to_wstring(x) + L" to " + std::to_wstring(y); };
    check("drawing objects do not pile up", b.gdi <= a.gdi + 8, text("", a.gdi, b.gdi));
    check("windows and menus do not pile up", b.user <= a.user + 8, text("", a.user, b.user));
    check("handles do not pile up", b.handles <= a.handles + 24, text("", a.handles, b.handles));
    Sleep(1000); a = used(); Sleep(20000); b = used();
    check("at rest it takes next to nothing", (b.cpu - a.cpu) / 20 < 0.02, std::to_wstring((b.cpu - a.cpu) / 20 * 100) + L"% of one processor");
}
static void tCrash() {
    TerminateProcess(bars.hProcess, 1);
    check("after a crash Windows' own taskbar comes back", until(6000, [] { HWND a = explorerBar(false); return a && IsWindowVisible(a); }));
    Sleep(1500);
    startBars();
    check("and Multi-bar starts again", barsMain() && !IsWindowVisible(explorerBar(false)));
    check("a normal exit ends it", endBars());
    Sleep(800);
    HWND a = explorerBar(false), b = explorerBar(true);
    check("and Windows' taskbars are back", a && IsWindowVisible(a) && (!b || IsWindowVisible(b)));
    startBars();
}
static void tGame() {   // the real full-screen program that is already running; only the Windows key and the bar
    HWND g = gameWindow();
    if (!g) { info("game", L"not running"); return; }
    showGame(true);
    Sleep(6500);   // as in tWindows
    int m = monOf(g), good = 0; S got;
    open(L"left", L"One", m, 200, 200);
    for (int k = 0; k < 6; k++) {
        Item i;
        if (item(m, Window_, i, gameExe)) click(i.rc);
        if (!until(3000, [&] { return GetForegroundWindow() == g; })) { got += L"game not in front; "; clickItem(m, Window_, gameExe); Sleep(1000); }
        Sleep(800);
        keys({VK_LWIN}); until(2500, [] { return launcherOpen(); }); Sleep(400);
        clickItem(m, Window_, L"left.exe");
        bool ok = until(3500, [] { return front(L"One") && !launcherOpen(); });
        good += ok; if (!ok) got += where(GetForegroundWindow()) + L"; ";
        closeStart();
    }
    check("over the real game, the Windows key and a click show an app", good == 6, std::to_wstring(good) + L" of 6 " + got);
    closeApps();
}

int wmain(int c, wchar_t** v) {
    if (c < 4) { printf("pctest <MultiBar.exe> <testapp.exe> <work folder> [bars launch windows start numbers full tray desktop home comeback menu designs designer soak crash right game=fm.exe]   (game= alone runs only its own part)\n"); return 1; }
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    exe = v[1]; app = v[2]; home = v[3];
    if (barsMain()) { printf("Multi-bar is already running; exit it first\n"); return 1; }
    SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED);
    EnumDisplayMonitors(nullptr, nullptr, [](HMONITOR h, HDC, LPRECT, LPARAM) -> BOOL { MONITORINFO i = {sizeof i}; GetMonitorInfoW(h, &i); mons.push_back({h, i.rcMonitor, i.rcWork, 96}); return TRUE; }, 0);
    std::sort(mons.begin(), mons.end(), [](const Mon& a, const Mon& b) { return a.rc.left < b.rc.left; });
    if (mons.size() < 2) { printf("needs two monitors\n"); return 1; }
    CreateDirectoryW(home.c_str(), nullptr); CreateDirectoryW(folder().c_str(), nullptr);
    for (const wchar_t* n : {L"left", L"jumpy", L"solo"}) CopyFileW(app.c_str(), (folder() + n + L".exe").c_str(), FALSE);
    DeleteFileW((home + L"\\log.txt").c_str()); DeleteFileW((home + L"\\design.txt").c_str());
    const RECT& r0 = mons[0].rc;
    S s = L"labels=1\nseen=1\n";
    S x = std::to_wstring(r0.left + 300), y = std::to_wstring(r0.top + 300);
    // Pins are stored per monitor; without a block the program would take over the pins of Windows.
    for (size_t m = 0; m < mons.size(); m++) {
        MONITORINFOEXW mi; mi.cbSize = sizeof mi; GetMonitorInfoW(mons[m].h, &mi);
        DISPLAY_DEVICEW d = {sizeof d};
        EnumDisplayDevicesW(mi.szDevice, 0, &d, EDD_GET_DEVICE_INTERFACE_NAME);
        s += S(L"monitor=") + d.DeviceID + L"\n";
        s += L"pin=Left\t" + folder() + L"left.exe\tLeft " + x + L" " + y + L" aware\t\t" + folder() + L"\n";
        s += L"pin=Jumpy\t" + folder() + L"jumpy.exe\tJumpy " + x + L" " + y + L" aware jump=700\t\t" + folder() + L"\n";
    }
    write(L"settings.txt", s);
    for (int i = 4; i < c; i++) if (S(v[i]).compare(0, 5, L"game=") == 0) gameExe = S(v[i]).substr(5);
    startBars();
    if (c > 5) showGame(false);
    for (size_t m = 0; m < mons.size(); m++) mons[m].dpi = (UINT)look()[m].dpi;
    for (auto& m : mons) { MONITORINFO i = {sizeof i}; GetMonitorInfoW(m.h, &i); m.work = i.rcWork; }
    if (!barsMain()) { printf("Multi-bar did not start\n"); cleanUp(); return 1; }
    struct { const wchar_t* name; void (*f)(); } parts[] = {{L"bars", tBars}, {L"launch", tLaunch}, {L"windows", tWindows}, {L"start", tStart}, {L"numbers", tNumbers}, {L"full", tFull},
        {L"tray", tTray}, {L"desktop", tDesktop}, {L"home", tHome}, {L"comeback", tComeback}, {L"menu", tMenu}, {L"designs", tDesigns}, {L"designer", tDesigner}, {L"soak", tSoak}, {L"crash", tCrash}};
    for (auto& p : parts) {
        bool want = c < 5;
        for (int i = 4; i < c; i++) want |= !lstrcmpW(v[i], p.name);
        if (!want) continue;
        printf("---- %ls\n", p.name);
        p.f();
    }
    for (int i = 4; i < c; i++) if (S(v[i]) == L"right") { printf("---- right\n"); tRight(); }   // only when asked for
    if (!gameExe.empty()) { printf("---- game\n"); tGame(); }
    cleanUp();
    printf("%d passed, %d failed\n", passed, failed);
    return failed ? 1 : 0;
}
