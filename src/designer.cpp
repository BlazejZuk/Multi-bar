// The designer: change how the bars look and try the result on a pretend desktop. It runs as
// its own program window, with or without the bars. Every frame runs the same code twice over:
// once for the input it was given, once to draw, so there are no control objects to keep in step.
#include <unordered_map>
#include "panel.h"
#include "custom.h"
#include "ui.h"
#include <cmath>
#include <commdlg.h>
#include <dwmapi.h>
#include <random>
using namespace Gdiplus;

// ---- input and drawing basics -------------------------------------------------------
HWND g_wnd;
static HINSTANCE g_inst;
UINT g_dpi = 96;
Input g_in;
Graphics* g_g;
static int g_clientW, g_clientH;
std::wstring g_active, g_focus;       // the control being dragged; the text box being typed in
static std::wstring g_typed;                 // what is in that text box
static size_t g_caret;
bool g_again;                         // draw once more
static bool g_moving;                        // something on the page is still moving: this part of it
static RECT g_movingRc;
RECT g_clip;                          // clicks outside it do not count, for scrolled pages
// The picture of the window is kept, and only what changed is drawn again.
static HDC g_dc;
static unsigned* g_bits;
static RECT g_paint;                         // the part that is being drawn
static std::vector<RECT> g_spots;            // everything that looked where the mouse is
static bool g_quiet;                         // but not now
float g_dt;                           // seconds since the last picture
double g_now;
static float g_scrollAt;
std::function<void()> g_later;        // dialogs open after the frame, never inside it
int px(double v) { return (int)std::lround(v * g_dpi / 96); }

