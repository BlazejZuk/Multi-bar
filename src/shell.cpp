// Everything that touches the Windows taskbar itself. MultiBar only hides and
// shows its windows; it changes no Windows setting, so an Explorer restart or a
// reboot also brings the original back.
#include "design.h"
#include <atomic>
#include <deque>
#include <mutex>
#include <servprov.h>
#include <shobjidl.h>
#include <thread>

std::vector<WinTaskbar> windowsTaskbars() {
    std::vector<WinTaskbar> out;
    for (const wchar_t* cls : {L"Shell_TrayWnd", L"Shell_SecondaryTrayWnd"}) {
        HWND h = nullptr;
        while ((h = FindWindowExW(nullptr, h, cls, nullptr))) {
            DWORD pid = 0;
            GetWindowThreadProcessId(h, &pid);
            if (pid == GetCurrentProcessId()) continue;   // our own tray host
            WinTaskbar t;
            t.hwnd = h;
            t.primary = cls[6] == L'T';
            t.mon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
            GetWindowRect(h, &t.rc);
            out.push_back(t);
        }
    }
    return out;
}

bool windowsTaskbarAutoHides() {
    APPBARDATA d = {sizeof d};
    return SHAppBarMessage(ABM_GETSTATE, &d) & ABS_AUTOHIDE;
}

static void setVisible(bool show) {
    for (auto& t : windowsTaskbars())
        if (!!IsWindowVisible(t.hwnd) != show)
            SetWindowPos(t.hwnd, nullptr, 0, 0, 0, 0,
                         SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS |
                             (show ? SWP_SHOWWINDOW : SWP_HIDEWINDOW));
}
void hideWindowsTaskbars() { setVisible(false); }
// While windows may use other space than Windows thinks, this file says so, for whoever
// has to put it right after a crash.
// Windows moves maximized windows along only when Explorer changes the space, so we do it.
static void refit(HMONITOR mon, const RECT& was, const RECT& now) {
    struct Q { HMONITOR mon; RECT was, now; int slack; } q = {mon, was, now, MulDiv(16, dpiOf(mon), 96)};
    if (sameRect(was, now)) return;
    EnumWindows([](HWND h, LPARAM p) -> BOOL {
        Q& q = *(Q*)p;
        DWORD pid = 0;
        GetWindowThreadProcessId(h, &pid);
        if (pid == GetCurrentProcessId() || !IsWindowVisible(h) || !IsZoomed(h) || IsIconic(h) || MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) != q.mon) return TRUE;
        RECT r;
        GetWindowRect(h, &r);
        for (auto s : {&RECT::left, &RECT::top, &RECT::right, &RECT::bottom}) {   // its frame reaches a little beyond the space
            if (abs(r.*s - q.was.*s) > q.slack) return TRUE;                      // it did not fill the space: leave it
            r.*s += q.now.*s - q.was.*s;
        }
        SetWindowPos(h, nullptr, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS);
        return TRUE;
    }, (LPARAM)&q);
}
static std::wstring spaceFile() { return dataDir() + L"\\space.txt"; }
void showWindowsTaskbars() {
    setVisible(true);
    if (GetFileAttributesW(spaceFile().c_str()) == INVALID_FILE_ATTRIBUTES) return;
    DeleteFileW(spaceFile().c_str());
    bool hides = windowsTaskbarAutoHides();
    EnumDisplayMonitors(nullptr, nullptr, [](HMONITOR m, HDC, LPRECT, LPARAM hides) -> BOOL {
        MONITORINFO mi = {sizeof mi};
        if (!GetMonitorInfoW(m, &mi)) return TRUE;
        RECT r = mi.rcMonitor;
        if (!hides)
            for (auto& t : windowsTaskbars())
                if (t.mon == m && t.rc.bottom == r.bottom && t.rc.left == r.left && t.rc.right == r.right) r.bottom = t.rc.top;
        if (sameRect(r, mi.rcWork)) return TRUE;
        RECT now = r;
        SystemParametersInfoW(SPI_SETWORKAREA, 0, &now, SPIF_SENDCHANGE);
        refit(m, mi.rcWork, r);
        return TRUE;
    }, hides);
}

