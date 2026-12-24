// The panel for sound and network. mixer.cpp does what it asks for.
#include "panel.h"

struct Row {
    enum What { Head, Speaker, App_, Out, Link, Windows } what;
    RECT rc = {};
    std::wstring text, target;      // target: the program, the speakers' id, or the settings page
    int volume = 0;
    bool muted = false, on = false;
    wchar_t glyph = 0;
};
static std::vector<Row> g_rows;
static int g_drag = -1;             // the row whose slider the mouse holds

static int px(int v) { return panelPx(v); }
static const int kWide = 340;

static std::wstring appName(const std::wstring& exe) {   // "Mozilla Firefox" rather than "firefox"
    static std::map<std::wstring, std::wstring> known;
    auto it = known.find(exe);
    if (it != known.end()) return it->second;
    std::wstring name = baseName(exe);
    name = name.substr(0, name.rfind(L'.'));
    for (auto& w : g_windows) if (w.app.target == exe && !w.title.empty()) name = w.title;   // games often have no description
    IShellItem2* i = nullptr;
    if (SUCCEEDED(SHCreateItemFromParsingName(exe.c_str(), nullptr, IID_PPV_ARGS(&i)))) {
        static const PROPERTYKEY description = {{0x0cef7d53, 0xfa64, 0x11d1, {0xa2, 0x03, 0x00, 0x00, 0xf8, 0x1f, 0xed, 0xee}}, 3};
        LPWSTR s = nullptr;
        if (SUCCEEDED(i->GetString(description, &s)) && s) { if (*s) name = s; CoTaskMemFree(s); }
        i->Release();
    }
    return known[exe] = name;
}
static SIZE build() {   // what is in the panel, and where
    SoundState s = soundNow();
    QuickStatus q = quickStatus();
    g_rows.clear();
    int y = px(10), wide = px(kWide);
    auto add = [&](Row r, int high, int col = 0, int cols = 1) {
        int w = (wide - px(16)) / cols;
        r.rc = {px(8) + col * w, y, px(8) + (col + 1) * w, y + px(high)};
        g_rows.push_back(r);
        if (col == cols - 1) y += px(high);
    };
    if (s.volume >= 0) {
        Row r = {Row::Speaker};
        r.volume = s.volume;
        r.muted = s.muted;
        r.glyph = (wchar_t)(s.muted ? 0xE74F : s.volume < 34 ? 0xE993 : s.volume < 67 ? 0xE994 : 0xE995);
        add(r, 44);
    } else add({Row::Head, {}, tr(L"No speakers")}, 30);
    for (size_t i = 0; i < s.apps.size() && i < 6; i++) {
        Row r = {Row::App_, {}, appName(s.apps[i].exe), s.apps[i].exe};
        r.volume = s.apps[i].volume;
        r.muted = s.apps[i].muted;
        add(r, 46);
    }
    if (s.outs.size() > 1) {
        add({Row::Head, {}, tr(L"Play sound through")}, 30);
        for (size_t i = 0; i < s.outs.size() && i < 6; i++) {
            Row r = {Row::Out, {}, s.outs[i].name, s.outs[i].id};
            r.on = s.outs[i].on;
            add(r, 32);
        }
    }
    y += px(9);   // with a line in the middle
    std::wstring t = quickText(q), net = t.substr(0, t.find(L'\n'));
    Row n = {Row::Link, {}, q.net == QuickStatus::Unknown ? tr(L"Network") : net, L"ms-settings:network-status"};
    n.glyph = q.net == QuickStatus::Wireless ? 0xE701 : q.net == QuickStatus::Offline ? 0xE774 : 0xE839;
    add(n, 36);
    if (q.battery >= 0) {
        Row b = {Row::Link, {}, t.substr(t.rfind(L'\n') == std::wstring::npos ? 0 : t.rfind(L'\n') + 1), L"ms-settings:powersleep"};
        b.glyph = 0xE83F;
        add(b, 36);
    }
    auto link = [&](const wchar_t* text, const wchar_t* page, int glyph, int col) { Row r = {Row::Link, {}, tr(text), page}; r.glyph = (wchar_t)glyph; add(r, 36, col, 2); };
    link(L"Sound", L"ms-settings:sound", 0xE767, 0);
    link(L"Bluetooth", L"ms-settings:bluetooth", 0xE702, 1);
    link(L"Display", L"ms-settings:display", 0xE7F4, 0);
    Row w = {Row::Windows, {}, tr(L"Windows' panel")};
    w.glyph = 0xE713;
    add(w, 36, 1, 2);
    return {wide, y + px(8)};
}

static RECT iconRect(const Row& r) { return {r.rc.left + px(4), r.rc.bottom - px(38), r.rc.left + px(38), r.rc.bottom - px(4)}; }
static RECT track(const Row& r) {
    int mid = r.what == Row::App_ ? r.rc.bottom - px(14) : (r.rc.top + r.rc.bottom) / 2;
    return {r.rc.left + px(50), mid - px(2), r.rc.right - px(50), mid + px(2)};
}
static bool slides(const Row& r) { return r.what == Row::Speaker || r.what == Row::App_; }
static int rowAt(POINT p) {
    for (size_t i = 0; i < g_rows.size(); i++) if (PtInRect(&g_rows[i].rc, p)) return (int)i;
    return -1;
}

