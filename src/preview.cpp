// The live pictures of an app's windows that appear when the mouse rests on its button.
// Windows draws the pictures itself (DWM thumbnails), so they cost almost nothing.
#include "design.h"
#include <dwmapi.h>

struct Cell {
    HWND window = nullptr;
    HTHUMBNAIL thumb = nullptr;
    SIZE src = {};
    RECT rc = {}, pic = {};
};
static HWND g_wnd, g_wait, g_blocked;
static Hover g_open;                    // what the preview was opened for
static std::vector<Cell> g_cells;
static MediaState g_media;              // the player's buttons under the pictures; no id is none
static ULONGLONG g_waitSince, g_awaySince;
static UINT g_dpi = 96;
static bool g_tracking;
static int g_hot = -1;                  // cell under the mouse
static bool g_hotX;
static int g_hotMedia = -2;             // -1 previous, 0 play or pause, 1 next, -2 none
static const int kHead = 36, kMediaRow = 36;

static int px(int v) { return MulDiv(v, g_dpi, 96); }
static RECT xRect(const Cell& c) { return {c.rc.right - px(34), c.rc.top + px(4), c.rc.right - px(4), c.rc.top + px(32)}; }
static RECT mediaRect(int button) {
    RECT c = softSize(g_wnd);
    int x = c.right / 2 + button * px(44), y = c.bottom - px(kMediaRow);
    return {x - px(20), y, x + px(20), y + px(30)};
}
static bool mediaHas(int button) { return !g_media.id.empty() && (button < 0 ? g_media.previous : button > 0 ? g_media.next : g_media.toggle); }

void roundCorners(HWND h) {
    DWORD round = 2;   // DWMWCP_ROUND; older Windows ignores it
    DwmSetWindowAttribute(h, 33 /* DWMWA_WINDOW_CORNER_PREFERENCE */, &round, sizeof round);
}

static void drawMedia(Gdiplus::Graphics& g, int button) {
    RECT r = mediaRect(button);
    if (button == g_hotMedia && mediaHas(button)) fillRound(g, r, (float)px(5), g_theme.hover);
    drawMediaButton(g, button, g_media.playing, (r.left + r.right) / 2.0f, (r.top + r.bottom) / 2.0f, g_dpi / 96.0f, mediaHas(button) ? g_theme.text : g_theme.dim);
}

static void paint(HDC dc, const RECT& c) {
    {
        Gdiplus::Graphics g(dc);
        g.SetSmoothingMode(Gdiplus::SmoothingModeAntiAlias);
        g.SetInterpolationMode(Gdiplus::InterpolationModeHighQualityBicubic);
        Gdiplus::SolidBrush bg(g_theme.bg);
        g.FillRectangle(&bg, 0, 0, (INT)c.right, (INT)c.bottom);
        Gdiplus::Pen edge(Gdiplus::Color(90, 128, 128, 128));
        g.DrawRectangle(&edge, 0, 0, (INT)c.right - 1, (INT)c.bottom - 1);
        for (int i = 0; i < (int)g_cells.size(); i++) {
            Cell& k = g_cells[i];
            Win* w = findWin(k.window);
            if (i == g_hot && g_cells.size() > 1) {
                RECT r = k.rc;
                InflateRect(&r, -px(3), -px(3));
                fillRound(g, r, (float)px(5), g_theme.hover);
            }
            if (w && w->icon)
                g.DrawImage(w->icon.get(), Gdiplus::RectF((float)k.rc.left + px(10), (float)k.rc.top + px(10), (float)px(16), (float)px(16)));
            if (!k.thumb && w && w->icon && !IsRectEmpty(&k.pic)) {   // no live picture: show the icon large
                int s = min(px(48), (int)(k.pic.bottom - k.pic.top));
                g.DrawImage(w->icon.get(), Gdiplus::RectF((k.pic.left + k.pic.right - s) / 2.0f, (k.pic.top + k.pic.bottom - s) / 2.0f, (float)s, (float)s));
            }
            if (g_cells.size() > 1 && i != g_hot) continue;   // the X only where the mouse is
            RECT x = xRect(k);
            bool over = i == g_hot && g_hotX;
            if (over) fillRound(g, x, (float)px(4), Gdiplus::Color(196, 43, 28));
            Gdiplus::Pen pen(over ? Gdiplus::Color(255, 255, 255) : g_theme.text, px(3) / 2.0f);
            float cx = (x.left + x.right) / 2.0f, cy = (x.top + x.bottom) / 2.0f, d = px(9) / 2.0f;
            g.DrawLine(&pen, cx - d, cy - d, cx + d, cy + d);
            g.DrawLine(&pen, cx - d, cy + d, cx + d, cy - d);
        }
        if (!g_media.id.empty()) for (int b = -1; b <= 1; b++) drawMedia(g, b);
    }
    HFONT f = CreateFontW(-px(12), 0, 0, 0, FW_NORMAL, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, popupFont().c_str());
    HGDIOBJ of = SelectObject(dc, f);
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, g_theme.textRef);
    for (auto& k : g_cells)
        if (Win* w = findWin(k.window)) {
            RECT t = {k.rc.left + px(34), k.rc.top, k.rc.right - px(38), k.rc.top + px(kHead)};
            DrawTextW(dc, w->title.c_str(), -1, &t, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
        }
    SelectObject(dc, of);
    DeleteObject(f);
}

