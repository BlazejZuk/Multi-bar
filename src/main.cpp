#include "design.h"
#include <algorithm>
#include <commctrl.h>
#include <map>

HWND g_mainWnd;
static UINT g_msgTaskbarCreated, g_msgShellHook, g_msgReport, g_msgDesign;
enum { T_REFRESH = 1, T_TICK = 2, T_SYNC = 3, T_REBUILD = 4, T_FAST = 5, T_EDGE = 6 };

static const GUID kScreen = {0x6fe69556, 0x704a, 0x47a0, {0x8f, 0x24, 0xc2, 0x8d, 0x93, 0x6f, 0xda, 0x47}};   // GUID_CONSOLE_DISPLAY_STATE: 0 is off

void requestExit() { PostMessageW(g_mainWnd, WM_CLOSE, 0, 0); }

static bool isNotificationCentre(HWND h) {
    if (className(h) != L"Windows.UI.Core.CoreWindow") return false;
    std::wstring e = lower(baseName(appOf(h).target));
    return e == L"shellexperiencehost.exe" || e == L"shellhost.exe";
}

// At once after a quiet moment, but only ten times a second for a program that changes its title all the time
static bool g_refreshAsked;
static ULONGLONG g_refreshed;
static void refreshSoon() {
    if (g_refreshAsked) return;
    g_refreshAsked = true;
    ULONGLONG passed = GetTickCount64() - g_refreshed;
    SetTimer(g_mainWnd, T_REFRESH, passed < 100 ? (UINT)(130 - passed) : 30, nullptr);
}
static void CALLBACK onEvent(HWINEVENTHOOK, DWORD ev, HWND h, LONG obj, LONG child, DWORD, DWORD) {
    if (obj != OBJID_WINDOW || child != CHILDID_SELF || !h) return;
    if (ev != EVENT_OBJECT_DESTROY && GetAncestor(h, GA_ROOT) != h) return;
    if (ev == EVENT_OBJECT_DESTROY) launchGone(h);
    if (ev == EVENT_OBJECT_SHOW || ev == EVENT_OBJECT_UNCLOAKED) launchOnShown(h);
    if (ev == EVENT_OBJECT_SHOW && className(h).compare(0, 6, L"Shell_") == 0) barsTick();   // Windows taskbar came back
    if (ev == EVENT_SYSTEM_FOREGROUND) { launchOnForeground(h); setFlash(h, false); barsFullscreen(); if (isNotificationCentre(h)) notifySeen(); panelTick(); }
    if (ev == EVENT_SYSTEM_MOVESIZEEND) { launchForget(h); if (Win* w = findWin(h)) w->moved = GetTickCount64(); }
    // Most of these are menus, tooltips and parts of windows, which have no button.
    if (ev == EVENT_OBJECT_NAMECHANGE || ev == EVENT_OBJECT_DESTROY || ev == EVENT_OBJECT_HIDE || ev == EVENT_OBJECT_CLOAKED) { if (!findWin(h)) return; }
    else if ((ev == EVENT_OBJECT_SHOW || ev == EVENT_OBJECT_UNCLOAKED) && !findWin(h) && !isAppWindow(h, false) && !isAppWindow(h, true)) return;
    if (ev == EVENT_OBJECT_NAMECHANGE) forgetIcon(h);
    refreshSoon();
}

// While nobody touches the PC, the regular looks around can wait: what matters comes with an event anyway.
static bool g_calm;
static void pace(HWND h) {
    LASTINPUTINFO i = {sizeof i};
    bool now = GetLastInputInfo(&i) && GetTickCount() - i.dwTime > 5000 && !launchBusy() && !barsShowSeconds();
    if (now == g_calm) return;
    g_calm = now;
    SetTimer(h, T_TICK, g_calm ? 1000 : 500, nullptr);
    SetTimer(h, T_FAST, g_calm ? 500 : 150, nullptr);
    if (barsHide()) SetTimer(h, T_EDGE, g_calm ? 100 : 15, nullptr);
}
void paceCheck() { if (g_calm) pace(g_mainWnd); }

