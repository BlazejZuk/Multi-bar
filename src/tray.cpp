// Tray icons. Programs hand their icons to whichever window of class Shell_TrayWnd
// they find first. MultiBar keeps a hidden one in front of Explorer's, notes each icon
// and passes every message on, so Explorer stays up to date and takes over again the
// moment MultiBar ends. The technique and message layout follow ManagedShell (Apache 2.0).
#include "design.h"

std::vector<TrayIcon> g_trayIcons;
static HWND g_host, g_pop;
static UINT g_popDpi = 96;
static HMONITOR g_popMon;
static int g_popHot = -1;
static bool g_popTracking;
static bool g_announcing;
static const int kCols = 6;

#pragma pack(push, 4)
struct IconMsg {              // always 32-bit handles, whatever the sender is
    DWORD magic, message, cbSize, hWnd, uID, uFlags, uCallbackMessage, hIcon;
    WCHAR szTip[128];
    DWORD dwState, dwStateMask;
    WCHAR szInfo[256];
    DWORD uVersion;
    WCHAR szInfoTitle[64];
    DWORD dwInfoFlags;
    GUID guidItem;
    DWORD hBalloonIcon;
};
struct IconRectMsg { DWORD magic, message, cbSize, pad, hWnd, uID; GUID guidItem; };
#pragma pack(pop)
static const DWORD kMagic = 0x34753423;

static HWND handle32(DWORD h) { return (HWND)(LONG_PTR)(LONG)h; }

static HWND explorerTray() {
    for (auto& t : windowsTaskbars()) if (t.primary) return t.hwnd;
    return nullptr;
}

static TrayIcon* find(HWND h, UINT id, const GUID& g) {
    for (auto& t : g_trayIcons)
        if ((h && t.hwnd == h && t.id == id) || (g != GUID_NULL && t.guid == g)) return &t;
    return nullptr;
}
TrayIcon* findTray(HWND h, UINT id) { return find(h, id, GUID_NULL); }

// Icons the user keeps visible in Settings > Personalization > Taskbar stay on the bar;
// the rest go in the pop-up, just like on the Windows taskbar.
static std::vector<std::pair<std::wstring, std::wstring>> g_promoted;   // program, guid
static bool isPromoted(const TrayIcon& t) {
    wchar_t g[64] = L"";
    if (t.guid != GUID_NULL) StringFromGUID2(t.guid, g, 64);
    for (auto& p : g_promoted)
        if ((g[0] && lower(g) == p.second) || (!t.exe.empty() && p.first == t.exe)) return true;
    return false;
}
// Windows tells when the settings changed, so that they need not be read again and again.
static bool promotedChanged() {
    static HKEY key;
    static HANDLE event = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    static bool asked = false;
    if (asked && WaitForSingleObject(event, 0) != WAIT_OBJECT_0) return false;
    if (!key && RegOpenKeyExW(HKEY_CURRENT_USER, L"Control Panel\\NotifyIconSettings", 0, KEY_READ, &key)) { key = nullptr; return true; }
    asked = !RegNotifyChangeKeyValue(key, TRUE, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, event, TRUE);
    if (!asked) { RegCloseKey(key); key = nullptr; }
    return true;
}
static void loadPromoted() {
    g_promoted.clear();
    HKEY k;
    if (RegOpenKeyExW(HKEY_CURRENT_USER, L"Control Panel\\NotifyIconSettings", 0, KEY_READ, &k)) return;
    wchar_t name[256];
    DWORD len = 256;
    for (DWORD i = 0; RegEnumKeyExW(k, i, name, &len, nullptr, nullptr, nullptr, nullptr) == ERROR_SUCCESS; i++, len = 256) {
        DWORD on = 0, n = sizeof on;
        RegGetValueW(k, name, L"IsPromoted", RRF_RT_REG_DWORD, nullptr, &on, &n);
        if (!on) continue;
        wchar_t exe[1024] = L"", guid[64] = L"";
        n = sizeof exe;
        if (RegGetValueW(k, name, L"ExecutablePath", RRF_RT_REG_SZ, nullptr, exe, &n)) exe[0] = 0;
        n = sizeof guid;
        if (RegGetValueW(k, name, L"IconGuid", RRF_RT_REG_SZ, nullptr, guid, &n)) guid[0] = 0;
        g_promoted.push_back({lower(baseName(exe)), lower(guid)});
    }
    RegCloseKey(k);
}

