// Lays out and draws a bar from a Design and a Scene. Knows nothing about real windows, so
// the designer's preview and the real bars cannot differ.
#include "design.h"
#include <cmath>
#include <unordered_map>
using namespace Gdiplus;

static const int kText = TextRenderingHintAntiAliasGridFit;

// ---- text ----------------------------------------------------------------------
// Fonts and widths are kept, because looking a font up takes longer than drawing with it.
// Never freed: they would outlive GDI+ at exit.
static Font* fontOf(const std::wstring& name, float px, bool bold) {
    static auto& kept = *new std::map<std::pair<std::wstring, int>, std::unique_ptr<Font>>;
    int size = (int)(max(px, 1.0f) * 16 + 0.5f);
    if (kept.size() > 300) kept.clear();   // a slider can ask for very many sizes
    auto& f = kept[{name, size * 2 + bold}];
    if (!f) {
        FontFamily wanted(name.c_str()), segoe(L"Segoe UI");
        const FontFamily* family = wanted.IsAvailable() ? &wanted : segoe.IsAvailable() ? &segoe : FontFamily::GenericSansSerif();
        f = std::make_unique<Font>(family, size / 16.0f, bold ? FontStyleBold : FontStyleRegular, UnitPixel);
    }
    return f.get();
}
SizeF measure(const std::wstring& t, const std::wstring& font, float px, bool bold) {
    static auto& kept = *new std::map<std::pair<std::wstring, int>, SizeF>;
    std::pair<std::wstring, int> key = {font + L"|" + t, (int)(px * 16 + 0.5f) * 2 + bold};
    auto it = kept.find(key);
    if (it != kept.end()) return it->second;
    if (kept.size() > 2000) kept.clear();
    static auto& g = *new Graphics(new Bitmap(1, 1, PixelFormat32bppPARGB));
    g.SetTextRenderingHint((TextRenderingHint)kText);
    RectF out;
    StringFormat f(StringFormat::GenericTypographic());
    f.SetFormatFlags(f.GetFormatFlags() | StringFormatFlagsMeasureTrailingSpaces);
    g.MeasureString(t.c_str(), -1, fontOf(font, px, bold), PointF(0, 0), &f, &out);
    return kept[key] = SizeF(out.Width, out.Height);
}
void drawText(Graphics& g, const std::wstring& t, const RECT& r, const std::wstring& font, float px, bool bold, const Color& c, int align, bool wrap) {
    if (r.right <= r.left || t.empty()) return;
    StringFormat f(StringFormat::GenericTypographic());
    f.SetFormatFlags(wrap ? 0 : StringFormatFlagsNoWrap | StringFormatFlagsNoFitBlackBox);
    f.SetTrimming(StringTrimmingEllipsisCharacter);
    f.SetAlignment(align == 1 ? StringAlignmentCenter : align == 2 ? StringAlignmentFar : StringAlignmentNear);
    SolidBrush b(c);
    g.SetTextRenderingHint((TextRenderingHint)kText);
    Font* z = fontOf(font, px, bold);
    float top = (float)r.top, high = (float)(r.bottom - r.top);
    if (!wrap) {   // centred by the height of the font, not of these letters, so that neighbours line up
        float line = std::ceil(z->GetHeight(&g));
        top = std::floor(top + (high - line) / 2);
        high = line + 1;
    }
    g.DrawString(t.c_str(), -1, z, RectF((float)r.left, top, (float)(r.right - r.left), high), &f, &b);
}

struct Print {   // a fingerprint of everything put into it
    unsigned long long h = 1469598103934665603ull;
    void bytes(const void* p, size_t n) { for (size_t i = 0; i < n; i++) h = (h ^ ((const BYTE*)p)[i]) * 1099511628211ull; }
    template <class T> Print& operator<<(const T& v) { bytes(&v, sizeof v); return *this; }
    Print& operator<<(const std::wstring& t) { *this << t.size(); bytes(t.data(), t.size() * 2); return *this; }
};

// ---- pictures that are kept ------------------------------------------------------
// Text and icons take most of the time of drawing a button, and they are the same in nearly every
// picture. What is asked for a second time is kept ready to be copied. Something that differs in
// every picture, as while it fades in, is never asked for twice and takes no memory.
struct Kept { std::vector<unsigned> px; int w = 0, h = 0; unsigned used = 0; };
static std::unordered_map<unsigned long long, Kept> g_kept;
static size_t g_keptSize;             // pixels
static unsigned g_keptTurn;
static const size_t kKeptMost = 1024 * 1024;
static DrawTarget g_target;
void drawInto(const DrawTarget& t) { g_target = t; }

static void keepLess() {   // half of it goes, the longest unused first
    std::vector<unsigned> age;
    for (auto& k : g_kept) age.push_back(k.second.used);
    std::nth_element(age.begin(), age.begin() + age.size() / 2, age.end());
    unsigned middle = age[age.size() / 2];
    for (auto it = g_kept.begin(); it != g_kept.end();) {
        if (it->second.used > middle) { ++it; continue; }
        g_keptSize -= it->second.px.size();
        it = g_kept.erase(it);
    }
}
void keptTidy() {   // now and then: what was not used since the last time goes
    static unsigned last;
    for (auto it = g_kept.begin(); it != g_kept.end();) {
        if (it->second.used > last) { ++it; continue; }
        g_keptSize -= it->second.px.size();
        it = g_kept.erase(it);
    }
    last = g_keptTurn;
}
// The picture with that fingerprint, which belongs at x, y; at: where that is among the pixels. None: the caller has to draw it itself this time.
template <class F> static const Kept* kept(Graphics& g, unsigned long long key, int x, int y, int w, int h, POINT& at, F draw) {
    if (!g_target.px || w <= 0 || h <= 0 || (size_t)w * h > kKeptMost / 8) return nullptr;
    Matrix m;
    REAL e[6];
    g.GetTransform(&m);
    m.GetElements(e);
    if (e[0] != 1 || e[1] != 0 || e[2] != 0 || e[3] != 1 || e[4] != std::floor(e[4]) || e[5] != std::floor(e[5])) return nullptr;
    if (g_kept.size() > 4000 || g_keptSize > kKeptMost) keepLess();
    auto put = g_kept.try_emplace(key);
    Kept& k = put.first->second;
    k.used = ++g_keptTurn;
    if (put.second) return nullptr;
    if (k.px.empty()) {
        k.w = w;
        k.h = h;
        k.px.assign((size_t)w * h, 0);
        g_keptSize += k.px.size();
        Bitmap b(w, h, w * 4, PixelFormat32bppPARGB, (BYTE*)k.px.data());
        Graphics o(&b);
        o.SetSmoothingMode(SmoothingModeAntiAlias);
        o.SetInterpolationMode(InterpolationModeHighQualityBicubic);
        o.SetPixelOffsetMode(PixelOffsetModeHalf);
        o.TranslateTransform((float)-x, (float)-y);
        draw(o);
    }
    g.Flush(FlushIntentionSync);
    at = {x + (LONG)e[4], y + (LONG)e[5]};
    return &k;
}
// For every line of it that can be seen: f(the target's pixels, its own, how many, x and y of the first one in it)
template <class F> static void overKept(const Kept& k, POINT at, F f) {
    const DrawTarget& t = g_target;
    int l = max(at.x, t.clip.left), r = min(at.x + k.w, t.clip.right), top = max(at.y, t.clip.top), end = min(at.y + k.h, t.clip.bottom);
    if (l < r) for (int j = top; j < end; j++) f(t.px + (size_t)j * t.stride + l, &k.px[(size_t)(j - at.y) * k.w + l - at.x], r - l, l - at.x, j - at.y);
}
template <class F> static bool keptAt(Graphics& g, unsigned long long key, int x, int y, int w, int h, F draw) {
    POINT at;
    const Kept* k = kept(g, key, x, y, w, h, at, draw);
    if (k) overKept(*k, at, [](unsigned* to, const unsigned* from, int n, int, int) { blendOver(to, to, from, n); });
    return k;
}
// Lays a colour over one pixel; a: 0 to 255
static inline void tint(unsigned& d, const Color& c, unsigned a) {
    if (!a) return;
    unsigned v = d, k = 255 - a;
    auto part = [&](int s, unsigned c) { return ((v >> s & 255) * k + c * a + 127) / 255 << s; };
    d = part(0, c.GetB()) | part(8, c.GetG()) | part(16, c.GetR()) | part(24, 255);
}

// Windows 11 calls its icon font Segoe Fluent Icons, Windows 10 Segoe MDL2 Assets.
const std::wstring& glyphFont() {
    static std::wstring name;
    static bool looked = false;
    if (!looked) {
        looked = true;
        for (const wchar_t* n : {L"Segoe MDL2 Assets", L"Segoe Fluent Icons"}) if (FontFamily(n).IsAvailable()) name = n;
    }
    return name;
}
bool haveGlyphs() { return !glyphFont().empty(); }

std::wstring clockText(const Design& d, const SYSTEMTIME& t) {
    wchar_t a[96] = L"", b[128] = L"";
    if (d.time) {
        const wchar_t* f = d.hours == 1 ? d.seconds ? L"HH:mm:ss" : L"HH:mm" : d.hours == 2 ? d.seconds ? L"h:mm:ss tt" : L"h:mm tt" : nullptr;
        GetTimeFormatEx(LOCALE_NAME_USER_DEFAULT, f || d.seconds ? 0 : TIME_NOSECONDS, &t, f, a, 96);
    }
    if (d.date) {
        const wchar_t* f = d.dateStyle == 1 ? L"ddd d MMM" : d.dateStyle == 2 ? L"yyyy-MM-dd" : d.dateStyle == 3 ? d.dateFormat.c_str() : d.edge >= 2 ? L"d MMM" : nullptr;   // a narrow bar has no room for a year
        if (!GetDateFormatEx(f ? dateLocale() : LOCALE_NAME_USER_DEFAULT, f ? 0 : DATE_SHORTDATE, &t, f && *f ? f : nullptr, b, 128, nullptr)) b[0] = 0;
    }
    std::wstring first = d.dateFirst ? b : a, second = d.dateFirst ? a : b;
    if (a[0] && b[0]) first += d.oneLine ? L"   " : L"\n";
    return first + second;
}
static std::vector<std::wstring> lines(const std::wstring& s) {
    size_t n = s.find(L'\n');
    if (n == std::wstring::npos) return {s};
    return {s.substr(0, n), s.substr(n + 1)};
}