// A second copy of the program waits for this one to end, however it ends, and
// then puts the Windows taskbar back.
void startWatchdog() {
    wchar_t exe[MAX_PATH], cmd[MAX_PATH + 40];
    GetModuleFileNameW(nullptr, exe, MAX_PATH);
    _snwprintf(cmd, MAX_PATH + 39, L"\"%ls\" --watch %lu", exe, GetCurrentProcessId());
    STARTUPINFOW si = {sizeof si};
    PROCESS_INFORMATION pi;
    if (CreateProcessW(exe, cmd, nullptr, nullptr, FALSE, 0, nullptr, nullptr, &si, &pi)) {
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
    } else {
        logf(L"watchdog failed to start: %lu", GetLastError());
    }
}
int runWatchdog(DWORD pid) {
    HANDLE p = OpenProcess(SYNCHRONIZE, FALSE, pid);
    if (p) { WaitForSingleObject(p, INFINITE); CloseHandle(p); }
    // A new copy may already have taken over.
    HANDLE m = OpenMutexW(SYNCHRONIZE, FALSE, L"MultiBar.Running");
    if (m) { CloseHandle(m); return 0; }
    for (int i = 0; i < 5; i++) { showWindowsTaskbars(); Sleep(200); }
    return 0;
}

static const ULONG_PTR kOurs = 0x4D42;   // marks key presses that we made ourselves
static const WORD kMask = 0xE8;          // a key code no keyboard uses

void pressWinKey(WORD key) {
    INPUT in[4] = {};
    int n = 0;
    auto add = [&](WORD vk, DWORD fl) {
        in[n].type = INPUT_KEYBOARD;
        in[n].ki.wVk = vk;
        in[n].ki.dwExtraInfo = kOurs;
        in[n++].ki.dwFlags = fl;
    };
    add(VK_LWIN, KEYEVENTF_EXTENDEDKEY);
    if (key) { add(key, 0); add(key, KEYEVENTF_KEYUP); }
    add(VK_LWIN, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP);
    SendInput(n, in, sizeof(INPUT));
}

bool isStartHost(HWND h) {
    if (className(h) != L"Windows.UI.Core.CoreWindow") return false;
    std::wstring e = lower(baseName(appOf(h).target));
    return e == L"startmenuexperiencehost.exe" || e == L"searchhost.exe" || e == L"searchapp.exe";
}

// ---- Start menu on a chosen monitor -------------------------------------
// Windows has no public call for this. These are Explorer's own interfaces, as
// documented by the RetroBar project (Apache 2.0). If a Windows update changes
// them the query fails, and the plain Windows key is used instead.
static const GUID CLSID_ImmersiveShell_ = {0xc2f03a33, 0x21f5, 0x47fa, {0xb4, 0xbb, 0x15, 0x63, 0x62, 0xa2, 0xf2, 0x39}};
static const GUID SID_MonitorManager = {0x47094e3a, 0x0cf2, 0x430f, {0x80, 0x6f, 0xcf, 0x9e, 0x4f, 0x0f, 0x12, 0xdd}};
static const GUID IID_MonitorManager = {0x4d4c1e64, 0xe410, 0x4faa, {0xba, 0xfa, 0x59, 0xca, 0x06, 0x9b, 0xfe, 0xc2}};
static const GUID SID_Launcher = {0x6f86e01c, 0xc649, 0x4d61, {0xbe, 0x23, 0xf1, 0x32, 0x2d, 0xde, 0xca, 0x9d}};
static const GUID IID_Launcher = {0xd8d60399, 0xa0f1, 0xf987, {0x55, 0x51, 0x32, 0x1f, 0xd1, 0xb4, 0x98, 0x64}};

static const GUID CLSID_AppVisibility_ = {0x7e5fe3d9, 0x985f, 0x4908, {0x91, 0xf9, 0xee, 0x19, 0xf9, 0xfd, 0x15, 0x14}};
static const GUID IID_AppVisibility_ = {0x2246ea2d, 0xcaea, 0x4444, {0xa3, 0xc4, 0x6d, 0xe8, 0x27, 0xe4, 0x43, 0x13}};

struct MonitorManager : IUnknown {
    virtual HRESULT STDMETHODCALLTYPE GetCount(UINT*) = 0;
    virtual HRESULT STDMETHODCALLTYPE GetConnectedCount(UINT*) = 0;
    virtual HRESULT STDMETHODCALLTYPE GetAt(UINT, IUnknown**) = 0;
    virtual HRESULT STDMETHODCALLTYPE GetFromHandle(HMONITOR, IUnknown**) = 0;
};
struct Launcher : IUnknown {
    virtual HRESULT STDMETHODCALLTYPE ShowStartView(int method, int flags) = 0;
    virtual HRESULT STDMETHODCALLTYPE Dismiss(int) = 0;
    virtual HRESULT STDMETHODCALLTYPE Dismiss2(int) = 0;
    virtual HRESULT STDMETHODCALLTYPE DismissNow() = 0;
    virtual HRESULT STDMETHODCALLTYPE IsVisible(BOOL*) = 0;
    virtual HRESULT STDMETHODCALLTYPE OnStartButtonPressed(int, int) = 0;
    virtual HRESULT STDMETHODCALLTYPE SetForeground() = 0;
    virtual HRESULT STDMETHODCALLTYPE ConnectToMonitor(IUnknown*) = 0;
};