// Sound, network and battery have their own button on the bar already.
static bool isSystemIcon(const GUID& g) { return g.Data1 >= 0x7820ae73 && g.Data1 <= 0x7820ae78 && g.Data2 == 0x23e3; }

static bool onIcon(const IconMsg& m) {
    HWND owner = handle32(m.hWnd);
    GUID guid = (m.uFlags & NIF_GUID) ? m.guidItem : GUID_NULL;
    if (isSystemIcon(guid)) return false;
    TrayIcon* t = find(owner, m.uID, guid);
    switch (m.message) {
    case NIM_ADD:
    case NIM_MODIFY: {
        if (!t) {
            if (!IsWindow(owner)) return false;
            TrayIcon n;
            n.hwnd = owner;
            n.id = m.uID;
            n.guid = guid;
            n.exe = lower(baseName(appOf(owner).target));
            g_trayIcons.push_back(n);
            t = &g_trayIcons.back();
            logf(L"tray icon added: %ls window %x id %x flags %x%ls", t->exe.c_str(), m.hWnd, m.uID, m.uFlags,
                 (m.uFlags & NIF_STATE) && (m.dwState & m.dwStateMask & NIS_HIDDEN) ? L" hidden" : L"");
        }
        if (IsWindow(owner)) { t->hwnd = owner; t->id = m.uID; }
        if (m.uFlags & NIF_MESSAGE) t->callback = m.uCallbackMessage;
        if (m.uFlags & NIF_STATE) if (m.dwStateMask & NIS_HIDDEN) t->hidden = m.dwState & NIS_HIDDEN;
        if (m.uFlags & NIF_TIP) t->tip = m.szTip;
        if (m.uFlags & NIF_ICON) t->icon = m.hIcon ? iconToBitmap((HICON)handle32(m.hIcon)) : nullptr;
        t->promoted = isPromoted(*t);
        return true;
    }
    case NIM_DELETE:
        if (!t) return false;
        logf(L"tray icon removed: %ls id %x", t->exe.c_str(), m.uID);
        g_trayIcons.erase(g_trayIcons.begin() + (t - &g_trayIcons[0]));
        return true;
    case NIM_SETVERSION:
        if (!t || m.uVersion > 4) return false;
        t->version = m.uVersion;
        return true;
    }
    return false;
}

static LRESULT forward(UINT msg, WPARAM wp, LPARAM lp, HWND self) {
    HWND to = explorerTray();
    if (!to) return DefWindowProcW(self, msg, wp, lp);
    if (msg == WM_USER + 372) { PostMessageW(to, msg, wp, lp); return 0; }
    DWORD_PTR r = 0;
    SendMessageTimeoutW(to, msg, wp, lp, SMTO_ABORTIFHUNG, 3000, &r);
    return r;
}

// Wine's tray refuses the message layout real programs use, so tests cannot ask it.
static bool underWine() {
    static bool w = GetProcAddress(GetModuleHandleW(L"ntdll.dll"), "wine_get_version") != nullptr;
    return w;
}
// Explorer says no to adding an icon either because it already has it, which is fine, or
// because the icon is not valid. Changing an icon only works if Explorer has it.
static bool explorerHas(const IconMsg& m, WPARAM sender, HWND self) {
    if (!explorerTray() || underWine()) return true;
    IconMsg q = m;
    q.message = NIM_MODIFY;
    q.uFlags &= ~NIF_INFO;   // no second notification
    COPYDATASTRUCT c = {1, sizeof q, &q};
    return forward(WM_COPYDATA, sender, (LPARAM)&c, self) != 0;
}

static bool samePicture(const BitmapPtr& a, const BitmapPtr& b) {
    if (a == b) return true;
    if (!a || !b || a->GetWidth() != b->GetWidth() || a->GetHeight() != b->GetHeight()) return false;
    Gdiplus::Rect r(0, 0, a->GetWidth(), a->GetHeight());
    Gdiplus::BitmapData x, y;
    if (a->LockBits(&r, Gdiplus::ImageLockModeRead, PixelFormat32bppPARGB, &x) != Gdiplus::Ok) return false;
    bool same = b->LockBits(&r, Gdiplus::ImageLockModeRead, PixelFormat32bppPARGB, &y) == Gdiplus::Ok;
    if (same) {
        for (int i = 0; i < r.Height && same; i++) same = !memcmp((BYTE*)x.Scan0 + i * x.Stride, (BYTE*)y.Scan0 + i * y.Stride, r.Width * 4);
        b->UnlockBits(&y);
    }
    a->UnlockBits(&x);
    return same;
}

