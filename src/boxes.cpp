// Boxes around the buttons of apps: their shape, how they are filled and lined, and where the colour comes from.
#include "design.h"
using namespace Gdiplus;

static Color with(const Color& c, float a) { return Color((BYTE)max(0.0f, min(255.0f, a)), c.GetR(), c.GetG(), c.GetB()); }
static Color mix(const Color& a, const Color& b, float k) {
    auto m = [&](BYTE x, BYTE y) { return (BYTE)(x + (y - x) * k + 0.5f); };
    return Color(m(a.GetA(), b.GetA()), m(a.GetR(), b.GetR()), m(a.GetG(), b.GetG()), m(a.GetB(), b.GetB()));
}

// The colour an icon has most of, bright enough to be seen on a bar. Greys count little, so a white sheet with a blue sign is blue.
static Color colourIn(const BitmapPtr& icon, const Color& none) {
    struct Seen { std::weak_ptr<Bitmap> of; Color c; bool any; };
    static std::map<Bitmap*, Seen> seen;
    if (!icon) return none;
    auto it = seen.find(icon.get());
    if (it != seen.end() && it->second.of.lock() == icon) return it->second.any ? it->second.c : none;
    if (seen.size() > 300) seen.clear();
    int w = icon->GetWidth(), h = icon->GetHeight();
    double r = 0, g = 0, b = 0, sum = 0;
    BitmapData d;
    Rect all(0, 0, w, h);
    if (icon->LockBits(&all, ImageLockModeRead, PixelFormat32bppARGB, &d) == Ok) {
        for (int y = 0; y < h; y += max(1, h / 32))
            for (int x = 0; x < w; x += max(1, w / 32)) {
                unsigned p = ((unsigned*)((BYTE*)d.Scan0 + (ptrdiff_t)y * d.Stride))[x];
                int R = p >> 16 & 255, G = p >> 8 & 255, B = p & 255, most = max(R, max(G, B)), least = min(R, min(G, B));
                double k = (p >> 24) / 255.0 * (most - least) * (most - least);
                r += R * k; g += G * k; b += B * k; sum += k;
            }
        icon->UnlockBits(&d);
    }
    Seen s = {icon, none, sum > 40000};
    if (s.any) {
        r /= sum; g /= sum; b /= sum;
        double most = max(r, max(g, b)), up = most < 200 ? 200 / max(1.0, most) : 1;
        s.c = Color((BYTE)min(255.0, r * up), (BYTE)min(255.0, g * up), (BYTE)min(255.0, b * up));
    }
    seen[icon.get()] = s;
    return s.any ? s.c : none;
}

// 0 as the buttons, 1 square, 2 round ends, 3 cut corners, 4 slanted, 5 a tab: flat at the edge of the screen
static void shape(GraphicsPath& p, const Design& d, RectF r, float rad) {
    float w = r.Width, h = r.Height, x = r.X, y = r.Y, least = min(w, h);
    auto lines = [&](std::initializer_list<PointF> v) { p.AddPolygon(v.begin(), (INT)v.size()); };
    if (d.boxShape == 3) {
        float c = least * 0.22f;
        lines({{x + c, y}, {x + w - c, y}, {x + w, y + c}, {x + w, y + h - c}, {x + w - c, y + h}, {x + c, y + h}, {x, y + h - c}, {x, y + c}});
        return;
    }
    if (d.boxShape == 4) {
        float s = least * 0.2f;
        lines({{x + s, y}, {x + w, y}, {x + w - s, y + h}, {x, y + h}});
        return;
    }
    float k = d.boxShape == 1 ? 0 : d.boxShape == 2 ? least / 2 : min(rad, least / 2), q = 2 * k;
    if (d.boxShape == 5) k = max(k, least * 0.16f), q = 2 * k;
    if (q < 1) { p.AddRectangle(r); return; }
    // The corners from the upper left on; those of a tab at the edge of the screen are square
    const bool flat[4][4] = {{0, 0, 1, 1}, {1, 1, 0, 0}, {1, 0, 0, 1}, {0, 1, 1, 0}};
    PointF at[4] = {{x, y}, {x + w - q, y}, {x + w - q, y + h - q}, {x, y + h - q}}, sharp[4] = {{x, y}, {x + w, y}, {x + w, y + h}, {x, y + h}};
    for (int i = 0; i < 4; i++) {
        if (d.boxShape == 5 && flat[d.edge][i]) p.AddLine(sharp[i], sharp[i]);
        else p.AddArc(at[i].X, at[i].Y, q, q, 180.0f + 90 * i, 90);
    }
    p.CloseFigure();
}
static RectF place(const BarView& b, const RECT& r) {
    float u = b.dpi / 96.0f, in = std::floor(b.d.boxSpace * u);
    RectF f(r.left + in, r.top + in, r.right - r.left - 2 * in, r.bottom - r.top - 2 * in);
    if (b.d.boxShape == 5) {   // a tab reaches the edge
        if (b.d.edge == 0) f.Height += in;
        if (b.d.edge == 1) { f.Y -= in; f.Height += in; }
        if (b.d.edge == 2) { f.X -= in; f.Width += in; }
        if (b.d.edge == 3) f.Width += in;
    }
    f.Width = max(f.Width, 2.0f);
    f.Height = max(f.Height, 2.0f);
    return f;
}