static HRESULT startOn(HMONITOR mon, bool show) {
    IServiceProvider* sp = nullptr;
    MonitorManager* mm = nullptr;
    Launcher* la = nullptr;
    IUnknown* im = nullptr;
    HRESULT hr = CoCreateInstance(CLSID_ImmersiveShell_, nullptr, CLSCTX_LOCAL_SERVER, IID_IServiceProvider, (void**)&sp);
    if (SUCCEEDED(hr)) hr = sp->QueryService(SID_MonitorManager, IID_MonitorManager, (void**)&mm);
    if (SUCCEEDED(hr)) hr = mm->GetFromHandle(mon, &im);
    if (SUCCEEDED(hr)) hr = sp->QueryService(SID_Launcher, IID_Launcher, (void**)&la);
    if (SUCCEEDED(hr)) hr = la->ConnectToMonitor(im);
    if (SUCCEEDED(hr) && show) hr = la->ShowStartView(0xB /* start button */, 4 /* ignore focus error */);
    if (la) la->Release();
    if (im) im->Release();
    if (mm) mm->Release();
    if (sp) sp->Release();
    return hr;
}

HMONITOR startMenuMonitor() {
    HWND fg = GetForegroundWindow();
    return fg && isStartHost(fg) && !isCloaked(fg) ? MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST) : nullptr;
}
// Windows' own word on whether Start is open. Slower than the check above, but it also
// holds when Start is on screen without being in front.
bool startIsOpen() {
    if (startMenuMonitor()) return true;
    IAppVisibility* v = nullptr;
    BOOL open = FALSE;
    if (FAILED(CoCreateInstance(CLSID_AppVisibility_, nullptr, CLSCTX_INPROC_SERVER, IID_AppVisibility_, (void**)&v))) return false;
    if (FAILED(v->IsLauncherVisible(&open))) open = FALSE;
    v->Release();
    return open;
}

static std::atomic<unsigned> g_startTurn{0};   // a newer request ends an older one
void closeStart() {   // only while it is open: the key would open it otherwise
    g_startTurn++;
    launchStartClosed();
    pressWinKey(0);
}
void openStart(HMONITOR mon) {
    activateForget();
    if (startMenuMonitor() == mon) { closeStart(); return; }   // already open here
    launchStartOpens();
    DWORD pid = 0;
    GetWindowThreadProcessId(FindWindowW(L"Progman", nullptr), &pid);
    if (pid) AllowSetForegroundWindow(pid);
    // Off the UI thread, so a slow Explorer cannot freeze the bars.
    unsigned turn = ++g_startTurn;
    std::thread([mon, turn] {
        CoInitializeEx(nullptr, COINIT_MULTITHREADED);
        // Explorer can say yes and still not show it, so look, and ask once more.
        for (int go = 1; go <= 2; go++) {
            HRESULT hr = startOn(mon, true);
            bool shown = false;
            int ms = 0;
            for (; SUCCEEDED(hr) && !shown && ms < 600 && turn == g_startTurn; ms += 30) { Sleep(30); shown = startIsOpen(); }
            logf(L"start menu on chosen monitor: 0x%08lx, %ls after %d ms", (unsigned long)hr, shown ? L"open" : L"not open", ms);
            if (shown || turn != g_startTurn) break;
            if (FAILED(hr) || go == 2) { pressWinKey(0); break; }
        }
        CoUninitialize();
    }).detach();
}

// Search has no call of its own. It opens where Start was last told to be.
void openSearch(HMONITOR mon) {
    activateForget();
    launchStartOpens();
    std::thread([mon] {
        CoInitializeEx(nullptr, COINIT_MULTITHREADED);
        HRESULT hr = startOn(mon, false);
        logf(L"search on chosen monitor: 0x%08lx", (unsigned long)hr);
        pressWinKey('S');
        CoUninitialize();
    }).detach();
}