static LRESULT CALLBACK hostProc(HWND h, UINT msg, WPARAM wp, LPARAM lp) {
    if (msg == WM_COPYDATA && lp) {
        COPYDATASTRUCT* c = (COPYDATASTRUCT*)lp;
        if (c->dwData == 1 && c->lpData && c->cbData >= offsetof(IconMsg, szTip) && *(DWORD*)c->lpData == kMagic) {
            IconMsg m = {};
            memcpy(&m, c->lpData, min<size_t>(c->cbData, sizeof m));
            m.szTip[127] = 0;
            LRESULT r = forward(msg, wp, lp, h);
            if (m.message == NIM_ADD && !r && !explorerHas(m, wp, h)) {
                logf(L"tray icon refused by Explorer: window %x id %x flags %x state %x", m.hWnd, m.uID, m.uFlags, m.dwState & m.dwStateMask);
                return 0;
            }
            // Explorer refuses icons it already has. The program should still hear that it worked.
            TrayIcon* t = find(handle32(m.hWnd), m.uID, m.guidItem);
            TrayIcon was = t ? *t : TrayIcon();
            bool ours = (m.message != NIM_MODIFY || r || t) && onIcon(m);
            t = find(handle32(m.hWnd), m.uID, m.guidItem);
            // Some programs hand in the same icon every second.
            bool moved = m.message != NIM_MODIFY || !t || t->hidden != was.hidden || t->promoted != was.promoted;
            bool other = moved || t->tip != was.tip || !samePicture(t->icon, was.icon);
            if (ours && (moved || (other && t->promoted))) barsRepaint();
            if (ours && other) trayPopupUpdate();
            return ours || r;
        }
        if (c->dwData == 3 && c->lpData && c->cbData >= sizeof(IconRectMsg) && *(DWORD*)c->lpData == kMagic) {
            IconRectMsg* q = (IconRectMsg*)c->lpData;   // "where is my icon?"
            if (TrayIcon* t = find(handle32(q->hWnd), q->uID, q->guidItem))
                if (!IsRectEmpty(&t->screen))
                    return q->message == 1 ? MAKELONG(t->screen.left, t->screen.top) : MAKELONG(t->screen.right, t->screen.bottom);
        }
    }
    if (msg == WM_COPYDATA || msg == WM_ACTIVATEAPP || msg == WM_COMMAND || msg >= WM_USER) return forward(msg, wp, lp, h);
    if (msg == WM_WINDOWPOSCHANGING) ((WINDOWPOS*)lp)->flags &= ~SWP_SHOWWINDOW;
    return DefWindowProcW(h, msg, wp, lp);
}

// ---- badges and progress ---------------------------------------------------
// Programs set these through ITaskbarList3, which sends a message to the window named in
// the tray's TaskbandHWND property. Ours notes what it needs and passes everything on.
static HWND g_band;
static LRESULT CALLBACK bandProc(HWND h, UINT msg, WPARAM wp, LPARAM lp) {
    if (msg < WM_USER || msg >= WM_APP) return DefWindowProcW(h, msg, wp, lp);
    if (Win* w = findWin((HWND)wp)) {
        int was = w->progress, state = w->progressState;
        if (msg == WM_USER + 64) { w->progress = (int)lp; if (!w->progressState) w->progressState = 2; }
        if (msg == WM_USER + 65) { w->progressState = (int)lp; if (!lp) w->progress = 0; }
        if (msg == WM_USER + 79) w->badge = lp ? iconToBitmap((HICON)lp) : nullptr;
        if (w->progress / 256 != was / 256 || w->progressState != state || msg == WM_USER + 79) barsRepaint();   // some programs tell it hundreds of times a second
    }
    HWND real = explorerTray();
    if (real) real = (HWND)GetPropW(real, L"TaskbandHWND");
    if (!real) return 0;
    DWORD_PTR r = 0;
    if (InSendMessage()) SendMessageTimeoutW(real, msg, wp, lp, SMTO_ABORTIFHUNG, 3000, &r);
    else PostMessageW(real, msg, wp, lp);
    return r;
}
void trayAskForBadges() {
    UINT made = RegisterWindowMessageW(L"TaskbarButtonCreated");
    for (auto& w : g_windows) SendNotifyMessageW(w.hwnd, made, 0, 0);
}