bool boxed(const Design& d, const Item& it) { return d.appBox && (it.kind == Kind::Window || (it.kind == Kind::Pin && !d.boxFor)); }
void fillBox(Graphics& g, const BarView& b, const RECT& r, const Color& c) {
    GraphicsPath p;
    shape(p, b.d, place(b, r), b.d.buttonCorner * b.dpi / 96.0f);
    SolidBrush s(c);
    g.FillPath(&s, &p);
}
void drawBox(Graphics& g, const BarView& b, const ItemLook& k, const RECT& r, float on, float A) {
    const Design& d = b.d;
    const Theme& t = b.theme;
    if (d.boxFor == 2) A *= on;
    if (A <= 0) return;
    float u = b.dpi / 96.0f, thick = max(1.0f, d.boxLine * u), rad = d.buttonCorner * u;
    Color base = d.boxColour ? colourOf(d.boxColour) : t.text;
    if (d.boxFrom) base = colourIn(k.icon, base);
    Color used = d.boxUsed ? colourOf(d.boxUsed) : d.boxFrom ? base : t.accent;
    Color c = mix(base, used, on);
    float fill = min(100.0f, d.boxFill * (1 + 0.8f * on)) * 2.55f * A, line = (150 + 105 * on) * A;
    if (d.boxLineColour) { Color own = mix(colourOf(d.boxLineColour), used, on); base = own; }
    Color lined = mix(d.boxLineColour ? base : c, used, on);
    RectF f = place(b, r);
    auto stroke = [&](float wide, const Color& c, float in) {
        RectF q(f.X + in, f.Y + in, f.Width - 2 * in, f.Height - 2 * in);
        if (q.Width < 1 || q.Height < 1) return;
        GraphicsPath p;
        shape(p, d, q, max(0.0f, rad - in));
        Pen pen(c, wide);
        pen.SetLineJoin(LineJoinRound);
        if (d.boxShape == 1) pen.SetLineJoin(LineJoinMiter);
        g.DrawPath(&pen, &p);
    };
    GraphicsPath p;
    shape(p, d, f, rad);
    if (d.boxShadow)
        for (int i = 3; i > 0; i--) {   // soft, and only below: the picture of a button ends at its edge
            GraphicsPath s;
            shape(s, d, RectF(f.X + i * 0.3f * u, f.Y + i * u, f.Width - i * 0.6f * u, f.Height), rad);
            SolidBrush dark(with(Color(0, 0, 0), 30 * A));
            g.FillPath(&dark, &s);
        }
    if (d.appBox == 1 || d.appBox == 3) { SolidBrush s(with(c, fill)); g.FillPath(&s, &p); }
    if (d.appBox == 2 || d.appBox == 3) stroke(thick, with(lined, line), thick / 2);
    if (d.appBox == 4) {   // glass: light from above
        LinearGradientBrush s(PointF(f.X, f.Y - 1), PointF(f.X, f.Y + f.Height + 1), with(mix(c, Color(255, 255, 255), 0.45f), fill * 1.7f), with(c, fill * 0.35f));
        g.FillPath(&s, &p);
        stroke(thick, with(mix(lined, Color(255, 255, 255), 0.4f), line * 0.6f), thick / 2);
    }
    if (d.appBox == 5) {   // raised, and pressed in while it is in use
        Color high = with(Color(255, 255, 255), 0), low = with(Color(0, 0, 0), 0);
        LinearGradientBrush s(PointF(f.X, f.Y - 1), PointF(f.X, f.Y + f.Height + 1), with(mix(c, Color(255, 255, 255), 0.3f - 0.3f * on), max(fill, 60 * A)), with(mix(c, Color(0, 0, 0), 0.45f - 0.3f * on), max(fill, 60 * A)));
        g.FillPath(&s, &p);
        high = with(high, 130 * A * (1 - on) + 30 * A * on);
        low = with(low, 150 * A);
        GraphicsState st = g.Save();   // the upper and left edges are lit, the others dark; the other way round when pressed
        float x0 = f.X - 1, y0 = f.Y - 1, x1 = f.X + f.Width + 1, y1 = f.Y + f.Height + 1, m = min(x1 - x0, y1 - y0) / 2;   // they meet in the corners, as on a picture frame
        PointF a[6] = {{x0, y1}, {x0, y0}, {x1, y0}, {x1 - m, y0 + m}, {x0 + m, y0 + m}, {x0 + m, y1 - m}};
        PointF z[6] = {{x0, y1}, {x1, y1}, {x1, y0}, {x1 - m, y0 + m}, {x1 - m, y1 - m}, {x0 + m, y1 - m}};
        GraphicsPath upper, lower;
        upper.AddPolygon(a, 6);
        lower.AddPolygon(z, 6);
        g.SetClip(&upper, CombineModeIntersect);
        stroke(thick, on > 0.5f ? low : high, thick / 2);
        g.Restore(st);
        st = g.Save();
        g.SetClip(&lower, CombineModeIntersect);
        stroke(thick, on > 0.5f ? high : low, thick / 2);
        g.Restore(st);
    }
    if (d.appBox == 6) {   // neon: a bright line in its own light
        SolidBrush s(with(c, fill * 0.6f));
        g.FillPath(&s, &p);
        float in = 3 * u + thick / 2;
        for (float wide : {6.0f, 4.0f, 2.0f}) stroke(thick + wide * u, with(lined, (26 + 20 * on) * A), in);
        stroke(thick, with(mix(lined, Color(255, 255, 255), t.light ? 0 : 0.35f), line), in);
    }
    if (d.appBox == 7) {   // only the corners
        SolidBrush s(with(c, fill * 0.5f));
        g.FillPath(&s, &p);
        float n = min(f.Width, f.Height) * (0.22f + 0.08f * on), h = thick / 2, x0 = f.X + h, y0 = f.Y + h, x1 = f.X + f.Width - h, y1 = f.Y + f.Height - h;
        Pen pen(with(lined, line), thick);
        PointF v[4][3] = {{{x0, y0 + n}, {x0, y0}, {x0 + n, y0}}, {{x1 - n, y0}, {x1, y0}, {x1, y0 + n}}, {{x1, y1 - n}, {x1, y1}, {x1 - n, y1}}, {{x0 + n, y1}, {x0, y1}, {x0, y1 - n}}};
        for (auto& q : v) g.DrawLines(&pen, q, 3);
    }
}