Look g_look;
static void loadLook() {
    DWORD light = 0, n = sizeof light;
    RegGetValueW(HKEY_CURRENT_USER, L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", L"AppsUseLightTheme", RRF_RT_REG_DWORD, nullptr, &light, &n);
    if (light) g_look = {Color(246, 246, 248), Color(236, 237, 241), Color(255, 255, 255), Color(244, 246, 252), Color(222, 223, 228), Color(28, 29, 33),
                         Color(108, 110, 120), Color(45, 105, 220), Color(255, 255, 255), Color(240, 241, 245), true};
    else g_look = {Color(24, 25, 29), Color(31, 32, 37), Color(39, 40, 46), Color(49, 51, 59), Color(57, 59, 68), Color(240, 241, 245),
                   Color(154, 157, 168), Color(96, 150, 255), Color(12, 16, 28), Color(29, 30, 35), false};
    BOOL dark = !light;
    DwmSetWindowAttribute(g_wnd, 20 /* dark title bar */, &dark, sizeof dark);
}

RECT rect(int x, int y, int w, int h) { return {x, y, x + w, y + h}; }
bool inside(const RECT& r) {
    RECT q;
    if (!g_quiet && IntersectRect(&q, &r, &g_clip)) g_spots.push_back(q);
    return PtInRect(&r, g_in.p) && PtInRect(&g_clip, g_in.p);
}
bool drawn(const RECT& r) { RECT q; return IntersectRect(&q, &r, &g_paint); }
bool clicked(const RECT& r) { return g_in.pressed && inside(r); }
// Puts pixels into the picture, as they are or over what is there
void put(const RECT& r, const unsigned* from, int stride, bool over) {
    RECT q, c;
    if (!IntersectRect(&c, &g_clip, &g_paint) || !IntersectRect(&q, &r, &c)) return;
    RECT all = {0, 0, g_clientW, g_clientH};
    if (!IntersectRect(&q, &q, &all)) return;
    if (g_g) g_g->Flush(FlushIntentionSync);
    for (int y = q.top; y < q.bottom; y++) {
        unsigned* to = g_bits + (size_t)y * g_clientW + q.left;
        const unsigned* p = from + (size_t)(y - r.top) * stride + (q.left - r.left);
        if (over) blendOver(to, to, p, q.right - q.left);
        else memcpy(to, p, (q.right - q.left) * 4);
    }
}
// A rounded rectangle, or only a line of that width along its edge. Done by hand because GDI+ needs 20 times as long.
static void shape(const RECT& r, float rad, const Color& c, float line) {
    RECT q, k, all = {0, 0, g_clientW, g_clientH};
    if (!IntersectRect(&k, &g_clip, &g_paint) || !IntersectRect(&q, &r, &k) || !IntersectRect(&q, &q, &all)) return;
    if (g_g) g_g->Flush(FlushIntentionSync);
    float W = (float)(r.right - r.left), H = (float)(r.bottom - r.top);
    rad = max(0.0f, min(rad, min(W, H) / 2));
    auto blend = [&](unsigned& to, float cover) {
        int a = (int)(cover * c.GetA() + 0.5f);
        if (a <= 0) return;
        if (a >= 255) { to = 0xFF000000 | c.GetR() << 16 | c.GetG() << 8 | c.GetB(); return; }
        auto mix = [&](int shift, int v) { return (unsigned)((v * a + (int)(to >> shift & 255) * (255 - a) + 127) / 255) << shift; };
        to = mix(24, 255) | mix(16, c.GetR()) | mix(8, c.GetG()) | mix(0, c.GetB());
    };
    auto unit = [](float v) { return v < 0 ? 0 : v > 1 ? 1 : v; };
    int n = (int)std::ceil(max(rad, line));   // beyond this, a row has only one colour
    for (int y = q.top; y < q.bottom; y++) {
        unsigned* row = g_bits + (size_t)y * g_clientW;
        float fy = y - r.top + 0.5f, ry = fy < rad ? rad - fy : fy > H - rad ? fy - (H - rad) : 0;
        auto cover = [&](int x) {
            float fx = x - r.left + 0.5f, rx = fx < rad ? rad - fx : fx > W - rad ? fx - (W - rad) : 0;
            float in = rx > 0 && ry > 0 ? rad - std::sqrt(rx * rx + ry * ry) : min(min(fx, W - fx), min(fy, H - fy));   // how far inside the edge
            return line > 0 ? unit(in + 0.5f) - unit(in - line + 0.5f) : unit(in + 0.5f);
        };
        int from = max((int)q.left, min((int)r.left + n, (int)q.right)), to = max(from, min((int)r.right - n, (int)q.right));
        for (int x = q.left; x < from; x++) blend(row[x], cover(x));
        for (int x = to; x < q.right; x++) blend(row[x], cover(x));
        float mid = from < to ? cover(from) : 0;
        if (mid >= 1 && c.GetA() == 255) std::fill(row + from, row + to, 0xFF000000 | c.GetR() << 16 | c.GetG() << 8 | c.GetB());
        else if (mid > 0) for (int x = from; x < to; x++) blend(row[x], mid);
    }
}
void box(const RECT& r, double rad, const Color& c) { shape(r, (float)px(rad), c, 0); }
void outline(const RECT& r, double rad, const Color& c, double w) { shape(r, (float)px(rad), c, (float)max(1, px(w))); }
static int widthAsIs(const std::wstring& t, double size = 13, bool bold = false) {
    return (int)std::ceil(measure(t, L"Segoe UI", (float)(size * g_dpi / 96), bold).Width);
}
int widthOf(const std::wstring& t, double size, bool bold) { return widthAsIs(tr(t), size, bold); }
// Where the capitals of a font stand in a picture of that height: their top and bottom together. Fonts have
// different room above and below, so this is looked at instead of trusted; then neighbours of any size line up.
static int capitals(double size, bool bold, int high) {
    static std::map<std::pair<int, int>, int> kept;
    auto put = kept.insert({{(int)(size * 10) * 2 + bold, high}, high});
    if (!put.second) return put.first->second;
    int w = high * 2, from = -1, to = -1;
    std::vector<unsigned> px((size_t)w * high, 0);
    Bitmap canvas(w, high, w * 4, PixelFormat32bppPARGB, (BYTE*)px.data());
    Graphics g(&canvas);
    drawText(g, L"H", {0, 0, w, high}, L"Segoe UI", (float)(size * g_dpi / 96), bold, Color(255, 255, 255), 0);
    g.Flush(FlushIntentionSync);
    for (int y = 0; y < high; y++) for (int x = 0; x < w; x++) if (px[(size_t)y * w + x] >> 24 > 127) { if (from < 0) from = y; to = y + 1; }
    return put.first->second = from < 0 ? high : from + to;
}
// Drawing text is the slowest part of a page, so every text is drawn once and kept.
void say(const std::wstring& t, const RECT& r, const Color& c, int align, double size, bool bold, bool wrap) { sayAsIs(tr(t), r, c, align, size, bold, wrap); }
void sayAsIs(const std::wstring& t, const RECT& r, const Color& c, int align, double size, bool bold, bool wrap) {
    if (t.empty() || r.right <= r.left || !drawn(r)) return;
    struct Words { std::vector<unsigned> px; int w, h; };
    static std::unordered_map<std::wstring, Words> kept;
    static size_t used;
    int room = r.right - r.left, need = wrap ? room : widthAsIs(t, size, bold) + px(2), high = wrap ? r.bottom - r.top : (int)std::ceil(size * g_dpi / 96 * 1.7);
    bool cut = need > room;
    if (cut) need = room;
    std::wstring key = t + L"|" + std::to_wstring((int)(size * 10) * 4 + (bold ? 2 : 0) + (wrap ? 1 : 0)) + L"|" + std::to_wstring(c.GetValue()) + L"|" + std::to_wstring(g_dpi);
    if (cut || wrap) key += L"|" + std::to_wstring(room) + L"|" + std::to_wstring(wrap ? high * 4 + align : 0);
    auto it = kept.find(key);
    if (it == kept.end()) {
        if (used > 6000000) { kept.clear(); used = 0; }
        Words& n = kept[key];
        n.w = need;
        n.h = high;
        n.px.assign((size_t)need * high, 0);
        used += n.px.size();
        Bitmap canvas(need, high, need * 4, PixelFormat32bppPARGB, (BYTE*)n.px.data());
        Graphics g(&canvas);
        drawText(g, t, {0, 0, need, high}, L"Segoe UI", (float)(size * g_dpi / 96), bold, c, wrap ? align : 0, wrap);
        it = kept.find(key);
    }
    const Words& n = it->second;
    int x = align == 1 ? r.left + (room - n.w) / 2 : align == 2 ? r.right - n.w : r.left;
    RECT q = rect(x, wrap ? r.top : (r.top + r.bottom - capitals(size, bold, n.h)) / 2, n.w, n.h);
    put(q, n.px.data(), n.w, true);
}

// This part of the page needs another picture soon.
void stir(const RECT& r) {
    RECT q, sum;
    g_moving = true;
    if (!IntersectRect(&q, &r, &g_clip)) return;
    InflateRect(&q, px(3), px(3));
    UnionRect(&sum, &g_movingRc, &q);
    g_movingRc = sum;
}

// Moves towards a value over the next pictures. Every control is known by its place on the page.
float eased(const RECT& r, float to) {
    static std::map<std::pair<int, int>, float> kept;
    if (kept.size() > 2000) kept.clear();
    float& v = kept.insert({{(int)r.left, (int)r.top + (int)g_scrollAt}, to}).first->second;
    if (v == to) return v;
    v += (to - v) * (1 - std::exp(-g_dt / 0.04f));
    if (std::fabs(to - v) < 0.01f) v = to; else stir(r);
    return v;
}
static Color blendOf(const Color& a, const Color& b, float k) {
    auto m = [&](BYTE x, BYTE y) { return (BYTE)(x + (y - x) * k + 0.5f); };
    return Color(m(a.GetA(), b.GetA()), m(a.GetR(), b.GetR()), m(a.GetG(), b.GetG()), m(a.GetB(), b.GetB()));
}

bool button(const std::wstring& t, const RECT& r, bool strong, bool enabled) {
    bool hot = enabled && inside(r);
    box(r, 6, !enabled ? g_look.side : strong ? (hot ? Color(255, min(255, g_look.accent.GetR() + 18), min(255, g_look.accent.GetG() + 18), 255) : g_look.accent)
                                             : hot ? g_look.cardHot : g_look.card);
    if (!strong) outline(r, 6, g_look.line);
    say(t, r, !enabled ? g_look.dim : strong ? g_look.onAccent : g_look.text, 1, 13, strong);
    return enabled && clicked(r);
}
bool toggle(const RECT& r, bool on) {   // draws at the right end of r, all of r reacts
    int w = px(38), h = px(20), x = r.right - w, y = (r.top + r.bottom - h) / 2;
    float way = eased(rect(x, y, w, h), on ? 1.0f : 0.0f);
    box(rect(x, y, w, h), 10, blendOf(g_look.field, g_look.accent, way));
    if (way < 0.5f) outline(rect(x, y, w, h), 10, g_look.dim);
    int d = px(12), k = x + px(4) + (int)std::lround((w - d - px(8)) * way);
    box(rect(k, y + px(4), d, d), 6, blendOf(g_look.dim, g_look.onAccent, way));
    return clicked(r);
}
int segments(const std::vector<std::wstring>& names, const RECT& r, int on) {   // the one that was clicked, or -1
    int n = (int)names.size(), hit = -1;
    double size = 12;
    int need = 0;
    for (auto& t : names) need = max(need, widthOf(t, size) + px(10));
    if (need * n > r.right - r.left) size = 11;
    box(r, 6, g_look.field);
    if (on >= 0 && on < n) {
        float at = eased(r, (float)on);
        RECT q = {r.left + (LONG)((r.right - r.left) * at / n), r.top, r.left + (LONG)((r.right - r.left) * (at + 1) / n), r.bottom};
        InflateRect(&q, -px(2), -px(2));
        box(q, 5, g_look.accent);
    }
    for (int i = 0; i < n; i++) {
        RECT q = {r.left + (r.right - r.left) * i / n, r.top, r.left + (r.right - r.left) * (i + 1) / n, r.bottom};
        InflateRect(&q, -px(2), -px(2));
        if (i == on) {}
        else if (inside(q)) box(q, 5, g_look.cardHot);
        say(names[i], q, i == on ? g_look.onAccent : g_look.text, 1, size, i == on);
        if (clicked(q)) hit = i;
    }
    return hit;
}

// Text box. Returns true when Enter was pressed or the box was left with a new text.
static bool g_replaceAll;   // the next key replaces what is there, as after a click in an address bar
bool textBox(const std::wstring& id, const RECT& r, std::wstring& value, bool live, const std::wstring& hint, int align) {
    bool mine = g_focus == id, done = false;
    if (clicked(r) && !mine) {
        g_focus = id;
        g_typed = value;
        g_caret = g_typed.size();
        g_replaceAll = !live;
        mine = true;
        g_again = true;
    } else if (g_in.pressed && mine && !inside(r)) {
        done = value != g_typed;
        value = g_typed;
        g_focus.clear();
        mine = false;
    }
    if (mine) {
        std::wstring was = g_typed;
        for (wchar_t c : g_in.chars) {
            if (c < 32) continue;
            if (g_replaceAll) { g_typed.clear(); g_caret = 0; g_replaceAll = false; }
            if (g_typed.size() < 300) g_typed.insert(g_caret++, 1, c);
        }
        if (g_in.key) {
            if (g_in.key == VK_BACK && g_replaceAll) { g_typed.clear(); g_caret = 0; }
            else if (g_in.key == VK_BACK && g_caret) g_typed.erase(--g_caret, 1);
            if (g_in.key == VK_DELETE && g_caret < g_typed.size()) g_typed.erase(g_caret, 1);
            if (g_in.key == VK_LEFT && g_caret) g_caret--;
            if (g_in.key == VK_RIGHT && g_caret < g_typed.size()) g_caret++;
            if (g_in.key == VK_HOME) g_caret = 0;
            if (g_in.key == VK_END) g_caret = g_typed.size();
            g_replaceAll = false;
            if (g_in.key == VK_ESCAPE) { g_focus.clear(); return false; }
            if (g_in.key == VK_RETURN) { value = g_typed; g_focus.clear(); done = true; }
        }
        if (live && was != g_typed) { value = g_typed; done = true; }
    }
    box(r, 5, g_look.field);
    outline(r, 5, mine ? g_look.accent : inside(r) ? g_look.dim : g_look.line);
    RECT q = {r.left + px(8), r.top, r.right - px(8), r.bottom};
    const std::wstring& shown = mine ? g_typed : value;
    if (shown.empty() && !mine) say(hint, q, g_look.dim, align, 12);
    int w = widthAsIs(shown, 12), over = mine ? max(0, w - (int)(q.right - q.left)) : 0;
    Region old;
    g_g->GetClip(&old);
    g_g->IntersectClip(Rect(q.left, q.top, q.right - q.left, q.bottom - q.top));
    RECT t = q;
    if (over) { t.left -= over; align = 0; t.right = t.left + w + px(20); }
    int x = align == 1 ? (q.left + q.right - w) / 2 : t.left;
    if (mine && g_replaceAll) { RECT sel = {x, q.top + px(5), x + w, q.bottom - px(5)}; SolidBrush b(Color(90, g_look.accent.GetR(), g_look.accent.GetG(), g_look.accent.GetB())); g_g->FillRectangle(&b, (INT)sel.left, (INT)sel.top, (INT)(sel.right - sel.left), (INT)(sel.bottom - sel.top)); }
    sayAsIs(shown, t, g_look.text, align, 12);
    if (mine) {
        int c = x + widthAsIs(g_typed.substr(0, g_caret), 12);
        SolidBrush b(g_look.text);
        g_g->FillRectangle(&b, c, (INT)q.top + px(6), max(1, px(1)), (INT)(q.bottom - q.top) - px(12));
    }
    g_g->SetClip(&old);
    return done;
}

bool slider(const std::wstring& id, const RECT& r, int& v, int lo, int hi) {
    if (clicked(r)) g_active = id;
    int a = r.left + px(7), b = r.right - px(7), was = v;
    if (g_active == id && (g_in.down || g_in.released))
        v = max(lo, min(hi, lo + (int)std::lround((double)(g_in.p.x - a) / max(1, b - a) * (hi - lo))));
    int y = (r.top + r.bottom) / 2, x = a + MulDiv(b - a, v - lo, max(1, hi - lo));
    box({a, y - px(2), b, y + px(2)}, 2, g_look.line);
    box({a, y - px(2), x, y + px(2)}, 2, g_look.accent);
    int d = px(g_active == id || inside(r) ? 8 : 7);
    box({x - d, y - d, x + d, y + d}, 8, g_look.accent);
    box({x - px(3), y - px(3), x + px(3), y + px(3)}, 3, g_look.card);
    return v != was;
}

// ---- what is being designed -----------------------------------------------------------
std::vector<Monitor> g_monitors;
std::wstring g_target;             // a monitor's id, or empty for all of them
Designs g_saved, g_done;           // on disk; at the last undo step
Designs g_edit;                           // being edited
Section g_section = Section::Designer;
static std::vector<Designs> g_undo, g_redo;
static bool g_live;
Design g_d;                        // the design in front of the user
static std::vector<NamedDesign> g_own;    // saved ones
static std::wstring g_note;               // a short message at the bottom
static ULONGLONG g_noteUntil;
void note(const std::wstring& t) {
    if (t == g_note && GetTickCount64() + 3000 < g_noteUntil) return;
    g_note = t;
    g_noteUntil = GetTickCount64() + 3500;
    g_again = true;
    SetTimer(g_wnd, 2, 3520, nullptr);
}

static bool sameAll(const Designs& a, const Designs& b) {
    if (!same(a.all, b.all) || a.own.size() != b.own.size()) return false;
    for (auto& o : a.own) { auto it = b.own.find(o.first); if (it == b.own.end() || !same(o.second, it->second)) return false; }
    return true;
}
HWND barsWindow() { return FindWindowW(L"MultiBar.Main", nullptr); }
void tellBars() { if (HWND w = barsWindow()) PostMessageW(w, RegisterWindowMessageW(L"MultiBar.DesignChanged"), 0, 0); }
static void apply(bool quiet) {
    if (!g_edit.save()) { note(L"The design could not be saved."); return; }
    g_saved = g_edit;
    HWND w = barsWindow();
    tellBars();
    bool other = g_saved.all.daily || !g_saved.all.nightDesign.empty();
    if (!quiet) note(w && other && !same(g_saved.now(g_target), g_saved.of(g_target)) ? L"Saved. Your bars show the design of the day or night now, see Behaviour." : w ? L"Your bars now look like this." : L"Saved. Multi-bar uses it the next time it starts.");
}
static void take() { g_d = g_target.empty() ? g_edit.all : g_edit.of(g_target); }
static void put() {   // a monitor gets a design of its own with its first change
    if (g_target.empty()) g_edit.all = g_d;
    else if (g_edit.own.count(g_target) || !same(g_d, g_edit.all)) g_edit.own[g_target] = g_d;
}
// Outside the designer a change counts at once, but only that change: a design somebody is still trying out
// stays where it is. What differs between the first two is brought over to what is saved.
static void carry(const Designs& from, const Designs& to) {
    auto differs = [](const Field& f, const Design& a, const Design& b) { return f.num ? a.*f.num != b.*f.num : a.*f.str != b.*f.str; };
    auto copy = [](const Field& f, Design& a, const Design& b) { if (f.num) a.*f.num = b.*f.num; else a.*f.str = b.*f.str; };
    Designs next = g_saved;
    for (auto& f : designFields()) if (differs(f, from.all, to.all)) copy(f, next.all, to.all);
    for (auto& m : to.own) {
        Design& d = next.own.insert({m.first, g_saved.all}).first->second;
        for (auto& f : designFields()) if (differs(f, from.of(m.first), m.second)) copy(f, d, m.second);
    }
    for (auto& m : from.own) if (!to.own.count(m.first)) next.own.erase(m.first);
    if (sameAll(next, g_saved)) return;
    if (!next.save()) { note(L"The settings could not be saved."); return; }
    g_saved = next;
    tellBars();
}
void commit() {   // one undo step per finished change
    put();
    if (sameAll(g_edit, g_done)) return;
    bool design = g_section == Section::Designer;
    if (!design && g_target.empty())   // monitors with a design of their own follow, unless they had another value
        for (auto& f : designFields())
            for (auto& m : g_edit.own) {
                if (f.num && m.second.*f.num == g_done.all.*f.num) m.second.*f.num = g_edit.all.*f.num;
                if (f.str && m.second.*f.str == g_done.all.*f.str) m.second.*f.str = g_edit.all.*f.str;
            }
    if (!design && !g_live) carry(g_done, g_edit);
    g_again = true;   // what the page says about it was drawn before
    g_undo.push_back(g_done);
    if (g_undo.size() > 200) g_undo.erase(g_undo.begin());
    g_redo.clear();
    g_done = g_edit;
    if (g_live) apply(true);
}
void replaceDesigns(const Designs& d) {
    g_edit = d;
    take();
    commit();
    g_again = true;
}
static void step(std::vector<Designs>& from, std::vector<Designs>& to) {
    if (from.empty()) return;
    to.push_back(g_edit);
    if (g_section != Section::Designer && !g_live) carry(g_edit, from.back());
    g_edit = g_done = from.back();
    from.pop_back();
    take();
    g_focus.clear();
    if (g_live) apply(true);
}

// ---- the pretend desktop ----------------------------------------------------------------
struct FakeApp { App app; BitmapPtr icon; };
struct FakeWindow {
    HWND id;
    int app;
    std::wstring title;
    double x, y, w, h;      // parts of the desktop
    bool min = false, max = false, flash = false, other = false;   // other: on another monitor
    int badge = 0, progress = 0;
};
static std::vector<FakeApp> g_apps;
static std::vector<int> g_pins;
static std::vector<FakeWindow> g_wins;    // back to front
static HWND g_front;
static BarView g_bar;
static BarCanvas g_canvas;
static Scene g_scene;
static double g_showed;                   // when the moving background was last drawn
static bool g_barMoves;                   // the preview wants another picture soon
static RECT g_area;                       // where the preview is
static RECT g_changed;                    // which part of it is new
static bool g_only;                       // nothing but the preview is being drawn
static int g_opening = -1;                // the app that is just starting
static double g_opensAt;
static int g_crowd = 1, g_wall = 0, g_zoom = 0;     // none, few, many; own, light, dark; actual, whole screen
static bool g_extras = true, g_full = false, g_startOpen = false, g_playing = true;
static float g_shown = 1;                 // of a bar that hides itself
static ULONGLONG g_leftBar;
// A part of the bar that is being dragged, from the preview or from the Layout page
static struct {
    Kind kind = Kind::None;
    int fromZone = -1, fromAt = 0;        // -1: it was not on the bar
    int zone = -1, at = 0;                // where it would land now; -1 nowhere, -2 off the bar
    POINT grab = {};
    SIZE size = {};
} g_held;
static std::wstring& zoneOf(Design& d, int z) { return z == 0 ? d.left : z == 1 ? d.centre : d.right; }
static std::wstring partLabel(Kind k) {
    int own = ownIndex(k);
    std::wstring t = own < 0 ? L"" : g_d.*ownPart(own).text;
    if (!t.empty()) return t.size() > 22 ? t.substr(0, 20) + L"\x2026" : t;
    for (auto& p : parts()) if (p.kind == k) return p.label;
    return L"";
}
static void holdPart(Kind k, int zone, int at, POINT grab, SIZE size) {   // it leaves its place at once
    g_held.kind = k;
    g_held.fromZone = zone;
    g_held.fromAt = at;
    g_held.zone = -1;
    g_held.grab = grab;
    g_held.size = size;
    g_active = L"part";
    if (zone < 0) return;
    auto v = partsOf(zoneOf(g_d, zone));
    if (at < (int)v.size()) v.erase(v.begin() + at);
    zoneOf(g_d, zone) = zoneText(v);
}
static void dropPart(int zone, int at) {
    auto v = partsOf(zoneOf(g_d, zone));
    v.insert(v.begin() + max(0, min(at, (int)v.size())), g_held.kind);
    zoneOf(g_d, zone) = zoneText(v);
}
static void heldPart() {   // after everything else, so that it lies on top
    if (g_held.kind == Kind::None) return;
    if (!g_in.down) {
        if (g_held.zone >= 0) dropPart(g_held.zone, g_held.at);
        else if (g_held.zone == -1 && g_held.fromZone >= 0) dropPart(g_held.fromZone, g_held.fromAt);   // dropped beside everything: back it goes
        g_held.kind = Kind::None;
        g_again = true;
        return;
    }
    RECT q = rect(g_in.p.x - g_held.grab.x, g_in.p.y - g_held.grab.y, g_held.size.cx, g_held.size.cy);
    box(q, 6, g_look.accent);
    say(partLabel(g_held.kind), q, g_look.onAccent, 1, 12);
}
static int g_press = -1;                  // the bar button the mouse went down on
static POINT g_pressAt;
static int g_dragWin = -1;
static int g_page, g_scroll, g_pageHigh;
static int pageOf(const wchar_t* name);
static void openPage(int n);
static std::wstring g_find;               // what to look for among all settings; empty shows the chosen page
static double g_dragX, g_dragY;
static RECT g_desk, g_barRc;

static BitmapPtr letterIcon(const wchar_t* letter, Color a, Color b) {
    auto p = std::make_shared<Bitmap>(96, 96, PixelFormat32bppPARGB);
    Graphics g(p.get());
    g.SetSmoothingMode(SmoothingModeAntiAlias);
    GraphicsPath q;
    for (int k = 0; k < 4; k++) q.AddArc(k == 1 || k == 2 ? 48 : 6, k > 1 ? 48 : 6, 42, 42, 180.0f + 90 * k, 90);
    q.CloseFigure();
    LinearGradientBrush br(PointF(0, 0), PointF(96, 96), a, b);
    g.FillPath(&br, &q);
    drawText(g, letter, {0, 0, 96, 94}, L"Segoe UI", 54, true, Color(255, 255, 255), 1);
    return p;
}
static void loadApps() {
    static const struct { const wchar_t *name, *letter; int a, b; } made[] = {
        {L"Files", L"F", (int)0xFFF6B73C, (int)0xFFE8892B}, {L"Browser", L"B", (int)0xFF3FA7F5, (int)0xFF2563EB},
        {L"Mail", L"M", (int)0xFF38BDF8, (int)0xFF0E7490}, {L"Chat", L"C", (int)0xFF8B8CF8, (int)0xFF5B45E0},
        {L"Music", L"M", (int)0xFF34D399, (int)0xFF0F8A5F}, {L"Photos", L"P", (int)0xFFF472B6, (int)0xFFBE2A76},
        {L"Code", L"<", (int)0xFF5EA1F7, (int)0xFF274690}, {L"Game", L"G", (int)0xFFFB7185, (int)0xFFB91C3C}};
    // The person's own pins when there are any, so the preview looks like their PC.
    for (auto& m : g_cfg.pins) {
        if (!g_apps.empty()) break;
        for (auto& p : m.apps) {
            if (g_apps.size() >= 7) break;
            BitmapPtr i = appIcon(p, 96);
            if (i) g_apps.push_back({p, i});
        }
    }
    g_pins.clear();
    size_t own = g_apps.size();
    for (auto& m : made) {
        if (g_apps.size() >= 8 && own >= 5) break;
        App a;
        a.name = tr(m.name);
        a.target = std::wstring(L"pretend\\") + m.name;
        g_apps.push_back({a, letterIcon(m.letter, colourOf(m.a), colourOf(m.b))});
    }
    for (int i = 0; i < min(5, (int)g_apps.size()); i++) g_pins.push_back(i);
}
static HWND newId() { static UINT_PTR n = 1000; return (HWND)(++n); }
static FakeWindow& openWindow(int app, const std::wstring& title, double x, double y, double w, double h) {
    g_wins.push_back({newId(), app, title, x, y, w, h});
    return g_wins.back();
}
static void fillDesktop() {
    g_wins.clear();
    int n = (int)g_apps.size();
    auto name = [&](int i) { return g_apps[i % n].app.name; };
    if (g_crowd >= 1) {
        openWindow(1 % n, name(1), 0.06, 0.10, 0.42, 0.58);
        openWindow(0, tr(L"Documents"), 0.52, 0.08, 0.36, 0.48);
        openWindow(n - 1, name(n - 1), 0.34, 0.26, 0.40, 0.50).badge = g_extras ? 3 : 0;
    }
    if (g_crowd >= 2) {
        openWindow(1 % n, tr(L"%1 - second window", name(1)), 0.12, 0.2, 0.4, 0.5).min = true;
        openWindow(1 % n, tr(L"%1 - third window", name(1)), 0.2, 0.15, 0.4, 0.5).min = true;
        openWindow(0, tr(L"Downloads"), 0.5, 0.3, 0.36, 0.4).min = true;
        for (int i = 2; i < n - 1; i++) openWindow(i, name(i), 0.1 + i * 0.05, 0.12 + i * 0.03, 0.38, 0.5).min = i % 2;
    }
    if (g_crowd >= 1 && g_extras) {
        g_wins[1].progress = 40000;
        openWindow(3 % n, name(3), 0.2, 0.3, 0.3, 0.4).min = true;
        g_wins.back().flash = true;
    }
    auto& far_ = openWindow(2 % n, tr(L"%1 (other monitor)", name(2)), 0.2, 0.2, 0.4, 0.5);
    far_.other = far_.min = true;
    g_front = nullptr;
    for (auto& w : g_wins) if (!w.min) g_front = w.id;
}
static FakeWindow* fake(HWND h) { for (auto& w : g_wins) if (w.id == h) return &w; return nullptr; }
static void toFront(HWND h) {
    for (size_t i = 0; i < g_wins.size(); i++)
        if (g_wins[i].id == h) {
            g_wins[i].min = g_wins[i].flash = false;
            std::rotate(g_wins.begin() + i, g_wins.begin() + i + 1, g_wins.end());
        }
    g_front = h;
}
static void nextFront() { g_front = nullptr; for (auto& w : g_wins) if (!w.min && !w.other) g_front = w.id; }

static ItemLook fakeLook(const Item& it, int) {
    ItemLook k;
    if (it.kind == Kind::Icon) { k.icon = g_apps[it.id % g_apps.size()].icon; return k; }
    if (it.kind == Kind::Pin) { for (auto& a : g_apps) if (a.app.target == it.app.target && a.app.aumid == it.app.aumid) k.icon = a.icon; return k; }
    FakeWindow* w = fake(it.hwnd);
    if (!w) return k;
    k.icon = g_apps[w->app].icon;
    k.title = w->title;
    k.minimized = w->min;
    for (HWND h : it.all)
        if (FakeWindow* o = fake(h)) {
            k.active |= h == g_front;
            k.flash |= o->flash;
            if (o->badge) k.count = std::to_wstring(o->badge);
            if (o->progress) { k.progress = o->progress; k.progressState = 2; }
        }
    if (it.kind == Kind::Pin && g_opening >= 0) k.starting = g_apps[g_opening].app.target == it.app.target && g_apps[g_opening].app.aumid == it.app.aumid;
    return k;
}
Scene fakeScene(const Design& d) {
    Scene s;
    s.look = fakeLook;
    if (d.labelText) s.look = [](const Item& i, int px) {
        ItemLook k = fakeLook(i, px);
        if (FakeWindow* w = i.kind == Kind::Window ? fake(i.hwnd) : nullptr) k.title = g_apps[w->app].app.name;
        return k;
    };
    s.quick.known = s.quick.internet = true;
    s.quick.net = QuickStatus::Wireless;
    s.quick.bars = 4;
    s.quick.volume = 45;
    s.quick.battery = 80;
    s.fresh = g_extras ? 2 : 0;
    s.media.id = L"player";
    s.media.playing = g_playing;
    s.media.previous = s.media.next = s.media.toggle = true;
    s.load.cpu = 23;
    s.load.memory = 58;
    for (int i = 0; i < 30; i++) s.load.past.push_back(18 + (i * 37 % 29) + (i > 11 && i < 17 ? 40 : 0));
    GetLocalTime(&s.now);
    std::vector<int> order = g_pins;
    std::vector<const FakeWindow*> wins;
    for (auto& w : g_wins) wins.push_back(&w);
    std::sort(wins.begin(), wins.end(), [](auto* a, auto* b) { return a->id < b->id; });   // buttons keep their order
    for (auto* w : wins) if (std::find(order.begin(), order.end(), w->app) == order.end()) order.push_back(w->app);
    for (int a : order) {
        bool any = false;
        size_t first = s.apps.size();
        for (auto* w : wins) {
            if (w->app != a || (w->other && !d.allMonitors)) continue;
            if (any && d.group) {
                Item& i = s.apps.back();
                i.all.push_back(w->id);
                if (!w->min) i.hwnd = w->id;
                continue;
            }
            Item i;
            i.kind = Kind::Window;
            i.hwnd = w->id;
            i.all = {w->id};
            s.apps.push_back(i);
            any = true;
        }
        if (!any && d.pins && std::find(g_pins.begin(), g_pins.end(), a) != g_pins.end()) {
            Item i;
            i.kind = Kind::Pin;
            i.app = g_apps[a].app;
            s.apps.push_back(i);
        }
        if (first < s.apps.size()) s.apps[first].slot = std::to_wstring(a);
    }
    if (d.labelsFor)
        for (auto& i : s.apps) if (i.kind == Kind::Window) i.wide = std::find(i.all.begin(), i.all.end(), g_front) != i.all.end();
    for (int k = 0; k < 2; k++) {
        Item i;
        i.kind = Kind::Icon;
        i.hwnd = (HWND)(UINT_PTR)(10 + k);
        i.id = (UINT)(g_apps.size() - 1 - k);
        s.icons.push_back(i);
    }
    return s;
}

static BitmapPtr wallpaper() {
    static BitmapPtr own;
    static bool looked = false;
    if (g_wall) return nullptr;
    if (!looked) {
        looked = true;
        wchar_t f[MAX_PATH] = L"";
        SystemParametersInfoW(SPI_GETDESKWALLPAPER, MAX_PATH, f, 0);
        Bitmap raw(f);
        if (f[0] && raw.GetLastStatus() == Ok && raw.GetWidth()) {
            double k = min(1.0, 1600.0 / raw.GetWidth());
            own = std::make_shared<Bitmap>((int)(raw.GetWidth() * k), max(1, (int)(raw.GetHeight() * k)), PixelFormat32bppPARGB);
            Graphics g(own.get());
            g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
            g.DrawImage(&raw, 0, 0, own->GetWidth(), own->GetHeight());
        }
    }
    return own;
}
static void drawWallNow(Graphics& g, const RECT& r);
static void drawWall(Graphics& g, const RECT& r) {   // drawn once per size, then copied
    static std::unique_ptr<Bitmap> kept;
    static int kind = -1;
    int w = r.right - r.left, h = r.bottom - r.top;
    if (w <= 0 || h <= 0) return;
    if (!kept || kind != g_wall || (int)kept->GetWidth() != w || (int)kept->GetHeight() != h) {
        kept = std::make_unique<Bitmap>(w, h, PixelFormat32bppPARGB);
        kind = g_wall;
        Graphics k(kept.get());
        k.SetSmoothingMode(SmoothingModeAntiAlias);
        k.SetInterpolationMode(InterpolationModeHighQualityBicubic);
        drawWallNow(k, {0, 0, w, h});
    }
    GraphicsState st = g.Save();
    g.SetInterpolationMode(InterpolationModeNearestNeighbor);
    g.SetCompositingMode(CompositingModeSourceCopy);
    g.DrawImage(kept.get(), (INT)r.left, (INT)r.top, w, h);
    g.Restore(st);
}
static void drawWallNow(Graphics& g, const RECT& r) {
    RectF f((float)r.left, (float)r.top, (float)(r.right - r.left), (float)(r.bottom - r.top));
    if (BitmapPtr w = wallpaper()) {
        float k = max(f.Width / w->GetWidth(), f.Height / w->GetHeight()), sw = f.Width / k, sh = f.Height / k;
        g.DrawImage(w.get(), f, (w->GetWidth() - sw) / 2, (w->GetHeight() - sh) / 2, sw, sh, UnitPixel);
        return;
    }
    bool light = g_wall == 1;
    LinearGradientBrush b(PointF(f.X - 1, f.Y - 1), PointF(f.X + f.Width, f.Y + f.Height), light ? Color(222, 233, 248) : Color(18, 30, 62),
                          light ? Color(246, 226, 214) : Color(76, 32, 92));
    g.FillRectangle(&b, f);
    for (int i = 0; i < 4; i++) {   // soft shapes, so that see-through bars have something behind them
        SolidBrush s(light ? Color(60, 255, 255 - i * 14, 255 - i * 30) : Color(38, 90 + i * 40, 120, 255 - i * 34));
        float z = f.Width * (0.24f + 0.07f * i);
        g.FillEllipse(&s, f.X + f.Width * (0.04f + 0.25f * i) - z / 4, f.Y + f.Height * (0.75f - 0.17f * (i % 3)), z, z);
    }
}

static RECT workArea(const RECT& desk, const RECT& strip, const Design& d) {
    RECT r = desk;
    if (!d.reserve || d.autoHide || d.none) return r;
    int gap = g_bar.px(d.away);
    if (d.edge == 0) r.bottom = strip.top - gap;
    if (d.edge == 1) r.top = strip.bottom + gap;
    if (d.edge == 2) r.left = strip.right + gap;
    if (d.edge == 3) r.right = strip.left - gap;
    return r;
}
static RECT windowRect(const FakeWindow& w, const RECT& work) {
    if (w.max) return work;
    int W = work.right - work.left, H = work.bottom - work.top;
    return rect(work.left + (int)(w.x * W), work.top + (int)(w.y * H), (int)(w.w * W), (int)(w.h * H));
}

static void drawWindows(Graphics& g, const RECT& work, float u) {
    for (auto& w : g_wins) {
        if (w.min || w.other) continue;
        RECT r = windowRect(w, work);
        bool front = w.id == g_front;
        if (!w.max) { RECT s = r; InflateRect(&s, (int)(3 * u), (int)(3 * u)); OffsetRect(&s, 0, (int)(2 * u)); fillRound(g, s, 9 * u, Color(front ? 70 : 36, 0, 0, 0)); }
        fillRound(g, r, w.max ? 0 : 7 * u, front ? Color(250, 251, 253) : Color(233, 235, 240));
        RECT t = {r.left + (int)(32 * u), r.top, r.right - (int)(64 * u), r.top + (int)(30 * u)};
        g.DrawImage(g_apps[w.app].icon.get(), RectF(r.left + 9 * u, r.top + 7 * u, 16 * u, 16 * u));
        drawText(g, w.title, t, L"Segoe UI", 12 * u, false, front ? Color(30, 32, 38) : Color(130, 134, 145));
        Pen p(front ? Color(70, 74, 84) : Color(160, 164, 174), max(1.0f, 1.2f * u));
        float x = r.right - 18 * u, y = r.top + 15 * u;
        g.DrawLine(&p, x - 4 * u, y - 4 * u, x + 4 * u, y + 4 * u);
        g.DrawLine(&p, x - 4 * u, y + 4 * u, x + 4 * u, y - 4 * u);
        g.DrawRectangle(&p, x - 28 * u, y - 4 * u, 8 * u, 8 * u);
        SolidBrush b(front ? Color(226, 230, 238) : Color(220, 223, 230));
        float left = r.left + 16 * u, wide = r.right - r.left - 32 * u;
        for (int i = 0; i < 8; i++) {
            float ly = r.top + (46 + i * 22) * u;
            if (ly + 12 * u > r.bottom - 8 * u) break;
            g.FillRectangle(&b, left, ly, wide * (0.95f - 0.12f * ((i * 5 + w.app) % 5)), 10 * u);
        }
    }
}

static const PanelKind *g_panel, *g_panelWas;   // the one that opened last; the one that was open when the mouse went down
static void openPanel(const PanelKind& kind, const Item& it, const wchar_t* about) {
    if (g_panelWas == &kind) return;   // a second click only closes it
    RECT r = it.rc;
    OffsetRect(&r, g_barRc.left, g_barRc.top);
    MapWindowPoints(g_wnd, nullptr, (POINT*)&r, 2);
    if (*about) note(about);
    g_later = [&kind, r] {
        static bool first = true;   // the names of apps and the state of the network, which the bars always know
        if (first) statusStart();
        first = false;
        refreshWindows();
        g_theme = g_bar.theme;
        g_panel = &kind;
        panelToggle(kind, MonitorFromWindow(g_wnd, MONITOR_DEFAULTTONEAREST), g_dpi, r, g_bar.d.edge);
    };
}

static bool preview(const RECT& area) {   // true when the mouse is over it
    Design& d = g_d;
    int W = area.right - area.left, H = area.bottom - area.top;
    // Actual size: a piece of screen as large as this area. Whole screen: all of the monitor, scaled down.
    const Monitor* m = nullptr;
    for (auto& o : g_monitors) if (o.id == g_target || !m) m = &o;
    double shrink = 1;
    g_desk = area;
    if (g_zoom && m) {
        double mw = (m->rc.right - m->rc.left) * 96.0 / m->dpi, mh = (m->rc.bottom - m->rc.top) * 96.0 / m->dpi;
        shrink = min(W / mw, H / mh) * 96 / g_dpi;
        int w = (int)(mw * shrink * g_dpi / 96), h = (int)(mh * shrink * g_dpi / 96);
        g_desk = rect(area.left + (W - w) / 2, area.top + (H - h) / 2, w, h);
    }
    const RECT& k = g_desk;
    bool side = d.edge >= 2;
    if (g_opening >= 0 && g_now > g_opensAt) {   // an app takes a moment to start, so that its icon can show it
        double o = (g_wins.size() % 6) * 0.05;
        int app = g_opening;
        g_opening = -1;
        toFront(openWindow(app, g_apps[app].app.name, 0.14 + o, 0.08 + o, 0.42, 0.52).id);
    }
    if (g_bar.d.edge != d.edge) { g_bar.acts.clear(); g_bar.bodyLen = 0; }
    g_bar.d = d;
    g_bar.theme = themeOf(d);
    g_scene = fakeScene(d);
    UINT dpiWas = g_bar.dpi;
    int room = side ? k.bottom - k.top : k.right - k.left, thick, gap;
    RECT strip;
    for (;; shrink *= 0.9) {   // a piece of screen is too low for a bar at the side: smaller until its buttons fit
        g_bar.dpi = max(8, (int)(g_dpi * shrink));
        thick = max(4, g_bar.px(d.height));
        gap = g_bar.px(d.away);
        strip = k;
        if (d.edge == 0) { strip.bottom -= gap; strip.top = strip.bottom - thick; }
        if (d.edge == 1) { strip.top += gap; strip.bottom = strip.top + thick; }
        if (d.edge == 2) { strip.left += gap; strip.right = strip.left + thick; }
        if (d.edge == 3) { strip.right -= gap; strip.left = strip.right - thick; }
        g_bar.size = {strip.right - strip.left, strip.bottom - strip.top};
        layoutBar(g_bar, g_scene, room);
        bool squeezed = false;
        for (auto& i : g_bar.items) squeezed |= (i.kind == Kind::Pin || i.kind == Kind::Window) && i.rc.bottom - i.rc.top < g_bar.px(d.button);
        if (!side || g_zoom || !squeezed || shrink < 0.35) break;
    }
    float u = g_bar.dpi / 96.0f;
    if (dpiWas != g_bar.dpi || g_bar.space != room) { g_bar.acts.clear(); g_bar.bodyLen = 0; }
    g_bar.space = room;
    g_bar.realLength = 0;
    if (m && !g_zoom && !d.fit) {   // this piece of screen is shorter than the monitor
        int all = MulDiv(side ? m->rc.bottom - m->rc.top : m->rc.right - m->rc.left, g_bar.dpi, m->dpi);
        if (all > room) g_bar.realLength = (side ? g_bar.size.cy : g_bar.size.cx) + (all - room) * d.length / 100;
    }
    g_bar.from = (room - (side ? g_bar.size.cy : g_bar.size.cx)) / 2;
    settleBar(g_bar, g_scene);
    g_barRc = strip;
    if (side) { g_barRc.top += (room - g_bar.size.cy) / 2; g_barRc.bottom = g_barRc.top + g_bar.size.cy; }
    else { g_barRc.left += (room - g_bar.size.cx) / 2; g_barRc.right = g_barRc.left + g_bar.size.cx; }
    RECT work = workArea(k, strip, d);

    // --- the mouse on the pretend desktop
    bool here = inside(k);
    POINT at = {g_in.p.x - g_barRc.left, g_in.p.y - g_barRc.top};
    RECT reach = strip;
    if (d.edge == 0) reach.bottom = k.bottom;
    if (d.edge == 1) reach.top = k.top;
    if (d.edge == 2) reach.left = k.left;
    if (d.edge == 3) reach.right = k.right;
    RECT edge = reach;
    if (g_shown < 0.5f) {
        if (d.edge == 0) edge.top = k.bottom - px(5);
        if (d.edge == 1) edge.bottom = k.top + px(5);
        if (d.edge == 2) edge.right = k.left + px(5);
        if (d.edge == 3) edge.left = k.right - px(5);
    }
    ULONGLONG now = GetTickCount64();
    bool wantBar = !g_full && !d.none && (!d.autoHide || (here && PtInRect(&edge, g_in.p)) || g_startOpen);
    if (g_full && g_startOpen && !d.none) wantBar = true;
    if (wantBar) g_leftBar = now;
    static double drawnAt;
    float dt = g_barMoves ? (float)min(0.05, g_now - drawnAt) : 1 / 120.0f;
    drawnAt = g_now;
    float goal = wantBar || (!g_full && !d.none && now - g_leftBar < (ULONGLONG)d.hideDelay) ? 1.0f : 0.0f;
    g_barMoves = false;
    if (g_shown != goal) {
        float step = moves(d) ? dt / 0.18f : 1;
        g_shown = goal > g_shown ? min(goal, g_shown + step) : max(goal, g_shown - step);
        g_barMoves = true;
    }
    if (!wantBar && goal > 0) g_barMoves = true;
    bool overBar = here && g_shown > 0.9f && PtInRect(&g_barRc, g_in.p);
    int hot = mouseOn(g_bar, at, overBar && g_dragWin < 0 && g_held.kind == Kind::None);
    g_bar.hot = hot;
    if (g_in.pressed && here && !overBar) {
        bool inMenu = g_startOpen;
        g_startOpen = false;
        for (int i = (int)g_wins.size(); i-- > 0 && !inMenu && !g_full;) {
            FakeWindow& w = g_wins[i];
            RECT r = windowRect(w, work);
            if (w.min || w.other || !PtInRect(&r, g_in.p)) continue;
            RECT x = {r.right - (int)(32 * u), r.top, r.right, r.top + (int)(30 * u)}, big = {x.left - (int)(28 * u), x.top, x.left, x.bottom};
            HWND id = w.id;
            if (PtInRect(&x, g_in.p)) { g_wins.erase(g_wins.begin() + i); nextFront(); break; }
            if (PtInRect(&big, g_in.p)) w.max = !w.max;
            else if (g_in.p.y < r.top + 30 * u && !w.max) {
                g_active = L"window";
                g_dragX = w.x - (double)g_in.p.x / (work.right - work.left);
                g_dragY = w.y - (double)g_in.p.y / (work.bottom - work.top);
                g_dragWin = 1;
            }
            toFront(id);
            break;
        }
        g_again = true;
    }
    if (g_dragWin >= 0) {
        if (FakeWindow* w = fake(g_front)) {
            w->x = min(0.95, max(-0.3, g_dragX + (double)g_in.p.x / (work.right - work.left)));
            w->y = min(0.95, max(0.0, g_dragY + (double)g_in.p.y / (work.bottom - work.top)));
        }
        if (!g_in.down) g_dragWin = -1;
    }
    if (g_in.pressed) { g_panelWas = panelMonitor() ? g_panel : nullptr; panelClose(); }
    if (g_in.pressed && overBar && (hot < 0 || d.clickButtons)) clickOn(g_bar, at);
    if (g_in.pressed && overBar && hot >= 0) {
        g_press = hot;
        g_pressAt = g_in.p;
        g_active = L"bar";
        Act& a = g_bar.acts[hot];
        a.press = max(a.press, 0.6f);
        a.tap = 0;
        a.tapAt = side ? POINT{at.x, at.y + g_bar.from} : POINT{at.x + g_bar.from, at.y};
    }
    if (g_press >= (int)g_bar.items.size()) g_press = -1;
    if (g_press >= 0 && g_in.down && (abs(g_in.p.x - g_pressAt.x) > px(6) || abs(g_in.p.y - g_pressAt.y) > px(6))) {
        Item it = g_bar.items[g_press];
        Kind k = it.kind == Kind::Pin || it.kind == Kind::Window ? Kind::Apps : it.kind == Kind::Icon ? Kind::Tray : it.kind;
        SIZE z = {widthOf(partLabel(k), 12) + px(22), px(34)};
        holdPart(k, it.zone, it.part, {z.cx / 2, z.cy / 2}, z);
        g_press = -1;
        g_startOpen = false;
        g_again = true;
    }
    bool act = g_press >= 0 && g_in.released && overBar && hot == g_press;
    if (g_in.released) g_press = -1;
    g_bar.down = g_press;
    RECT dropMark = {};
    if (g_held.kind != Kind::None && here && g_shown > 0.9f && PtInRect(&reach, g_in.p)) {
        // The area whose parts are under the mouse, or else the nearest third of the bar
        int lo[3], hi[3], mouse = side ? at.y : at.x, whole = side ? g_bar.size.cy : g_bar.size.cx, zone = -1;
        for (int z = 0; z < 3; z++) { lo[z] = INT_MAX; hi[z] = INT_MIN; }
        for (auto& i : g_bar.items) {
            lo[i.zone] = min(lo[i.zone], (int)(side ? i.rc.top : i.rc.left));
            hi[i.zone] = max(hi[i.zone], (int)(side ? i.rc.bottom : i.rc.right));
        }
        for (int z = 0; z < 3; z++) if (mouse >= lo[z] - px(12) && mouse <= hi[z] + px(12)) zone = z;
        if (zone < 0 && d.fit) {
            int best = INT_MAX;
            for (int z = 0; z < 3; z++) if (lo[z] <= hi[z]) { int far_ = mouse < lo[z] ? lo[z] - mouse : mouse - hi[z]; if (far_ < best) { best = far_; zone = z; } }
        }
        if (zone < 0) zone = max(0, min(2, mouse * 3 / max(1, whole)));
        int to = 0, x = -1;   // before the first part whose middle is beyond the mouse
        std::map<int, std::pair<int, int>> room;
        for (auto& i : g_bar.items) if (i.zone == zone) {
            int a = side ? i.rc.top : i.rc.left, b = side ? i.rc.bottom : i.rc.right;
            auto r = room.insert({i.part, {a, b}});
            if (!r.second) r.first->second = {min(a, r.first->second.first), max(b, r.first->second.second)};
        }
        for (auto& r : room) {
            if ((r.second.first + r.second.second) / 2 >= mouse) { if (x < 0) x = r.second.first; break; }
            to = r.first + 1;
            x = -1;
            auto next = room.upper_bound(r.first);
            x = next == room.end() ? r.second.second : next->second.first;
            if (next != room.end() && (next->second.first + next->second.second) / 2 < mouse) x = -1;
        }
        if (room.empty()) x = zone == 0 ? g_bar.px(d.inset) : zone == 2 ? whole - g_bar.px(d.inset) : whole / 2;
        g_held.zone = zone;
        g_held.at = to;
        dropMark = side ? rect(g_barRc.left + px(2), g_barRc.top + x - px(1), g_bar.size.cx - px(4), px(3))
                        : rect(g_barRc.left + x - px(1), g_barRc.top + px(2), px(3), g_bar.size.cy - px(4));
    }
    if (act) {
        Item it = g_bar.items[hot];
        bool start = false;
        switch (it.kind) {
        case Kind::Start: start = !g_startOpen; break;
        case Kind::Pin:
            for (int i = 0; i < (int)g_apps.size(); i++)
                if (g_apps[i].app.target == it.app.target && g_apps[i].app.aumid == it.app.aumid) {
                    g_opening = i;
                    g_opensAt = g_now + (moves(d) && d.starting != 3 ? 1.2 : 0);
                    break;
                }
            break;
        case Kind::Window: {
            auto in = std::find(it.all.begin(), it.all.end(), g_front);
            if (it.all.size() > 1) toFront(in == it.all.end() || in + 1 == it.all.end() ? it.all[0] : in[1]);
            else if (in != it.all.end()) { if (!d.click) { fake(g_front)->min = true; nextFront(); } }
            else toFront(it.hwnd);
            break;
        }
        case Kind::Desktop: {
            bool any = false;
            for (auto& w : g_wins) any |= !w.min && !w.other;
            for (auto& w : g_wins) if (!w.other) w.min = any;
            nextFront();
            break;
        }
        case Kind::Music: if (it.id == 1) g_playing = !g_playing; break;
        case Kind::Load: note(L"Opens Task Manager on the real bar."); break;
        case Kind::Own1: case Kind::Own2: case Kind::Own3: {
            const std::wstring& open = d.*ownPart(ownIndex(it.kind)).open;
            note(open.empty() ? L"A right click leads to its settings." : tr(L"On the real bar this opens %1", open));
            break;
        }
        // These panels are ours, so the preview opens the real ones.
        case Kind::Quick:
            if (d.panel == 1) note(L"Opens Windows' quick settings on the real bar.");
            else openPanel(kSoundPanel, it, d.panel ? L"This is the real panel: it changes your volume." : L"The real panel, for monitors where Windows cannot show its own.");
            break;
        case Kind::Clock:
            if (d.calendar == 1) note(L"Opens Windows' calendar on the real bar.");
            else openPanel(kCalendarPanel, it, d.calendar ? L"" : L"The main monitor opens Windows' own calendar instead.");
            break;
        case Kind::Icon: case Kind::Tray: case Kind::Bell: case Kind::Search: case Kind::TaskView: case Kind::Widgets:
            for (auto& p : parts()) if (p.kind == (it.kind == Kind::Icon ? Kind::Tray : it.kind)) note(tr(L"%1 opens on the real bar.", tr(p.label)));
            break;
        default: break;
        }
        g_startOpen = start;
        g_again = true;
    }

    if (g_in.right && here) {   // straight to the settings of what is under the mouse
        int page = overBar ? pageOf(L"Background") : -1;
        if (hot >= 0) {
            switch (g_bar.items[hot].kind) {
            case Kind::Pin: case Kind::Window: page = pageOf(L"App buttons"); break;
            case Kind::Clock: page = pageOf(L"Clock"); break;
            case Kind::Start: page = pageOf(L"Start button"); break;
            case Kind::Icon: case Kind::Tray: case Kind::Quick: case Kind::Bell: case Kind::Load: page = pageOf(L"Tray and extras"); break;
            case Kind::Own1: case Kind::Own2: case Kind::Own3: page = pageOf(L"Own parts"); break;
            default: page = pageOf(L"Layout"); break;
            }
        }
        if (page >= 0) openPage(page);
    }

    g_barMoves |= stepBar(g_bar, dt);
    if (g_bar.fxLive || answers(d)) g_barMoves |= stepEffects(g_bar, true) < 1e8;
    if (g_opening >= 0) g_barMoves = true;

    // --- drawing it
    if (!drawn(area)) return here;
    static std::vector<unsigned> desk;   // the pretend desktop without the bar, drawn when something on it changes
    static std::wstring deskIs;
    int kw = k.right - k.left, kh = k.bottom - k.top;
    if (kw <= 0 || kh <= 0) return here;
    RECT start = {};
    for (auto& i : g_bar.items) if (i.kind == Kind::Start) start = i.rc;
    std::wstring is = std::to_wstring(kw) + L" " + std::to_wstring(kh) + L" " + std::to_wstring(g_wall) + L" " + std::to_wstring(u) + L" " + std::to_wstring(work.left - k.left) + L" " + std::to_wstring(work.top - k.top) + L" " +
                      std::to_wstring(work.right - k.left) + L" " + std::to_wstring(work.bottom - k.top) + (g_full ? L" full" : L"");
    if (g_startOpen) is += L" start " + std::to_wstring(g_barRc.left + start.left) + L" " + std::to_wstring(g_barRc.top + start.top) + L" " + std::to_wstring(d.edge) + (g_bar.theme.light ? L"l" : L"d");
    for (auto& w : g_wins) if (!w.min && !w.other) is += L"|" + std::to_wstring((UINT_PTR)w.id) + L" " + std::to_wstring(w.x) + L" " + std::to_wstring(w.y) + (w.max ? L"m" : L"") + (w.id == g_front ? L"f" : L"");
    bool newDesk = is != deskIs || desk.size() != (size_t)kw * kh;
    if (newDesk) {
        deskIs = is;
        desk.assign((size_t)kw * kh, 0);
        Bitmap canvas(kw, kh, kw * 4, PixelFormat32bppPARGB, (BYTE*)desk.data());
        Graphics g(&canvas);
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
        g.TranslateTransform((float)-k.left, (float)-k.top);
        drawWall(g, k);
        if (!g_full) drawWindows(g, work, u);
        else {
            SolidBrush b(Color(10, 12, 16));
            g.FillRectangle(&b, (INT)k.left, (INT)k.top, (INT)(k.right - k.left), (INT)(k.bottom - k.top));
            drawText(g, tr(L"A full-screen game or video"), k, L"Segoe UI", 20 * u, false, Color(120, 128, 145), 1);
        }
        if (g_startOpen) {
            int w = (int)(360 * u), h = min((int)(380 * u), (int)(k.bottom - k.top) * 7 / 10);
            RECT b = start.right ? start : RECT{0, 0, g_barRc.right - g_barRc.left, g_barRc.bottom - g_barRc.top};
            OffsetRect(&b, g_barRc.left, g_barRc.top);
            int x = (b.left + b.right - w) / 2, y = (b.top + b.bottom - h) / 2, o = (int)(10 * u);
            if (d.edge == 0) y = g_barRc.top - h - o;
            if (d.edge == 1) y = g_barRc.bottom + o;
            if (d.edge == 2) x = g_barRc.right + o;
            if (d.edge == 3) x = g_barRc.left - w - o;
            x = max((int)k.left + o, min(x, (int)k.right - w - o));
            y = max((int)k.top + o, min(y, (int)k.bottom - h - o));
            RECT r = rect(x, y, w, h);
            fillRound(g, r, 10 * u, g_bar.theme.light ? Color(248, 248, 250) : Color(38, 40, 48));
            Color c = g_bar.theme.light ? Color(40, 42, 50) : Color(235, 236, 240);
            drawText(g, L"Start", {r.left + 2 * o, r.top + o, r.right, r.top + 4 * o}, L"Segoe UI", 15 * u, true, c);
            for (int i = 0; i < (int)g_apps.size(); i++)
                g.DrawImage(g_apps[i].icon.get(), RectF(r.left + (24 + i % 4 * 82) * u, r.top + (56 + i / 4 * 84) * u, 40 * u, 40 * u));
        }
    }

    // The bar as it is now, and where it lies while it slides in or out
    bool alive = movesBehind(d) && g_shown > 0.01f, show = alive && g_now - g_showed >= showPause(d, g_bar.stirred()) - 0.002;
    if (show) g_showed = g_now;
    RECT part = {};
    if (g_shown > 0.01f) part = g_canvas.paint(g_bar, g_scene, show);
    SIZE z = g_canvas.size();
    float out = g_shown * g_shown * (3 - 2 * g_shown);
    int travel = (int)((1 - out) * (thick + gap));
    int dx = d.edge == 2 ? -travel : d.edge == 3 ? travel : 0, dy = d.edge == 0 ? travel : d.edge == 1 ? -travel : 0;
    RECT inPic = g_canvas.bar(), pic = rect(strip.left - (side ? inPic.left : 0) + dx, strip.top - (side ? 0 : inPic.top) + dy, z.cx, z.cy);
    if (g_shown <= 0.01f) pic = {};
    static RECT picWas, markWas;
    static bool hintWas;
    bool hint = g_shown <= 0.01f && !g_full;
    RECT dirty = part;
    if (!IsRectEmpty(&part)) OffsetRect(&dirty, pic.left, pic.top);
    auto also = [&](const RECT& r) { RECT sum; UnionRect(&sum, &dirty, &r); dirty = sum; };
    if (!sameRect(pic, picWas)) { also(pic); also(picWas); }
    if (!sameRect(dropMark, markWas)) { also(dropMark); also(markWas); }
    if (newDesk || hint != hintWas) dirty = k;
    static int strengthWas = 100;
    int strength = d.faint >= 100 || g_held.kind != Kind::None ? 100 : (int)std::lround(d.faint + (100 - d.faint) * g_bar.near_);
    if (strength != strengthWas) { also(pic); strengthWas = strength; }
    picWas = pic;
    markWas = dropMark;
    hintWas = hint;
    IntersectRect(&g_changed, &dirty, &k);
    RECT was = g_paint, clip = g_clip;
    if (g_only) g_paint = g_changed;   // the rest of the window stays as it is
    if (IsRectEmpty(&g_paint)) { g_paint = was; return here; }
    g_clip = k;
    put(k, desk.data(), kw, false);
    if (g_shown > 0.01f && blurs(d)) {   // a rough stand-in for the blur Windows does
        RECT b = inPic;
        OffsetRect(&b, pic.left, pic.top);
        Graphics& g = *g_g;
        int sw = max(2L, (b.right - b.left) / 14), sh = max(2L, (b.bottom - b.top) / 14);
        Bitmap small_(sw, sh, PixelFormat32bppPARGB), whole(kw, kh, kw * 4, PixelFormat32bppPARGB, (BYTE*)desk.data());
        {
            Graphics s(&small_);
            s.SetInterpolationMode(InterpolationModeHighQualityBilinear);
            ImageAttributes a;
            a.SetWrapMode(WrapModeTileFlipXY);
            s.DrawImage(&whole, RectF(0, 0, (float)sw, (float)sh), (float)(b.left - k.left), (float)(b.top - k.top), (float)(b.right - b.left), (float)(b.bottom - b.top), UnitPixel, &a);
        }
        GraphicsPath p;
        float c = max(1.0f, min((float)g_bar.px(d.corner) * 2, (float)min(b.right - b.left, b.bottom - b.top)));
        p.AddArc((float)b.left, (float)b.top, c, c, 180, 90);
        p.AddArc(b.right - c, (float)b.top, c, c, 270, 90);
        p.AddArc(b.right - c, b.bottom - c, c, c, 0, 90);
        p.AddArc((float)b.left, b.bottom - c, c, c, 90, 90);
        p.CloseFigure();
        GraphicsState st = g.Save();
        g.SetClip(Rect(g_paint.left, g_paint.top, g_paint.right - g_paint.left, g_paint.bottom - g_paint.top));
        g.SetClip(&p, CombineModeIntersect);
        g.SetInterpolationMode(InterpolationModeHighQualityBilinear);
        ImageAttributes a;
        a.SetWrapMode(WrapModeTileFlipXY);
        g.DrawImage(&small_, RectF((float)b.left, (float)b.top, (float)(b.right - b.left), (float)(b.bottom - b.top)), 0, 0, (float)sw, (float)sh, UnitPixel, &a);
        g.Restore(st);
    }
    if (g_shown > 0.01f && strength < 100) {
        static std::vector<unsigned> weak;
        weak.assign(g_canvas.pixels(), g_canvas.pixels() + (size_t)z.cx * z.cy);
        unsigned k = strength * 256 / 100;
        for (auto& c : weak) c = ((c & 0xFF00FF) * k >> 8 & 0xFF00FF) | ((c >> 8 & 0xFF00FF) * k & 0xFF00FF00);
        put(pic, weak.data(), z.cx, true);
    } else if (g_shown > 0.01f) put(pic, g_canvas.pixels(), z.cx, true);
    if (hint) {   // an empty preview would look broken
        const wchar_t* t = d.none ? L"No bar here. The windows of this monitor are on the main bar." : L"The bar is hidden. Move the mouse to this edge.";
        int w = widthOf(t) + px(28), h = px(28), o = px(10);
        int x = d.edge == 2 ? k.left + o : d.edge == 3 ? k.right - o - w : (k.left + k.right - w) / 2;
        int y = d.edge == 0 ? k.bottom - o - h : d.edge == 1 ? k.top + o : (k.top + k.bottom - h) / 2;
        box(rect(x, y, w, h), 14, Color(215, 20, 22, 28));
        say(t, rect(x, y, w, h), Color(235, 236, 240), 1);
    }
    if (dropMark.right) box(dropMark, 1, g_look.accent);
    outline(k, 0, g_look.line);
    g_paint = was;
    g_clip = clip;
    return here;
}

// ---- pop-ups: lists and the colour picker ------------------------------------------------
enum class Pop { None, List, Colour };
static Pop g_pop;
static RECT g_popRc;
static const Field* g_popField;
static std::vector<std::wstring> g_popList;
static std::function<void(int)> g_popPick;
static int g_popScroll, g_popOn;            // g_popOn: the entry that is chosen now
static double g_hue, g_sat, g_val;
static int g_alpha;
static bool g_popNew;

static void openPop(Pop p, const RECT& by, int w, int h) {
    g_pop = p;
    int x = min((int)by.left, g_clientW - w - px(8)), y = by.bottom + px(4);
    if (y + h > g_clientH - px(8)) y = max(px(8), (int)by.top - h - px(4));
    g_popRc = rect(max(px(8), x), y, w, min(h, g_clientH - px(16)));
    g_popScroll = 0;
    g_popNew = true;   // the click that opened it does not count for it
    g_focus.clear();
}
void openList(const RECT& by, std::vector<std::wstring> names, int current, std::function<void(int)> pick) {
    g_popList = std::move(names);
    g_popPick = std::move(pick);
    int wide = max((int)(by.right - by.left), px(200));
    for (auto& n : g_popList) wide = max(wide, min(widthOf(n, 13, true) + px(42), px(420)));   // long names are not cut
    // As tall as there is room for; when some do not fit, half an entry at the end says that there are more.
    int row = px(28), all = (int)g_popList.size() * row + px(8), room = max((int)(g_clientH - by.bottom), (int)by.top) - px(14);
    int high = min(all, min(room, 16 * row + px(8)));
    if (high < all) high = max(4, (high - px(8) - row / 2) / row) * row + row / 2 + px(8);
    openPop(Pop::List, by, wide, high);
    g_popOn = current;
    g_popScroll = high < all ? max(0, current * row - (high - px(8)) / 2 + row / 2) : 0;
}
static Color fromHsv(double h, double s, double v, int a = 255) {
    double f = h * 6 - std::floor(h * 6), p = v * (1 - s), q = v * (1 - f * s), t = v * (1 - (1 - f) * s);
    int i = (int)std::floor(h * 6) % 6;
    double c[6][3] = {{v, t, p}, {q, v, p}, {p, v, t}, {p, q, v}, {t, p, v}, {v, p, q}};
    return Color((BYTE)a, (BYTE)(c[i][0] * 255 + 0.5), (BYTE)(c[i][1] * 255 + 0.5), (BYTE)(c[i][2] * 255 + 0.5));
}
static void toHsv(const Color& c) {
    double r = c.GetR() / 255.0, g = c.GetG() / 255.0, b = c.GetB() / 255.0, hi = max({r, g, b}), lo = min({r, g, b}), d = hi - lo;
    g_val = hi;
    g_sat = hi > 0 ? d / hi : 0;
    if (d > 0) {
        g_hue = hi == r ? (g - b) / d : hi == g ? 2 + (b - r) / d : 4 + (r - g) / d;
        g_hue = g_hue / 6 + (g_hue < 0 ? 1 : 0);
    }
    g_alpha = c.GetA();
}
static bool hasAlpha(const Field& f) {
    return f.num == &Design::hover || f.num == &Design::active || f.num == &Design::flash || f.num == &Design::borderColour;
}
static Color autoColour(const Field& f) {   // what "automatic" means right now
    Design d = g_d;
    d.*f.num = 0;
    Theme t = themeOf(d);
    if (f.num == &Design::back) return t.bg;
    if (f.num == &Design::back2) return t.bg2;
    if (f.num == &Design::accent || f.num == &Design::markColour || f.num == &Design::startColour) return t.accent;
    if (f.num == &Design::hover) return t.hover;
    if (f.num == &Design::active) return t.active;
    if (f.num == &Design::flash) return t.flash;
    if (f.num == &Design::badge) return t.badge;
    if (f.num == &Design::borderColour) return t.border;
    if (f.num == &Design::show1 || f.num == &Design::show2) return showColour(d, t, f.num == &Design::show2);
    if (f.num == &Design::rimColour) return t.accent;
    return t.text;
}
static void setColour(const Color& c) { g_d.*g_popField->num = (int)((unsigned)max((int)c.GetA(), 1) << 24 | c.GetR() << 16 | c.GetG() << 8 | c.GetB()); }
static void chequer(const RECT& r) {
    HatchBrush b(HatchStyleLargeCheckerBoard, Color(190, 190, 190), Color(240, 240, 240));
    g_g->FillRectangle(&b, (INT)r.left, (INT)r.top, (INT)(r.right - r.left), (INT)(r.bottom - r.top));
}

static void colourPop(const RECT& r) {
    const Field& f = *g_popField;
    int pad = px(12), w = r.right - r.left - 2 * pad, x = r.left + pad, y = r.top + pad;
    RECT sv = rect(x, y, w, px(120));
    if (clicked(sv)) g_active = L"sv";
    if (g_active == L"sv" && (g_in.down || g_in.released)) {
        g_sat = min(1.0, max(0.0, (double)(g_in.p.x - sv.left) / w));
        g_val = 1 - min(1.0, max(0.0, (double)(g_in.p.y - sv.top) / px(120)));
        setColour(fromHsv(g_hue, g_sat, g_val, g_alpha));
    }
    SolidBrush hue(fromHsv(g_hue, 1, 1));
    Rect sr(sv.left, sv.top, w, px(120));
    g_g->FillRectangle(&hue, sr);
    LinearGradientBrush white(Point(sv.left - 1, 0), Point(sv.right, 0), Color(255, 255, 255, 255), Color(0, 255, 255, 255));
    g_g->FillRectangle(&white, sr);
    LinearGradientBrush black(Point(0, sv.top - 1), Point(0, sv.bottom), Color(0, 0, 0, 0), Color(255, 0, 0, 0));
    g_g->FillRectangle(&black, sr);
    float cx = (float)(sv.left + g_sat * w), cy = (float)(sv.top + (1 - g_val) * px(120));
    Pen ring(Color(255, 255, 255), (REAL)px(2)), ring2(Color(0, 0, 0), (REAL)px(1));
    g_g->DrawEllipse(&ring, cx - px(6), cy - px(6), (REAL)px(12), (REAL)px(12));
    g_g->DrawEllipse(&ring2, cx - px(7), cy - px(7), (REAL)px(14), (REAL)px(14));
    y += px(130);
    RECT hr = rect(x, y, w, px(14));
    if (clicked(hr)) g_active = L"hue";
    if (g_active == L"hue" && (g_in.down || g_in.released)) {
        g_hue = min(0.9999, max(0.0, (double)(g_in.p.x - hr.left) / w));
        if (g_sat < 0.02) g_sat = 0.7;   // on grey the hue would seem to do nothing
        if (g_val < 0.05) g_val = 0.7;
        setColour(fromHsv(g_hue, g_sat, g_val, g_alpha));
    }
    for (int i = 0; i < w; i += 2) {
        SolidBrush b(fromHsv(min(0.9999, (double)i / w), 1, 1));
        g_g->FillRectangle(&b, x + i, y, 2, px(14));
    }
    int hx = x + (int)(g_hue * w);
    box({hx - px(3), y - px(2), hx + px(3), y + px(16)}, 3, Color(255, 255, 255));
    outline({hx - px(3), y - px(2), hx + px(3), y + px(16)}, 3, Color(60, 60, 60));
    y += px(24);
    if (hasAlpha(f)) {
        say(L"Strength", rect(x, y, px(70), px(22)), g_look.dim, 0, 12);
        int v = MulDiv(g_alpha, 100, 255);
        if (slider(L"alpha", rect(x + px(66), y, w - px(66), px(22)), v, 1, 100)) { g_alpha = MulDiv(v, 255, 100); setColour(fromHsv(g_hue, g_sat, g_val, g_alpha)); }
        y += px(28);
    }
    static const DWORD swatch[] = {0xFFFFFFFF, 0xFFC8CCD4, 0xFF7B8190, 0xFF202020, 0xFF000000, 0xFFE5484D, 0xFFF76B15, 0xFFFFC53D,
                                   0xFF46A758, 0xFF12A594, 0xFF0090FF, 0xFF3E63DD, 0xFF6E56CF, 0xFFD6409F, 0xFF8D6E63, 0xFF0B1026};
    int cell = w / 8;
    for (int i = 0; i < 16; i++) {
        RECT q = rect(x + i % 8 * cell + px(2), y + i / 8 * px(24) + px(2), cell - px(4), px(20));
        Color c = colourOf((int)swatch[i]);
        box(q, 4, c);
        outline(q, 4, inside(q) ? g_look.accent : g_look.line);
        if (clicked(q)) { int a = g_alpha; toHsv(c); g_alpha = hasAlpha(f) ? a : 255; setColour(fromHsv(g_hue, g_sat, g_val, g_alpha)); }
    }
    y += px(56);
    Color now = g_d.*f.num ? colourOf(g_d.*f.num) : autoColour(f);
    wchar_t hex[16];
    _snwprintf(hex, 16, L"#%02X%02X%02X", now.GetR(), now.GetG(), now.GetB());
    std::wstring t = hex;
    if (textBox(L"hex", rect(x, y, px(92), px(28)), t, false)) {
        size_t s = t.find_first_not_of(L"# ");
        std::wstring h = s == std::wstring::npos ? L"" : t.substr(s);
        if (h.size() == 3) h = {h[0], h[0], h[1], h[1], h[2], h[2]};
        if (h.size() == 6 && h.find_first_not_of(L"0123456789abcdefABCDEF") == std::wstring::npos) {
            unsigned v = wcstoul(h.c_str(), nullptr, 16);
            toHsv(Color((BYTE)g_alpha, (BYTE)(v >> 16), (BYTE)(v >> 8), (BYTE)v));
            setColour(Color((BYTE)g_alpha, (BYTE)(v >> 16), (BYTE)(v >> 8), (BYTE)v));
        }
    }
    if (button(L"Automatic", rect(x + px(100), y, w - px(100), px(28)))) { g_d.*f.num = 0; toHsv(autoColour(f)); }
}
static void listPop(const RECT& r) {
    int row = px(28), all = (int)g_popList.size() * row, high = r.bottom - r.top - px(8);
    if (inside(r)) g_popScroll -= g_in.wheel * row * 2 / WHEEL_DELTA;
    g_popScroll = max(0, min(g_popScroll, all - high));
    RECT track = {r.right - px(11), r.top + px(6), r.right - px(4), r.bottom - px(6)};
    if (all > high) {
        int th = track.bottom - track.top, bh = max(px(24), th * high / all), by = track.top + MulDiv(th - bh, g_popScroll, all - high);
        static int grabbed;
        RECT grab = {track.left - px(3), track.top, r.right, track.bottom}, bar = {track.left, by, track.right - px(1), by + bh};
        if (clicked(grab)) { g_active = L"poplist"; grabbed = g_in.p.y >= by && g_in.p.y < by + bh ? g_in.p.y - by : bh / 2; }
        if (g_active == L"poplist") {
            g_popScroll = max(0, min(MulDiv(g_in.p.y - grabbed - track.top, all - high, max(1, th - bh)), all - high));
            bar.top = track.top + MulDiv(th - bh, g_popScroll, all - high);
            bar.bottom = bar.top + bh;
            g_again |= g_in.down;
        }
        box(bar, 3, g_active == L"poplist" || inside(grab) ? g_look.dim : g_look.line);
    }
    int right = r.right - (all > high ? px(14) : px(4));
    Region old;
    g_g->GetClip(&old);
    g_g->IntersectClip(Rect(r.left, r.top + px(4), r.right - r.left, high));
    int hit = -1;
    for (int i = g_popScroll / row; i < (int)g_popList.size(); i++) {
        RECT q = rect(r.left + px(4), r.top + px(4) + i * row - g_popScroll, right - r.left - px(4), row);
        if (q.top > r.bottom) break;
        if (inside(q) && g_active != L"poplist") box(q, 4, g_look.cardHot);
        if (i == g_popOn) box(rect(q.left, (q.top + q.bottom) / 2 - px(8), px(3), px(16)), 1, g_look.accent);
        RECT t = {q.left + px(8), q.top, q.right - px(8), q.bottom};
        say(g_popList[i], t, g_look.text, 0, 13, i == g_popOn);
        if (clicked(q) && g_active != L"poplist") hit = i;
    }
    g_g->SetClip(&old);
    if (hit >= 0) { g_pop = Pop::None; g_popPick(hit); g_again = true; }
}
static void popFrame() {
    RECT shade = g_popRc;
    InflateRect(&shade, px(4), px(4));
    box(shade, 10, Color(60, 0, 0, 0));
    box(g_popRc, 8, g_look.card);
    outline(g_popRc, 8, g_look.line);
    g_clip = g_popRc;
    if (g_pop == Pop::Colour) colourPop(g_popRc);
    else listPop(g_popRc);
}

// ---- pages ----------------------------------------------------------------------------------
static const wchar_t* kPages[] = {L"Designs", L"Layout", L"Size and place", L"Background", L"App buttons", L"App boxes", L"Effects", L"Animation", L"Clock", L"Start button", L"Tray and extras",
                                  L"Own pictures", L"Own parts", L"Text and colours", L"Mouse and clicks"};
enum { kAppsPage = 4, kBoxPage = 5, kShowPage = 7, kPicturePage = 11, kOwnPage = 12 };
static const int kPageCount = sizeof kPages / sizeof *kPages;
static int pageOf(const wchar_t* name) {
    for (int i = 0; i < kPageCount; i++) if (!lstrcmpW(kPages[i], name)) return i;
    return 0;
}
static std::wstring plain(std::wstring s) {   // spelling should not matter
    s = lower(s);
    for (auto& r : {std::make_pair(L"color", L"colour"), std::make_pair(L"center", L"centre"), std::make_pair(L"gray", L"grey")})
        for (size_t a = 0; (a = s.find(r.first, a)) != std::wstring::npos; a += lstrlenW(r.second)) s.replace(a, lstrlenW(r.first), r.second);
    static const wchar_t marked[] = L"ąćęłńóśźż", simple[] = L"acelnoszz";   // nor whether somebody types the Polish letters
    for (auto& c : s) if (const wchar_t* p = c ? wcschr(marked, c) : nullptr) c = simple[p - marked];
    return s;
}
bool finds(const std::wstring& text) {      // every word somebody looks for is somewhere in there
    std::wstring all = plain(text), q = plain(g_find) + L" ";
    for (size_t a = 0, b; (b = q.find(L' ', a)) != std::wstring::npos; a = b + 1) if (all.find(q.substr(a, b - a)) == std::wstring::npos) return false;
    return true;
}
static bool found(const Field& f, bool byPage) {   // every word has to be somewhere in its texts
    static const std::pair<int Design::*, const wchar_t*> more[] = {
        {&Design::opacity, L"transparent transparency see-through glass"}, {&Design::height, L"height size"}, {&Design::length, L"width"},
        {&Design::away, L"floating gap margin"}, {&Design::gradient, L"gradient"}, {&Design::appBox, L"border frame tile card button style"}, {&Design::hoverStyle, L"hover animation zoom"},
        {&Design::smooth, L"animation"}, {&Design::group, L"combine group"}, {&Design::mark, L"indicator underline"}, {&Design::autoHide, L"autohide auto-hide"},
        {&Design::border, L"border"}, {&Design::mode, L"theme"}, {&Design::hours, L"am pm"}, {&Design::percent, L"percent"}, {&Design::labels, L"labels text"},
        {&Design::show, L"animated background moving wallpaper aurora matrix equalizer music visualizer stars space christmas winter"}, {&Design::rim, L"glow border outline ring"}, {&Design::follow, L"cursor interactive animation glow trail pet"},
        {&Design::motion, L"animation smooth spring speed"}, {&Design::arrive, L"animation open"}, {&Design::starting, L"animation launch loading jump"},
        {&Design::attention, L"animation flash blink"}, {&Design::press, L"animation click"}, {&Design::clickShow, L"click effect interactive empty space fireworks explosion splash party animation"}, {&Design::clickHue, L"click effect"}, {&Design::showPower, L"animation background brightness"},
        {&Design::showSpeed, L"animation background"}, {&Design::show1, L"animation background"}, {&Design::show2, L"animation background"}, {&Design::rest, L"battery laptop"}};
    std::wstring all = f.label + std::wstring(L" ") + (byPage ? f.page : L"") + (f.type == Field::Choice ? std::wstring(L" ") + f.choices : L"");
    for (auto& m : more) if (f.num == m.first) all += std::wstring(L" ") + m.second;
    all += std::wstring(L" ") + tr(f.label) + (byPage ? std::wstring(L" ") + tr(f.page) : L"") + (f.type == Field::Choice ? std::wstring(L" ") + tr(f.choices) : L"");   // English words work as well
    return finds(all);
}
static void openPage(int n) { g_section = Section::Designer; g_page = n; g_scroll = 0; g_scrollAt = 0; g_focus.clear(); g_find.clear(); g_again = true; }
void openDesignerPage(const wchar_t* name) { openPage(pageOf(name)); }
void openSection(Section s) { g_section = s; g_scroll = 0; g_scrollAt = 0; g_focus.clear(); g_find.clear(); g_again = true; panelClose(); }
void pickMonitor(const std::wstring& id) { put(); g_target = id; take(); g_again = true; }

std::vector<std::wstring> split(const std::wstring& english) {
    const std::wstring s = tr(english);
    std::vector<std::wstring> v;
    size_t a = 0, b;
    while ((b = s.find(L'|', a)) != std::wstring::npos) { v.push_back(s.substr(a, b - a)); a = b + 1; }
    v.push_back(s.substr(a));
    return v;
}
static std::vector<std::wstring>& fontNames() {
    static std::vector<std::wstring> v;
    if (!v.empty()) return v;
    HDC dc = GetDC(nullptr);
    LOGFONTW f = {};
    f.lfCharSet = DEFAULT_CHARSET;
    EnumFontFamiliesExW(dc, &f, [](const LOGFONTW* l, const TEXTMETRICW*, DWORD kind, LPARAM p) -> int {
        if (l->lfFaceName[0] != L'@' && kind & TRUETYPE_FONTTYPE) ((std::vector<std::wstring>*)p)->push_back(l->lfFaceName);
        return 1;
    }, (LPARAM)&v, 0);
    ReleaseDC(nullptr, dc);
    std::sort(v.begin(), v.end());
    v.erase(std::unique(v.begin(), v.end()), v.end());
    if (v.empty()) v.push_back(L"Segoe UI");
    return v;
}
const wchar_t kIcons[] = L"Pictures, icons and programs\0*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.ico;*.exe;*.dll\0All files\0*.*\0";
const wchar_t kPictures[] = L"Pictures, animations and videos\0*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.ico;*.tif;*.tiff;*.webp;*.avif;*.heic;*.mp4;*.m4v;*.mov;*.wmv;*.avi;*.webm;*.mkv\0All files\0*.*\0";
bool pickFile(HWND owner, bool save, const wchar_t* filter, const wchar_t* ext, std::wstring& path) {
    wchar_t f[1024] = L"";
    lstrcpynW(f, path.c_str(), 1024);
    std::wstring kinds;   // pairs of a name and its endings, each with a 0 behind it
    for (bool name = true; *filter; filter += lstrlenW(filter) + 1, name = !name) kinds += std::wstring(name ? tr(filter) : filter) + L'\0';
    OPENFILENAMEW o = {sizeof o};
    o.hwndOwner = owner;
    o.lpstrFilter = kinds.c_str();
    o.lpstrFile = f;
    o.nMaxFile = 1024;
    o.lpstrDefExt = ext;
    o.Flags = OFN_NOCHANGEDIR | (save ? OFN_OVERWRITEPROMPT : OFN_FILEMUSTEXIST);
    if (!(save ? GetSaveFileNameW(&o) : GetOpenFileNameW(&o))) return false;
    path = f;
    return true;
}

static void arrow(int cx, int cy) {   // of a list that opens downwards
    float u = g_dpi / 96.0f, x = (float)cx, y = (float)cy;
    Pen pen(g_look.dim, 1.5f * u);
    pen.SetLineCap(LineCapRound, LineCapRound, DashCapRound);
    pen.SetLineJoin(LineJoinRound);
    PointF p[3] = {{x - 4 * u, y - 2 * u}, {x, y + 2 * u}, {x + 4 * u, y - 2 * u}};
    g_g->DrawLines(&pen, p, 3);
}

void chooser(const RECT& r, const std::vector<std::wstring>& names, int on, std::function<void(int)> pick) {
    on = max(0, min((int)names.size() - 1, on));
    box(r, 5, g_look.field);
    outline(r, 5, inside(r) ? g_look.dim : g_look.line);
    say(names[on], {r.left + px(10), r.top, r.right - px(24), r.bottom}, g_look.text, 0, 12);
    if (drawn(r)) arrow(r.right - px(13), (r.top + r.bottom) / 2);
    if (clicked(r)) openList(r, names, on, pick);
}
int heading(const RECT& r, int y, const std::wstring& t, const std::wstring& about) {
    say(t, rect(r.left + px(2), y + px(6), r.right - r.left, px(24)), g_look.text, 0, 14, true);
    if (about.empty()) return px(36);
    say(about, rect(r.left + px(2), y + px(28), r.right - r.left - px(4), px(20)), g_look.dim, 0, 12);
    return px(54);
}
RECT card(const RECT& r, const std::wstring& t, const std::wstring& about, BitmapPtr icon) {
    box(r, 8, inside(r) ? g_look.cardHot : g_look.card);
    int x = r.left + px(14), mid = (r.top + r.bottom) / 2;
    if (icon) {
        if (drawn(r)) g_g->DrawImage(icon.get(), x, mid - px(14), px(28), px(28));
        x += px(40);
    }
    RECT right = {max((LONG)x, r.right - px(14) - max(px(220), (int)(r.right - r.left) * 2 / 5)), mid - px(15), r.right - px(14), mid + px(15)};
    RECT words = {x, r.top, right.left - px(10), r.bottom};
    if (about.empty()) say(t, words, g_look.text);
    else {
        say(t, {words.left, mid - px(20), words.right, mid + px(1)}, g_look.text);
        say(about, {words.left, mid - px(1), words.right, mid + px(19)}, g_look.dim, 0, 11);
    }
    return right;
}

static void fieldRow(const Field& f, const RECT& r) {
    static const Design standard;
    std::wstring id = f.key;
    box(r, 8, inside(r) ? g_look.cardHot : g_look.card);
    int pad = px(14), mid = (r.top + r.bottom) / 2, wide = r.right - r.left;
    bool changed = f.num ? g_d.*f.num != standard.*f.num : g_d.*f.str != standard.*f.str;
    int control = min(px(220), wide / 2), named = widthOf(f.label) + px(4);
    if (f.type != Field::Toggle) control = min(control, max(px(176), wide - 2 * pad - px(8) - named));   // a long name gets a little of its room
    RECT label = {r.left + pad, r.top, r.right - pad - control - px(8), r.bottom}, c = {r.right - pad - control, mid - px(14), r.right - pad, mid + px(14)};
    if (f.type == Field::Toggle) label.right = r.right - pad - px(46);
    if (changed) {
        RECT reset = {r.left + px(3), mid - px(8), r.left + px(13), mid + px(8)}, dot = {r.left + px(5), mid - px(3), r.left + px(11), mid + px(3)};
        InflateRect(&dot, inside(reset) ? px(2) : 0, inside(reset) ? px(2) : 0);
        box(dot, 5, g_look.accent);   // a changed setting; click the dot to undo just this one
        if (inside(reset)) note(L"Click the dot to go back to the standard value.");
        if (clicked(reset)) {
            if (f.num) g_d.*f.num = standard.*f.num;
            else g_d.*f.str = standard.*f.str;
            return;
        }
    }
    if (g_find.empty() && f.num == &Design::blur && g_d.blur && !blurs(g_d)) {
        say(f.label, {label.left, label.top + px(4), label.right, mid + px(4)}, g_look.text);
        say(L"\x201CTransparency effects\x201D are off in Windows, so nothing blurs", {label.left, mid, label.right, r.bottom - px(3)}, g_look.dim, 0, 11);
    } else if (g_find.empty()) say(f.label, label, g_look.text, 0, named > label.right - label.left ? 12 : 13);
    else {   // among the results it says where it belongs, and a setting that has no effect now leads to its page
        bool now = !f.when || f.when(g_d);
        if (!now) label.right = r.right - pad;
        say(f.label, {label.left, label.top + px(4), label.right, mid + px(4)}, now ? g_look.text : g_look.dim);
        say(now ? tr(f.page) : tr(L"%1, needs another setting there first", tr(f.page)), {label.left, mid, label.right, r.bottom - px(3)}, g_look.dim, 0, 11);
        if (!now) {
            if (clicked(r)) for (int i = 0; i < kPageCount; i++) if (!lstrcmpW(kPages[i], f.page)) openPage(i);
            return;
        }
    }
    switch (f.type) {
    case Field::Toggle:
        if (toggle({r.left + px(16), r.top, r.right - pad, r.bottom}, g_d.*f.num)) g_d.*f.num = !(g_d.*f.num);
        break;
    case Field::Number: {
        int& v = g_d.*f.num;
        int lo = f.lo, hi = f.hi;
        RECT s = {c.left, c.top, c.right - px(62), c.bottom}, n = {c.right - px(56), c.top, c.right, c.bottom};
        slider(id, s, v, lo, hi);
        std::wstring t = std::to_wstring(v) + (g_focus == id + L"#" ? L"" : std::wstring(f.choices[0] == L'%' ? L"" : L" ") + f.choices);
        if (textBox(id + L"#", n, t, false, L"", 1) && _wtoi(t.c_str())) v = max(lo, min(hi, _wtoi(t.c_str())));
        else if (!t.empty() && t[0] == L'0' && g_focus.empty() && g_in.key == VK_RETURN) v = max(lo, 0);
        break;
    }
    case Field::Choice: {
        auto names = split(f.choices);
        int longest = 0;
        for (auto& n : names) longest = max(longest, widthOf(n, 12, true) + px(10));
        if (names.size() <= 3 && longest * (int)names.size() <= c.right - c.left) {
            int hit = segments(names, c, g_d.*f.num);
            if (hit >= 0) g_d.*f.num = hit;
            break;
        }
        auto num = f.num;
        chooser(c, names, g_d.*num, [num](int i) { g_d.*num = i; });
        break;
    }
    case Field::Colour: {
        bool own = g_d.*f.num;
        Color now = own ? colourOf(g_d.*f.num) : autoColour(f);
        RECT s = {c.right - px(120), c.top, c.right, c.bottom}, q = {s.left + px(5), s.top + px(5), s.left + px(35), s.bottom - px(5)};
        box(s, 5, g_look.field);
        outline(s, 5, inside(s) ? g_look.dim : g_look.line);
        if (now.GetA() < 255) chequer(q);
        SolidBrush b(now);
        g_g->FillRectangle(&b, (INT)q.left, (INT)q.top, (INT)(q.right - q.left), (INT)(q.bottom - q.top));
        wchar_t hex[16];
        _snwprintf(hex, 16, L"#%02X%02X%02X", now.GetR(), now.GetG(), now.GetB());
        say(own ? hex : L"Automatic", {q.right + px(8), s.top, s.right, s.bottom}, own ? g_look.text : g_look.dim, 0, 12);
        if (clicked(s)) {
            g_popField = &f;
            toHsv(now);
            if (!hasAlpha(f)) g_alpha = 255;
            openPop(Pop::Colour, s, px(268), px(258) + (hasAlpha(f) ? px(28) : 0));
        }
        break;
    }
    case Field::Text: textBox(id, c, g_d.*f.str, true); break;
    case Field::Open: {
        RECT more = {c.right - px(28), c.top, c.right, c.bottom}, s = {c.left, c.top, more.left - px(6), c.bottom};
        textBox(id, s, g_d.*f.str, true, L"Program, file, folder or address");
        if (button(L"\x2026", more)) {
            auto str = f.str;
            g_later = [str] {
                std::wstring p;
                if (pickFile(g_wnd, false, L"Programs\0*.exe;*.lnk;*.bat;*.cmd\0All files\0*.*\0", L"", p)) { g_d.*str = p; commit(); }
            };
        }
        break;
    }
    case Field::Picture: {
        std::wstring& v = g_d.*f.str;
        RECT s = c;
        if (!v.empty()) {
            RECT x = {c.right - px(28), c.top, c.right, c.bottom};
            s.right = x.left - px(6);
            if (button(L"\x00D7", x)) { v.clear(); break; }
        }
        if (button(v.empty() ? L"Choose\x2026" : pictureTitle(v), s)) choosePicture(f.str);
        break;
    }
    case Field::FontName: {
        box(c, 5, g_look.field);
        outline(c, 5, inside(c) ? g_look.dim : g_look.line);
        say(g_d.*f.str, {c.left + px(10), c.top, c.right - px(24), c.bottom}, g_look.text, 0, 12);
        arrow(c.right - px(13), mid);
        if (clicked(c)) {
            auto& all = fontNames();
            int at = (int)(std::find(all.begin(), all.end(), g_d.*f.str) - all.begin());
            openList(c, all, at, [](int i) { g_d.font = fontNames()[i]; });
        }
        break;
    }
    default: break;
    }
}
static bool shownNow(const Field& f) {
    return f.num != &Design::show && f.num != &Design::follow && (f.num != &Design::none || !g_target.empty()) && (!forAll(f) || g_target.empty()) && (!f.when || f.when(g_d));
}
std::vector<const Field*> fieldsOf(const wchar_t* page) {
    std::vector<const Field*> v;
    for (auto& f : designFields()) if (!lstrcmpW(f.page, page) && shownNow(f)) v.push_back(&f);
    return v;
}
std::vector<const Field*> fieldsOf(const std::vector<int Design::*>& want) {
    std::vector<const Field*> v;
    for (auto m : want) for (auto& f : designFields()) if (f.num == m && shownNow(f)) v.push_back(&f);
    return v;
}
int fieldList(const RECT& r, int y, const std::vector<const Field*>& v, int left) {
    int gap = px(8), cols = r.right - r.left > px(760) ? 2 : 1, w = (r.right - r.left - gap * (cols - 1)) / cols, h = px(46), n = 0;
    int size = (int)v.size(), rows = (size + cols - 1) / cols;
    if (cols == 2 && left && left < size) rows = max(left, size - left);
    else left = rows;
    for (auto* f : v) {
        int col = n >= left;
        RECT q = rect(r.left + col * (w + gap), y + (n - col * left) * (h + gap), w, h);
        if (q.bottom > g_clip.top && q.top < g_clip.bottom) fieldRow(*f, q);
        n++;
    }
    return rows * (h + gap);
}
int fieldsPage(const RECT& r, int y, int left) {
    if (g_find.empty()) return fieldList(r, y, fieldsOf(kPages[g_page]), left);
    std::vector<const Field*> v;
    for (int byPage = 0; byPage < 2 && v.empty(); byPage++)   // the names of pages count only when nothing else fits
        for (auto& f : designFields())
            if (f.type != Field::Parts && (f.num != &Design::none || !g_target.empty()) && (!forAll(f) || g_target.empty()) && found(f, byPage)) v.push_back(&f);
    // best first: named so, then the others, then those without effect now
    auto rank = [](const Field* f) { return (f->when && !f->when(g_d) ? 2 : 0) + (plain(std::wstring(f->label) + L"|" + tr(f->label)).find(plain(g_find)) == std::wstring::npos); };
    std::stable_sort(v.begin(), v.end(), [&](const Field* a, const Field* b) { return rank(a) < rank(b); });
    if (v.empty()) {
        say(L"No setting is called that. Parts such as the clock are added and moved on the Layout page.", rect(r.left + px(4), y, r.right - r.left, px(30)), g_look.dim);
        return px(40);
    }
    return fieldList(r, y, v);
}

// Always the same few apps, so that the pictures differ only in their design.
static bool ownEmpty(int n) { auto& o = ownPart(n); return (g_d.*o.text).empty() && (g_d.*o.picture).empty() && (g_d.*o.open).empty(); }
static void showOwn(int n) {   // on the bar, unless it is there
    Kind k = n == 0 ? Kind::Own1 : n == 1 ? Kind::Own2 : Kind::Own3;
    if (hasPart(g_d, k)) return;
    auto v = partsOf(g_d.right);
    size_t at = 0;   // behind the own parts that are there already
    for (size_t i = 0; i < v.size(); i++) if (ownIndex(v[i]) >= 0) at = i + 1;
    v.insert(v.begin() + at, k);
    g_d.right = zoneText(v);
}
static int ownPage(const RECT& r, int y) {
    int top = y;
    SYSTEMTIME now;
    GetLocalTime(&now);
    std::wstring year = std::to_wstring(now.wYear + 1);
    struct { const wchar_t* name; std::wstring text, open; } examples[] = {
        {L"Week number", tr(L"Week {week}"), L""}, {L"World clock", tr(L"New York|{time New York}"), L""}, {L"Countdown", tr(L"{days %1-01-01} days|to %1", year), L""},
        {L"Free space", L"C: {free C}", L""}, {L"Weekday", L"{date dddd}|{date d MMMM}", L""}, {L"Folder button", tr(L"Downloads"), L"%USERPROFILE%\\Downloads"},
        {L"Website button", tr(L"Weather"), L"https://www.msn.com/weather"}};
    say(L"Examples", rect(r.left + px(2), y, px(70), px(30)), g_look.dim, 0, 12);
    int x = r.left + px(66);
    for (auto& e : examples) {
        int w = widthOf(e.name) + px(24);
        if (button(e.name, rect(x, y, w, px(30)))) {
            int n = 0;
            while (n < 3 && !ownEmpty(n)) n++;
            if (n == 3) note(L"All three own parts are in use. Empty one first.");
            else { g_d.*ownPart(n).text = e.text; g_d.*ownPart(n).open = e.open; showOwn(n); }
        }
        x += w + px(6);
    }
    y += px(38);
    bool was[3] = {ownEmpty(0), ownEmpty(1), ownEmpty(2)};
    y += fieldsPage(r, y, 6);   // no part is split over the columns
    for (int n = 0; n < 3; n++) if (was[n] && !ownEmpty(n)) showOwn(n);
    say(L"Live values in a text: {time}  {time HH:mm:ss}  {time Tokyo}  {time utc+9}  {date}  {date dddd}  {week}  {days 2027-06-30}  {cpu}  {memory}  {battery}  {volume}  {free C}  {uptime}.  "
        L"A | starts a second line.", rect(r.left + px(2), y + px(2), r.right - r.left - px(4), px(40)), g_look.dim, 0, 12, false, true);
    return y + px(44) - top;
}

static int g_iconRound = 0;
void iconsChanged() {
    g_iconRound++;
    for (auto& a : g_apps) if (a.app.target.compare(0, 8, L"pretend\\")) if (BitmapPtr i = appIcon(a.app, 96)) a.icon = i;
    tellBars();
}

static Scene cardScene(const Design& d) {
    std::vector<FakeWindow> wins;
    wins.swap(g_wins);
    HWND front = g_front;
    bool extras = g_extras;
    g_extras = false;
    int n = (int)g_apps.size();
    openWindow(1 % n, g_apps[1 % n].app.name, 0, 0, 1, 1);
    g_front = openWindow(2 % n, g_apps[2 % n].app.name, 0, 0, 1, 1).id;
    Scene s = fakeScene(d);
    size_t most = d.labels ? 3 : 5;
    if (s.apps.size() > most) s.apps.resize(most);
    s.icons.clear();
    std::vector<ItemLook> looks;
    for (auto& i : s.apps) looks.push_back(fakeLook(i, 0));
    std::map<HWND, ItemLook> byWindow;
    for (size_t i = 0; i < s.apps.size(); i++) if (s.apps[i].hwnd) byWindow[s.apps[i].hwnd] = looks[i];
    s.look = [byWindow](const Item& i, int size) { auto it = byWindow.find(i.hwnd); return i.hwnd && it != byWindow.end() ? it->second : fakeLook(i, size); };
    g_wins.swap(wins);
    g_front = front;
    g_extras = extras;
    return s;
}
// Pictures on the page that move by themselves. They are put into the window directly, without drawing the page.
struct Alive {
    RECT r, clip;
    std::function<bool(bool due)> draw;   // due: it is time for another picture of what always moves; true when it changed
    std::function<bool()> keen;           // it follows the mouse now, so it gets every picture
};
static std::vector<Alive> g_alive;
static double g_aliveAt;                  // when they were last drawn
static const double kAlivePause = 1 / 31.0;
void lives(const RECT& r, std::function<bool(bool)> draw, std::function<bool()> keen) {
    for (auto& a : g_alive) if (sameRect(a.r, r)) { a = {r, g_clip, draw, keen}; return; }
    g_alive.push_back({r, g_clip, draw, keen});
}
static void show(const RECT& r);
static bool playAlive() {   // true while one of them follows the mouse
    if (g_alive.empty() || g_pop != Pop::None || g_held.kind != Kind::None) return false;
    g_now = seconds();
    bool due = g_now - g_aliveAt >= kAlivePause - 0.002, keen = false;
    if (due) g_aliveAt = g_now;
    RECT clip = g_clip, paint = g_paint;
    for (auto& a : g_alive) {
        bool follows = a.keen && a.keen();
        if (!follows && !due) continue;
        g_clip = a.clip;
        g_paint = a.r;
        if (a.draw(due)) show(a.r);
        keen |= follows;
    }
    g_clip = clip;
    g_paint = paint;
    return keen;
}
struct Card { BarView v; Scene s; BarCanvas canvas; int x = 0, y = 0; bool moves = false, busy = false; double at = 0; };
static bool overCard(const Card& c, const RECT& r) { return PtInRect(&r, g_in.p) && PtInRect(&g_clip, g_in.p); }
// Under the mouse it does what the real bar would do.
static bool stepCard(Card& c, const RECT& r, bool due) {
    bool here = overCard(c, r), moves = c.moves && due;
    if (!here && !c.busy && !moves) return false;
    POINT p = {g_in.p.x - r.left - c.x - c.canvas.bar().left, g_in.p.y - r.top - c.y - c.canvas.bar().top};
    c.v.hot = mouseOn(c.v, p, here && p.x >= 0 && p.y >= 0 && p.x < c.v.size.cx && p.y < c.v.size.cy);
    c.busy = stepBar(c.v, c.busy ? min(0.05, g_now - c.at) : 1 / 120.0);
    c.at = c.v.now = g_now;
    if (c.v.fxLive || answers(c.v.d)) c.busy |= stepEffects(c.v, true) < 1e8;
    return !IsRectEmpty(&(const RECT&)c.canvas.paint(c.v, c.s, moves));
}
void drawCard(const Design& d, const RECT& r) {
    if (!drawn(r)) return;
    int w = r.right - r.left, h = r.bottom - r.top;
    static std::map<std::wstring, std::shared_ptr<Card>> cache;
    static std::map<std::wstring, std::vector<unsigned>> walls;   // one for each size of card
    std::wstring size = std::to_wstring(w) + L"x" + std::to_wstring(h) + L" " + std::to_wstring(g_wall) + L" " + std::to_wstring(g_iconRound), key = designText(d) + size;
    if (walls.size() > 8 && !walls.count(size)) { walls.clear(); cache.clear(); g_alive.clear(); }
    auto& wall = walls[size];
    if (wall.empty()) {
        wall.assign((size_t)w * h, 0);
        Bitmap canvas(w, h, w * 4, PixelFormat32bppPARGB, (BYTE*)wall.data());
        Graphics g(&canvas);
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
        drawWallNow(g, {0, 0, w, h});
    }
    if (cache.size() > 120) cache.clear();
    auto& c = cache[key];
    if (!c) {
        c = std::make_shared<Card>();
        BarView& v = c->v;
        v.d = d;
        v.theme = themeOf(d);
        v.dpi = max(20u, g_dpi * 60 / 100 * min(100, max(40, w * 100 / px(230))) / 100);   // smaller bars on smaller cards
        c->s = cardScene(d);
        bool side = d.edge >= 2;
        int thick = v.px(d.height), gap = v.px(d.away);
        v.space = side ? h : w;
        v.size = {side ? thick : w, side ? h : thick};
        layoutBar(v, c->s, v.space);
        if (d.labels && !side) {   // a name that would be cut looks worse than the icon alone
            bool again = false;
            for (auto& i : v.items) {
                if (i.kind != Kind::Window || !i.wide || measure(c->s.look(i, 0).title, d.font, d.fontSize * v.dpi / 96.0f, d.bold).Width <= i.rc.right - i.rc.left - v.px(d.icon) - v.px(24)) continue;
                for (auto& a : c->s.apps) if (a.hwnd == i.hwnd) a.wide = false;
                again = true;
            }
            if (again) layoutBar(v, c->s, v.space);
        }
        v.from = (v.space - (side ? v.size.cy : v.size.cx)) / 2;
        settleBar(v, c->s);
        restBar(v);
        c->moves = movesBehind(d);
        v.now = g_now;
        c->canvas.paint(v, c->s, true);
        RECT bar = c->canvas.bar();
        c->x = side ? (d.edge == 2 ? gap : w - gap - thick) - bar.left : 0;
        c->y = side ? 0 : (d.edge == 1 ? gap : h - gap - thick) - bar.top;
    }
    auto lay = [r, w, &wall, c = c.get()] {
        put(r, wall.data(), w, false);
        RECT clip = g_clip, in;
        if (IntersectRect(&in, &clip, &r)) {
            g_clip = in;
            SIZE z = c->canvas.size();
            put(rect(r.left + c->x, r.top + c->y, z.cx, z.cy), c->canvas.pixels(), z.cx, true);
        }
        g_clip = clip;
    };
    lay();
    lives(r, [r, lay, c = c](bool due) { if (!stepCard(*c, r, due)) return false; lay(); return true; }, [r, clip = g_clip, c = c] { return c->busy || (PtInRect(&r, g_in.p) && PtInRect(&clip, g_in.p)); });
}
static Design surprise() {
    static std::mt19937 rng((unsigned)GetTickCount64());
    auto roll = [](int n) { return (int)(rng() % n); };
    auto pick = [&](std::initializer_list<int> v) { return v.begin()[roll((int)v.size())]; };
    auto argb = [](const Color& c) { return (int)((unsigned)c.GetA() << 24 | c.GetR() << 16 | c.GetG() << 8 | c.GetB()); };
    double h = roll(360) / 360.0, h2 = std::fmod(h + (pick({30, 45, 150, 180, 210})) / 360.0, 1.0);
    bool light = roll(4) == 0;
    Design d;
    d.mode = light ? 2 : 1;
    d.back = argb(light ? fromHsv(h, 0.08, 0.97) : fromHsv(h, 0.45, 0.16 + roll(12) / 100.0));
    if (roll(2)) { d.gradient = 1 + roll(2); d.back2 = argb(light ? fromHsv(h2, 0.16, 0.95) : fromHsv(h2, 0.5, 0.3)); }
    d.accent = argb(fromHsv(h2, light ? 0.75 : 0.55, light ? 0.75 : 1));
    d.text = argb(light ? fromHsv(h, 0.4, 0.2) : fromHsv(h, 0.06, 0.98));
    d.height = pick({40, 48, 48, 56, 64});
    d.icon = d.height / 2 + pick({-2, 0, 4});
    d.button = d.icon + pick({12, 16, 20});
    d.margin = pick({3, 4, 6});
    d.buttonCorner = pick({0, 5, 10, 18});
    d.labels = roll(3) == 0;
    d.group = !d.labels;
    if (roll(2)) { d.away = pick({6, 8, 12}); d.corner = pick({8, 14, 22}); d.inset = 6; }
    int l = roll(4);
    if (l == 1) { d.centre = L"start apps"; d.left = L""; }
    if (l == 2) { d.left = L"clock"; d.centre = L"start apps"; d.right = L"tray status bell desktop"; d.clockAlign = 2; }
    if (l == 3 && d.away) { d.left = L""; d.centre = L"start line apps line tray status clock"; d.right = L""; d.fit = 1; }
    d.opacity = pick({100, 100, 90, 75});
    d.blur = d.opacity < 100;
    d.mark = pick({0, 0, 1, 2, 3});
    d.markSize = d.mark == 1 ? 4 : pick({2, 3});
    d.hoverStyle = pick({0, 1, 2, 4, 5});
    if (d.hoverStyle == 4) d.grow = pick({40, 60});
    if (roll(5) < 2) {   // something moves behind it, in the same two colours
        d.show = 1 + roll(13);
        d.showPower = light ? pick({35, 50}) : pick({60, 80});
        d.showSpeed = pick({60, 100});
        d.show1 = argb(fromHsv(h2, light ? 0.45 : 0.7, 1));
        d.show2 = argb(fromHsv(std::fmod(h2 + pick({40, 90, 320}) / 360.0, 1.0), light ? 0.45 : 0.75, 0.95));
    }
    if (d.away && roll(4) == 0) d.rim = 1 + roll(3);
    d.motion = pick({1, 1, 2, 3});
    d.arrive = roll(4);
    d.starting = roll(3);
    d.press = roll(2);
    d.startStyle = pick({0, 0, 1, 2, 3});
    d.plates = roll(4) == 0;
    d.border = d.away && roll(2);
    return d;
}
// The strongest colour of the picture behind the windows, for background and accent.
void coloursFrom(Bitmap* w, bool mode) {   // mode: also a light or dark bar, whichever fits
    double weight[36] = {}, sat[36] = {}, light = 0, n = 0;
    double h = g_hue, s = g_sat, v = g_val;
    int a = g_alpha;
    for (int y = 0; y < 48; y++)
        for (int x = 0; x < 64; x++) {
            Color c;
            w->GetPixel((INT)(x * w->GetWidth() / 64), (INT)(y * w->GetHeight() / 48), &c);
            toHsv(c);
            int k = min(35, (int)(g_hue * 36));
            double much = g_sat * g_sat * g_val;
            much *= c.GetA() / 255.0;
            weight[k] += much;
            sat[k] += much * g_sat;
            light += (c.GetR() * 0.30 + c.GetG() * 0.59 + c.GetB() * 0.11) / 255 * c.GetA() / 255;
            n += c.GetA() / 255.0;
        }
    g_hue = h; g_sat = s; g_val = v; g_alpha = a;
    int best = 0;
    for (int k = 1; k < 36; k++) if (weight[k] > weight[best]) best = k;
    double hue = (best + 0.5) / 36, strong = weight[best] > n * 0.004 ? sat[best] / weight[best] : 0;   // a grey picture stays grey
    if (mode) g_d.mode = light > 0.6 * n ? 2 : 1;
    bool pale = themeOf(g_d).light;
    auto argb = [](const Color& c) { return (int)((unsigned)c.GetA() << 24 | c.GetR() << 16 | c.GetG() << 8 | c.GetB()); };
    g_d.back = argb(pale ? fromHsv(hue, 0.10 * strong, 0.96) : fromHsv(hue, 0.55 * strong, 0.17));
    g_d.back2 = argb(pale ? fromHsv(hue, 0.22 * strong, 0.93) : fromHsv(hue, 0.6 * strong, 0.30));
    g_d.accent = argb(pale ? fromHsv(hue, max(0.0, 0.85 * strong), 0.7) : fromHsv(hue, 0.6 * strong, 1));
    g_d.text = 0;
}
static bool fromWallpaper() {
    int was = g_wall;
    g_wall = 0;
    BitmapPtr w = wallpaper();
    g_wall = was;
    if (w) coloursFrom(w.get(), false);
    return w != nullptr;
}
void useDesign(const Design& n) {
    Design was = g_d;
    g_d = n;
    keepWhole(g_d, was);
    g_startOpen = false;
}
// For the bars at once, also when something else is still being tried out in the designer.
void useNow(const Design& n) {
    useDesign(n);
    put();
    Designs next = g_saved;
    if (g_target.empty()) next.all = g_d;
    else next.own[g_target] = g_edit.own[g_target] = g_d;   // chosen for this monitor, so it stays when the others change
    if (sameAll(next, g_saved)) return;
    if (!next.save()) { note(L"The settings could not be saved."); return; }
    g_saved = next;
    tellBars();
}

// A design from somebody else must not bring a button that starts something, or fetch pictures
// from another computer.
static Design safe(Design n) {
    bool cut = false;
    for (int i = 0; i < 3; i++) {
        std::wstring& open = n.*ownPart(i).open;
        if (!open.empty() && open != g_d.*ownPart(i).open) { open.clear(); cut = true; }
    }
    // Only pictures that are kept here, never the path of a file: Windows would read whatever it is.
    for (auto p : pictureFields()) if (n.*p != g_d.*p && !(n.*p).empty() && !openPicture(n.*p)) { (n.*p).clear(); if (!cut) note(L"One of its pictures is missing. Save it as a file to pass on the pictures too."); }
    if (cut) note(L"Its buttons open nothing until you say what, on the Own parts page.");
    return n;
}
static int designsPage(const RECT& r, int y) {
    static std::wstring name;
    int gap = px(10), top = y, x = r.left;
    auto place = [&](const wchar_t* t) {   // the next button in the row, or the first of a new row
        int w = widthOf(t) + px(28);
        if (x + w > r.right) { x = r.left; y += px(40); }
        RECT q = rect(x, y, w, px(32));
        x += w + gap;
        return q;
    };
    RECT box_ = rect(x, y, px(190), px(32));
    textBox(L"name", box_, name, true, L"Name for this design");
    x += px(196);
    if (button(L"Save as my own", place(L"Save as my own"), false, !name.empty())) {
        if (saveDesign(name, g_d)) { note(tr(L"Saved as \x201C%1\x201D.", name)); name.clear(); g_focus.clear(); }
        else note(L"That name does not work for a file.");
        g_own = savedDesigns();
    }
    if (button(L"Surprise me", place(L"Surprise me"))) useDesign(surprise());
    if (button(L"Colours from my wallpaper", place(L"Colours from my wallpaper"))) {
        if (!fromWallpaper()) note(L"There is no wallpaper picture to take colours from.");
    }
    if (button(L"Copy", place(L"Copy"))) {
        std::wstring t = designText(g_d);
        if (OpenClipboard(g_wnd)) {
            EmptyClipboard();
            HGLOBAL m = GlobalAlloc(GMEM_MOVEABLE, (t.size() + 1) * 2);
            if (m) { memcpy(GlobalLock(m), t.c_str(), (t.size() + 1) * 2); GlobalUnlock(m); SetClipboardData(CF_UNICODETEXT, m); }
            CloseClipboard();
            note(L"Copied as text. Anyone with Multi-bar can paste it.");
        }
    }
    if (button(L"Paste", place(L"Paste"))) {
        std::wstring t;
        if (OpenClipboard(g_wnd)) {
            if (HANDLE m = GetClipboardData(CF_UNICODETEXT)) { if (auto* s = (const wchar_t*)GlobalLock(m)) t = s; GlobalUnlock(m); }
            CloseClipboard();
        }
        Design n;
        if (readDesign(t, n)) { note(L"Pasted."); useDesign(safe(n)); }
        else note(L"There is no Multi-bar design on the clipboard.");
    }
    static const wchar_t kinds[] = L"Multi-bar designs\0*.multibar\0All files\0*.*\0";
    if (button(L"Open file\x2026", place(L"Open file\x2026")))
        g_later = [] {
            std::wstring p;
            if (!pickFile(g_wnd, false, kinds, L"multibar", p)) return;
            bringPackage(p, [](bool good, const std::wstring& t) {
                Design n;
                if (good && readDesign(t, n)) { useDesign(safe(n)); commit(); }
                else note(L"That file is not a Multi-bar design.");
            });
        };
    if (button(L"Save file\x2026", place(L"Save file\x2026")))
        g_later = [] {
            std::wstring p = tr(L"My design.multibar");
            if (pickFile(g_wnd, true, kinds, L"multibar", p)) note(savePackage(p, designText(g_d), picturesOf(g_d)) ? L"Saved." : L"The file could not be saved.");
        };
    y += px(46);

    auto cards = [&](const std::vector<NamedDesign>& v, bool own) {
        int cols = max(1, (int)(r.right - r.left + gap) / px(320)), w = (r.right - r.left - gap * (cols - 1)) / cols, h = px(118), n = 0;
        for (auto& k : v) {
            RECT q = rect(r.left + n % cols * (w + gap), y + n / cols * (h + gap), w, h);
            n++;
            if (q.bottom < g_clip.top || q.top > g_clip.bottom) continue;
            bool on = same(own ? k.d : dressed(k.d, g_d), g_d);
            box(q, 8, inside(q) ? g_look.cardHot : g_look.card);
            drawCard(k.d, rect(q.left + px(4), q.top + px(4), w - px(8), px(72)));
            outline(q, 8, on ? g_look.accent : g_look.line, on ? 2 : 1);
            say(k.name, {q.left + px(12), q.top + px(78), q.right - px(30), q.top + px(97)}, g_look.text, 0, 13, true);
            say(own ? L"Yours" : k.about, {q.left + px(12), q.top + px(96), q.right - px(8), q.top + px(113)}, g_look.dim, 0, 11);
            if (own) {
                RECT xr = {q.right - px(30), q.top + px(80), q.right - px(8), q.top + px(102)};
                if (inside(xr)) box(xr, 4, Color(196, 43, 28));
                say(L"\x00D7", xr, inside(xr) ? Color(255, 255, 255) : g_look.dim, 1, 15);
                if (clicked(xr)) {
                    std::wstring gone = k.name;
                    g_later = [gone] {
                        if (MessageBoxW(g_wnd, tr(L"Delete your design \x201C%1\x201D?", gone).c_str(), APP_TITLE, MB_OKCANCEL | MB_ICONQUESTION) == IDOK) {
                            deleteDesign(gone);
                            g_own = savedDesigns();
                        }
                    };
                    continue;
                }
            }
            if (clicked(q)) useDesign(own ? k.d : dressed(k.d, g_d));
        }
        y += (n + cols - 1) / cols * (h + gap);
    };
    if (!g_own.empty()) {
        cards(g_own, true);
        y += px(6);
    }
    cards(readyDesigns(), false);
    return y - top;
}

static int usualHue(int follow) { return follow == 3 || follow == 5 || follow == 9 || follow == 12 ? 0 : 1; }   // water, grass, fire and a cat have colours of their own
// What can follow the mouse: a pretend mouse shows it, until the real one comes.
static int followTiles(const RECT& r, int y) {
    const Field* f = nullptr;
    for (auto& o : designFields()) if (o.num == &Design::follow) f = &o;
    auto names = split(f->choices);
    int gap = px(8), cols = max(2, (int)(r.right - r.left + gap) / px(168)), w = (r.right - r.left - gap * (cols - 1)) / cols, h = px(76), n = (int)names.size();
    struct Tile { std::vector<unsigned> back, pic, over; BarView v; };
    static std::vector<Tile> tiles;
    static std::wstring tilesAre;
    std::wstring are = std::to_wstring(w) + L" " + std::to_wstring(g_dpi) + designText(g_d);
    if (are != tilesAre) { tilesAre = are; tiles.assign(n, Tile()); }
    for (int i = 0; i < n; i++) {
        RECT q = rect(r.left + i % cols * (w + gap), y + i / cols * (h + gap), w, h), p = rect(q.left + px(4), q.top + px(4), w - px(8), px(46));
        if (q.bottom < g_clip.top || q.top > g_clip.bottom) continue;
        bool on = g_d.follow == i, hot = inside(q);
        if (drawn(q)) {
            box(q, 8, hot ? g_look.cardHot : g_look.card);
            int W = p.right - p.left, H = p.bottom - p.top;
            Tile& t = tiles[i];
            if (t.back.empty()) {
                t.back.assign((size_t)W * H, 0);
                t.v.d = g_d;
                Design& d = t.v.d;
                d.follow = i;
                d.followHue = i == g_d.follow ? g_d.followHue : usualHue(i);
                d.edge = d.edge >= 2 ? 0 : d.edge;
                d.corner = d.border = d.hairline = 0;
                d.opacity = max(60, d.opacity);
                d.motion = 1;
                d.followSize = min(d.followSize, 100) * 2 / 3;   // a tile is much shorter than a bar
                t.v.theme = themeOf(d);
                t.v.dpi = g_dpi;
                t.v.size = {W, H};
                t.v.space = W;
                t.v.len = (float)W;
                Bitmap canvas(W, H, W * 4, PixelFormat32bppPARGB, (BYTE*)t.back.data());
                Graphics g(&canvas);
                drawBack(g, t.v, {W, H});
            }
            auto play = [&t, p, W, H, i](bool due) {
                if (!due || t.back.empty()) return false;
                POINT at = {g_in.p.x - p.left, g_in.p.y - p.top};
                if (!PtInRect(&p, g_in.p)) at = {(LONG)(W * (0.5 + 0.4 * std::sin(g_now * 1.3 + i))), (LONG)(H * (0.55 + 0.25 * std::sin(g_now * 1.9 + i * 2)))};
                mouseOn(t.v, at, true);
                t.v.near_ = 1;
                t.v.now = g_now;
                stepEffects(t.v, true);
                t.v.fxDue = false;
                t.pic = t.back;
                int lo, hi;
                if (effectsSpan(t.v, lo, hi) && (lo = max(lo, 0)) < (hi = min(hi, W))) {
                    t.over.assign((size_t)W * H, 0);
                    paintEffects(t.v, t.over.data(), W, W, H, {lo, 0, hi, H});
                    blendOver(t.pic.data(), t.back.data(), t.over.data(), W * H);
                }
                put(p, t.pic.data(), W, false);
                return true;
            };
            play(true);
            if (i) lives(p, play);
            outline(q, 8, on ? g_look.accent : g_look.line, on ? 2 : 1);
            say(names[i], {q.left + px(10), q.top + px(52), q.right - px(6), q.bottom - px(3)}, g_look.text, 0, 12, on);
        }
        if (clicked(q) && !on) { g_d.follow = i; g_d.followHue = usualHue(i); }
    }
    return (n + cols - 1) / cols * (h + gap);
}
// What can move behind the buttons, to choose from, in the colours of this design
// Ready-made boxes, each on the bar as it is now
static int boxesPage(const RECT& r, int y) {
    static Design now;   // the pictures wait until the mouse lets go of a slider
    if (g_active.empty()) now = g_d;
    auto& all = boxStyles();
    int gap = px(8), cols = max(2, (int)(r.right - r.left + gap) / px(230)), w = (r.right - r.left - gap * (cols - 1)) / cols, h = px(88), top = y, n = (int)all.size();
    for (int i = 0; i < n; i++) {
        RECT q = rect(r.left + i % cols * (w + gap), y + i / cols * (h + gap), w, h);
        if (q.bottom < g_clip.top || q.top > g_clip.bottom) continue;
        Design d = now, mine = g_d;
        useBoxes(d, all[i].d);
        useBoxes(mine, all[i].d);
        bool on = same(mine, g_d) || (!i && !g_d.appBox);
        if (d.edge >= 2) d.edge = 0;   // these pictures are wide
        d.left = L"apps"; d.centre = d.right = L""; d.length = 100; d.fit = 0;   // only what this page is about
        box(q, 8, inside(q) ? g_look.cardHot : g_look.card);
        drawCard(d, rect(q.left + px(4), q.top + px(4), w - px(8), px(56)));
        outline(q, 8, on ? g_look.accent : inside(q) ? g_look.dim : g_look.line, on ? 2 : 1);
        say(all[i].name, {q.left + px(10), q.top + px(62), q.right - px(6), q.bottom - px(3)}, g_look.text, 0, 12, on);
        if (clicked(q)) g_d = mine;
    }
    y += (n + cols - 1) / cols * (h + gap) + px(4);
    return y + fieldsPage(r, y) - top;
}
static int showsPage(const RECT& r, int y) {
    const Field* f = nullptr;
    for (auto& o : designFields()) if (o.num == &Design::show) f = &o;
    auto names = split(f->choices);
    int gap = px(8), cols = max(2, (int)(r.right - r.left + gap) / px(168)), w = (r.right - r.left - gap * (cols - 1)) / cols, h = px(76), top = y, n = (int)names.size();
    struct Tile { std::vector<unsigned> back, pic; BarView v; };
    static std::vector<Tile> tiles;
    static std::wstring tilesAre;
    std::wstring are = std::to_wstring(w) + L" " + std::to_wstring(g_dpi) + designText(g_d);
    if (are != tilesAre) { tilesAre = are; tiles.assign(n, Tile()); g_alive.clear(); }
    for (int i = 0; i < n; i++) {
        RECT q = rect(r.left + i % cols * (w + gap), y + i / cols * (h + gap), w, h), p = rect(q.left + px(4), q.top + px(4), w - px(8), px(46));
        if (q.bottom < g_clip.top || q.top > g_clip.bottom) continue;
        bool on = g_d.show == i, hot = inside(q);
        if (drawn(q)) {
            box(q, 8, hot ? g_look.cardHot : g_look.card);
            int W = p.right - p.left, H = p.bottom - p.top;
            Tile& t = tiles[i];
            if (t.back.empty()) {
                t.back.assign((size_t)W * H, 0);
                t.v.d = g_d;
                t.v.d.show = i;
                t.v.d.edge = t.v.d.edge >= 2 ? 0 : t.v.d.edge;
                t.v.d.corner = t.v.d.border = t.v.d.hairline = 0;
                t.v.d.opacity = max(60, t.v.d.opacity);
                t.v.theme = themeOf(t.v.d);
                t.v.dpi = g_dpi;
                Bitmap canvas(W, H, W * 4, PixelFormat32bppPARGB, (BYTE*)t.back.data());
                Graphics g(&canvas);
                drawBack(g, t.v, {W, H});
            }
            auto play = [&t, p, W, H, i](bool due) {
                if (!due) return false;
                t.pic = t.back;
                if (i) paintShow(t.v, {t.pic.data(), W, W, H}, g_now);
                put(p, t.pic.data(), W, false);
                return true;
            };
            play(true);
            if (i) lives(p, play);
            outline(q, 8, on ? g_look.accent : g_look.line, on ? 2 : 1);
            say(names[i], {q.left + px(10), q.top + px(52), q.right - px(6), q.bottom - px(3)}, g_look.text, 0, 12, on);
        }
        if (clicked(q)) g_d.show = i;
    }
    y += (n + cols - 1) / cols * (h + gap) + px(4);
    y += heading(r, y, L"Follows the mouse on the bar", L"Costs nothing while the mouse is elsewhere. Try it on the preview above.");
    y += followTiles(r, y) + px(8);
    y += fieldsPage(r, y);
    return y - top;
}

// Parts are dragged between three areas of the bar and the store below.
static int layoutPage(const RECT& r, int y) {
    int top = y, gap = px(8), h = px(34);
    static const wchar_t* names[2][3] = {{L"Left", L"Centre", L"Right"}, {L"Top", L"Middle", L"Bottom"}};
    bool side = g_d.edge >= 2;
    RECT quick = rect(r.left, y, min(px(420), (int)(r.right - r.left)), px(42));
    box(quick, 8, g_look.card);
    say(L"Start and apps", {quick.left + px(14), quick.top, quick.right, quick.bottom}, g_look.text);
    int centred = appsCentred(g_d);
    int pick = segments({names[side][0], L"In the middle"}, {quick.right - px(240), quick.top + px(7), quick.right - px(10), quick.bottom - px(7)}, centred);
    if (pick >= 0 && pick != centred) centreApps(g_d);
    const wchar_t* normal = L"Everything back to normal";
    if (button(normal, rect(quick.right + gap, y + px(5), widthOf(normal) + px(28), px(32)))) {
        Design n;
        g_d.left = n.left; g_d.centre = n.centre; g_d.right = n.right;
    }
    y += px(50);
    say(L"Drag the parts here, or on the bar above. The bottom row takes them off the bar. A right click on the bar leads to a part\x2019s settings.",
        rect(r.left, y, r.right - r.left, px(20)), g_look.dim, 0, 12);
    y += px(26);
    bool holding = g_held.kind != Kind::None;
    auto chip = [&](Kind k, const RECT& q, int zone, int at) {
        box(q, 6, inside(q) && !holding ? g_look.cardHot : g_look.field);
        outline(q, 6, g_look.line);
        say(partLabel(k), q, g_look.text, 1, 12);
        return clicked(q) && !holding ? std::function<void()>([=] { holdPart(k, zone, at, {g_in.p.x - q.left, g_in.p.y - q.top}, {q.right - q.left, q.bottom - q.top}); })
                                      : std::function<void()>();
    };
    std::function<void()> take;   // only after everything is drawn, because it changes the zones
    int zw = (r.right - r.left - 2 * gap) / 3, most = 1;
    for (int z = 0; z < 3; z++) {   // how tall the areas must be for their parts
        int x = px(8), rows = 1;
        for (Kind k : partsOf(zoneOf(g_d, z))) { int w = widthOf(partLabel(k), 12) + px(22); if (x + w > zw - px(8)) { x = px(8); rows++; } x += w + px(6); }
        most = max(most, rows);
    }
    int zh = px(30) + most * (h + px(6)) + px(8);
    for (int z = 0; z < 3; z++) {
        RECT a = rect(r.left + z * (zw + gap), y, zw, zh);
        bool over = holding && inside(a);
        box(a, 8, over ? g_look.cardHot : g_look.card);
        outline(a, 8, over || (holding && g_held.zone == z) ? g_look.accent : g_look.line);
        say(names[side][z], {a.left + px(12), a.top + px(4), a.right, a.top + px(26)}, g_look.dim, 0, 12, true);
        std::vector<RECT> chips;
        int x = a.left + px(8), cy = a.top + px(30);
        for (Kind k : partsOf(zoneOf(g_d, z))) {
            int w = min(widthOf(partLabel(k), 12) + px(22), zw - px(16));
            if (x + w > a.right - px(8)) { x = a.left + px(8); cy += h + px(6); }
            RECT q = rect(x, cy, w, h);
            if (auto t = chip(k, q, z, (int)chips.size())) take = t;
            chips.push_back(q);
            x += w + px(6);
        }
        if (!over) continue;
        int at = (int)chips.size();
        for (int i = at; i-- > 0;) {
            RECT& q = chips[i];
            if (g_in.p.y < q.top - px(3) || (g_in.p.y <= q.bottom + px(3) && g_in.p.x < (q.left + q.right) / 2)) at = i;
        }
        box(chips.empty() ? rect(a.left + px(5), a.top + px(30), px(2), h) : at < (int)chips.size() ? rect(chips[at].left - px(4), chips[at].top, px(2), h)
                          : rect(chips.back().right + px(2), chips.back().top, px(2), h), 1, g_look.accent);
        g_held.zone = z;
        g_held.at = at;
    }
    y += zh + gap;
    // The store: everything that is not on the bar
    std::vector<std::pair<Kind, RECT>> store;
    int x = r.left + px(8), cy = y + px(30);
    for (auto& p : parts()) {
        bool many = p.kind == Kind::Space || p.kind == Kind::Line;   // as many as you like
        if (!many && (hasPart(g_d, p.kind) || p.kind == g_held.kind)) continue;
        int w = widthOf(partLabel(p.kind), 12) + px(22);
        if (x + w > r.right - px(8)) { x = r.left + px(8); cy += h + px(6); }
        store.push_back({p.kind, rect(x, cy, w, h)});
        x += w + px(6);
    }
    RECT a = {r.left, y, r.right, cy + h + px(12)};
    bool over = holding && inside(a);
    box(a, 8, over ? g_look.cardHot : g_look.side);
    outline(a, 8, over ? g_look.accent : g_look.line);
    if (over) g_held.zone = -2;
    say(L"Not on the bar", {a.left + px(12), a.top + px(4), a.right, a.top + px(26)}, g_look.dim, 0, 12, true);
    for (auto& s : store) if (auto t = chip(s.first, s.second, -1, 0)) take = t;
    if (take) { take(); g_again = true; }
    return a.bottom + gap - top;
}

// ---- the window --------------------------------------------------------------------------------
// ---- what all sections share
static const int kStrip = 46;
static const struct { Section s; const wchar_t* name; } kSections[] = {
    {Section::Home, L"Home"}, {Section::Monitors, L"Monitors"}, {Section::Apps, L"Apps"}, {Section::Behaviour, L"Behaviour"}, {Section::Designer, L"Designer"}, {Section::General, L"General"}};
static void findBox(const RECT& q) {
    std::wstring was = g_find;
    RECT x = {q.right - px(26), q.top, q.right, q.bottom};
    bool escape = g_focus == L"find" && g_in.key == VK_ESCAPE;
    if (escape || (!g_find.empty() && clicked(x))) { g_find.clear(); g_focus.clear(); g_in.pressed = false; g_in.key = 0; }
    textBox(L"find", q, g_find, true, L"Find a setting");
    if (!g_find.empty()) say(L"\x00D7", x, inside(x) ? g_look.text : g_look.dim, 1, 14);
    if (was != g_find) { g_scroll = 0; g_again = true; }
}
static void sections() {
    int x = px(10), h = px(kStrip);
    box(rect(0, 0, g_clientW, h), 0, g_look.side);
    box(rect(0, h - 1, g_clientW, 1), 0, g_look.line);
    RECT mark = {};
    for (auto& s : kSections) {
        bool on = s.s == g_section;
        RECT q = rect(x, px(6), widthOf(s.name, 14, true) + px(28), h - px(12));
        if (inside(q) && !on) box(q, 6, g_look.cardHot);
        say(s.name, q, on ? g_look.text : g_look.dim, 1, 14, on);
        if (on) mark = rect(q.left + px(12), h - px(3), q.right - q.left - px(24), px(3));
        if (clicked(q) && !on) openSection(s.s);
        x = q.right + px(4);
    }
    box(mark, 1, g_look.accent);
}
static int undoButtons(int x, int y) {   // returns where they end
    int h = px(32);
    if (button(L"Undo", rect(x, y, px(64), h), false, !g_undo.empty())) step(g_undo, g_redo);
    if (button(L"Redo", rect(x + px(70), y, px(64), h), false, !g_redo.empty())) step(g_redo, g_undo);
    return x + px(140);
}
static int monitorPicker(const wchar_t* t, int x, int y) {   // whose design it is, and undo; returns where it ends
    int h = px(32);
    std::vector<std::wstring> names = {L"All monitors"};
    int current = 0;
    for (size_t i = 0; i < g_monitors.size(); i++) {
        names.push_back(g_edit.own.count(g_monitors[i].id) ? tr(L"%1 (own design)", g_monitors[i].label) : g_monitors[i].label);
        if (g_monitors[i].id == g_target) current = (int)i + 1;
    }
    say(t, rect(x, y, px(100), h), g_look.dim);
    x += widthOf(t) + px(12);
    RECT m = rect(x, y, px(220), h);
    chooser(m, names, current, [](int i) { pickMonitor(i ? g_monitors[i - 1].id : L""); });
    x = m.right + px(8);
    if (!g_target.empty() && g_edit.own.count(g_target)) {
        const wchar_t* t = L"Use the shared one again";
        if (button(t, rect(x, y, widthOf(t) + px(24), h))) { g_edit.own.erase(g_target); take(); }
        x += widthOf(t) + px(32);
    }
    return undoButtons(x, y);
}
static void scrolled(const RECT& page, const std::function<int(int)>& page_) {   // page_ draws from there down and returns its height
    g_clip = page;
    if (inside(page)) g_scroll -= g_in.wheel * px(60) / WHEEL_DELTA;
    g_scroll = max(0, min(g_scroll, g_pageHigh - (int)(page.bottom - page.top)));
    Region old;
    g_g->GetClip(&old);
    g_g->SetClip(Rect(page.left - px(2), page.top, page.right - page.left + px(4), page.bottom - page.top), CombineModeIntersect);
    if (g_active == L"scroll" || g_dt >= 1) g_scrollAt = (float)g_scroll;
    else if (g_scrollAt != g_scroll) {
        g_scrollAt += (g_scroll - g_scrollAt) * (1 - std::exp(-g_dt / 0.045f));
        if (std::fabs(g_scroll - g_scrollAt) < 0.6f) g_scrollAt = (float)g_scroll; else stir(page);
    }
    int from = page.top - (int)std::lround(g_scrollAt);
    int was = g_pageHigh;
    g_pageHigh = page_(from) + px(10);
    if (g_pageHigh != was) g_again = true;
    g_g->SetClip(&old);
    int view = page.bottom - page.top;
    g_clip = {0, 0, g_clientW, g_clientH};
    if (g_pageHigh > view) {
        RECT track = {g_clientW - px(12), page.top, g_clientW - px(4), page.bottom - px(6)};
        int th = track.bottom - track.top, bh = max(px(24), th * view / g_pageHigh), by = track.top + MulDiv(th - bh, g_scroll, max(1, g_pageHigh - view));
        RECT bar = {track.left + px(1), by, track.right - px(1), by + bh};
        static int grabbed;
        if (clicked(track)) { g_active = L"scroll"; grabbed = PtInRect(&bar, g_in.p) ? g_in.p.y - by : bh / 2; }
        if (g_active == L"scroll") { g_scroll = MulDiv(g_in.p.y - grabbed - track.top, g_pageHigh - view, max(1, th - bh)); g_scroll = max(0, min(g_scroll, g_pageHigh - view)); g_again |= g_in.down; }
        box(bar, 3, g_active == L"scroll" || inside(track) ? g_look.dim : g_look.line);
    }
}
static void settingsFrame() {
    int pad = px(14), y = px(kStrip) + px(8);
    if (g_section == Section::Monitors || g_section == Section::Behaviour) monitorPicker(g_section == Section::Monitors ? L"Monitor" : L"Settings for", pad, y);
    else {
        const wchar_t* t = L"Every change counts at once.";
        say(t, rect(pad + px(2), y, px(300), px(32)), g_look.dim, 0, 12);
        if (g_section != Section::Apps) undoButtons(pad + widthOf(t, 12) + px(18), y);   // rules for apps have no undo
    }
    findBox(rect(g_clientW - pad - px(230), y, px(230), px(32)));
    y += px(42);
    int wide = min(g_clientW - 2 * pad - px(6), px(1160)), left = pad + (g_clientW - 2 * pad - px(6) - wide) / 2;
    RECT page = {left, y, left + wide, g_clientH};
    scrolled(page, [&](int from) {
        if (!g_find.empty()) { int rules = rulesFound(page, from); return rules + fieldsPage(page, from + rules); }
        switch (g_section) {
        case Section::Home: return homePage(page, from);
        case Section::Monitors: return monitorsPage(page, from);
        case Section::Apps: return appsPage(page, from);
        case Section::Behaviour: return behaviourPage(page, from);
        default: return generalPage(page, from);
        }
    });
}
static void overlays(const Input& real, const RECT& area) {
    if (GetTickCount64() < g_noteUntil) {
        int nw = widthOf(g_note) + px(32);
        RECT q = rect((g_clientW - nw) / 2, g_section != Section::Designer ? g_clientH - px(52) : g_d.edge == 1 ? area.bottom - px(48) : area.top + px(14), nw, px(34));   // not over the bar
        box(q, 17, Color(235, 20, 22, 28));
        say(g_note, q, Color(255, 255, 255), 1);
    }
    if (g_pop != Pop::None) {
        g_in = real;
        if (g_popNew) g_in.pressed = false;
        popFrame();
    }
    g_popNew = false;
}

static void frame() {
    g_again = false;
    g_spots.clear();
    g_alive.erase(std::remove_if(g_alive.begin(), g_alive.end(), [](const Alive& a) { return drawn(a.r); }), g_alive.end());   // what is still there comes back below
    g_g->SetClip(Rect(g_paint.left, g_paint.top, g_paint.right - g_paint.left, g_paint.bottom - g_paint.top));
    g_held.zone = -1;
    RECT all = {0, 0, g_clientW, g_clientH};
    g_clip = all;
    box(all, 0, g_look.bg);
    Input real = g_in;
    if (g_pop != Pop::None) {   // what is under an open pop-up gets no mouse
        if (g_in.pressed && !g_popNew && !PtInRect(&g_popRc, g_in.p)) g_pop = Pop::None;
        g_in.p = {-1000, -1000};
        g_in.pressed = g_in.right = false;
        g_in.wheel = 0;
        if (g_focus == L"hex") { g_in.key = 0; g_in.chars.clear(); }
    }

    sections();
    if (g_section != Section::Designer) { g_area = {}; settingsFrame(); overlays(real, all); return; }

    // top row
    int pad = px(14), y = px(kStrip) + px(8), h = px(32), x = pad;
    x = monitorPicker(L"Design for", x, y);
    x = g_clientW - pad;
    bool running = barsWindow() != nullptr, changed = !sameAll(g_edit, g_saved);
    const wchar_t* go = running ? L"Use on my bars" : L"Save design";
    int w = widthOf(go, 13, true) + px(32);
    if (button(go, rect(x - w, y, w, h), true, changed || g_live)) { put(); apply(false); }
    x -= w + px(10);
    if (!running) {
        const wchar_t* t = L"Start Multi-bar";
        w = widthOf(t) + px(26);
        if (button(t, rect(x - w, y, w, h)))
            g_later = [] {
                if (!sameAll(g_edit, g_saved)) apply(true);
                wchar_t exe[MAX_PATH];
                GetModuleFileNameW(nullptr, exe, MAX_PATH);
                ShellExecuteW(nullptr, nullptr, exe, nullptr, nullptr, SW_SHOWNORMAL);
            };
        x -= w + px(10);
    } else {
        const wchar_t* t = L"Change them while I design";
        w = widthOf(t, 12) + px(50);
        RECT q = rect(x - w, y, w, h);
        say(t, q, g_look.dim, 0, 12);
        if (toggle(q, g_live)) { g_live = !g_live; if (g_live) { put(); apply(true); } }
    }
    y += h + px(12);

    // the preview and its switches
    int lower = max(max(px(270), g_clientH * 45 / 100), min((kPageCount + 1) * px(24) + px(12), g_clientH - y - px(44) - px(190)));   // room for all names of pages, if the preview can spare it
    RECT area = {pad, y, g_clientW - pad, g_clientH - lower - px(44)};
    g_area = area;
    g_quiet = true;
    if (g_active == L"compare") {
        Design now = g_d;
        g_d = g_target.empty() ? g_saved.all : g_saved.of(g_target);
        preview(area);
        g_d = now;
    } else preview(area);
    g_quiet = false;
    y = area.bottom + px(8);
    x = pad;
    auto group = [&](const wchar_t* t, const std::vector<std::wstring>& v, int on, int wide) {
        say(t, rect(x, y, px(90), px(28)), g_look.dim, 0, 12);
        x += widthOf(t, 12) + px(8);
        int hit = segments(v, rect(x, y, px(wide), px(28)), on);
        x += px(wide) + px(16);
        return hit;
    };
    int hit = group(L"Windows", {L"None", L"Few", L"Many"}, g_crowd, 150);
    if (hit >= 0) { g_crowd = hit; g_full = false; fillDesktop(); }
    hit = group(L"Behind", {L"Mine", L"Light", L"Dark"}, g_wall, 150);
    if (hit >= 0) g_wall = hit;
    hit = group(L"View", {g_d.edge < 2 ? L"Actual size" : L"Close up", L"Whole screen"}, g_zoom, 180);
    if (hit >= 0) g_zoom = hit;
    auto flip = [&](const wchar_t* t, bool& v) {
        int wide = widthOf(t, 12) + px(48);
        RECT q = rect(x, y, wide, px(28));
        say(t, q, g_look.dim, 0, 12);
        x += wide + px(16);
        if (toggle(q, v)) { v = !v; return true; }
        return false;
    };
    if (flip(L"Badges and progress", g_extras)) fillDesktop();
    flip(L"Full screen", g_full);
    const wchar_t* hold = g_active == L"compare" ? L"This is before" : L"Hold to see before";
    RECT cmp = rect(x, y, widthOf(L"Hold to see before", 12) + px(22), px(28));
    if (changed && cmp.right < g_clientW - pad && button(hold, cmp)) { g_active = L"compare"; g_again = true; }
    y += px(36);

    // pages
    int sw = px(168), row = min(px(34), (g_clientH - y - px(6)) / (kPageCount + 1));
    RECT side = {0, y, sw + pad, g_clientH};
    box({0, y, g_clientW, g_clientH}, 0, g_look.side);
    int now = g_find.empty() ? g_page : -1;
    findBox(rect(px(8), side.top + px(6), sw - px(10), min(row - px(2), px(28))));
    for (int i = 0; i < kPageCount; i++) {
        RECT q = rect(px(8), side.top + px(6) + (i + 1) * row, sw - px(2), row - px(2));
        if (i == now) box(q, 6, g_look.card);
        else if (inside(q)) box(q, 6, g_look.cardHot);
        if (i == now) box(rect(q.left, (q.top + q.bottom) / 2 - px(8), px(3), px(16)), 2, g_look.accent);
        say(kPages[i], {q.left + px(14), q.top, q.right, q.bottom}, g_look.text, 0, row < px(23) ? 12 : 13, i == now);
        if (clicked(q) && i != now) openPage(i);
    }
    RECT page = {side.right + px(4), y + px(10), g_clientW - pad - px(6), g_clientH};
    scrolled(page, [&](int from) {
        return g_page == 0 && g_find.empty() ? designsPage(page, from) : g_find.empty() && g_page == 1 ? layoutPage(page, from) : !g_find.empty() ? fieldsPage(page, from)
             : g_page == kAppsPage ? iconsPage(page, from) : g_page == kBoxPage ? boxesPage(page, from) : g_page == kOwnPage ? ownPage(page, from) : g_page == kShowPage ? showsPage(page, from) : g_page == kPicturePage ? customPage(page, from) : fieldsPage(page, from);
    });

    heldPart();
    overlays(real, area);
}

// only: that part of the window; nothing: all of it. The preview can also be drawn alone.
static bool g_wantAll, g_wantPreview;
static Took g_took[3];   // the preview alone, parts of the page, everything
static RECT g_wantPart;
static void show(const RECT& r) {
    RECT q, all = {0, 0, g_clientW, g_clientH};
    if (!IntersectRect(&q, &r, &all)) return;
    HDC screen = GetDC(g_wnd);
    BitBlt(screen, q.left, q.top, q.right - q.left, q.bottom - q.top, g_dc, q.left, q.top, SRCCOPY);
    ReleaseDC(g_wnd, screen);
}
static bool fitPicture() {
    static int w, h;
    static HBITMAP bmp;
    if (g_bits && w == g_clientW && h == g_clientH) return true;
    if (!g_dc) g_dc = CreateCompatibleDC(nullptr);
    BITMAPINFO bi = {};
    bi.bmiHeader = {sizeof(BITMAPINFOHEADER), g_clientW, -g_clientH, 1, 32, BI_RGB, 0, 0, 0, 0, 0};
    void* bits = nullptr;
    HBITMAP now = CreateDIBSection(g_dc, &bi, DIB_RGB_COLORS, &bits, nullptr, 0);
    if (!now) return g_bits != nullptr;
    SelectObject(g_dc, now);
    if (bmp) DeleteObject(bmp);
    bmp = now;
    g_bits = (unsigned*)bits;
    w = g_clientW;
    h = g_clientH;
    return true;
}
static void plan();
static void draw(const RECT* only = nullptr, bool preview_ = false) {
    static bool busy = false, pageMoved = false;
    static double last;
    if (busy || g_clientW <= 0 || g_clientH <= 0 || !fitPicture()) return;
    busy = true;
    RECT all = {0, 0, g_clientW, g_clientH};
    g_now = seconds();
    if (!preview_) {
        g_dt = pageMoved ? (float)min(0.05, g_now - last) : 1 / 120.0f;
        last = g_now;
        g_moving = false;
        g_movingRc = {};
    }
    if (!only && !preview_) { g_wantAll = false; g_wantPart = {}; }
    {
        Bitmap canvas(g_clientW, g_clientH, g_clientW * 4, PixelFormat32bppPARGB, (BYTE*)g_bits);
        Graphics g(&canvas);
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
        g_g = &g;
        if (preview_) {
            g_clip = g_paint = all;
            g_only = g_quiet = true;
            Design now = g_d;
            preview(g_area);
            g_only = g_quiet = false;
            g_paint = g_changed;
            if (g_again || !same(now, g_d)) g_wantAll = true;
        } else {
            g_paint = only ? *only : all;
            RECT both;
            if (only && IntersectRect(&both, only, &g_area)) { UnionRect(&both, only, &g_area); g_paint = both; }   // the preview is always drawn whole
            Design before = g_d;
            for (int i = 0; i < 3; i++) {   // again after a change, so the picture is never one step behind
                frame();
                g_dt = 0;
                bool released = g_in.released, wasDown = g_in.down;
                g_in.pressed = g_in.released = g_in.right = false;
                g_in.wheel = g_in.key = 0;
                g_in.chars.clear();
                if (released) g_active.clear();
                if (!wasDown && g_active.empty()) commit();
                if (!g_again && same(before, g_d)) break;
                before = g_d;
                g_paint = all;
            }
        }
        g_g = nullptr;
    }
    if (!IsRectEmpty(&g_paint)) show(g_paint);
    g_took[preview_ ? 0 : only ? 1 : 2].add(seconds() - g_now);
    busy = false;
    if (!preview_) {
        pageMoved = g_moving;
        if (g_moving) { UnionRect(&g_movingRc, &g_movingRc, &g_wantPart); g_wantPart = g_movingRc; }
    }
    if (g_later) {
        auto f = std::move(g_later);
        g_later = nullptr;
        f();
        g_in = Input();
        g_wantAll = true;
    }
    plan();
}
// When the next picture is needed
static bool g_follows;
static void plan() {
    if (g_wantAll || !IsRectEmpty(&g_wantPart) || g_barMoves || g_follows) { frameNext(); return; }
    // What moves all the time needs fewer pictures, and none while another window is in use.
    if (GetForegroundWindow() != g_wnd && !panelMonitor()) return;
    double pause = 1e9, now = seconds();
    if (g_section == Section::Designer && movesBehind(g_d)) pause = g_showed + showPause(g_d, g_bar.stirred()) - 0.002 - now;
    if (!g_alive.empty() && g_pop == Pop::None && g_held.kind == Kind::None) pause = min(pause, g_aliveAt + kAlivePause - now);
    if (pause < 1e8) frameNext(max(0.0, pause));
}
static void tick(bool preview_ = false) {   // time for another picture
    if (IsIconic(g_wnd)) return;
    if (g_wantAll) { draw(); return; }
    if (!IsRectEmpty(&g_wantPart)) {
        RECT r = g_wantPart, both;
        g_wantPart = {};
        draw(&r);
        if (g_wantAll || IntersectRect(&both, &r, &g_area)) return;
    }
    bool front = GetForegroundWindow() == g_wnd || panelMonitor();
    g_follows = front && playAlive();
    if (g_section != Section::Designer) { g_barMoves = false; plan(); return; }
    if (!preview_ && !g_barMoves && !(movesBehind(g_d) && front && seconds() >= g_showed + showPause(g_d, g_bar.stirred()) - 0.003)) { plan(); return; }
    bool over = GetTickCount64() < g_noteUntil || g_pop != Pop::None || g_held.kind != Kind::None;   // something lies on the preview
    if (over) draw(&g_area);
    else draw(nullptr, true);
}
static void ask() { InvalidateRect(g_wnd, nullptr, FALSE); }   // drawn once for however many requests are waiting
void redraw() { g_wantAll = true; ask(); }

static void findMonitors() {
    g_monitors.clear();
    EnumDisplayMonitors(nullptr, nullptr, [](HMONITOR m, HDC, LPRECT, LPARAM) -> BOOL {
        MONITORINFOEXW mi;
        mi.cbSize = sizeof mi;
        if (!GetMonitorInfoW(m, &mi)) return TRUE;
        std::wstring d = mi.szDevice;
        std::wstring label = monitorLabel(m);
        CharUpperBuffW(&label[0], 1);
        g_monitors.push_back({stableId(d), label, m, mi.rcMonitor, dpiOf(m)});
        return TRUE;
    }, 0);
}

// Only what the mouse enters or leaves looks different afterwards.
void showNow(const RECT& r, const RECT& within, void (*f)()) {   // straight into the window, without drawing the page
    RECT clip = g_clip, paint = g_paint, q;
    if (!g_bits || !IntersectRect(&q, &r, &within)) return;
    g_clip = within;
    g_paint = q;
    f();
    g_clip = clip;
    g_paint = paint;
    show(q);
}
static void moveMouse(POINT p) {
    if (g_section == Section::Designer && g_page == kPicturePage && g_find.empty() && g_pop == Pop::None && !g_wantAll && drawingOn(p)) return;
    POINT was = g_in.p;
    g_in.p = p;
    if (g_in.down || g_held.kind != Kind::None) { redraw(); return; }
    bool some = false;
    for (auto r : g_spots)
        if (PtInRect(&r, was) != PtInRect(&r, p)) {
            InflateRect(&r, px(4), px(4));
            RECT sum;
            UnionRect(&sum, &g_wantPart, &r);
            g_wantPart = sum;
            some = true;
        }
    if (g_pop == Pop::None && (PtInRect(&g_area, was) || PtInRect(&g_area, p))) g_wantPreview = some = true;
    if (some) ask();
}

void changeLanguage(int n) {
    if (!languageChoose(n)) { note(L"The language could not be saved."); return; }
    SetWindowTextW(g_wnd, tr(APP_TITLE L" settings"));
    findMonitors();   // their names
    loadApps();
    fillDesktop();
    tellBars();
    redraw();
}

static const UINT WM_OPEN = WM_APP + 20;       // from a second copy: show that section, for that monitor
static LRESULT CALLBACK proc(HWND h, UINT msg, WPARAM wp, LPARAM lp) {
    switch (msg) {
    case WM_PAINT: {
        PAINTSTRUCT ps;
        HDC dc = BeginPaint(h, &ps);
        bool part = !IsRectEmpty(&g_wantPart);
        if (g_bits && !g_wantAll && !part && !g_wantPreview) BitBlt(dc, 0, 0, g_clientW, g_clientH, g_dc, 0, 0, SRCCOPY);   // it was covered
        EndPaint(h, &ps);
        if (g_wantAll || !g_bits) draw();
        else if (part) { RECT r = g_wantPart; g_wantPart = {}; draw(&r); }
        else if (g_wantPreview) tick(true);
        g_wantPreview = false;
        return 0;
    }
    case WM_ERASEBKGND: return 1;
    case WM_MOVE: panelClose(); break;
    case WM_ACTIVATE: if (LOWORD(wp) == WA_INACTIVE) panelClose(); break;
    case WM_SIZE:
        panelClose();
        g_clientW = LOWORD(lp);
        g_clientH = HIWORD(lp);
        g_pop = Pop::None;
        draw();
        return 0;
    case WM_GETMINMAXINFO: {   // no larger than the monitor it is on
        MONITORINFO mi = {sizeof mi};
        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mi);
        ((MINMAXINFO*)lp)->ptMinTrackSize = {min((LONG)px(1000), mi.rcWork.right - mi.rcWork.left), min((LONG)px(660), mi.rcWork.bottom - mi.rcWork.top)};
        return 0;
    }
    case WM_DPICHANGED: {
        g_dpi = LOWORD(wp);
        RECT* r = (RECT*)lp;
        SetWindowPos(h, nullptr, r->left, r->top, r->right - r->left, r->bottom - r->top, SWP_NOZORDER | SWP_NOACTIVATE);
        return 0;
    }
    case WM_DISPLAYCHANGE: findMonitors(); redraw(); return 0;
    case WM_SETTINGCHANGE: if (lp && !lstrcmpW((LPCWSTR)lp, L"ImmersiveColorSet")) { loadLook(); redraw(); } return 0;
    case WM_OPEN:
        if (lp > 0 && lp <= (LPARAM)g_monitors.size() && g_edit.own.count(g_monitors[lp - 1].id)) pickMonitor(g_monitors[lp - 1].id);
        if (wp <= (WPARAM)Section::General) openSection((Section)wp);
        redraw();
        return 0;
    case WM_FRAME: framesStart(); tick(); softFrame(); return 0;
    case WM_TIMER: {
        if (wp == 2) { KillTimer(h, 2); draw(); return 0; }
        static int turn;   // the clock of the preview; now and then also whether the bars are running
        if (++turn % 4 == 0) draw(); else tick(true);
        return 0;
    }
    case WM_MOUSEMOVE: {
        TRACKMOUSEEVENT t = {sizeof t, TME_LEAVE, h, 0};
        TrackMouseEvent(&t);
        moveMouse({GET_X_LPARAM(lp), GET_Y_LPARAM(lp)});
        return 0;
    }
    case WM_MOUSELEAVE: if (!g_in.down) moveMouse({-1000, -1000}); return 0;
    case WM_LBUTTONDOWN:
        SetCapture(h);
        g_in.p = {GET_X_LPARAM(lp), GET_Y_LPARAM(lp)};
        g_in.down = g_in.pressed = true;
        draw();
        return 0;
    case WM_LBUTTONUP:
        if (!g_in.down) return 0;
        g_in.p = {GET_X_LPARAM(lp), GET_Y_LPARAM(lp)};
        g_in.down = false;
        g_in.released = true;
        ReleaseCapture();
        draw();
        return 0;
    case WM_RBUTTONUP: g_in.p = {GET_X_LPARAM(lp), GET_Y_LPARAM(lp)}; g_in.right = true; draw(); return 0;
    case WM_CAPTURECHANGED: if (g_in.down) { g_in.down = false; g_in.released = true; draw(); } return 0;
    case WM_MOUSEWHEEL: g_in.wheel += GET_WHEEL_DELTA_WPARAM(wp); draw(); return 0;
    case WM_CHAR:
        if (wp >= 32) { g_in.chars += (wchar_t)wp; redraw(); }
        return 0;
    case WM_KEYDOWN:
        if (GetKeyState(VK_CONTROL) & 0x8000) {
            bool text = !g_focus.empty();
            if (wp == 'Z' && !text) step(g_undo, g_redo);
            if (wp == 'Y' && !text) step(g_redo, g_undo);
            if (wp == 'F') { g_focus = L"find"; g_typed = g_find; g_caret = g_find.size(); }
            if (wp == 'S') { put(); apply(false); }
            if (wp == 'V' && text && OpenClipboard(h)) {
                if (HANDLE m = GetClipboardData(CF_UNICODETEXT)) { if (auto* s = (const wchar_t*)GlobalLock(m)) g_in.chars += std::wstring(s).substr(0, 200); GlobalUnlock(m); }
                CloseClipboard();
            }
            draw();
            return 0;
        }
        if (wp == VK_ESCAPE && g_pop != Pop::None) g_pop = Pop::None;
        else g_in.key = (int)wp;
        draw();
        return 0;
    case WM_CLOSE:
        put();
        if (!sameAll(g_edit, g_saved)) {
            int r = MessageBoxW(h, tr(L"Keep the changes to your bars?"), APP_TITLE, MB_YESNOCANCEL | MB_ICONQUESTION);
            if (r == IDCANCEL) return 0;
            if (r == IDYES) apply(true);
        }
        DestroyWindow(h);
        return 0;
    case WM_DESTROY:
        logf(L"designer pictures: %d of the preview (%.1f ms, longest %.0f), %d of parts (%.1f, %.0f), %d of everything (%.1f, %.0f)", g_took[0].n, g_took[0].each(), g_took[0].most * 1000,
             g_took[1].n, g_took[1].each(), g_took[1].most * 1000, g_took[2].n, g_took[2].each(), g_took[2].most * 1000);
        {   // the steps of a drawing, and too many old pictures
            std::vector<std::wstring> needed = picturesOf(g_saved.all);
            for (auto& o : g_saved.own) for (auto& n : picturesOf(o.second)) needed.push_back(n);
            for (auto& o : savedDesigns()) for (auto& n : picturesOf(o.d)) needed.push_back(n);
            closePaper(needed);
            tidyPictures(needed);
        }
        PostQuitMessage(0);
        return 0;
    case WM_DROPFILES: {   // one picture, for the background
        wchar_t f[1024] = L"";
        DragQueryFileW((HDROP)wp, 0, f, 1024);
        DragFinish((HDROP)wp);
        if (*f) { bringPicture(f, &Design::image); openDesignerPage(L"Own pictures"); redraw(); }
        return 0;
    }
    }
    return DefWindowProcW(h, msg, wp, lp);
}