bool trayAnnouncing() { return g_announcing; }

void trayInit(HINSTANCE inst) {
    loadPromoted();
    WNDCLASSW wc = {};
    wc.lpfnWndProc = hostProc;
    wc.hInstance = inst;
    wc.lpszClassName = L"Shell_TrayWnd";
    RegisterClassW(&wc);
    g_host = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, wc.lpszClassName, L"", WS_POPUP, 0, 0, 0, 0, nullptr, nullptr, inst, nullptr);
    if (!g_host) { logf(L"tray host failed: %lu", GetLastError()); return; }
    wc.lpfnWndProc = DefWindowProcW;
    wc.lpszClassName = L"TrayNotifyWnd";   // some programs look for this child
    RegisterClassW(&wc);
    CreateWindowExW(0, wc.lpszClassName, nullptr, WS_CHILD, 0, 0, 0, 0, g_host, nullptr, inst, nullptr);
    wc.lpfnWndProc = bandProc;
    wc.lpszClassName = L"MultiBar.Band";
    RegisterClassW(&wc);
    g_band = CreateWindowExW(WS_EX_TOOLWINDOW, wc.lpszClassName, nullptr, WS_POPUP, 0, 0, 0, 0, nullptr, nullptr, inst, nullptr);
    SetPropW(g_host, L"TaskbandHWND", g_band);
    trayKeepFront();
    // Ask running programs to hand in their icons again, as after an Explorer restart.
    g_announcing = true;
    SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(L"TaskbarCreated"), 0, 0);
    g_announcing = false;
}
void trayDestroy() {
    trayPopupClose();
    if (g_host) { RemovePropW(g_host, L"TaskbandHWND"); DestroyWindow(g_host); }
    if (g_band) DestroyWindow(g_band);
    g_host = g_band = nullptr;
}