static LRESULT CALLBACK mainProc(HWND h, UINT msg, WPARAM wp, LPARAM lp) {
    if (msg == g_msgTaskbarCreated && msg) {   // Explorer restarted
        if (trayAnnouncing()) return 0;
        logf(L"explorer restarted");
        SetTimer(h, T_REBUILD, 1000, nullptr);
        return 0;
    }
    if (msg == g_msgDesign && msg) { barsIconsChanged(); barsDesignChanged(); return 0; }
    if (msg == g_msgReport && msg) { barsReport(); return 0; }
    if (msg == g_msgShellHook && msg) {
        if (wp == 0x8006 /* HSHELL_FLASH */ && (HWND)lp != GetForegroundWindow() && !activating((HWND)lp)) { setFlash((HWND)lp, true); barsRepaint(); }
        return 0;
    }
    switch (msg) {
    case WM_TIMER:
        if (wp == T_REFRESH) { KillTimer(h, wp); g_refreshAsked = false; g_refreshed = GetTickCount64(); refreshWindows(); barsWindows(); barsRepaint(); }
        else if (wp == T_TICK) {
            static int turn, look;
            bool all = !g_calm || ++look % 3 == 0;   // going through all windows is most of the work here
            if (all) barsTick();
            if (++turn % 4 == 0) barsSync();
            if (turn % 60 == 0) keptTidy();   // it asks Explorer; a change of the monitors has a message of its own
            static WORD minute = 99;
            SYSTEMTIME t;
            GetLocalTime(&t);
            bool tray = trayTick();
            WORD now = barsShowSeconds() ? t.wSecond : t.wMinute;
            bool load = barsShowLoad() && loadTick();
            static std::wstring player;
            if (barsHave(Kind::Music)) {
                mediaWanted();
                MediaState m = mediaNow();
                std::wstring p = m.id + (m.playing ? L"+" : L"-") + (m.previous ? L"<" : L"") + (m.next ? L">" : L"");
                load |= p != player;
                player = p;
            }
            bool changed = all && refreshWindows();
            if (all) { barsWindows(); rulesTick(); }
            placesTick();   // a monitor can go or return while nobody is there
            if (changed || tray || load || now != minute) { minute = now; barsRepaint(); }
        } else if (wp == T_FAST) {
            static HWND front;   // not every change of the window in front comes with an event
            if (HWND fg = GetForegroundWindow(); fg != front) { front = fg; refreshSoon(); }
            launchDesktopTick(); launchTick(); activateTick(); panelTick(); trayKeepFront(); previewTick(); barsTipTick();
            static bool watch;   // the edge of the screen should answer at once, but only bars that hide need that
            if (watch != barsHide()) { watch = !watch; if (watch) SetTimer(h, T_EDGE, 15, nullptr); else KillTimer(h, T_EDGE); }
            pace(h);
        }
        else if (wp == T_EDGE) { barsAutoHide(); pace(h); }
        else if (wp == T_SYNC) { KillTimer(h, wp); barsSync(); }
        else if (wp == T_REBUILD) { KillTimer(h, wp); barsRebuild(); }
        return 0;
    case WM_DISPLAYCHANGE: logf(L"displays changed: %d", GetSystemMetrics(SM_CMONITORS)); stableIdsForget(); SetTimer(h, T_REBUILD, 1000, nullptr); return 0;
    case WM_SETTINGCHANGE:
        if (lp && !lstrcmpW((LPCWSTR)lp, L"ImmersiveColorSet")) SetTimer(h, T_REBUILD, 500, nullptr);
        return 0;
    case WM_STATUS_CHANGED: barsRepaint(); return 0;
    case WM_FRAME: framesStart(); barsFrame(); softFrame(); return 0;
    case WM_STARTED: launchStarted(lp); return 0;
    case WM_POWERBROADCAST:
        if (wp == PBT_POWERSETTINGCHANGE) {
            auto* s = (const POWERBROADCAST_SETTING*)lp;
            if (IsEqualGUID(s->PowerSetting, kScreen) && s->DataLength >= sizeof(DWORD)) barsRest(!*(const DWORD*)s->Data);
        }
        return TRUE;
    case WM_HOTKEY: if (wp == HOTKEY_WIN) onWinKey(); else if (wp == HOTKEY_WIN_SHIFT) onWinNumber(true); else if (wp >= HOTKEY_OWN && wp < HOTKEY_OWN + 3) barsOwnKey((int)wp - HOTKEY_OWN); else requestExit(); return 0;
    case WM_ENDSESSION: if (wp) showWindowsTaskbars(); return 0;
    case WM_CLOSE: DestroyWindow(h); return 0;
    case WM_DESTROY: PostQuitMessage(0); return 0;
    }
    return DefWindowProcW(h, msg, wp, lp);
}