static void paint(Gdiplus::Graphics& g, const RECT& c) {
    const Theme& t = g_theme;
    std::wstring font = popupFont();
    Gdiplus::SolidBrush accent(t.accent);
    Gdiplus::Pen edge(Gdiplus::Color(90, 128, 128, 128));
    POINT mouse = panelMouse();
    int over = g_drag >= 0 ? g_drag : rowAt(mouse);
    bool line = false;
    for (int i = 0; i < (int)g_rows.size(); i++) {
        Row& r = g_rows[i];
        if ((r.what == Row::Link || r.what == Row::Windows) && !line) {
            line = true;
            g.DrawLine(&edge, (INT)px(12), (INT)r.rc.top - px(5), (INT)c.right - px(12), (INT)r.rc.top - px(5));
        }
        bool hot = i == over;
        if (hot && !slides(r) && r.what != Row::Head) fillRound(g, r.rc, (float)px(5), t.hover);
        RECT text = {r.rc.left + px(44), r.rc.top, r.rc.right - px(8), r.rc.bottom};
        if (slides(r)) {
            RECT ic = iconRect(r), k = track(r);
            if (hot && g_drag < 0 && PtInRect(&ic, mouse)) fillRound(g, ic, (float)px(5), t.hover);
            if (r.what == Row::Speaker) panelGlyph(g, r.glyph, ic, (float)px(18), r.muted ? t.dim : t.text);
            else {
                App a;
                a.target = r.target;
                if (BitmapPtr b = appIcon(a, 32)) g.DrawImage(b.get(), Gdiplus::RectF((float)ic.left + px(6), (float)ic.top + px(6), (float)px(22), (float)px(22)));
                if (r.muted) { Gdiplus::Pen p(Gdiplus::Color(232, 72, 85), (float)px(2)); g.DrawLine(&p, (INT)ic.left + px(6), (INT)ic.bottom - px(6), (INT)ic.right - px(6), (INT)ic.top + px(6)); }
                drawText(g, r.text, {k.left, r.rc.top + px(4), r.rc.right - px(8), r.rc.top + px(24)}, font, (float)px(12), false, r.muted ? t.dim : t.text);
            }
            int x = k.left + (k.right - k.left) * r.volume / 100, d = px(hot ? 8 : 7);
            fillRound(g, k, (float)px(2), Gdiplus::Color(110, 128, 128, 128));
            if (x > k.left) fillRound(g, {k.left, k.top, x, k.bottom}, (float)px(2), r.muted ? t.dim : t.accent);
            Gdiplus::SolidBrush knob(r.muted ? t.dim : t.accent);
            g.FillEllipse(&knob, x - d, (INT)(k.top + k.bottom) / 2 - d, 2 * d, 2 * d);
            drawText(g, std::to_wstring(r.volume), {k.right + px(12), k.top - px(12), r.rc.right - px(6), k.bottom + px(12)}, font, (float)px(12), false, r.muted ? t.dim : t.text, 2);
        } else if (r.what == Row::Head) drawText(g, r.text, {r.rc.left + px(10), r.rc.top + px(4), r.rc.right, r.rc.bottom}, font, (float)px(12), true, t.text);
        else {
            RECT ic = {r.rc.left + px(4), r.rc.top, r.rc.left + px(38), r.rc.bottom};
            if (r.what == Row::Out) {
                int m = (r.rc.top + r.rc.bottom) / 2, x = (ic.left + ic.right) / 2, d = px(7);
                Gdiplus::Pen p(r.on ? t.accent : t.dim, px(3) / 2.0f);
                g.DrawEllipse(&p, x - d, m - d, 2 * d, 2 * d);
                if (r.on) g.FillEllipse(&accent, x - px(4), m - px(4), 2 * px(4), 2 * px(4));
            } else panelGlyph(g, r.glyph, ic, (float)px(16), t.text);
            drawText(g, r.text, text, font, (float)px(12), false, t.text);
        }
    }
}

static void slide(int row, int volume) {
    Row& r = g_rows[row];
    volume = max(0, min(100, volume));
    if (volume == r.volume && !r.muted) return;
    bool app = r.what == Row::App_;
    if (r.muted) soundSet({app ? SoundOrder::AppMute : SoundOrder::Mute, r.target, 0});
    soundSet({app ? SoundOrder::AppVolume : SoundOrder::Volume, r.target, volume});
    r.volume = volume;
    r.muted = false;
    panelPaint();
}
static void slideTo(int row, int x) { RECT k = track(g_rows[row]); slide(row, MulDiv(x - k.left, 100, max(1L, k.right - k.left))); }

static void down(POINT p) {
    int i = rowAt(p);
    if (i < 0 || !slides(g_rows[i])) return;
    RECT ic = iconRect(g_rows[i]);
    if (PtInRect(&ic, p)) return;
    g_drag = i;
    slideTo(i, p.x);
}
static void move(POINT p) { if (g_drag >= 0) slideTo(g_drag, p.x); }
static void up(POINT p) {
    if (g_drag >= 0) { g_drag = -1; return; }
    int i = rowAt(p);
    if (i < 0) return;
    Row r = g_rows[i];
    if (slides(r)) { soundSet({r.what == Row::App_ ? SoundOrder::AppMute : SoundOrder::Mute, r.target, !r.muted}); panelPlace(); }
    else if (r.what == Row::Out) { if (!r.on) soundSet({SoundOrder::Output, r.target, 0}); panelPlace(); }
    else if (r.what == Row::Link || r.what == Row::Windows) {
        HMONITOR mon = panelMonitor();
        panelClose();
        if (r.what == Row::Link) launchSettings(r.target.c_str(), mon);
        else openQuick(mon);
    }
}
static void wheel(POINT p, int steps) {
    int i = rowAt(p);
    if (i < 0 || !slides(g_rows[i])) i = 0;
    if (g_drag < 0 && !g_rows.empty() && slides(g_rows[i])) slide(i, g_rows[i].volume + 2 * steps);
}
static void open(HWND h) { soundWatch(h); }   // the first answer shows the panel
static void close() { soundWatch(nullptr); g_drag = -1; }
const PanelKind kSoundPanel = {open, close, build, paint, down, move, up, wheel};