void trayKeepFront() {
    if (g_host && FindWindowW(L"Shell_TrayWnd", nullptr) != g_host)
        SetWindowPos(g_host, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
}

bool trayTick() {
    static int n = 0;
    bool changed = false;
    for (size_t i = g_trayIcons.size(); i-- > 0;)
        if (!IsWindow(g_trayIcons[i].hwnd)) { g_trayIcons.erase(g_trayIcons.begin() + i); changed = true; }
    if (++n % 6 == 0 && promotedChanged()) {
        loadPromoted();
        for (auto& t : g_trayIcons) {
            bool p = isPromoted(t);
            if (p != t.promoted) { t.promoted = p; changed = true; }
        }
    }
    if (changed) trayPopupUpdate();
    return changed;
}

// ---- passing the mouse on to the program that owns the icon ---------------
static void tell(const TrayIcon& t, UINT what) {
    POINT p;
    GetCursorPos(&p);
    if (t.version >= 4) SendNotifyMessageW(t.hwnd, t.callback, MAKEWPARAM(p.x, p.y), MAKELPARAM(what, t.id));
    else SendNotifyMessageW(t.hwnd, t.callback, t.id, what);
}
void trayMouse(HWND h, UINT id, UINT msg) {
    TrayIcon* found = findTray(h, id);
    if (!found || !found->callback) return;
    TrayIcon t = *found;
    static HWND lastWnd;
    static UINT lastId, lastMsg;
    static DWORD lastAt;
    if (msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN || msg == WM_MBUTTONDOWN) {
        DWORD pid = 0;
        GetWindowThreadProcessId(t.hwnd, &pid);
        AllowSetForegroundWindow(pid);   // so its menu closes when you click elsewhere
        DWORD now = GetTickCount();
        bool twice = lastWnd == h && lastId == id && lastMsg == msg && now - lastAt <= GetDoubleClickTime();
        lastWnd = h; lastId = id; lastMsg = twice ? 0 : msg; lastAt = now;
        tell(t, twice ? msg + 2 : msg);   // xBUTTONDBLCLK = xBUTTONDOWN + 2
        return;
    }
    tell(t, msg);
    if (t.version >= 3 && msg == WM_LBUTTONUP) tell(t, NIN_SELECT);
    if (t.version >= 3 && msg == WM_RBUTTONUP) tell(t, WM_CONTEXTMENU);
}
void trayHover(HWND h, UINT id, bool in) {
    TrayIcon* t = findTray(h, id);
    // A program without a text can draw its own when told the mouse is there.
    if (t && t->version >= 4 && t->tip.empty()) tell(*t, in ? NIN_POPUPOPEN : NIN_POPUPCLOSE);
}
std::wstring trayTip(HWND h, UINT id) {
    TrayIcon* t = findTray(h, id);
    return t ? t->tip : L"";
}

// ---- pop-up with the icons that are not on the bar ------------------------
static std::vector<TrayIcon*> inPopup() {
    std::vector<TrayIcon*> v;
    for (auto& t : g_trayIcons) if (!t.hidden && !t.promoted) v.push_back(&t);
    return v;
}
static int px(int v) { return MulDiv(v, g_popDpi, 96); }
static RECT cell(int i) {
    int x = px(8) + i % kCols * px(40), y = px(8) + i / kCols * px(40);
    return {x, y, x + px(40), y + px(40)};
}
static int popHit(POINT p) {
    int n = (int)inPopup().size();
    for (int i = 0; i < n; i++) { RECT r = cell(i); if (PtInRect(&r, p)) return i; }
    return -1;
}

static void popPaint(HDC dc, const RECT& c) {
    auto icons = inPopup();
    {
        Gdiplus::Graphics g(dc);
        g.SetSmoothingMode(Gdiplus::SmoothingModeAntiAlias);
        g.SetInterpolationMode(Gdiplus::InterpolationModeHighQualityBicubic);
        g.SetPixelOffsetMode(Gdiplus::PixelOffsetModeHalf);
        Gdiplus::SolidBrush bg(g_theme.bg);
        g.FillRectangle(&bg, 0, 0, (INT)c.right, (INT)c.bottom);
        Gdiplus::Pen edge(Gdiplus::Color(90, 128, 128, 128));
        g.DrawRectangle(&edge, 0, 0, (INT)c.right - 1, (INT)c.bottom - 1);
        for (size_t i = 0; i < icons.size(); i++) {
            RECT r = cell((int)i);
            if ((int)i == g_popHot) fillRound(g, r, (float)px(5), g_theme.hover);
            int s = px(16);
            drawTrayIcon(g, *icons[i], r.left + (px(40) - s) / 2, r.top + (px(40) - s) / 2, s);
        }
    }
    if (icons.empty()) {
        HFONT f = CreateFontW(-px(12), 0, 0, 0, FW_NORMAL, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, popupFont().c_str());
        HGDIOBJ of = SelectObject(dc, f);
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, g_theme.textRef);
        RECT all = c;
        DrawTextW(dc, tr(L"No hidden tray icons"), -1, &all, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SelectObject(dc, of);
        DeleteObject(f);
    }
}

static void hoverTo(int n) {
    static HWND w;
    static UINT id;
    auto v = inPopup();
    if (n == g_popHot) return;
    if (w) trayHover(w, id, false);
    w = nullptr;
    g_popHot = n;
    if (n >= 0 && n < (int)v.size()) { w = v[n]->hwnd; id = v[n]->id; trayHover(w, id, true); }
    RECT r = n >= 0 ? cell(n) : RECT();
    MapWindowPoints(g_pop, nullptr, (POINT*)&r, 2);
    showTip(r, g_popDpi, w ? trayTip(w, id) : L"");
    softRedraw(g_pop);
}

static HHOOK g_mouseHook;
static LRESULT CALLBACK mouseHook(int code, WPARAM wp, LPARAM lp);
static void clickedAt(POINT p);
static const UINT WM_CLICKED = WM_APP + 2;

static LRESULT CALLBACK popProc(HWND h, UINT msg, WPARAM wp, LPARAM lp) {
    if (!g_pop || h != g_pop) return DefWindowProcW(h, msg, wp, lp);   // on its way in or out
    switch (msg) {
    case WM_PAINT: softPaint(h, popPaint); return 0;
    case WM_CLICKED: clickedAt({(LONG)wp, (LONG)lp}); return 0;
    case WM_ERASEBKGND: return 1;
    case WM_MOUSEACTIVATE: return MA_NOACTIVATE;
    case WM_MOUSELEAVE: g_popTracking = false; hoverTo(-1); return 0;
    case WM_MOUSEMOVE:
        if (!g_popTracking) {
            TRACKMOUSEEVENT t = {sizeof t, TME_LEAVE, h, 0};
            g_popTracking = TrackMouseEvent(&t);
        }
        hoverTo(popHit({GET_X_LPARAM(lp), GET_Y_LPARAM(lp)}));
        [[fallthrough]];
    case WM_LBUTTONDOWN: case WM_RBUTTONDOWN: case WM_MBUTTONDOWN:
    case WM_LBUTTONUP: case WM_RBUTTONUP: case WM_MBUTTONUP: {
        auto v = inPopup();
        int n = popHit({GET_X_LPARAM(lp), GET_Y_LPARAM(lp)});
        if (n >= 0) trayMouse(v[n]->hwnd, v[n]->id, msg);
        return 0;
    }
    }
    return DefWindowProcW(h, msg, wp, lp);
}

static RECT g_popAnchor;
static int g_popEdge;
void trayPopupUpdate() {
    if (!g_pop) return;
    int n = max(1, (int)inPopup().size()), cols = min(n, kCols), rows = (n + kCols - 1) / kCols;
    int w = max(cols * px(40) + px(16), inPopup().empty() ? px(170) : 0), h = rows * px(40) + px(16);
    POINT at = beside(g_popAnchor, g_popEdge, g_popMon, {w, h}, px(10));
    int x = at.x, y = at.y;
    softRedraw(g_pop);
    softPlace(g_pop, {x, y, x + w, y + h}, g_popEdge);
    int i = 0;
    for (auto* t : inPopup()) {
        t->screen = cell(i++);
        OffsetRect(&t->screen, x, y);
    }
}
void trayPopupClose() {
    if (!g_pop) return;
    if (g_mouseHook) UnhookWindowsHookEx(g_mouseHook);
    g_mouseHook = nullptr;
    hoverTo(-1);
    softClose(g_pop);
    g_pop = nullptr;
    g_popTracking = false;
}
HMONITOR trayPopupMonitor() { return g_pop ? g_popMon : nullptr; }
void trayPopupToggle(HMONITOR mon, UINT dpi, const RECT& anchor, int edge) {
    bool again = g_pop && g_popMon == mon;
    trayPopupClose();
    if (again) return;
    static bool reg = false;
    HINSTANCE inst = GetModuleHandleW(nullptr);
    if (!reg) {
        WNDCLASSW wc = {};
        wc.lpfnWndProc = popProc;
        wc.hInstance = inst;
        wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
        wc.lpszClassName = L"MultiBar.Tray";
        reg = RegisterClassW(&wc);
    }
    g_popMon = mon;
    g_popDpi = dpi;
    g_popAnchor = anchor;
    g_popEdge = edge;
    g_pop = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, L"MultiBar.Tray", APP_TITLE, WS_POPUP, 0, 0, 1, 1,
                            nullptr, nullptr, inst, nullptr);
    roundCorners(g_pop);
    g_mouseHook = SetWindowsHookExW(WH_MOUSE_LL, mouseHook, inst, 0);
    trayPopupUpdate();
}

// ---- a click anywhere else closes the pop-up ------------------------------
static LRESULT CALLBACK mouseHook(int code, WPARAM wp, LPARAM lp) {   // only installed while the pop-up is open
    if (code == HC_ACTION && g_pop && (wp == WM_LBUTTONDOWN || wp == WM_RBUTTONDOWN || wp == WM_MBUTTONDOWN)) {
        POINT p = ((MSLLHOOKSTRUCT*)lp)->pt;
        PostMessageW(g_pop, WM_CLICKED, (WPARAM)p.x, (LPARAM)p.y);
    }
    return CallNextHookEx(nullptr, code, wp, lp);
}
static void clickedAt(POINT p) {
    DWORD pid = 0;
    GetWindowThreadProcessId(WindowFromPoint(p), &pid);
    if (pid == GetCurrentProcessId()) return;   // the bars decide for themselves
    for (auto& t : g_trayIcons) {               // a menu opened by one of the icons
        DWORD owner = 0;
        GetWindowThreadProcessId(t.hwnd, &owner);
        if (owner == pid && className(WindowFromPoint(p)) == L"#32768") return;
    }
    trayPopupClose();
}