// ---- layout --------------------------------------------------------------------
struct StatusBit { QuickGlyph glyph; std::wstring number; };
static std::vector<StatusBit> statusBits(const Design& d, const QuickStatus& all) {
    std::vector<StatusBit> v;
    for (int part = 0; part < 3; part++) {
        QuickStatus q = all;
        if (part != 0 || !d.network) q.net = QuickStatus::Unknown;
        if (part != 1 || !d.sound) q.volume = -1;
        if (part != 2 || !d.battery) q.battery = -1;
        for (auto& g : quickGlyphs(q)) {
            int n = part == 1 ? q.volume : part == 2 ? q.battery : -1;
            v.push_back({g, d.percent && n >= 0 ? std::to_wstring(n) + L"%" : L""});
        }
    }
    return v;
}
static bool sideways(const Design& d) { return d.edge >= 2; }
static bool isButton(Kind k) {
    return k == Kind::Start || k == Kind::Search || k == Kind::TaskView || k == Kind::Widgets || k == Kind::Pin || k == Kind::Window;
}
static float textSize(const BarView& b, int size) { return size * b.dpi / 96.0f; }
// A status icon with room around it, as wide for every icon so the bar does not twitch.
static int glyphRoom(const BarView& b) { return b.px(b.d.glyph) + b.px(10); }

static std::wstring steady(std::wstring t) {   // digits differ in width; measure with one that is wide
    for (auto& c : t) if (c >= L'0' && c <= L'9') c = L'0';
    return t;
}
static int ownPictureSize(const BarView& b) { return min(b.px(b.d.icon), max(8, (int)(sideways(b.d) ? b.size.cx : b.size.cy) - 2 * b.px(b.d.margin) - b.px(4))); }
static int lengthOf(const BarView& b, Kind k, const Scene& s) {
    const Design& d = b.d;
    bool side = sideways(d);
    switch (k) {
    case Kind::Start:
        if (d.startStyle == 4 && !side) return max(b.px(d.button), (int)measure(d.startText, d.font, textSize(b, d.startSize), true).Width + b.px(20));
        return b.px(d.button);
    case Kind::Search: case Kind::TaskView: case Kind::Widgets: return b.px(d.button);
    case Kind::Icon: return b.px(d.trayButton);
    case Kind::Tray: return b.px(max(28, d.trayButton));
    case Kind::Bell: return b.px(max(28, d.glyph + 12));
    case Kind::Desktop: return b.px(8);
    case Kind::Space: return b.px(20);
    case Kind::Line: return b.px(9);
    case Kind::Quick: {
        if (!haveGlyphs() || !s.quick.known) return b.px(40);
        int w = b.px(10);
        for (auto& x : statusBits(d, s.quick)) {
            w += glyphRoom(b);
            if (!x.number.empty() && !side) w += (int)measure(L"100%", d.font, textSize(b, d.fontSize), d.bold).Width + b.px(4);
        }
        return w;
    }
    case Kind::Music: return b.px(max(26, d.glyph + 10));
    case Kind::Load:
        if (side) return b.px(44);
        if (d.loadStyle) return b.px(d.loadStyle == 1 ? 34 : 60);
        return (int)std::ceil(measure(L"RAM 100%", d.font, textSize(b, d.fontSize), d.bold).Width) + b.px(14);
    case Kind::Clock: {
        std::wstring t = steady(clockText(d, s.now));
        if (t.empty()) return b.px(24);
        float w = 0, h = 0;
        for (auto& l : lines(t)) {
            SizeF z = measure(l, d.font, textSize(b, d.clockSize), d.clockBold);
            w = max(w, z.Width);
            h += z.Height;
        }
        return side ? (int)h + b.px(10) : (int)std::ceil(w) + b.px(18);
    }
    case Kind::Own1: case Kind::Own2: case Kind::Own3: {
        auto& o = ownPart(ownIndex(k));
        std::wstring t = steady(ownText(d.*o.text, s, true));
        int icon = (d.*o.picture).empty() ? 0 : ownPictureSize(b);
        if (t.empty()) return icon ? icon + b.px(12) : b.px(24);
        float w = 0, h = 0;
        for (auto& l : lines(t)) { SizeF z = measure(l, d.font, textSize(b, d.ownSize), d.ownBold); w = max(w, z.Width); h += z.Height; }
        return side ? (int)h + icon + b.px(10) : (int)std::ceil(w) + b.px(18) + (icon ? icon + b.px(2) : 0);
    }
    default: return 0;
    }
}

void layoutBar(BarView& b, const Scene& s, int maxLength) {
    const Design& d = b.d;
    bool side = sideways(d);
    int across = side ? b.size.cx : b.size.cy;
    int pad = min(b.px(d.margin), max(0, across / 2 - 2)), gap = b.px(d.gap), small_ = b.px(2);
    struct Cell { Item it; int len; };
    std::vector<Cell> zone[3];
    const std::wstring* text[3] = {&d.left, &d.centre, &d.right};
    int iconsLeft = maxLength / 3 / max(1, b.px(d.trayButton));
    for (int z = 0; z < 3; z++) {
        int part = -1;
        for (Kind k : partsOf(*text[z])) {
            size_t before = zone[z].size();
            part++;
            auto mark = [&] { for (size_t i = before; i < zone[z].size(); i++) { zone[z][i].it.zone = z; zone[z][i].it.part = part; } };
            if (k == Kind::Apps) {
                for (auto& i : s.apps) if (i.kind != Kind::Pin || d.pins) zone[z].push_back({i, -1});
                mark();
                continue;
            }
            Item i;
            i.kind = k;
            zone[z].push_back({i, lengthOf(b, k, s)});
            if (k == Kind::Music)   // back, play, forward
                for (i.id = 1; i.id < 3; i.id++) zone[z].push_back({i, lengthOf(b, k, s)});
            if (k == Kind::Tray)
                for (auto& t : s.icons) if (iconsLeft-- > 0) zone[z].push_back({t, lengthOf(b, Kind::Icon, s)});
            mark();
        }
    }
    auto after = [&](Kind k) { return isButton(k) ? gap : k == Kind::Icon || k == Kind::Desktop || k == Kind::Music ? 0 : small_; };
    int inset = b.px(d.inset), first = inset + pad, last = inset + pad;
    for (int z = 2; z >= 0; z--)
        if (!zone[z].empty()) { if (zone[z].back().it.kind == Kind::Desktop) last = inset; break; }
    auto narrow = [](const Item& i) { return i.kind == Kind::Pin || !i.wide; };
    int fixed = first + last, pins = 0, wins = 0, zones = 0;
    for (auto& z : zone) {
        zones += !z.empty();
        for (size_t i = 0; i < z.size(); i++) {
            if (z[i].len >= 0) fixed += z[i].len;
            else (narrow(z[i].it) ? pins : wins)++;
            if (i + 1 < z.size()) fixed += after(z[i].it.kind);
        }
    }
    int between = b.px(8);
    fixed += max(0, zones - 1) * between;
    int target = d.fit ? maxLength : MulDiv(maxLength, d.length, 100);
    int pin = b.px(d.button), win = d.labels && (!side || across >= b.px(100)) && !side ? b.px(max(d.labelWidth, d.button)) : pin;
    int room = target - fixed;
    if (wins) win = min(win, max(min(pin, win), (room - pins * pin) / wins));
    if (pins * pin + wins * win > room && pins + wins) pin = win = max(4, room / (pins + wins));   // very full: shrink everything evenly
    int length = d.fit ? min(maxLength, fixed + pins * pin + wins * win) : target;
    (side ? b.size.cy : b.size.cx) = length;

    int total[3] = {};
    for (int z = 0; z < 3; z++)
        for (size_t i = 0; i < zone[z].size(); i++) {
            Cell& c = zone[z][i];
            if (c.len < 0) c.len = narrow(c.it) ? pin : win;
            total[z] += c.len + (i + 1 < zone[z].size() ? after(c.it.kind) : 0);
        }
    int end0 = first + total[0] + (total[0] ? between : 0), start2 = length - last - total[2];
    int start1 = max(end0, min((length - total[1]) / 2, start2 - (total[2] ? between : 0) - total[1]));
    int start[3] = {first, start1, start2};
    std::vector<Item> v;
    for (int z = 0; z < 3; z++) {
        int x = start[z];
        for (auto& c : zone[z]) {
            c.it.rc = side ? RECT{pad, x, across - pad, x + c.len} : RECT{x, pad, x + c.len, across - pad};
            x += c.len + after(c.it.kind);
            v.push_back(c.it);
        }
    }
    b.items = std::move(v);
    for (int* n : {&b.hot, &b.down, &b.over}) if (*n >= (int)b.items.size()) *n = -1;
}

int hitItem(const BarView& b, POINT p) {
    // The strip beside the buttons counts too, so the screen edge works.
    for (size_t i = 0; i < b.items.size(); i++) {
        const RECT& r = b.items[i].rc;
        if (b.items[i].kind == Kind::Space || b.items[i].kind == Kind::Line) continue;
        if (sideways(b.d) ? p.y >= r.top && p.y < r.bottom : p.x >= r.left && p.x < r.right) return (int)i;
    }
    return -1;
}