// ---- the Windows key ---------------------------------------------------------
// Explorer opens Start on the main monitor for a lone press of the Windows key, and starts
// its own pins for Windows key + number. For just these, we press a key that does not exist
// while the Windows key is still down. That makes Explorer see a shortcut it does not know,
// and the same shortcut is registered as ours, which also gives us the right to put a window
// in front. Every other shortcut, such as Win+E, is left alone. While a program that runs as
// administrator is in front, Windows hides keys from us and its own behaviour stays.
static std::mutex g_digitsLock;
static std::deque<int> g_digits;   // numbers pressed and not handled yet

static bool press(std::initializer_list<std::pair<WORD, DWORD>> keys) {
    std::vector<INPUT> in;
    for (auto& k : keys) {
        INPUT i = {};
        i.type = INPUT_KEYBOARD;
        i.ki.wVk = k.first;
        i.ki.dwFlags = k.second;
        i.ki.dwExtraInfo = kOurs;
        in.push_back(i);
    }
    return SendInput((UINT)in.size(), in.data(), sizeof(INPUT)) == in.size();
}
static bool isDown(int vk) { return GetAsyncKeyState(vk) & 0x8000; }

static LRESULT CALLBACK keyHook(int code, WPARAM wp, LPARAM lp) {
    static bool alone = false, held = false;
    static DWORD digit = 0;        // the number key whose release is ours too
    KBDLLHOOKSTRUCT* k = (KBDLLHOOKSTRUCT*)lp;
    if (code != HC_ACTION || k->dwExtraInfo == kOurs) return CallNextHookEx(nullptr, code, wp, lp);
    bool win = k->vkCode == VK_LWIN || k->vkCode == VK_RWIN, up = k->flags & LLKHF_UP;
    if (win && !up) {
        // Whether it was already down is Windows' word, not ours: a key-up can be missed,
        // for example on the lock screen.
        if (!isDown(k->vkCode)) {
            alone = !isDown(VK_CONTROL) && !isDown(VK_SHIFT) && !isDown(VK_MENU);
            digit = 0;
        }
        held = true;
    } else if (win) {
        bool open = held && alone;
        held = alone = false;
        if (open && press({{kMask, 0}, {kMask, KEYEVENTF_KEYUP}, {(WORD)k->vkCode, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY}}))
            return 1;   // ours replaces this key-up
    } else if (up) {
        if (digit == k->vkCode) { digit = 0; return 1; }
    } else {
        alone = false;
        bool number = k->vkCode >= '0' && k->vkCode <= '9';
        if (number && (isDown(VK_LWIN) || isDown(VK_RWIN)) && !isDown(VK_CONTROL) && !isDown(VK_MENU)) {
            if (digit == k->vkCode) return 1;   // the key repeating itself
            digit = k->vkCode;
            { std::lock_guard<std::mutex> g(g_digitsLock); g_digits.push_back(k->vkCode == '0' ? 10 : k->vkCode - '0'); }
            press({{kMask, 0}, {kMask, KEYEVENTF_KEYUP}});
            return 1;
        }
    }
    return CallNextHookEx(nullptr, code, wp, lp);
}
void watchWinKey() {
    if (!RegisterHotKey(g_mainWnd, HOTKEY_WIN, MOD_WIN | MOD_NOREPEAT, kMask) ||
        !RegisterHotKey(g_mainWnd, HOTKEY_WIN_SHIFT, MOD_WIN | MOD_SHIFT | MOD_NOREPEAT, kMask)) {
        logf(L"windows key stays with Windows: %lu", GetLastError());
        return;
    }
    // Its own thread, so that typing never waits for the bars.
    std::thread([] {
        if (!SetWindowsHookExW(WH_KEYBOARD_LL, keyHook, GetModuleHandleW(nullptr), 0)) {
            logf(L"windows key hook failed: %lu", GetLastError());
            return;
        }
        MSG m;
        while (GetMessageW(&m, nullptr, 0, 0) > 0) DispatchMessageW(&m);
    }).detach();
}