static void hoverAt(POINT p) {
    int hot = -1, media = -2;
    bool x = false;
    for (int i = 0; i < (int)g_cells.size(); i++)
        if (PtInRect(&g_cells[i].rc, p)) {
            RECT r = xRect(g_cells[i]);
            hot = i;
            x = PtInRect(&r, p);
        }
    if (!g_media.id.empty())
        for (int b = -1; b <= 1; b++) {
            RECT r = mediaRect(b);
            if (PtInRect(&r, p)) media = b;
        }
    if (hot != g_hot || x != g_hotX || media != g_hotMedia) softRedraw(g_wnd);
    g_hot = hot;
    g_hotX = x;
    g_hotMedia = media;
}

static LRESULT CALLBACK proc(HWND h, UINT msg, WPARAM wp, LPARAM lp) {
    POINT p = {GET_X_LPARAM(lp), GET_Y_LPARAM(lp)};
    if (!g_wnd || h != g_wnd) return DefWindowProcW(h, msg, wp, lp);   // on its way in or out
    switch (msg) {
    case WM_PAINT: softPaint(h, paint); return 0;
    case WM_ERASEBKGND: return 1;
    case WM_MOUSEACTIVATE: return MA_NOACTIVATE;
    case WM_MOUSELEAVE: g_tracking = false; hoverAt({-1, -1}); return 0;
    case WM_MOUSEMOVE:
        if (!g_tracking) {
            TRACKMOUSEEVENT t = {sizeof t, TME_LEAVE, h, 0};
            g_tracking = TrackMouseEvent(&t);
        }
        hoverAt(p);
        return 0;
    case WM_LBUTTONUP:
    case WM_MBUTTONUP: {
        hoverAt(p);
        if (g_hotMedia != -2) {
            if (msg == WM_LBUTTONUP && mediaHas(g_hotMedia)) mediaPress(g_media.id, g_hotMedia);
            return 0;
        }
        if (g_hot < 0) return 0;
        HWND w = g_cells[g_hot].window;
        bool close = msg == WM_MBUTTONUP || g_hotX;
        if (!close || g_cells.size() == 1) previewClose();
        if (close) PostMessageW(w, WM_SYSCOMMAND, SC_CLOSE, 0);
        else activateWindow(w);
        return 0;
    }
    }
    return DefWindowProcW(h, msg, wp, lp);
}

static void dropThumbs() {
    for (auto& c : g_cells) if (c.thumb) DwmUnregisterThumbnail(c.thumb);
    for (auto& c : g_cells) c.thumb = nullptr;
}
static void reset(bool keep) {   // keep: the window, for other pictures
    std::vector<HTHUMBNAIL> pictures;
    for (auto& c : g_cells) if (c.thumb) pictures.push_back(c.thumb);
    if (keep) dropThumbs();
    g_cells.clear();
    HWND w = g_wnd;
    g_wnd = g_wait = nullptr;
    g_open = Hover();
    g_media = MediaState();
    g_hot = -1;
    g_hotMedia = -2;
    g_hotX = g_tracking = false;
    if (keep) g_wnd = w;
    else if (w) softClose(w, pictures);
}
void previewClose() { reset(false); }
void previewBlock() {
    previewClose();
    g_blocked = barsHover().window;
}
HMONITOR previewMonitor() { return g_wnd ? g_open.mon : nullptr; }

static bool findMedia(const Hover& v, MediaState& m) {
    Win* w = findWin(v.window);
    return w && mediaFor(w->app, m);
}

// Side by side with pictures as large as fit, or a plain list when there are too many.
static SIZE arrange(int maxW, int maxH) {
    int n = (int)g_cells.size(), pad = px(8);
    static const double sizes[] = {0.7, 1, 1.5, 2.2};
    double big = sizes[max(0, min(3, g_open.size))];
    for (double shrink : {1.0, 0.8, 0.62, 0.48}) {
        int x = 0, high = 0;
        std::vector<SIZE> pics;
        for (auto& c : g_cells) {
            SIZE s = {(LONG)(px(200) * shrink), (LONG)(px(100) * shrink)};
            if (c.thumb && c.src.cx > 0 && c.src.cy > 0) {
                double f = min({px(260) * big * shrink / c.src.cx, px(170) * big * shrink / c.src.cy, 1.0});
                s = {max(1L, (LONG)(c.src.cx * f)), max(1L, (LONG)(c.src.cy * f))};
            }
            pics.push_back(s);
            high = max(high, (int)s.cy);
        }
        for (int i = 0; i < n; i++) {
            int w = max((int)pics[i].cx, px(n == 1 ? 180 : 130)) + 2 * pad;
            g_cells[i].rc = {x, 0, x + w, px(kHead) + high + pad};
            int left = x + (w - pics[i].cx) / 2, top = px(kHead) + (high - pics[i].cy) / 2;
            g_cells[i].pic = {left, top, left + pics[i].cx, top + pics[i].cy};
            x += w;
        }
        if (x <= maxW) return {x, px(kHead) + high + pad};
    }
    dropThumbs();
    int rows = max(1, min(n, maxH * 3 / 4 / px(kHead))), cols = (n + rows - 1) / rows, w = min(px(300), maxW / cols);
    for (int i = 0; i < n; i++) {
        int x = i / rows * w, y = i % rows * px(kHead);
        g_cells[i].rc = {x, y, x + w, y + px(kHead)};
        g_cells[i].pic = {};
    }
    return {cols * w, rows * px(kHead)};
}