int runDesigner(HINSTANCE inst, const std::wstring& monitor, bool settings) {
    Section section = settings ? Section::Home : Section::Designer;
    if (HWND open = FindWindowW(L"MultiBar.Designer", nullptr)) {   // one is enough
        int at = 0;
        findMonitors();
        for (size_t i = 0; i < g_monitors.size(); i++) if (g_monitors[i].id == monitor) at = (int)i + 1;
        PostMessageW(open, WM_OPEN, (WPARAM)section, at);
        ShowWindow(open, IsIconic(open) ? SW_RESTORE : SW_SHOW);
        SetForegroundWindow(open);
        return 0;
    }
    g_section = section;
    g_inst = inst;
    OleInitialize(nullptr);
    ULONG_PTR gdip;
    GdiplusStartupInput gi;
    GdiplusStartup(&gdip, &gi, nullptr);
    g_cfg.load();
    g_designs.load();
    rulesLoad();
    g_pretendSound = true;
    g_theme = themeOf(g_designs.all);
    g_saved = g_edit = g_done = g_designs;
    findMonitors();
    if (g_edit.own.count(monitor)) g_target = monitor;
    take();
    g_own = savedDesigns();
    loadApps();
    fillDesktop();

    WNDCLASSEXW wc = {sizeof wc};
    wc.lpfnWndProc = proc;
    wc.hInstance = inst;
    wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    wc.hIcon = LoadIconW(inst, MAKEINTRESOURCEW(1));
    wc.lpszClassName = L"MultiBar.Designer";
    RegisterClassExW(&wc);
    // On the monitor whose bar was used, at most as large as fits.
    HMONITOR m = nullptr;
    for (auto& o : g_monitors) if (o.id == monitor) m = o.h;
    POINT p;
    GetCursorPos(&p);
    if (!m) m = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY);
    MONITORINFO mi = {sizeof mi};
    GetMonitorInfoW(m, &mi);
    g_dpi = dpiOf(m);
    int W = min((int)(mi.rcWork.right - mi.rcWork.left) - px(20), px(1280)), H = min((int)(mi.rcWork.bottom - mi.rcWork.top) - px(20), px(860));
    g_wnd = CreateWindowExW(0, wc.lpszClassName, tr(APP_TITLE L" settings"), WS_OVERLAPPEDWINDOW, (mi.rcWork.left + mi.rcWork.right - W) / 2,
                            (mi.rcWork.top + mi.rcWork.bottom - H) / 2, W, H, nullptr, nullptr, inst, nullptr);
    if (!g_wnd) return 1;
    DragAcceptFiles(g_wnd, TRUE);
    loadLook();
    framesTell(g_wnd);
    SetTimer(g_wnd, 1, 500, nullptr);
    ShowWindow(g_wnd, SW_SHOWNORMAL);
    SetForegroundWindow(g_wnd);
    MSG msg;
    while (GetMessageW(&msg, nullptr, 0, 0) > 0) {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    return 0;
}