// ---- drawing ---------------------------------------------------------------------
static void roundPath(GraphicsPath& p, float x, float y, float w, float h, float rad) {
    float d = min(rad * 2, min(w, h));
    if (d <= 0.5f) { p.AddRectangle(RectF(x, y, w, h)); return; }
    p.AddArc(x, y, d, d, 180, 90);
    p.AddArc(x + w - d, y, d, d, 270, 90);
    p.AddArc(x + w - d, y + h - d, d, d, 0, 90);
    p.AddArc(x, y + h - d, d, d, 90, 90);
    p.CloseFigure();
}
// Round shapes are kept in white, so that one serves for every colour and strength. edge: only a line of that width along its inside
static const Kept* roundShape(Graphics& g, const RectF& r, float rad, float edge, POINT& at) {
    int x = (int)std::floor(r.X), y = (int)std::floor(r.Y);
    Print p;
    p << L'r' << r.X - x << r.Y - y << r.Width << r.Height << rad << edge;
    return kept(g, p.h, x, y, (int)std::ceil(r.X + r.Width) - x, (int)std::ceil(r.Y + r.Height) - y, at, [&](Graphics& o) {
        GraphicsPath q;
        roundPath(q, r.X + edge / 2, r.Y + edge / 2, r.Width - edge, r.Height - edge, rad);
        if (edge > 0) { Pen pen(Color(255, 255, 255), edge); o.DrawPath(&pen, &q); }
        else { SolidBrush b(Color(255, 255, 255)); o.FillPath(&b, &q); }
    });
}
static void fillShape(Graphics& g, const RectF& r, float rad, const Color& c) {
    if (r.Width <= 0 || r.Height <= 0 || !c.GetA()) return;
    POINT at;
    if (const Kept* k = roundShape(g, r, rad, 0, at)) {
        unsigned a = c.GetA();
        overKept(*k, at, [&](unsigned* to, const unsigned* from, int n, int, int) { for (int i = 0; i < n; i++) tint(to[i], c, ((from[i] >> 24) * a + 127) / 255); });
        return;
    }
    GraphicsPath p;
    roundPath(p, r.X, r.Y, r.Width, r.Height, rad);
    SolidBrush br(c);
    g.FillPath(&br, &p);
}
void fillRound(Graphics& g, const RECT& r, float rad, const Color& c) {
    fillShape(g, RectF((float)r.left, (float)r.top, (float)(r.right - r.left), (float)(r.bottom - r.top)), rad, c);
}
static Color fade(const Color& c, float f) { return Color((BYTE)(c.GetA() * f + 0.5f), c.GetR(), c.GetG(), c.GetB()); }

void drawTrayIcon(Graphics& g, const TrayIcon& t, int x, int y, int size) {
    if (t.icon) g.DrawImage(t.icon.get(), RectF((float)x, (float)y, (float)size, (float)size));
    else fillRound(g, {x, y, x + size, y + size}, size / 6.0f, g_theme.dim);
}

// The animations on buttons. They stay open while they are in use.
static int frameNow(const std::wstring& name, double t) {
    static std::map<std::wstring, std::shared_ptr<Picture>> open;
    if (!pictureMoves(name)) return 0;
    if (open.size() > 8) open.clear();
    auto& p = open[name];
    if (!p) p = openPicture(name);
    return p ? p->frameAt(t) : 0;
}
static BitmapPtr movingPicture(const std::wstring& name, int size, double t) {
    static std::map<std::wstring, BitmapPtr> frames;
    static size_t bytes;
    int frame = frameNow(name, t), most = min(512, max(16, (size + 15) / 16 * 16));
    std::wstring key = std::to_wstring(frame) + L"|" + std::to_wstring(most) + name;
    auto it = frames.find(key);
    if (it != frames.end()) return it->second;
    auto p = firstFrame(name, most, frame);
    size_t need = p ? (size_t)p->GetWidth() * p->GetHeight() * 4 : 0;
    if (bytes + need > 12u << 20) { frames.clear(); bytes = 0; }
    bytes += need;
    return frames[key] = p;
}
static BitmapPtr picture(const std::wstring& name, int size = 2560, double t = 0) {   // size: how large it is needed; what is much larger would only cost memory and time
    static std::map<std::wstring, BitmapPtr> cache;
    if (name.empty()) return nullptr;
    if (pictureMoves(name)) return movingPicture(name, size, t);
    int most = 128;
    while (most < size * 2 && most < 2560) most *= 2;
    most = min(most, 2560);
    std::wstring file = std::to_wstring(most) + L"|" + name;
    auto it = cache.find(file);
    if (it != cache.end()) return it->second;
    BitmapPtr out;
    if (name[0] == L':') {
        out = firstFrame(name, min(most, 512));
        if (cache.size() > 20) cache.clear();
        return cache[file] = out;
    }
    Bitmap raw(name.c_str());   // copied, because this one keeps the file open
    int w = raw.GetWidth(), h = raw.GetHeight();
    if (raw.GetLastStatus() == Ok && w > 0 && h > 0) {
        double f = min(1.0, (double)most / max(w, h));
        out = std::make_shared<Bitmap>(max(1, (int)(w * f)), max(1, (int)(h * f)), PixelFormat32bppPARGB);
        Graphics g(out.get());
        g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
        g.DrawImage(&raw, 0, 0, out->GetWidth(), out->GetHeight());
    }
    if (cache.size() > 20) cache.clear();
    return cache[file] = out;
}

// A picture as the background of a button
static void pictureOn(Graphics& g, const RECT& r, float round, const std::wstring& name, int stretched, float strength, double t) {
    static std::map<std::pair<int, int>, PictureLayer> layers;   // by size: buttons with and without a title
    static std::wstring of;
    int w = r.right - r.left, h = r.bottom - r.top;
    if (w < 1 || h < 1) return;
    if (of != name || layers.size() > 6) { layers.clear(); of = name; }
    PictureLayer& l = layers[{w, h}];
    l.most = 4u << 20;
    const unsigned* px = l.paint(name, {stretched ? 4 : 0, 50}, w, h, 96, false, t);
    if (!px) return;
    std::vector<unsigned> own(px, px + (size_t)w * h);
    fadePixels(own.data(), own.size(), (int)(strength * 100 + 0.5f));
    Bitmap b(w, h, w * 4, PixelFormat32bppPARGB, (BYTE*)own.data());
    TextureBrush br(&b, WrapModeClamp);
    br.TranslateTransform((float)r.left, (float)r.top);
    GraphicsPath p;
    roundPath(p, (float)r.left, (float)r.top, (float)w, (float)h, round);
    g.FillPath(&br, &p);
}

// Every picture gets a number of its own, because the address of one that is gone can come back.
static unsigned iconNumber(const BitmapPtr& icon) {
    struct Named { std::weak_ptr<Bitmap> is; unsigned number; };
    static std::unordered_map<Bitmap*, Named> known;
    static unsigned last;
    auto& n = known[icon.get()];
    if (n.is.lock() != icon) {
        n = {icon, ++last};
        if (known.size() > 500) for (auto it = known.begin(); it != known.end();) it = it->second.is.expired() ? known.erase(it) : std::next(it);
        return last;
    }
    return n.number;
}
// How bright it is, 0 to 255; more than that: it has colours of its own and shows on anything
static int iconLight(const BitmapPtr& icon) {
    static std::unordered_map<unsigned, int> known;
    unsigned id = iconNumber(icon);
    auto it = known.find(id);
    if (it != known.end()) return it->second;
    if (known.size() > 500) known.clear();
    double light = 0, solid = 0, colour = 0;
    int w = icon->GetWidth(), h = icon->GetHeight();
    for (int y = 0; y < 16; y++) for (int x = 0; x < 16; x++) {
        Color c;
        icon->GetPixel((2 * x + 1) * w / 32, (2 * y + 1) * h / 32, &c);
        solid += c.GetA();
        light += c.GetA() * (c.GetR() * 0.30 + c.GetG() * 0.59 + c.GetB() * 0.11);
        colour += c.GetA() * (max(max(c.GetR(), c.GetG()), c.GetB()) - min(min(c.GetR(), c.GetG()), c.GetB()));
    }
    return known[id] = solid < 1 || colour / solid > 60 ? 256 : (int)(light / solid);
}
static void drawIconNow(Graphics& g, Bitmap* icon, const RectF& at, int style, const Color& tint, float alpha) {
    if (style == 0 && alpha >= 1) { g.DrawImage(icon, at); return; }
    ColorMatrix m = {};
    for (int i = 0; i < 5; i++) m.m[i][i] = 1;
    if (style) {
        const float w[3] = {0.3f, 0.59f, 0.11f};
        for (int from = 0; from < 3; from++)
            for (int to = 0; to < 3; to++) m.m[from][to] = style == 4 ? 0 : style == 1 ? w[from] : w[from] * 0.35f;
        if (style == 4) { m.m[4][0] = tint.GetR() / 255.0f; m.m[4][1] = tint.GetG() / 255.0f; m.m[4][2] = tint.GetB() / 255.0f; }   // only its shape
        if (style == 2) {   // one colour: mostly the tint, with a little of the icon's light and dark
            m.m[4][0] = tint.GetR() / 255.0f * 0.75f;
            m.m[4][1] = tint.GetG() / 255.0f * 0.75f;
            m.m[4][2] = tint.GetB() / 255.0f * 0.75f;
        }
    }
    m.m[3][3] = alpha;
    ImageAttributes a;
    a.SetColorMatrix(&m);
    g.DrawImage(icon, at, 0, 0, (REAL)icon->GetWidth(), (REAL)icon->GetHeight(), UnitPixel, &a);
}

static void drawIcon(Graphics& g, const BitmapPtr& icon, const RectF& at, int style, const Color& tint, float alpha) {
    if (at.X == std::floor(at.X) && at.Y == std::floor(at.Y)) {
        Print p;
        p << L'i' << iconNumber(icon) << at.Width << style << tint.GetValue() << alpha;
        int z = (int)std::ceil(at.Width);
        if (keptAt(g, p.h, (int)at.X, (int)at.Y, z, z, [&](Graphics& o) { drawIconNow(o, icon.get(), at, style, tint, alpha); })) return;
    }
    drawIconNow(g, icon.get(), at, style, tint, alpha);
}

static void drawBadge(Graphics& g, float x, float y, float z, const std::wstring& text, const BarView& b) {   // a round one with a number
    bool dot = text == L"\x2022";
    float w = dot ? z * 0.6f : max(z, z * (0.45f + 0.35f * text.size()));
    RECT r = {(int)(x + z - w), (int)y, (int)(x + z), (int)(y + (dot ? z * 0.6f : z))};
    Color c = b.theme.badge;
    fillRound(g, r, z, c);
    if (dot) return;
    bool pale = c.GetR() * 3 + c.GetG() * 6 + c.GetB() > 1700;
    RECT wide = {r.left - (int)z, r.top, r.right + (int)z, r.bottom};
    drawText(g, text, wide, b.d.font, z * 0.68f, true, pale ? Color(0, 0, 0) : Color(255, 255, 255), 1);
}