void previewOpen(const Hover& v) {
    reset(g_wnd && v.window && v.mon == g_open.mon);
    g_awaySince = 0;
    static bool reg = false;
    HINSTANCE inst = GetModuleHandleW(nullptr);
    if (!reg) {
        WNDCLASSW wc = {};
        wc.lpfnWndProc = proc;
        wc.hInstance = inst;
        wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
        wc.lpszClassName = L"MultiBar.Preview";
        reg = RegisterClassW(&wc);
    }
    if (!v.window) return;
    g_dpi = v.dpi;
    if (!g_wnd) g_wnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, L"MultiBar.Preview", APP_TITLE, WS_POPUP, 0, 0, 1, 1,
                            nullptr, nullptr, inst, nullptr);
    if (!g_wnd) return;
    g_open = v;
    roundCorners(g_wnd);
    for (HWND h : v.windows) {
        Cell c;
        c.window = h;
        if (FAILED(DwmRegisterThumbnail(g_wnd, h, &c.thumb))) c.thumb = nullptr;
        if (c.thumb && FAILED(DwmQueryThumbnailSourceSize(c.thumb, &c.src))) c.src = {};
        g_cells.push_back(c);
    }
    MONITORINFO mi = {sizeof mi};
    GetMonitorInfoW(v.mon, &mi);
    SIZE s = arrange(mi.rcMonitor.right - mi.rcMonitor.left - px(16), mi.rcMonitor.bottom - mi.rcMonitor.top - px(80));
    if (findMedia(v, g_media)) { s.cy += px(kMediaRow); s.cx = max((int)s.cx, px(148)); }
    for (auto& c : g_cells) {
        if (!c.thumb) continue;
        DWM_THUMBNAIL_PROPERTIES t = {};
        t.dwFlags = DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY;
        t.rcDestination = c.pic;
        t.fVisible = TRUE;
        t.opacity = 255;
        DwmUpdateThumbnailProperties(c.thumb, &t);
    }
    POINT at = beside(v.button, v.edge, v.mon, s, px(8));
    softRedraw(g_wnd);
    softPlace(g_wnd, {at.x, at.y, at.x + s.cx, at.y + s.cy}, v.edge);
}

// Windows can open and close, and music can start, while the preview is up.
static void keepCurrent() {
    std::vector<HWND> left;
    for (HWND h : g_open.windows) if (findWin(h) && IsWindow(h)) left.push_back(h);
    if (left.empty()) { previewClose(); return; }
    mediaWanted();
    MediaState m;
    findMedia(g_open, m);
    if (left.size() != g_open.windows.size() || m.id != g_media.id) {
        Hover v = g_open;
        v.windows = left;
        v.window = left[0];
        previewOpen(v);
    } else if (m.playing != g_media.playing || m.next != g_media.next || m.previous != g_media.previous || m.toggle != g_media.toggle) {
        g_media = m;
        softRedraw(g_wnd);
    }
}

void previewTick() {
    Hover v = barsHover();
    ULONGLONG now = GetTickCount64();
    if (v.window != g_blocked) g_blocked = nullptr;
    if (v.window && v.window == g_blocked) return;
    if (g_wnd) {
        keepCurrent();
        if (!g_wnd) return;
        bool other = v.windows != g_open.windows || v.mon != g_open.mon;
        if (v.window && other && v.delay >= 0) { previewOpen(v); return; }
        POINT p;
        RECT r;
        GetCursorPos(&p);
        GetWindowRect(g_wnd, &r);
        InflateRect(&r, px(4), px(4));
        if ((v.window && !other) || PtInRect(&r, p)) { g_awaySince = 0; return; }
        // A moment's grace, to cross the gap between the button and the picture.
        if (!g_awaySince) g_awaySince = now;
        else if (now - g_awaySince >= 300) { previewClose(); g_awaySince = 0; }
        return;
    }
    if (v.window != g_wait) { g_wait = v.window; g_waitSince = now; }
    else if (v.window && v.delay >= 0 && now - g_waitSince >= (ULONGLONG)v.delay) previewOpen(v);
}