HMONITOR monitorInUse() {
    HWND fg = GetForegroundWindow();
    std::wstring c = fg ? className(fg) : L"";
    if (fg && c != L"Progman" && c != L"WorkerW" && c.compare(0, 6, L"Shell_") != 0) return MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
    POINT p;   // no window in use: go by the mouse
    GetCursorPos(&p);
    return MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
}
static std::wstring deviceOf(HMONITOR mon) {
    MONITORINFOEXW mi;
    mi.cbSize = sizeof mi;
    return GetMonitorInfoW(mon, &mi) ? mi.szDevice : L"?";
}
void onWinNumber(bool newWindow) {
    for (;;) {
        int n;
        {
            std::lock_guard<std::mutex> g(g_digitsLock);
            if (g_digits.empty()) return;
            n = g_digits.front();
            g_digits.pop_front();
        }
        HMONITOR mon = monitorInUse();
        logf(L"windows key + %d on %ls", n % 10, deviceOf(mon).c_str());
        barsNumber(n, newWindow, mon);
    }
}
void onWinKey() {
    bool number;
    { std::lock_guard<std::mutex> g(g_digitsLock); number = !g_digits.empty(); }
    if (number) { onWinNumber(false); return; }
    if (startIsOpen()) {   // the key closes it, as always
        logf(L"windows key: close start");
        closeStart();
        return;
    }
    HMONITOR mon = monitorInUse();
    POINT p = {};
    if (g_designs.all.startOn == 1) GetCursorPos(&p);
    if (g_designs.all.startOn) mon = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY);
    logf(L"windows key: start on %ls", deviceOf(mon).c_str());
    openStart(mon);
}

// ---- quick settings ------------------------------------------------------------
// Windows opens them on the main monitor when they are not opened from its own taskbar, so
// they are carried over. Only between monitors with the same scaling: otherwise the panel cuts
// itself off at its old size, whatever the order of moving and sizing, and half of it is missing.
static HMONITOR g_panelMon;
static ULONGLONG g_panelUntil;
static RECT g_panelRc;
static int g_panelMoves;
bool quickFits(HMONITOR mon) { return dpiOf(mon) == dpiOf(MonitorFromPoint({0, 0}, MONITOR_DEFAULTTOPRIMARY)); }
void openQuick(HMONITOR mon) {
    g_panelMon = mon;
    g_panelUntil = GetTickCount64() + 2500;
    g_panelMoves = 0;
    pressWinKey('A');
}
void panelTick() {   // also right when a window comes to the front
    if (!g_panelMon) return;
    if (GetTickCount64() > g_panelUntil) { g_panelMon = nullptr; return; }
    HWND h = GetForegroundWindow();
    if (!h || className(h) != L"ControlCenterWindow" || g_panelMoves >= 6) return;
    RECT r;
    GetWindowRect(h, &r);
    HMONITOR from = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
    if (!g_panelMoves) {
        if (from == g_panelMon || dpiOf(from) != dpiOf(g_panelMon)) return;
        MONITORINFO a = {sizeof a}, b = {sizeof b};
        GetMonitorInfoW(from, &a);
        GetMonitorInfoW(g_panelMon, &b);
        g_panelRc = r;
        OffsetRect(&g_panelRc, b.rcWork.right - a.rcWork.right, b.rcWork.bottom - a.rcWork.bottom);
        g_panelUntil = GetTickCount64() + 700;   // it may still put itself somewhere else
    } else if (sameRect(r, g_panelRc)) return;
    g_panelMoves++;
    BOOL ok = SetWindowPos(h, nullptr, g_panelRc.left, g_panelRc.top, g_panelRc.right - g_panelRc.left, g_panelRc.bottom - g_panelRc.top, SWP_NOZORDER | SWP_NOACTIVATE);
    logf(L"quick settings to %ld,%ld-%ld,%ld: %ls", g_panelRc.left, g_panelRc.top, g_panelRc.right, g_panelRc.bottom, ok ? L"ok" : L"FAILED");
}

// ---- the space windows may use ------------------------------------------------
// Only for a bar that is not exactly where Windows has its own. Nothing is saved: Windows
// works the space out again at the next start, when screens change, and when we put it back.
bool setWorkArea(const RECT& area) {
    HANDLE f = CreateFileW(spaceFile().c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, 0, nullptr);
    if (f != INVALID_HANDLE_VALUE) CloseHandle(f);
    RECT r = area;
    HMONITOR mon = MonitorFromRect(&area, MONITOR_DEFAULTTONEAREST);
    MONITORINFO was = {sizeof was};
    GetMonitorInfoW(mon, &was);
    // Quietly: when Explorer hears of the change, it puts its own space back at once.
    BOOL ok = SystemParametersInfoW(SPI_SETWORKAREA, 0, &r, 0);
    if (ok) refit(mon, was.rcWork, area);
    logf(L"space for windows is now %ld,%ld-%ld,%ld: %ls", r.left, r.top, r.right, r.bottom, ok ? L"ok" : L"FAILED");
    return ok;
}