// Our own drawings, so they do not depend on which icon fonts are installed.
void drawPart(Graphics& g, Kind k, float cx, float cy, float u, const Color& c) {
    Pen pen(c, 1.5f * u);
    pen.SetLineCap(LineCapRound, LineCapRound, DashCapRound);
    pen.SetLineJoin(LineJoinRound);
    SolidBrush fill(c);
    if (k == Kind::Search) {
        g.DrawEllipse(&pen, cx - 8 * u, cy - 8 * u, 12 * u, 12 * u);
        g.DrawLine(&pen, cx + 2.5f * u, cy + 2.5f * u, cx + 8 * u, cy + 8 * u);
    } else if (k == Kind::TaskView) {
        g.DrawRectangle(&pen, cx - 9 * u, cy - 8 * u, 12 * u, 12 * u);
        PointF p[4] = {{cx + 6 * u, cy - 4 * u}, {cx + 9 * u, cy - 4 * u}, {cx + 9 * u, cy + 8 * u}, {cx - 5 * u, cy + 8 * u}};
        g.DrawLines(&pen, p, 4);
    } else if (k == Kind::Widgets) {
        g.DrawRectangle(&pen, cx - 9 * u, cy - 8 * u, 7 * u, 16 * u);
        g.DrawRectangle(&pen, cx + 2 * u, cy - 8 * u, 7 * u, 6 * u);
        g.DrawRectangle(&pen, cx + 2 * u, cy + 2 * u, 7 * u, 6 * u);
    } else if (k == Kind::Bell) {
        GraphicsPath p;
        p.AddArc(cx - 5 * u, cy - 7 * u, 10 * u, 10 * u, 180, 180);
        p.AddLine(cx + 5 * u, cy + 1 * u, cx + 7 * u, cy + 4 * u);
        p.AddLine(cx - 7 * u, cy + 4 * u, cx - 5 * u, cy + 1 * u);
        p.CloseFigure();
        g.DrawPath(&pen, &p);
        g.DrawArc(&pen, cx - 2 * u, cy + 4 * u, 4 * u, 3.5f * u, 0, 180);
    } else if (k == Kind::Tray) {
        PointF p[3] = {{cx - 5 * u, cy + 2.5f * u}, {cx, cy - 2.5f * u}, {cx + 5 * u, cy + 2.5f * u}};
        g.DrawLines(&pen, p, 3);
    } else if (k == Kind::Quick) {   // two sliders
        for (int n = 0; n < 2; n++) {
            float y = cy + (n ? 4 : -4) * u, kx = cx + (n ? 3.5f : -3.5f) * u;
            g.DrawLine(&pen, cx - 8 * u, y, cx + 8 * u, y);
            g.FillEllipse(&fill, kx - 3 * u, y - 3 * u, 6 * u, 6 * u);
        }
    }
}
void drawMediaButton(Graphics& g, int button, bool playing, float cx, float cy, float u, const Color& c) {
    SolidBrush b(c);
    auto triangle = [&](float x, float dir) {
        PointF p[3] = {{x - 5 * u * dir, cy - 6 * u}, {x - 5 * u * dir, cy + 6 * u}, {x + 5 * u * dir, cy}};
        g.FillPolygon(&b, p, 3);
    };
    if (button) {
        triangle(cx - button * u, (float)button);
        g.FillRectangle(&b, cx + button * 5 * u - u, cy - 6 * u, 2 * u, 12 * u);
    } else if (playing) {
        g.FillRectangle(&b, cx - 5 * u, cy - 6 * u, 3 * u, 12 * u);
        g.FillRectangle(&b, cx + 2 * u, cy - 6 * u, 3 * u, 12 * u);
    } else triangle(cx + u, 1);
}
static void drawLoad(Graphics& g, const BarView& b, const LoadState& l, const RECT& r) {
    const Design& d = b.d;
    float u = b.dpi / 96.0f, cx = (r.left + r.right) / 2.0f, cy = (r.top + r.bottom) / 2.0f;
    Color c = d.loadColour ? colourOf(d.loadColour) : b.theme.accent, back = fade(b.theme.text, 0.16f);
    float high = min(26 * u, (r.bottom - r.top) - 8 * u);
    if (d.loadStyle == 1) {
        int v[2] = {l.cpu, l.memory};
        for (int i = 0; i < 2; i++) {
            float x = cx + (i ? 2 : -10) * u, full = high * v[i] / 100;
            GraphicsPath p;
            roundPath(p, x, cy - high / 2, 8 * u, high, 2 * u);
            SolidBrush under(back), over(i ? fade(c, 0.6f) : c);
            g.FillPath(&under, &p);
            g.FillRectangle(&over, x, cy + high / 2 - full, 8 * u, full);
        }
    } else if (d.loadStyle == 2) {
        float w = min(50 * u, (r.right - r.left) - 8 * u), x = cx - w / 2, base = cy + high / 2;
        SolidBrush under(back), over(fade(c, 0.35f));
        g.FillRectangle(&under, x, cy - high / 2, w, high);
        std::vector<PointF> p;
        for (size_t i = 0; i < l.past.size(); i++) p.push_back({x + w - (l.past.size() - 1 - i) * w / 29, base - max(1.0f, high * l.past[i] / 100)});
        if (p.size() > 1) {
            Pen pen(c, max(1.0f, 1.3f * u));
            g.DrawLines(&pen, p.data(), (INT)p.size());
            p.push_back({p.back().X, base});
            p.push_back({p[0].X, base});
            g.FillPolygon(&over, p.data(), (INT)p.size());
        }
        float m = high * l.memory / 100;
        SolidBrush line(fade(b.theme.text, 0.7f));   // memory: a level line
        g.FillRectangle(&line, x, base - m, w, max(1.0f, u));
    } else {
        float z = textSize(b, d.fontSize);
        int more = sideways(d) ? b.px(8) : 0;
        if (more) z = min(z, z * (r.right - r.left - 2) / max(1.0f, measure(L"RAM 88%", d.font, z, d.bold).Width));
        float h = z * 1.33f;
        bool two = r.bottom - r.top >= 2 * h;
        RECT q = {r.left - more, (LONG)(two ? cy - h : cy - h / 2), r.right + more, (LONG)(two ? cy : cy + h / 2)};
        drawText(g, L"CPU " + std::to_wstring(l.cpu) + L"%", q, d.font, z, d.bold, b.theme.text, 1);
        OffsetRect(&q, 0, (int)h);
        if (two) drawText(g, L"RAM " + std::to_wstring(l.memory) + L"%", q, d.font, z, d.bold, b.theme.text, 1);
    }
}
static float ease(float x) { return x * x * (3 - 2 * x); }   // slow at both ends
static float arriving(float x) { x = 1 - x; return 1 - x * x * x; }   // fast, then slower
// alive: from 0 to 1, as far as the mouse has brought it to life
void drawStart(Graphics& g, const Design& d, float cx, float cy, float u, const Color& c, float alive, double now) {
    float z = d.startSize * u, h = z / 2;
    alive = d.startMove ? ease(alive) : 0;
    SolidBrush b(c);
    GraphicsState st = g.Save();
    if (alive > 0 && (d.startStyle == 0 || d.startStyle == 2 || d.startStyle == 5)) {
        g.TranslateTransform(cx, cy);
        g.RotateTransform(d.startStyle == 5 ? -10 * alive : 90 * alive);
        g.TranslateTransform(-cx, -cy);
    }
    BitmapPtr own = d.startStyle == 5 ? picture(d.startImage, (int)z, now) : nullptr;
    if (own) {
        float f = z / max(own->GetWidth(), own->GetHeight()), w = own->GetWidth() * f, t = own->GetHeight() * f;
        g.DrawImage(own.get(), RectF(cx - w / 2, cy - t / 2, w, t));
    } else if (d.startStyle == 1) {
        Pen p(c, max(1.5f, z / 8));
        float in = z / 5 * (1 + 0.5f * alive);
        g.DrawEllipse(&p, cx - h + z / 16, cy - h + z / 16, z - z / 8, z - z / 8);
        g.FillEllipse(&b, cx - in, cy - in, in * 2, in * 2);
    } else if (d.startStyle == 2) {
        float r = z / 4.2f;
        for (int k = 0; k < 9; k++) g.FillEllipse(&b, cx - h + k % 3 * (z - r) / 2, cy - h + k / 3 * (z - r) / 2, r, r);
    } else if (d.startStyle == 3) {
        float t = max(1.5f, z / 9);
        for (int k = -1; k <= 1; k++) {
            GraphicsPath p;
            float w = z * (k ? 1 - 0.3f * alive : 1);
            roundPath(p, k < 0 ? cx + h - w : cx - h, cy + k * z * 0.33f - t / 2, w, t, t / 2);
            g.FillPath(&b, &p);
        }
    } else {
        float gap = z * (0.075f + 0.16f * alive * (1 - alive) * 4 * 0.5f), s = h - gap / 2;
        for (int k = 0; k < 4; k++) g.FillRectangle(&b, cx + (k & 1 ? gap / 2 : -h), cy + (k & 2 ? gap / 2 : -h), s, s);
    }
    g.Restore(st);
}

