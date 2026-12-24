// Our small windows (previews, panels, the hidden icons) come in and leave softly and glide to a new place.
#include "design.h"
#include <dwmapi.h>

struct Soft {
    HWND window;
    RECT from, to;
    double length;                   // seconds
    bool in, out;                    // it fades in, or out and is gone then
    std::vector<HTHUMBNAIL> pictures;
    int wait = 0;                    // pictures of the monitor to let pass: Windows needs a moment for a new window
    float x = 0;                     // how far it is, 0 to 1
    double last = seconds();
};
static std::vector<Soft> g_soft;
static struct Kept { HWND window; SIZE size; HDC dc; HBITMAP bmp; HGDIOBJ old; } g_kept;   // the picture of the one that glides
static void drop() {
    if (!g_kept.dc) return;
    SelectObject(g_kept.dc, g_kept.old);
    DeleteObject(g_kept.bmp);
    DeleteDC(g_kept.dc);
    g_kept = {};
}

static void put(HWND h, const RECT& r, bool show) {
    SetWindowPos(h, HWND_TOPMOST, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | (show ? SWP_SHOWWINDOW : 0));
}
static bool step(Soft& s, double now) {   // true when it is done
    double passed = min(now - s.last, 1 / 55.0);   // after a hiccup it goes on where it was, instead of jumping
    s.last = now;
    if (s.wait-- > 0) return false;
    float x = s.x = min(1.0f, s.x + (float)(passed / s.length)), k = 1 - (1 - x) * (1 - x) * (1 - x);
    if (k > 0.998f) k = x = 1;   // nobody would see the rest
    if (s.in || s.out) SetLayeredWindowAttributes(s.window, 0, (BYTE)(255 * (s.out ? 1 - x : k) + 0.5f), LWA_ALPHA);
    if (!s.out) {
        auto mid = [&](LONG a, LONG b) { return (LONG)std::lround(a + (b - a) * k); };
        RECT r = {mid(s.from.left, s.to.left), mid(s.from.top, s.to.top), mid(s.from.right, s.to.right), mid(s.from.bottom, s.to.bottom)}, was;
        GetWindowRect(s.window, &was);
        if (!sameRect(r, was)) put(s.window, r, false);
        if (r.right - r.left != was.right - was.left || r.bottom - r.top != was.bottom - was.top) InvalidateRect(s.window, nullptr, FALSE);
    }
    return x >= 1;
}
static void leave(Soft& s) {
    for (auto t : s.pictures) DwmUnregisterThumbnail(t);
    DestroyWindow(s.window);
}
static void forget(HWND h) {
    g_soft.erase(std::remove_if(g_soft.begin(), g_soft.end(), [&](const Soft& s) { return s.window == h; }), g_soft.end());
    if (g_kept.window == h) drop();
}

void softPlace(HWND h, const RECT& to, int edge) {
    bool first = !IsWindowVisible(h);
    for (auto& s : g_soft) if (s.window == h && sameRect(s.to, to)) return;
    RECT from;
    GetWindowRect(h, &from);
    if (!first && sameRect(from, to)) return;
    bool in = first;
    for (auto& s : g_soft) if (s.window == h) in |= s.in;
    forget(h);
    if (!moves(g_designs.all)) {
        if (GetWindowLongW(h, GWL_EXSTYLE) & WS_EX_LAYERED) SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
        put(h, to, true);
        return;
    }
    if (first) {   // from a little nearer to the bar
        int d = max(1, (int)(8 * dpiOf(MonitorFromRect(&to, MONITOR_DEFAULTTONEAREST)) / 96));
        from = to;
        OffsetRect(&from, edge == 2 ? -d : edge == 3 ? d : 0, edge == 0 ? d : edge == 1 ? -d : 0);
        SetWindowLongW(h, GWL_EXSTYLE, GetWindowLongW(h, GWL_EXSTYLE) | WS_EX_LAYERED);
        SetLayeredWindowAttributes(h, 0, 0, LWA_ALPHA);
        put(h, from, true);
        InvalidateRect(h, nullptr, FALSE);
        UpdateWindow(h);   // the slow part comes before the first step, while nothing can be seen yet
    }
    g_soft.push_back({h, from, to, 0.15, in, false, {}, first ? 2 : 0});
    frameNext();
}
void softClose(HWND h, const std::vector<HTHUMBNAIL>& pictures) {
    forget(h);
    Soft s = {h, {}, {}, 0.09, false, true, pictures};
    if (!moves(g_designs.all) || !IsWindowVisible(h)) { leave(s); return; }
    // It is as good as gone: clicks go to what is below.
    SetWindowLongW(h, GWL_EXSTYLE, GetWindowLongW(h, GWL_EXSTYLE) | WS_EX_LAYERED | WS_EX_TRANSPARENT);
    SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
    g_soft.push_back(s);
    frameNext();
}
RECT softSize(HWND h) {
    for (auto& s : g_soft) if (s.window == h && !s.out) return {0, 0, s.to.right - s.to.left, s.to.bottom - s.to.top};
    RECT c = {};
    GetClientRect(h, &c);
    return c;
}
void softRedraw(HWND h) {
    if (g_kept.window == h) drop();
    InvalidateRect(h, nullptr, FALSE);
}
void softPaint(HWND h, void (*draw)(HDC dc, const RECT& c)) {
    PAINTSTRUCT ps;
    HDC target = BeginPaint(h, &ps);
    RECT full = softSize(h), now;
    GetClientRect(h, &now);
    if (g_kept.window != h || g_kept.size.cx != full.right || g_kept.size.cy != full.bottom) {
        drop();
        HDC dc = CreateCompatibleDC(target);
        HBITMAP bmp = CreateCompatibleBitmap(target, full.right, full.bottom);
        g_kept = {h, {full.right, full.bottom}, dc, bmp, SelectObject(dc, bmp)};
        draw(dc, full);
    }
    BitBlt(target, 0, 0, min(now.right, full.right), min(now.bottom, full.bottom), g_kept.dc, 0, 0, SRCCOPY);
    if (!sameRect(now, full)) {   // on its way it is larger or smaller than the picture
        HBRUSH bg = CreateSolidBrush(g_theme.bg.ToCOLORREF());
        RECT right = {full.right - 1, 0, now.right, now.bottom}, below = {0, full.bottom - 1, now.right, now.bottom};
        if (now.right > full.right) FillRect(target, &right, bg);
        if (now.bottom > full.bottom) FillRect(target, &below, bg);
        DeleteObject(bg);
        auto mix = [](int c) { return (c * 165 + 128 * 90) / 255; };
        HBRUSH edge = CreateSolidBrush(RGB(mix(g_theme.bg.GetR()), mix(g_theme.bg.GetG()), mix(g_theme.bg.GetB())));
        FrameRect(target, &now, edge);
        DeleteObject(edge);
    }
    if (!softMoves(h)) drop();
    EndPaint(h, &ps);
}
bool softMoves(HWND h) {
    for (auto& s : g_soft) if (s.window == h) return true;
    return false;
}
void softFrame() {
    double now = seconds();
    std::vector<Soft> gone;
    for (size_t i = 0; i < g_soft.size();) {
        if (!step(g_soft[i], now)) { i++; continue; }
        if (g_soft[i].out) gone.push_back(g_soft[i]);
        g_soft.erase(g_soft.begin() + i);
    }
    for (auto& s : gone) leave(s);
    if (!g_soft.empty()) frameNext(barsPace());
}