// Ready-made ones to start from; each changes only the boxes.
const std::vector<BoxStyle>& boxStyles() {
    static const std::vector<BoxStyle> v = [] {
        std::vector<BoxStyle> v;
        auto add = [&](const wchar_t* name, int style, int shape, int fill, int line, int space, int from, int shadow, int who = 0) {
            Design d;
            d.appBox = style; d.boxShape = shape; d.boxFill = fill; d.boxLine = line; d.boxSpace = space; d.boxFrom = from; d.boxShadow = shadow; d.boxFor = who;
            v.push_back({name, d});
        };
        add(L"No box", 0, 0, 14, 1, 1, 0, 0);
        add(L"Soft box", 1, 0, 12, 1, 1, 0, 0);
        add(L"Thin frame", 2, 0, 14, 1, 1, 0, 0);
        add(L"Colour of the app", 3, 0, 24, 1, 1, 1, 0);
        add(L"Pills", 1, 2, 16, 1, 2, 0, 0);
        add(L"Colour pills", 3, 2, 30, 2, 2, 1, 0);
        add(L"Glass", 4, 0, 26, 1, 1, 0, 1);
        add(L"Raised keys", 5, 0, 30, 1, 1, 0, 1);
        add(L"Neon", 6, 0, 12, 2, 0, 1, 0);
        add(L"Corners", 7, 1, 8, 2, 3, 0, 0);
        add(L"Tabs", 3, 5, 18, 1, 2, 0, 0, 1);
        add(L"Slanted", 1, 4, 22, 1, 1, 1, 0);
        add(L"Cut corners", 3, 3, 14, 2, 1, 0, 0);
        add(L"Only the one in use", 3, 0, 28, 2, 1, 1, 0, 2);
        return v;
    }();
    return v;
}
void useBoxes(Design& d, const Design& from) {
    for (auto m : {&Design::appBox, &Design::boxFor, &Design::boxShape, &Design::boxFill, &Design::boxLine, &Design::boxSpace, &Design::boxFrom, &Design::boxShadow}) d.*m = from.*m;
}