Lay layOf(const BarView& b) {
    const Design& d = b.d;
    Lay l = {d.imageFit, d.imageAt, b.realLength, !d.centre.empty()};
    l.drift = d.imageDrift * (b.dpi / 96.0f) * 100 / max(1, d.imageSpeed);
    l.blur = d.imageBlur;
    l.dark = d.imageDark;
    l.tint = d.imageTint == 1 ? 0xFFFFFFFF : d.imageTint ? b.theme.accent.GetValue() | 0xFF000000 : 0;
    return l;
}
Lay layOfDrawing(const BarView& b) { return {b.d.drawingFit ? 4 : 3, b.d.drawingAt, b.realLength, !b.d.centre.empty()}; }
static void fillPicture(Graphics& g, const GraphicsPath& p, const std::wstring& name, const Lay& lay, int opacity, const BarView& b, SIZE z) {
    static PictureLayer kept[4];   // for a bar that is changing its length, and for the designer's small pictures
    static int turn;
    const unsigned* px = kept[turn = (turn + 1) % 4].paint(name, lay, z.cx, z.cy, b.dpi, b.side(), 0);
    if (!px) return;
    std::vector<unsigned> own(px, px + (size_t)z.cx * z.cy);
    fadePixels(own.data(), own.size(), opacity);
    Bitmap picture_(z.cx, z.cy, z.cx * 4, PixelFormat32bppPARGB, (BYTE*)own.data());
    TextureBrush br(&picture_, WrapModeClamp);
    g.FillPath(&br, &p);
}
void drawBack(Graphics& g, const BarView& b, SIZE z, bool pictures) {
    const Design& d = b.d;
    const Theme& t = b.theme;
    float W = (float)z.cx, H = (float)z.cy, line = (float)b.px(d.border), half = line / 2;
    float alpha = max(d.opacity / 100.0f, 0.004f);   // never quite nothing, or clicks would fall through
    GraphicsPath p;
    roundPath(p, half, half, W - line, H - line, max(0.0f, b.px(d.corner) - half));
    if (d.gradient) {
        LinearGradientBrush br(PointF(-1, -1), d.gradient == 1 ? PointF(W + 1, -1) : PointF(-1, H + 1), fade(t.bg, alpha), fade(t.bg2, alpha));
        g.FillPath(&br, &p);
    } else {
        SolidBrush br(fade(t.bg, alpha));
        g.FillPath(&br, &p);
    }
    if (isKept(d.image)) {
        if (pictures) fillPicture(g, p, d.image, layOf(b), d.imageOpacity, b, z);
    } else if (BitmapPtr img = picture(d.image)) {   // a setting from before 0.13
        ColorMatrix m = {};
        for (int i = 0; i < 5; i++) m.m[i][i] = 1;
        m.m[3][3] = d.imageOpacity / 100.0f;
        ImageAttributes a;
        a.SetColorMatrix(&m);
        a.SetWrapMode(WrapModeTile);
        float w = (float)img->GetWidth(), h = (float)img->GetHeight();
        TextureBrush br(img.get(), RectF(0, 0, w, h), &a);
        br.SetWrapMode(WrapModeTile);
        if (d.imageFit != 1) {
            float f = max(W / w, H / h);
            br.TranslateTransform((W - w * f) / 2, (H - h * f) / 2);
            br.ScaleTransform(f, f);
        }
        g.FillPath(&br, &p);
    }
    if (pictures && isKept(d.drawing)) fillPicture(g, p, d.drawing, layOfDrawing(b), d.drawingOpacity, b, z);
    if (d.border) {
        Pen pen(t.border, line);
        g.DrawPath(&pen, &p);
    } else if (d.hairline && !d.corner && d.opacity) {
        SolidBrush br(Color(40, 128, 128, 128));
        if (d.edge == 0) g.FillRectangle(&br, 0.0f, 0.0f, W, 1.0f);
        if (d.edge == 1) g.FillRectangle(&br, 0.0f, H - 1, W, 1.0f);
        if (d.edge == 2) g.FillRectangle(&br, W - 1, 0.0f, 1.0f, H);
        if (d.edge == 3) g.FillRectangle(&br, 0.0f, 0.0f, 1.0f, H);
    }
}

// A strip along the screen side or the desktop side of a button.
static RectF strip(const Design& d, const RECT& r, float thick, float len, float from) {   // from: its start, along the bar
    bool far_ = (d.edge == 0 || d.edge == 3) == (d.markSide == 0);   // at the bottom or right of the button
    if (d.edge < 2) return RectF(from, far_ ? r.bottom - thick : r.top, len, thick);
    return RectF(far_ ? r.right - thick : r.left, from, thick, len);
}
static void fillStrip(Graphics& g, const RectF& r, const Color& c) {
    fillShape(g, r, min(r.Width, r.Height) / 2, c);
}


// ---- one button ------------------------------------------------------------------
static Color between(const Color& a, const Color& b, float k) {
    auto m = [&](BYTE x, BYTE y) { return (BYTE)(x + (y - x) * k + 0.5f); };
    return Color(m(a.GetA(), b.GetA()), m(a.GetR(), b.GetR()), m(a.GetG(), b.GetG()), m(a.GetB(), b.GetB()));
}
static float hops(double t, double each) { return (float)std::fabs(std::sin(3.14159265 * t / each)); }

// A round light in a button: soft for the mouse, with an edge for a click.
static void fillLight(Graphics& g, const RECT& r, float round, float x, float y, float radius, const Color& c, float flat, float edge = 0) {
    if (radius < 1 || !c.GetA()) return;
    RectF all((float)r.left, (float)r.top, (float)(r.right - r.left), (float)(r.bottom - r.top));
    POINT at;
    if (const Kept* k = roundShape(g, all, round, edge, at)) {
        float px = x - r.left, py = y - r.top, most = radius * radius, by = 1 / (radius * (1 - min(flat, 0.99f))), a = c.GetA() / 255.0f;
        overKept(*k, at, [&](unsigned* to, const unsigned* from, int n, int fx, int fy) {
            float dy = fy + 0.5f - py;
            for (int i = 0; i < n; i++) {
                if (!from[i]) continue;
                float dx = fx + i + 0.5f - px, d2 = dx * dx + dy * dy;
                if (d2 < most) tint(to[i], c, (unsigned)((from[i] >> 24) * a * min(1.0f, (radius - std::sqrt(d2)) * by) + 0.5f));
            }
        });
        return;
    }
    GraphicsPath round_, p;
    round_.AddEllipse(x - radius, y - radius, radius * 2, radius * 2);
    PathGradientBrush b(&round_);
    b.SetCenterColor(c);
    Color out[1] = {fade(c, 0)};
    INT n = 1;
    b.SetSurroundColors(out, &n);
    if (flat > 0) b.SetFocusScales(flat, flat);
    if (edge > 0) {
        roundPath(p, r.left + edge / 2, r.top + edge / 2, r.right - r.left - edge, r.bottom - r.top - edge, round);
        Pen pen(&b, edge);
        g.DrawPath(&pen, &p);
    } else {
        roundPath(p, (float)r.left, (float)r.top, (float)(r.right - r.left), (float)(r.bottom - r.top), round);
        g.FillPath(&b, &p);
    }
}
// A light that runs round a button; where: from 0 to 1.
static void lightRound(Graphics& g, const RECT& r, float round, float where, const Color& c, float thick) {
    GraphicsPath p;
    roundPath(p, r.left + thick / 2, r.top + thick / 2, r.right - r.left - thick, r.bottom - r.top - thick, round);
    p.Flatten(nullptr, 0.2f);
    int n = p.GetPointCount();
    if (n < 3) return;
    std::vector<PointF> v(n);
    p.GetPathPoints(v.data(), n);
    v.push_back(v[0]);
    float all = 0, at = 0;
    for (int i = 0; i < n; i++) all += std::hypot(v[i + 1].X - v[i].X, v[i + 1].Y - v[i].Y);
    for (int i = 0; i < n; i++) {
        float len = std::hypot(v[i + 1].X - v[i].X, v[i + 1].Y - v[i].Y);
        int parts = max(1, (int)(len / (3 * thick)));
        for (int k = 0; k < parts; k++) {
            float a = (float)k / parts, e = (float)(k + 1) / parts, behind = where - (at + len * (a + e) / 2) / all;
            behind -= std::floor(behind);
            float light = max(0.0f, 1 - behind / 0.45f);
            if (light <= 0) continue;
            Pen pen(fade(c, light * light), thick);
            pen.SetLineCap(LineCapRound, LineCapRound, DashCapRound);
            g.DrawLine(&pen, v[i].X + (v[i + 1].X - v[i].X) * a, v[i].Y + (v[i + 1].Y - v[i].Y) * a, v[i].X + (v[i + 1].X - v[i].X) * e, v[i].Y + (v[i + 1].Y - v[i].Y) * e);
        }
        at += len;
    }
}

unsigned long long contentOf(const BarView& b, const Scene& s, const Item& it, const ItemLook& k) {
    Print p;
    p << it.kind << it.id << it.all.size() << (void*)k.icon.get() << (void*)k.badge.get() << k.count << k.active << k.flash << k.minimized << k.progress << k.progressState;
    if (b.d.labels) p << k.title;
    const QuickStatus& q = s.quick;
    if (it.kind == Kind::Quick) p << q.net << q.known << q.internet << q.muted << q.charging << q.bars << q.volume << q.battery;
    if (it.kind == Kind::Bell) p << s.fresh;
    if (it.kind == Kind::Clock) p << clockText(b.d, s.now);
    if (it.kind == Kind::Music) p << s.media.id << s.media.playing << s.media.previous << s.media.next << s.media.toggle;
    if (it.kind == Kind::Load) { p << s.load.cpu << s.load.memory << s.load.past.size(); for (int v : s.load.past) p << v; }
    if (ownIndex(it.kind) >= 0) p << ownText(b.d.*ownPart(ownIndex(it.kind)).text, s);
    return p.h;
}
// The same for how it is drawn at this moment, and which part of the bar that takes.
unsigned long long pictureOf(const BarView& b, const Act& a, int n, int& lo, int& hi) {
    Print p;
    auto part = [&](float v, float steps) { p << (int)std::lround(v * steps); };
    p << a.content << a.gone << (int)std::lround(a.at + a.push) << (int)std::lround(a.len) << a.item.rc.top << a.item.rc.left * (int)b.side();
    for (float v : {a.in, a.press, a.on, a.roll}) part(v, 255);
    part(a.glow, 100);   // the last bit of a fade is too faint to see
    part(a.size, 400);
    part((float)a.busy, 1000);
    part((float)a.tap, 1000);
    if (a.look.flash && b.d.attention && a.wants < 12) part((float)a.wants, 1000);
    if (a.look.progressState & 1) p << b.now;
    if (b.clicks.n) part(clickHop(b, a), 1);
    if (a.item.kind == Kind::Desktop) p << (n == b.hot);
    if (a.item.kind == Kind::Start && b.d.startStyle == 5) p << frameNow(b.d.startImage, b.now);
    if ((a.item.kind == Kind::Pin || a.item.kind == Kind::Window) && !b.d.buttonPicture.empty() && (b.d.buttonPictureOn || a.on > 0)) p << frameNow(b.d.buttonPicture, b.now);
    if (ownIndex(a.item.kind) >= 0) p << frameNow(b.d.*ownPart(ownIndex(a.item.kind)).picture, b.now);
    p << (n == b.down && b.carriedOver >= 0);
    if (n > 0 && n < (int)b.items.size() && b.d.plates) p << (b.items[n - 1].kind == Kind::Icon);
    float far_ = std::fabs(a.at + a.len / 2 - b.mouse) - a.len / 2;
    if (b.d.hoverStyle == 5 && b.near_ > 0 && far_ < b.px(90)) { part(b.near_, 255); part(b.mouse, 1); part(b.mouseAcross, 1); }
    int more = b.px(24) + (int)(b.px(b.d.icon) * (max(a.size, 1.0f) - 1 + (b.d.hoverStyle == 1 ? b.d.grow / 100.0f : 0))) + (a.item.kind == Kind::Icon ? b.px(b.d.trayButton) / 2 : 0);
    lo = (int)std::floor(a.at + a.push) - more;
    hi = (int)std::ceil(a.at + a.push + a.len * max(1.0f, a.size)) + more;
    return p.h;
}