int WINAPI wWinMain(HINSTANCE inst, HINSTANCE, PWSTR, int) {
    int argc = 0;
    LPWSTR* argv = CommandLineToArgvW(GetCommandLineW(), &argc);
    std::wstring cmd = argc > 1 ? argv[1] : L"";
    if (cmd == L"--watch" && argc > 2) return runWatchdog(wcstoul(argv[2], nullptr, 10));
    if (cmd == L"--picture" && argc > 3) ExitProcess(runPictureHelper((HANDLE)(UINT_PTR)_wcstoui64(argv[2], nullptr, 10), (HANDLE)(UINT_PTR)_wcstoui64(argv[3], nullptr, 10)));
    if (cmd == L"--restore") { showWindowsTaskbars(); return 0; }
    languageLoad();
    if (cmd == L"--design" || cmd == L"--settings") return runDesigner(inst, argc > 2 ? argv[2] : L"", cmd == L"--settings");

    HANDLE mutex = CreateMutexW(nullptr, FALSE, L"MultiBar.Running");
    if (!mutex || GetLastError() == ERROR_ALREADY_EXISTS) {
        return runDesigner(inst, L"", true);   // started again while the bars are up: most likely to change something
    }
    OleInitialize(nullptr);   // plain COM would not allow dropping things on a bar
    ULONG_PTR gdip;
    Gdiplus::GdiplusStartupInput gi;
    Gdiplus::GdiplusStartup(&gdip, &gi, nullptr);
    INITCOMMONCONTROLSEX ic = {sizeof ic, ICC_BAR_CLASSES};
    InitCommonControlsEx(&ic);

    g_cfg.importFromDualBar();
    g_cfg.load();
    rulesLoad();
    g_designs.load();
    if (g_cfg.firstRun && cmd != L"--quiet") {
        int r = MessageBoxW(nullptr,
            tr(APP_TITLE L" will hide the Windows taskbar and show its own bar on every monitor.\n\n"
            L"It does not change any Windows settings. To get the normal taskbar back at any time:\n"
            L"  \x2022  right-click an empty part of the bar and choose Exit, or\n"
            L"  \x2022  press Ctrl + Alt + Shift + Q.\n\nStart " APP_TITLE L"?"), APP_TITLE, MB_OKCANCEL | MB_ICONINFORMATION);
        if (r != IDOK) return 0;
    }
    logf(L"---- " APP_NAME L" " APP_VERSION L" started");

    WNDCLASSW wc = {};
    wc.lpfnWndProc = mainProc;
    wc.hInstance = inst;
    wc.lpszClassName = L"MultiBar.Main";
    RegisterClassW(&wc);
    // A hidden normal window, since message-only windows miss broadcasts.
    g_mainWnd = CreateWindowExW(WS_EX_TOOLWINDOW, wc.lpszClassName, APP_NAME, WS_POPUP, 0, 0, 0, 0, nullptr, nullptr, inst, nullptr);
    g_msgTaskbarCreated = RegisterWindowMessageW(L"TaskbarCreated");
    g_msgShellHook = RegisterWindowMessageW(L"SHELLHOOK");
    g_msgDesign = RegisterWindowMessageW(L"MultiBar.DesignChanged");
    g_msgReport = RegisterWindowMessageW(L"MultiBar.Report");
    if (!g_cfg.firstRun) g_designs.save();   // takes over the choices made before 0.8
    RegisterShellHookWindow(g_mainWnd);
    if (!RegisterHotKey(g_mainWnd, HOTKEY_EXIT, MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, 'Q')) logf(L"exit hotkey is taken");

    // A new version often sits in a new folder. Windows should start the one that is in use.
    if (startsWithWindows() && !GetEnvironmentVariableW(L"MULTIBAR_HOME", nullptr, 0)) setStartsWithWindows(true);

    startWatchdog();
    framesTell(g_mainWnd);
    RegisterPowerSettingNotification(g_mainWnd, &kScreen, DEVICE_NOTIFY_WINDOW_HANDLE);
    barsInit(inst);
    barsSync();
    trayInit(inst);
    trayAskForBadges();
    jumpListPrepare();
    statusStart();
    notifyStart();
    mediaStart();
    watchWinKey();
    std::vector<HWINEVENTHOOK> hooks;
    auto hook = [&](DWORD a, DWORD b) {
        hooks.push_back(SetWinEventHook(a, b, nullptr, onEvent, 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS));
    };
    hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND);
    hook(EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND);
    hook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND);
    hook(EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE);
    hook(EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE);
    hook(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED);
    SetTimer(g_mainWnd, T_TICK, 500, nullptr);
    SetTimer(g_mainWnd, T_FAST, 150, nullptr);

    const bool trace = GetEnvironmentVariableW(L"MULTIBAR_HOME", nullptr, 0) > 0;   // the tests want to know what holds us up
    std::map<UINT, Took> took;   // by message; timers of the main window by their number
    MSG m;
    while (GetMessageW(&m, nullptr, 0, 0) > 0) {
        double start = trace ? seconds() : 0;
        TranslateMessage(&m);
        DispatchMessageW(&m);
        if (trace) took[m.message == WM_TIMER && m.hwnd == g_mainWnd ? (UINT)m.wParam : m.message].add(seconds() - start);
        if (trace && seconds() - start > 0.01) logf(L"slow: message %04x (%d) took %.0f ms", m.message, (int)(m.wParam & 0xFFFF), (seconds() - start) * 1000);
    }
    for (auto k : hooks) UnhookWinEvent(k);
    if (trace) {   // where the time went
        std::vector<std::pair<UINT, Took>> v(took.begin(), took.end());
        std::sort(v.begin(), v.end(), [](auto& a, auto& b) { return a.second.sum > b.second.sum; });
        for (size_t i = 0; i < v.size() && i < 8; i++) logf(L"time: message %04x, %d times, %.0f ms, %.3f each", v[i].first, v[i].second.n, v[i].second.sum * 1000, v[i].second.each());
        FILETIME a, e, k, u;
        auto ms = [&] { return ((((ULONGLONG)k.dwHighDateTime << 32 | k.dwLowDateTime) + ((ULONGLONG)u.dwHighDateTime << 32 | u.dwLowDateTime)) / 10000.0); };
        if (GetProcessTimes(GetCurrentProcess(), &a, &e, &k, &u)) { double all = ms(); if (GetThreadTimes(GetCurrentThread(), &a, &e, &k, &u)) logf(L"time: %.0f ms of processor time, %.0f of it on the main thread", all, ms()); }
    }
    barsDestroy();
    trayDestroy();
    showWindowsTaskbars();
    logf(L"exited");
    ExitProcess(0);
}
