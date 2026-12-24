// The window for panels beside a button of the bar, such as the one for sound and the calendar. Windows' own
// only open on the main monitor, and cut themselves off when moved to one with other scaling.
#include "panel.h"
#include <windowsx.h>

static HWND g_wnd;
static const PanelKind* g_kind;
static HMONITOR g_mon;
static UINT g_dpi = 96;
static RECT g_anchor;
static int g_edge;
static HHOOK g_hook;
static bool g_tracking;
static POINT g_mouse = {-1, -1};
static const UINT WM_CLICKED = WM_APP + 2;

int panelPx(int v) { return MulDiv(v, g_dpi, 96); }
POINT panelMouse() { return g_mouse; }
void panelPaint() { if (g_wnd) softRedraw(g_wnd); }
void panelGlyph(Gdiplus::Graphics& g, wchar_t c, const RECT& r, float size, const Gdiplus::Color& col) {
    if (haveGlyphs()) { drawText(g, std::wstring(1, c), r, glyphFont(), size, false, col, 1); return; }
    Gdiplus::Pen p(col, panelPx(3) / 2.0f);
    g.DrawEllipse(&p, (r.left + r.right - size * 0.6f) / 2, (r.top + r.bottom - size * 0.6f) / 2, size * 0.6f, size * 0.6f);
}
void panelPlace() {
    if (!g_wnd) return;
    SIZE z = g_kind->build();
    POINT at = beside(g_anchor, g_edge, g_mon, z, panelPx(10));
    panelPaint();
    RECT was;
    GetWindowRect(g_wnd, &was);
    if (was.left != at.x || was.top != at.y || was.right - was.left != z.cx || was.bottom - was.top != z.cy || !IsWindowVisible(g_wnd))
        softPlace(g_wnd, {at.x, at.y, at.x + z.cx, at.y + z.cy}, g_edge);
}

static void paint(HDC dc, const RECT& c) {
    {
        Gdiplus::Graphics g(dc);
        g.SetSmoothingMode(Gdiplus::SmoothingModeAntiAlias);
        g.SetInterpolationMode(Gdiplus::InterpolationModeHighQualityBicubic);
        g.SetTextRenderingHint(Gdiplus::TextRenderingHintClearTypeGridFit);
        Gdiplus::SolidBrush bg(g_theme.bg);
        g.FillRectangle(&bg, 0, 0, (INT)c.right, (INT)c.bottom);
        Gdiplus::Pen edge(Gdiplus::Color(90, 128, 128, 128));
        g.DrawRectangle(&edge, 0, 0, (INT)c.right - 1, (INT)c.bottom - 1);
        g_kind->paint(g, c);
    }
}

static LRESULT CALLBACK proc(HWND h, UINT msg, WPARAM wp, LPARAM lp) {
    POINT p = {GET_X_LPARAM(lp), GET_Y_LPARAM(lp)};
    if (!g_wnd || h != g_wnd) return DefWindowProcW(h, msg, wp, lp);   // on its way in or out
    switch (msg) {
    case WM_PAINT: softPaint(h, paint); return 0;
    case WM_ERASEBKGND: return 1;
    case WM_MOUSEACTIVATE: return MA_NOACTIVATE;
    case WM_SOUND_CHANGED: if (softMoves(h)) SetTimer(h, 1, 60, nullptr); else if (GetCapture() != h) panelPlace(); return 0;   // it takes a while: not while it fades in
    case WM_TIMER: KillTimer(h, wp); PostMessageW(h, WM_SOUND_CHANGED, 0, 0); return 0;
    case WM_CLICKED: {
        DWORD pid = 0;
        GetWindowThreadProcessId(WindowFromPoint({(LONG)wp, (LONG)lp}), &pid);
        if (pid != GetCurrentProcessId()) panelClose();   // the bars decide for themselves
        return 0;
    }
    case WM_MOUSELEAVE: g_tracking = false; g_mouse = {-1, -1}; panelPaint(); return 0;
    case WM_MOUSEMOVE:
        if (!g_tracking) { TRACKMOUSEEVENT t = {sizeof t, TME_LEAVE, h, 0}; g_tracking = TrackMouseEvent(&t); }
        g_mouse = p;
        g_kind->move(p);
        panelPaint();
        return 0;
    case WM_MOUSEWHEEL: ScreenToClient(h, &p); g_kind->wheel(p, GET_WHEEL_DELTA_WPARAM(wp) / WHEEL_DELTA); return 0;
    case WM_LBUTTONDOWN: SetCapture(h); g_kind->down(p); return 0;
    case WM_LBUTTONUP: ReleaseCapture(); g_kind->up(p); return 0;
    }
    return DefWindowProcW(h, msg, wp, lp);
}

static LRESULT CALLBACK mouseHook(int code, WPARAM wp, LPARAM lp) {   // only while the panel is open
    if (code == HC_ACTION && g_wnd && (wp == WM_LBUTTONDOWN || wp == WM_RBUTTONDOWN || wp == WM_MBUTTONDOWN)) {
        POINT p = ((MSLLHOOKSTRUCT*)lp)->pt;
        PostMessageW(g_wnd, WM_CLICKED, (WPARAM)p.x, (LPARAM)p.y);
    }
    return CallNextHookEx(nullptr, code, wp, lp);
}
void panelClose() {
    if (!g_wnd) return;
    g_kind->close();
    if (g_hook) UnhookWindowsHookEx(g_hook);
    g_hook = nullptr;
    HWND h = g_wnd;
    g_wnd = nullptr;
    g_tracking = false;
    softClose(h);
}
HMONITOR panelMonitor() { return g_wnd ? g_mon : nullptr; }
void panelToggle(const PanelKind& kind, HMONITOR mon, UINT dpi, const RECT& anchor, int edge) {
    bool again = g_wnd && g_mon == mon && g_kind == &kind;
    panelClose();
    if (again) return;
    static bool reg = false;
    HINSTANCE inst = GetModuleHandleW(nullptr);
    if (!reg) {
        WNDCLASSW wc = {};
        wc.lpfnWndProc = proc;
        wc.hInstance = inst;
        wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
        wc.lpszClassName = L"MultiBar.Panel";
        reg = RegisterClassW(&wc);
    }
    g_kind = &kind;
    g_mon = mon;
    g_dpi = dpi;
    g_anchor = anchor;
    g_edge = edge;
    g_mouse = {-1, -1};
    g_wnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, L"MultiBar.Panel", APP_TITLE, WS_POPUP, 0, 0, 1, 1, nullptr, nullptr, inst, nullptr);
    roundCorners(g_wnd);
    g_hook = SetWindowsHookExW(WH_MOUSE_LL, mouseHook, inst, 0);
    kind.open(g_wnd);
}