// Text on the bar. Over something that moves it gets a soft edge in the colour of the bar, so that it stays readable.
static int edgeOf(const BarView& b) {   // 0 none, 1 soft, 2 strong: a picture can have any colour right behind a letter
    const Design& d = b.d;
    return d.textEdge == 2 ? 0 : !d.image.empty() || !d.buttonPicture.empty() || !d.drawing.empty() || d.textEdge == 1 ? 2 : d.show ? 1 : 0;
}
static Color edgeColour(const Color& c) { return c.GetR() * 3 + c.GetG() * 6 + c.GetB() > 1280 ? Color(0, 0, 0) : Color(255, 255, 255); }   // the opposite of the letters
static void fillMark(Graphics& g, const BarView& b, const RectF& r, const Color& c) {   // a line at a button, also with that edge
    float o = max(1.0f, b.dpi / 96.0f);
    if (edgeOf(b) == 2) fillStrip(g, RectF(r.X - o, r.Y - o, r.Width + 2 * o, r.Height + 2 * o), fade(edgeColour(b.theme.text), 0.4f * c.GetA() / 255));
    fillStrip(g, r, c);
}
static void writeNow(Graphics& g, const BarView& b, const std::wstring& t, const RECT& r, const std::wstring& font, float px, bool bold, const Color& c, int align = 0) {
    int kind = c.GetA() ? edgeOf(b) : 0;
    if (kind) {
        LONG o = max(1L, std::lround(b.dpi / 96.0f));
        Color behind = kind == 1 ? b.theme.bg : edgeColour(c);
        auto ring = [&](LONG far_, float much, bool sides) {
            Color edge = fade(Color(behind.GetR(), behind.GetG(), behind.GetB()), much * c.GetA() / 255);
            for (int i = 0; i < (sides ? 8 : 4); i++) {
                LONG x = i < 4 ? i & 1 ? far_ : -far_ : i == 4 ? far_ : i == 5 ? -far_ : 0, y = i < 4 ? i & 2 ? far_ : -far_ : i == 6 ? far_ : i == 7 ? -far_ : 0;
                drawText(g, t, {r.left + x, r.top + y, r.right + x, r.bottom + y}, font, px, bold, edge, align);
            }
        };
        if (kind == 2) ring(2 * o, 0.08f, true);
        ring(o, kind == 2 ? 0.32f : 0.4f, kind == 2);
    }
    drawText(g, t, r, font, px, bold, c, align);
}
static void write(Graphics& g, const BarView& b, const std::wstring& t, const RECT& r, const std::wstring& font, float px, bool bold, const Color& c, int align = 0) {
    if (r.right <= r.left || t.empty()) return;
    Print p;
    p << L't' << t << font << px << bold << c.GetValue() << align << r.right - r.left << r.bottom - r.top << edgeOf(b);
    if (edgeOf(b)) p << b.dpi << b.theme.bg.GetValue();
    int more = max(4, b.px(4));   // for the soft edge, and letters that lean over
    if (keptAt(g, p.h, r.left - more, r.top - more, r.right - r.left + 2 * more, r.bottom - r.top + 2 * more, [&](Graphics& o) { writeNow(o, b, t, r, font, px, bold, c, align); })) return;
    writeNow(g, b, t, r, font, px, bold, c, align);
}
// Text on its way in or out: the same letters at every strength, so that they are drawn only once
static void writeFading(Graphics& g, const BarView& b, const std::wstring& t, const RECT& r, const std::wstring& font, float px, bool bold, const Color& c, float light) {
    if (r.right <= r.left || t.empty() || light <= 0) return;
    Print p;
    p << L'f' << t << font << px << bold << c.GetValue() << r.right - r.left << r.bottom - r.top << edgeOf(b);
    if (edgeOf(b)) p << b.dpi << b.theme.bg.GetValue();
    int more = max(4, b.px(4));
    POINT at;
    const Kept* k = kept(g, p.h, r.left - more, r.top - more, r.right - r.left + 2 * more, r.bottom - r.top + 2 * more, at, [&](Graphics& o) { writeNow(o, b, t, r, font, px, bold, c, 0); });
    if (!k) { writeNow(g, b, t, r, font, px, bold, fade(c, light), 0); return; }
    static std::vector<unsigned> line;
    const unsigned much = (unsigned)(min(light, 1.0f) * 256 + 0.5f);
    overKept(*k, at, [&](unsigned* to, const unsigned* from, int n, int, int) {
        line.resize(max(line.size(), (size_t)n));
        for (int i = 0; i < n; i++) line[i] = ((from[i] & 0xFF00FF) * much >> 8 & 0xFF00FF) | ((from[i] >> 8 & 0xFF00FF) * much & 0xFF00FF00);
        blendOver(to, to, line.data(), n);
    });
}
static void symbol(Graphics& g, const BarView& b, Kind k, float cx, float cy, float u) {   // one of our own drawings, with the same edge
    const Color& c = b.theme.text;
    if (edgeOf(b) == 2) {
        bool dark = c.GetR() * 3 + c.GetG() * 6 + c.GetB() > 1280;
        float o = b.dpi / 96.0f;
        Color edge = dark ? Color(110, 0, 0, 0) : Color(110, 255, 255, 255);
        for (int i = 0; i < 4; i++) drawPart(g, k, cx + (i & 1 ? o : -o), cy + (i & 2 ? o : -o), u, edge);
    }
    drawPart(g, k, cx, cy, u, c);
}
static void drawClock(Graphics& g, const BarView& b, const Act& a, const RECT& r, float cy) {
    const Design& d = b.d;
    bool side = b.side();
    Color c = d.clockColour ? colourOf(d.clockColour) : b.theme.text;
    auto v = lines(a.text), old = lines(a.was);
    float z = textSize(b, d.clockSize), h = z * 1.33f, k = arriving(a.roll);
    float avail = (float)(side ? r.right - r.left - 2 : r.bottom - r.top);
    if (!side && h * v.size() > avail) z *= avail / (h * v.size());   // too low for two lines: smaller text
    h = z * 1.33f;
    float y = cy - h * v.size() / 2, lz = z;
    if (side) for (auto& l : v) lz = min(lz, z * avail / max(1.0f, measure(steady(l), d.font, z, d.clockBold).Width));
    int align = side ? 1 : d.clockAlign == 0 ? 2 : d.clockAlign == 1 ? 1 : 0, room = b.px(8);
    for (size_t i = 0; i < v.size(); i++, y += h) {
        const std::wstring& l = v[i];
        RECT q = side ? RECT{r.left - room, (LONG)y, r.right + room, (LONG)(y + h)} : RECT{r.left + room, (LONG)y, r.right - room, (LONG)(y + h)};
        if (a.roll >= 1 || old.size() != v.size() || old[i].size() != l.size() || old[i] == l) { write(g, b, l, q, d.font, lz, d.clockBold, c, align); continue; }
        // Only the digits that change move: the old ones up and out, the new ones in from below.
        size_t p = 0, e = l.size();
        while (p < l.size() && l[p] == old[i][p]) p++;
        while (e > p && l[e - 1] == old[i][e - 1]) e--;
        auto wide = [&](size_t n) { return measure(l.substr(0, n), d.font, lz, d.clockBold).Width; };
        float whole = wide(l.size()), x = align == 2 ? q.right - whole : align == 1 ? (q.left + q.right - whole) / 2 : (float)q.left;
        auto piece = [&](const std::wstring& t, float at, float down, float light) {
            LONG left = (LONG)std::lround(x + at), top = (LONG)std::lround(y + down);
            writeFading(g, b, t, {left, top, left + (LONG)whole + room, top + (LONG)h}, d.font, lz, d.clockBold, c, light);
        };
        piece(l.substr(0, p), 0, 0, 1);
        piece(old[i].substr(p, e - p), wide(p), -h * 0.55f * k, 1 - k);
        piece(l.substr(p, e - p), wide(p), h * 0.55f * (1 - k), k);
        piece(l.substr(e), wide(e), 0, 1);
    }
}

static void drawOne(Graphics& g, const BarView& b, const Scene& s, const Act& a, int n) {
    const Design& d = b.d;
    const Theme& t = b.theme;
    const Item& it = a.item;
    const ItemLook& k = a.look;
    float u = b.dpi / 96.0f, round = d.buttonCorner * u, glow = d.hoverStyle == 3 ? 0 : ease(a.glow);
    bool side = b.side(), app = it.kind == Kind::Pin || it.kind == Kind::Window, win = it.kind == Kind::Window;
    bool plain = it.kind == Kind::Space || it.kind == Kind::Line || it.kind == Kind::Desktop, carried = n == b.down && b.carriedOver >= 0;
    if (a.in <= 0) return;

    RECT r = it.rc;
    LONG lo = std::lround(a.at + a.push), hi = lo + std::lround(a.len + (d.fit ? (a.size - 1) * a.toLen : 0));
    if (side) { r.top = lo; r.bottom = hi; } else { r.left = lo; r.right = hi; }
    float cx = (r.left + r.right) / 2.0f, cy = (r.top + r.bottom) / 2.0f;
    const float dx[] = {0, 0, 1, -1}, dy[] = {-1, 1, 0, 0};   // from the screen edge towards the desktop
    float across = (float)(side ? r.right - r.left : r.bottom - r.top), whole = (float)(side ? r.bottom - r.top : r.right - r.left);

    // Coming and going: all of the button
    float A = 1, S = 1, rise = 0;
    if (a.in < 1) {
        float e = arriving(a.in);
        A = d.arrive == 3 ? min(1.0f, a.in * 2.5f) : e;
        if (d.arrive == 0) S = 0.35f + 0.65f * e;
        if (d.arrive == 1) rise = -(1 - e) * across * 0.8f;
        if (d.arrive == 3) { float x = a.in - 1; S = a.gone ? e : 1 + 2.7f * x * x * x + 1.7f * x * x; }   // past its size and back
    }
    auto light = [&](const Color& c, float f = 1) { return fade(c, f * A); };
    GraphicsState st = g.Save();
    if (S != 1 || rise) {
        g.TranslateTransform(cx + dx[d.edge] * rise, cy + dy[d.edge] * rise);
        g.ScaleTransform(max(S, 0.01f), max(S, 0.01f));
        g.TranslateTransform(-cx, -cy);
    }

    int own = ownIndex(it.kind);
    if (own >= 0) plain = (d.*ownPart(own).open).empty();   // only text: nothing to press
    bool boxy = app && boxed(d, it);
    if (boxy) {
        float used = win ? ease(a.on) : 0;
        Print p;
        p << L'b' << A << used << (void*)k.icon.get() << r.right - r.left << r.bottom - r.top << b.dpi << d.edge << d.buttonCorner << t.text.GetValue() << t.accent.GetValue();
        for (int v : {d.appBox, d.boxFor, d.boxShape, d.boxFill, d.boxLine, d.boxSpace, d.boxFrom, d.boxColour, d.boxLineColour, d.boxUsed, d.boxShadow}) p << v;
        if (!keptAt(g, p.h, r.left, r.top, r.right - r.left, r.bottom - r.top, [&](Graphics& o) { drawBox(o, b, k, r, used, A); })) drawBox(g, b, k, r, used, A);
    }
    auto fillButton = [&](const Color& c) { if (boxy) fillBox(g, b, r, c); else fillRound(g, r, round, c); };
    if ((d.plates && !plain && !boxy) || (own >= 0 && d.ownPlates)) {
        // Tray icons share one plate, so they read as a group.
        RECT q = r;
        if (it.kind == Kind::Icon) (side ? q.top : q.left) -= b.px(d.trayButton) / 2 * (n > 0 && n < (int)b.items.size() && b.items[n - 1].kind == Kind::Icon);
        float base = d.opacity < 40 ? 0.86f : 0.5f;
        fillRound(g, q, round, d.opacity < 40 ? light(t.bg, base) : light(t.active, base));
    }
    float shown = app && !d.buttonPicture.empty() ? d.buttonPictureOn == 2 || (d.buttonPictureOn == 1 && win) ? 1 : ease(a.on) : 0;
    if (shown > 0) pictureOn(g, r, round, d.buttonPicture, d.buttonPictureFit, shown * A, b.now);
    float up = 0;   // how far the icon is from its place, towards the desktop
    float hop = min(b.px(d.icon) * 0.55f, max(0.0f, ((side ? b.size.cx : b.size.cy) - b.px(d.icon)) / 2.0f) + headroom(b));
    if (k.flash) {
        float beat = 1;
        if (a.wants >= 0 && a.wants < 12 && d.attention == 1) beat = 0.62f + 0.38f * (float)std::cos(a.wants * 5.4);
        double turn = std::fmod(max(a.wants, 0.0), 2.0);
        if (a.wants < 12 && d.attention == 2 && turn < 0.84) up += hop * hops(turn, 0.42) * (turn < 0.42 ? 1 : 0.5f);
        if (a.wants < 12 && d.attention == 3 && turn < 0.9) (side ? cy : cx) += 4 * u * (float)(std::sin(turn * 42) * std::exp(-turn * 4));
        fillButton(light(t.flash, beat));
    }
    float on = d.activeFill && !k.flash && (d.buttonPicture.empty() || d.buttonPictureOn) ? a.on : 0;
    if (on > 0 && !boxy) fillRound(g, r, round, light(t.active, on));   // a box shows that itself
    if (d.hoverStyle == 5 && !plain && b.near_ > 0) {   // the light also shines on the edges of the buttons beside
        float x = side ? b.mouseAcross : b.mouse, y = side ? b.mouse : b.mouseAcross, R = 86 * u;
        if (glow > 0) fillLight(g, r, round, x, y, R, light(between(t.hover, Color(255, t.hover.GetR(), t.hover.GetG(), t.hover.GetB()), 0.2f), glow * b.near_), 0);
        fillLight(g, r, round, x, y, R, light(Color(200, t.text.GetR(), t.text.GetG(), t.text.GetB()), b.near_ * 0.75f), 0, max(1.0f, u));
    } else if (glow > 0 && !plain && d.hoverStyle != 1 && d.hoverStyle != 4) fillButton(light(t.hover, glow));
    if (a.tap >= 0 && d.press == 1 && !plain) {
        float x = (float)a.tap / 0.5f, R = arriving(x) * std::hypot((float)(r.right - r.left), across);
        fillLight(g, r, round, (float)a.tapAt.x, (float)a.tapAt.y, R, light(Color(70, t.text.GetR(), t.text.GetG(), t.text.GetB()), 1 - x), 0.86f);
    }
    if (a.busy >= 0) {
        if (d.starting == 0) up += hop * hops(a.busy, 0.62);
        if (d.starting == 2) lightRound(g, r, round, (float)(a.busy / 1.24), light(t.accent), max(1.5f, 2 * u));
    }

    if (b.clicks.n) up += min(hop, clickHop(b, a));

    float bigger = (d.hoverStyle == 1 && isButton(it.kind) ? 1 + glow * d.grow / 100.0f : 1) * a.size;
    if (d.hoverStyle == 2 && isButton(it.kind)) up += glow * 4 * u;
    if (carried) bigger *= 1.12f;
    if (d.press == 0 && !plain) bigger *= 1 - 0.16f * a.press;
    if (a.busy >= 0 && d.starting == 1) bigger *= 1 - 0.14f * hops(a.busy, 0.62);
    cx += dx[d.edge] * up;
    cy += dy[d.edge] * up;

    if (app) {
        bool label = win && d.labels && it.wide && !side && a.toLen >= b.px(70);
        float z0 = min((float)b.px(d.icon), min(whole, across)), z = z0 * bigger;
        if (a.size > 1) { cx += dx[d.edge] * z0 * (a.size - 1) / 2; cy += dy[d.edge] * z0 * (a.size - 1) / 2; }   // it stands on the bar and grows upwards
        float ix = label ? r.left + 10 * u - (z - z0) / 2 : cx - z / 2, iy = cy - z / 2;
        bool still = bigger == 1 && !up;
        RectF at(still ? std::floor(ix) : ix, still ? std::floor(iy) : iy, z, z);
        float alpha = (d.dimMinimized && k.minimized ? 0.45f : 1) * A;
        if (a.busy >= 0 && d.starting == 1) alpha *= 1 - 0.45f * hops(a.busy, 0.62);
        if (k.icon) {
            drawIcon(g, k.icon, at, d.iconStyle == 3 ? 1 : d.iconStyle, d.iconColour ? colourOf(d.iconColour) : t.text, alpha);
            if (d.iconStyle == 3 && a.glow > 0) drawIcon(g, k.icon, at, 0, t.text, alpha * a.glow);
        } else fillRound(g, {(int)at.X, (int)at.Y, (int)(at.X + z), (int)(at.Y + z)}, 4 * u, light(t.dim));
        float bz = max(12 * u, min(z * 0.66f, 24 * u)), bx = std::floor(at.X + z - bz * 0.7f), by = std::floor(at.Y - bz * 0.3f);
        if (A > 0.6f) {
            if (d.badges == 1 && (k.badge || !k.count.empty())) drawBadge(g, bx, by, bz, L"\x2022", b);
            else if (d.badges) {}
            else if (k.badge) g.DrawImage(k.badge.get(), RectF(bx, by, bz, bz));
            else if (!k.count.empty()) drawBadge(g, bx, by, bz, k.count, b);
            if (win && it.all.size() > 1 && d.several == 2) {   // at the lower corner, in the colours of the text
                float s = bz * 0.86f, x = std::floor(at.X + z - s * 0.7f), y = std::floor(at.Y + z - s * 0.75f);
                fillRound(g, {(int)x, (int)y, (int)(x + s), (int)(y + s)}, s, light(Color(255, t.text.GetR(), t.text.GetG(), t.text.GetB())));
                drawText(g, std::to_wstring(it.all.size()), {(LONG)(x - s), (LONG)y, (LONG)(x + 2 * s), (LONG)(y + s)}, d.font, s * 0.68f, true, light(Color(255, t.bg.GetR(), t.bg.GetG(), t.bg.GetB())), 1);
            }
        }
        if (label) {
            RECT q = {(LONG)(r.left + 10 * u + b.px(d.icon) + 8 * u), r.top, r.right - b.px(6), r.bottom};
            write(g, b, k.title, q, d.font, textSize(b, d.fontSize), d.bold, light(t.text, d.dimMinimized && k.minimized ? 0.6f : 1));
        }
    }
    if (win && k.progressState && d.progress) {
        float len = whole - 12 * u, thick = max(4 * u, d.markSize * u), from = (float)lo + 6 * u, part = len * min(k.progress, 65534) / 65534;
        fillMark(g, b, strip(d, r, thick, len, from), light(t.dim));
        if (k.progressState & 1) {   // busy, length unknown: a piece that travels along, slower at both ends
            float x = (float)std::fmod(b.now, 1.6) / 1.6f, e = ease(x);
            part = len * (0.12f + 0.3f * (float)std::sin(3.14159 * x));
            from += e * (len - part);
        }
        fillMark(g, b, strip(d, r, thick, part, from), light(k.progressState & 4 ? Color(218, 59, 46) : k.progressState & 8 ? Color(226, 179, 26) : Color(38, 166, 65)));
    } else if (win && d.mark != 4) {
        Color on_ = d.markColour ? colourOf(d.markColour) : t.accent, off = d.markColour ? fade(on_, 0.55f) : t.dim;
        float thick = d.markSize * u, way = d.glide ? 0 : ease(a.on);
        MarkPlace small_ = markOf(b, a, false), long_ = markOf(b, a, true), m = {small_.at + (long_.at - small_.at) * way, small_.len + (long_.len - small_.len) * way};
        Color c = light(d.glide ? off : between(off, on_, way));
        if (d.mark == 3) {
            Pen p(c, thick);
            GraphicsPath q;
            roundPath(q, r.left + thick / 2, r.top + thick / 2, r.right - r.left - thick, r.bottom - r.top - thick, round);
            g.DrawPath(&p, &q);
        } else {
            fillMark(g, b, strip(d, r, thick, m.len, m.at), c);
            float dot = d.mark == 1 ? thick : 4 * u;
            if (it.all.size() > 1 && d.mark != 2 && d.several < 2) {   // more windows behind this button
                float end = d.glide ? small_.at + small_.len + (long_.at + long_.len - small_.at - small_.len) * ease(a.on) : m.at + m.len;
                for (size_t n = 1; n < (d.several ? min(it.all.size(), (size_t)5) : 2); n++, end += dot + 2 * u) fillMark(g, b, strip(d, r, thick, dot, end + 2 * u), light(t.dim));
            }
        }
    }

    float gu = u * d.glyph / 16.0f;   // symbols follow the size of the status icons
    switch (it.kind) {
    case Kind::Start: {
        Color c = d.startColour ? colourOf(d.startColour) : d.startStyle == 4 ? t.text : t.accent;
        if (a.size > 1) { float z = d.startSize * u * (a.size - 1) / 2; cx += dx[d.edge] * z; cy += dy[d.edge] * z; }
        if (d.startStyle == 4) {
            float z = textSize(b, d.startSize) * bigger;
            if (side) z = min(z, z * (r.right - r.left - 4) / max(1.0f, measure(d.startText, d.font, z, true).Width));
            RECT q = {(LONG)cx - (LONG)(whole / 2) - b.px(20), (LONG)(cy - z), (LONG)cx + (LONG)(whole / 2) + b.px(20), (LONG)(cy + z)};
            write(g, b, d.startText, q, d.font, z, true, c, 1);
        } else drawStart(g, d, cx, cy, u * bigger, c, a.glow, b.now);
        break;
    }
    case Kind::Search: case Kind::TaskView: case Kind::Widgets:
        if (a.size > 1) { float z = 10 * gu * (a.size - 1); cx += dx[d.edge] * z; cy += dy[d.edge] * z; }
        symbol(g, b, it.kind, cx, cy, gu * bigger);
        break;
    case Kind::Tray: symbol(g, b, it.kind, cx, cy, gu * bigger); break;
    case Kind::Bell:
        symbol(g, b, it.kind, cx, cy, gu * bigger);
        if (s.fresh && d.bellCount) drawBadge(g, cx, cy - 12 * gu, 13 * gu, s.fresh > 99 ? L"99+" : std::to_wstring(s.fresh), b);
        break;
    case Kind::Music: {
        int which = (int)it.id - 1;
        bool can = !s.media.id.empty() && (which < 0 ? s.media.previous : which > 0 ? s.media.next : s.media.toggle);
        drawMediaButton(g, which, s.media.playing, cx, cy, gu * bigger, can ? t.text : fade(t.text, 0.35f));
        break;
    }
    case Kind::Load: drawLoad(g, b, s.load, r); break;
    case Kind::Own1: case Kind::Own2: case Kind::Own3: {
        auto& o = ownPart(own);
        RECT q = r;
        std::wstring text = ownText(d.*o.text, s);
        if (BitmapPtr p = picture(d.*o.picture, ownPictureSize(b), b.now)) {
            float z = (float)ownPictureSize(b), f = z / max(p->GetWidth(), p->GetHeight()), w = p->GetWidth() * f, h = p->GetHeight() * f;
            float x = text.empty() || side ? cx - w / 2 : r.left + 7 * u, y = side && !text.empty() ? r.top + 4 * u : cy - h / 2;
            g.DrawImage(p.get(), RectF(std::floor(x), std::floor(y), w, h));
            if (side) q.top += (LONG)z; else q.left += (LONG)(z + 2 * u);
        } else if (text.empty()) {   // not filled yet, but it can be seen and clicked
            write(g, b, L"\x2026", r, d.font, textSize(b, 14), true, t.dim, 1);
        }
        auto v = lines(text);
        float z = textSize(b, d.ownSize), h = z * 1.33f, avail = (float)(side ? q.right - q.left : q.bottom - q.top);
        if (!side && h * v.size() > avail) { z *= avail / (h * v.size()); h = z * 1.33f; }
        float y = (q.top + q.bottom) / 2.0f - h * v.size() / 2, lz = z;
        if (side) for (auto& l : v) lz = min(lz, z * avail / max(1.0f, measure(l, d.font, z, d.ownBold).Width));
        for (auto& l : v) {
            write(g, b, l, {q.left - (side ? b.px(8) : 0), (LONG)y, q.right + (side ? b.px(8) : 0), (LONG)(y + h)}, d.font, lz, d.ownBold, d.ownColour ? colourOf(d.ownColour) : t.text, 1);
            y += h;
        }
        break;
    }
    case Kind::Icon: {
        float z = b.px(d.trayIcon) * bigger;
        RectF at(std::floor(cx - z / 2), std::floor(cy - z / 2), z, z);
        if (k.icon) {
            if (edgeOf(b) == 2) {   // like the texts, or a white icon is gone on a white picture
                float o = std::floor(max(1.0f, u)), much = 0.27f;
                Color edge = edgeColour(t.text);
                int own = d.iconStyle == 2 ? 256 : iconLight(k.icon);
                bool bright = edge.GetR() > 128;   // the picture: the letters on it are dark
                if (own < 256 && (bright ? own > 170 : own < 85)) { edge = bright ? Color(0, 0, 0) : Color(255, 255, 255); much = 0.6f; }   // the icon is as bright as the picture
                for (int i = 0; i < 8; i++) {
                    if (i > 3 && much < 0.5f) break;
                    float x = i < 4 ? (i == 0 ? o : i == 1 ? -o : 0) : i & 1 ? o : -o, y = i < 4 ? (i == 2 ? o : i == 3 ? -o : 0) : i & 2 ? o : -o;
                    drawIcon(g, k.icon, RectF(at.X + x, at.Y + y, at.Width, at.Height), 4, edge, i < 4 ? much * A : much * 0.5f * A);
                }
            }
            drawIcon(g, k.icon, at, d.iconStyle == 3 ? 1 : d.iconStyle, d.iconColour ? colourOf(d.iconColour) : t.text, A);
            if (d.iconStyle == 3 && a.glow > 0) drawIcon(g, k.icon, at, 0, t.text, A * a.glow);
        } else fillRound(g, {(int)at.X, (int)at.Y, (int)(at.X + z), (int)(at.Y + z)}, z / 6, light(t.dim));
        break;
    }
    case Kind::Desktop:
        if (n != b.hot) break;
        [[fallthrough]];
    case Kind::Line: {
        SolidBrush br(t.dim);
        if (side) g.FillRectangle(&br, r.left + 6 * u, cy, (r.right - r.left) - 12 * u, max(1.0f, u));
        else g.FillRectangle(&br, cx, r.top + 6 * u, max(1.0f, u), (r.bottom - r.top) - 12 * u);
        break;
    }
    case Kind::Clock: drawClock(g, b, a, r, cy); break;
    case Kind::Quick: {
        if (!haveGlyphs() || !s.quick.known) { symbol(g, b, it.kind, cx, cy, gu * bigger); break; }
        int step = glyphRoom(b), at = (side ? r.top : r.left) + b.px(5);
        for (auto& x : statusBits(d, s.quick)) {
            RECT q = side ? RECT{r.left, at, r.right, at + step} : RECT{at, r.top, at + step, r.bottom};
            at += step;
            for (int pass = 0; pass < 2; pass++)
                if (wchar_t ch = pass ? x.glyph.main : x.glyph.faint)
                    write(g, b, std::wstring(1, ch), q, glyphFont(), textSize(b, d.glyph) * (bigger < 0.995f ? bigger : 1), false, fade(t.text, pass ? 1 : 0.3f), 1);
            if (!x.number.empty() && !side) {
                int w = (int)measure(L"100%", d.font, textSize(b, d.fontSize), d.bold).Width + b.px(4);
                RECT o = {at - b.px(3), r.top, at + w, r.bottom};
                write(g, b, x.number, o, d.font, textSize(b, d.fontSize), d.bold, t.text);
                at += w;
            }
        }
        break;
    }
    default: break;
    }
    g.Restore(st);
}

void drawItems(Graphics& g, BarView& b, const Scene& s, int lo, int hi) {
    const Design& d = b.d;
    float u = b.dpi / 96.0f;
    g.SetSmoothingMode(SmoothingModeAntiAlias);
    g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
    g.SetPixelOffsetMode(PixelOffsetModeHalf);
    int n = (int)b.acts.size(), last = b.carriedOver >= 0 ? b.down : -1;
    auto one = [&](int i) { if (i >= 0 && i < n && b.acts[i].hi > lo && b.acts[i].lo < hi) drawOne(g, b, s, b.acts[i], i); };
    for (int i = (int)b.items.size(); i < n; i++) one(i);   // those on their way out lie below the others
    for (int i = 0; i < (int)b.items.size(); i++) if (i != last) one(i);
    if (b.markIn > 0) {
        Color on = d.markColour ? colourOf(d.markColour) : b.theme.accent;
        RECT r = {};
        for (auto& i : b.items) if (i.kind == Kind::Window) { r = i.rc; break; }
        float thick = d.markSize * u;
        if (d.mark == 3) {
            (b.side() ? r.top : r.left) = 0;
            Pen p(fade(on, b.markIn), thick);
            GraphicsPath q;
            if (b.side()) roundPath(q, r.left + thick / 2, b.markAt + thick / 2, r.right - r.left - thick, b.markLen - thick, d.buttonCorner * u);
            else roundPath(q, b.markAt + thick / 2, r.top + thick / 2, b.markLen - thick, r.bottom - r.top - thick, d.buttonCorner * u);
            g.DrawPath(&p, &q);
        } else fillMark(g, b, strip(d, r, thick, b.markLen, b.markAt), fade(on, b.markIn));
    }
    one(last);
    if (b.dropTarget) {
        Pen edge(b.theme.accent, (float)b.px(3));
        GraphicsPath p;
        float W = (float)(b.side() ? b.size.cx : b.len), H = (float)(b.side() ? b.len : b.size.cy);
        roundPath(p, (b.side() ? 0 : b.at) + 1.5f * u, (b.side() ? b.at : 0) + 1.5f * u, W - 3 * u, H - 3 * u, (float)b.px(d.corner));
        g.DrawPath(&edge, &p);
    }
}

void paintBar(Graphics& g, BarView& b, const Scene& s) {
    settleBar(b, s);
    restBar(b);
    for (auto& a : b.acts) { a.lo = INT_MIN; a.hi = INT_MAX; }
    g.SetSmoothingMode(SmoothingModeAntiAlias);
    g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
    g.SetPixelOffsetMode(PixelOffsetModeHalf);
    drawBack(g, b, b.size);
    drawItems(g, b, s, INT_MIN + 1, INT_MAX);
}
