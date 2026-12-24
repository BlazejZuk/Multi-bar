#include "custom.h"
#include "paint.h"
#include "ui.h"
#include <cmath>
#include <commdlg.h>
#include <cstring>
#include <map>
#include <set>
#include <thread>
using namespace Gdiplus;

std::vector<std::wstring Design::*> pictureFields() {
    std::vector<std::wstring Design::*> v;
    for (auto& f : designFields()) if (f.type == Field::Picture) v.push_back(f.str);
    return v;
}
std::vector<std::wstring> picturesOf(const Design& d) {
    std::vector<std::wstring> v;
    for (auto p : pictureFields()) if (isKept(d.*p) && std::find(v.begin(), v.end(), d.*p) == v.end()) v.push_back(d.*p);
    return v;
}

// ---- bringing in a file -----------------------------------------------------------------
// In the background, because a long animation takes a while. The answer comes back as a message.
struct Brought {
    std::wstring Design::*to;
    std::wstring name, problem;
    std::function<void(bool, const std::wstring&)> package;   // for a file with designs: name is its text
    bool good;
};
static bool g_bringing;
static Paper g_paper;
static Ink g_ink;
static LRESULT CALLBACK broughtProc(HWND h, UINT msg, WPARAM wp, LPARAM lp) {
    if (msg != WM_APP) return DefWindowProcW(h, msg, wp, lp);
    std::unique_ptr<Brought> b((Brought*)lp);
    g_bringing = false;
    if (b->package) b->package(b->good, b->name);
    else if (b->name.empty()) note(b->problem);
    else if (b->to) {
        g_d.*b->to = b->name;
        if (b->to == &Design::startImage) g_d.startStyle = 5;
        auto p = openPicture(b->name);
        note(p && p->frames() > 1 ? trCount((int)p->frames(), L"An animation with %1 picture.|An animation with %1 pictures.") : L"Here it is.");
        commit();
    } else if (auto p = openPicture(b->name)) {   // a stamp
        double f = min(1.0, 256.0 / max(p->w, p->h));
        PictureLayer l;
        int w = max(1, (int)(p->w * f)), h = max(1, (int)(p->h * f));
        if (const unsigned* px = l.paint(b->name, {4, 50}, w, h, 96, false, 0)) {
            g_paper.stamp.assign(px, px + (size_t)w * h);
            g_paper.stampW = w;
            g_paper.stampH = h;
        }
    }
    redraw();
    return 0;
}
static HWND bringing() {   // the window that gets the answer; null while something else is on its way
    if (g_bringing) { note(L"Still busy with the last file."); return nullptr; }
    static HWND wnd;
    if (!wnd) {
        WNDCLASSW wc = {};
        wc.lpfnWndProc = broughtProc;
        wc.hInstance = GetModuleHandleW(nullptr);
        wc.lpszClassName = L"MultiBar.Brought";
        RegisterClassW(&wc);
        wnd = CreateWindowExW(0, wc.lpszClassName, L"", 0, 0, 0, 0, 0, HWND_MESSAGE, nullptr, wc.hInstance, nullptr);
    }
    g_bringing = wnd != nullptr;
    return wnd;
}
void bringPackage(const std::wstring& file, std::function<void(bool, const std::wstring&)> then) {
    HWND wnd = bringing();
    if (!wnd) return;
    std::thread([file, then, w = wnd] {
        auto* b = new Brought{nullptr, L"", L"", then, false};
        b->good = openPackage(file, b->name);
        if (!PostMessageW(w, WM_APP, 0, (LPARAM)b)) delete b;
    }).detach();
}
void bringPicture(const std::wstring& file, std::wstring Design::*to) {
    HWND wnd = bringing();
    if (!wnd) return;
    note(L"Reading the picture\x2026");
    std::thread([file, to, w = wnd] {
        auto* b = new Brought{to, L"", L"", nullptr, false};
        b->name = importPicture(file, b->problem);
        if (!PostMessageW(w, WM_APP, 0, (LPARAM)b)) delete b;
    }).detach();
}
void choosePicture(std::wstring Design::*to) {
    g_later = [to] {
        std::wstring p;
        if (pickFile(g_wnd, false, kPictures, L"", p)) bringPicture(p, to);
    };
}

static void pastePicture() {
    if (!OpenClipboard(g_wnd)) return;
    std::wstring name;
    bool any = false;
    if (HANDLE m = GetClipboardData(CF_BITMAP)) {   // Windows has read it already, so there is nothing left to be careful about
        Bitmap b((HBITMAP)m, nullptr);
        int w = b.GetWidth(), h = b.GetHeight();
        any = b.GetLastStatus() == Ok && w > 0 && h > 0;
        double f = any ? min(1.0, 2560.0 / max(w, h)) : 1;
        w = max(1, (int)(w * f));
        h = max(1, (int)(h * f));
        std::vector<Frame> one(1, {std::vector<unsigned>(any ? (size_t)w * h : 0), 100});
        if (any) {
            {
                Bitmap to(w, h, w * 4, PixelFormat32bppPARGB, (BYTE*)one[0].px.data());
                Graphics g(&to);
                g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
                g.DrawImage(&b, 0, 0, w, h);
            }
            name = keepPicture(L"Pasted", w, h, one);
        }
    }
    CloseClipboard();
    if (!name.empty()) g_d.image = name;
    else note(any ? L"The picture could not be saved." : L"There is no picture on the clipboard.");
}

// Stamps that are always there, in the colour that is chosen
static void readyStamp(int which) {
    const int z = 160;
    std::vector<unsigned> px((size_t)z * z);
    {
        Bitmap b(z, z, z * 4, PixelFormat32bppPARGB, (BYTE*)px.data());
        Graphics g(&b);
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        Color c(255, (BYTE)(g_ink.colour >> 16), (BYTE)(g_ink.colour >> 8), (BYTE)g_ink.colour);
        SolidBrush fill(c);
        const float m = z / 2.0f, pi = 3.14159265f;
        if (which == 0) {   // star
            PointF p[10];
            for (int i = 0; i < 10; i++) { float r = i & 1 ? 31.0f : 76.0f, a = -pi / 2 + i * pi / 5; p[i] = PointF(m + r * std::cos(a), m + 5 + r * std::sin(a)); }
            g.FillPolygon(&fill, p, 10);
        } else if (which == 1) {   // heart
            GraphicsPath p;
            p.AddBezier(80.0f, 146.0f, 10.0f, 96.0f, 0.0f, 62.0f, 16.0f, 34.0f);
            p.AddBezier(16.0f, 34.0f, 32.0f, 8.0f, 68.0f, 12.0f, 80.0f, 42.0f);
            p.AddBezier(80.0f, 42.0f, 92.0f, 12.0f, 128.0f, 8.0f, 144.0f, 34.0f);
            p.AddBezier(144.0f, 34.0f, 160.0f, 62.0f, 150.0f, 96.0f, 80.0f, 146.0f);
            g.FillPath(&fill, &p);
        } else if (which == 2) {   // snowflake
            Pen pen(c, 9);
            pen.SetLineCap(LineCapRound, LineCapRound, DashCapRound);
            for (int i = 0; i < 6; i++) {
                float a = i * pi / 3 + pi / 6;
                auto at = [&](float r, float turn) { return PointF(m + r * std::cos(a + turn), m + r * std::sin(a + turn)); };
                g.DrawLine(&pen, PointF(m, m), at(70, 0));
                for (float s : {-1.0f, 1.0f}) g.DrawLine(&pen, at(40, 0), at(62, s * 0.36f));
            }
        } else if (which == 4) {   // moon
            GraphicsPath p;
            p.AddArc(14.0f, 14.0f, 132.0f, 132.0f, 50.0f, 260.0f);
            p.AddArc(52.0f, 10.0f, 104.0f, 104.0f, 293.0f, -230.0f);
            p.CloseFigure();
            g.FillPath(&fill, &p);
        } else if (which == 5) {   // lightning
            PointF p[] = {{94, 6}, {34, 90}, {74, 90}, {58, 154}, {126, 62}, {84, 62}};
            g.FillPolygon(&fill, p, 6);
        } else if (which == 6) {   // flower
            for (int i = 0; i < 6; i++) { float a = i * pi / 3; g.FillEllipse(&fill, m + 44 * std::cos(a) - 27, m + 44 * std::sin(a) - 27, 54.0f, 54.0f); }
            SolidBrush heart(g_ink.colour == 0xFFC400 ? Color(255, 139, 90, 43) : Color(255, 255, 196, 0));
            g.FillEllipse(&heart, m - 24, m - 24, 48.0f, 48.0f);
        } else if (which == 7) {   // paw
            g.FillEllipse(&fill, 42, 76, 76, 66);
            const float toes[4][2] = {{10, 60}, {38, 18}, {84, 18}, {114, 60}};
            for (auto& t : toes) g.FillEllipse(&fill, t[0], t[1], 36.0f, 46.0f);
        } else if (which == 8) {   // note
            g.FillEllipse(&fill, 14, 108, 50, 38);
            g.FillEllipse(&fill, 92, 94, 50, 38);
            PointF p[] = {{52, 30}, {142, 12}, {142, 116}, {130, 116}, {130, 44}, {64, 57}, {64, 128}, {52, 128}};
            g.FillPolygon(&fill, p, 8);
        } else if (which == 9) {   // cloud
            g.FillEllipse(&fill, 8, 68, 62, 62);
            g.FillEllipse(&fill, 38, 32, 78, 78);
            g.FillEllipse(&fill, 92, 62, 62, 68);
            g.FillRectangle(&fill, 38, 84, 86, 46);
        } else {   // tree
            SolidBrush trunk(Color(255, 122, 78, 42));
            g.FillRectangle(&trunk, 70, 128, 20, 26);
            for (int i = 0; i < 3; i++) {
                float w = 34.0f + i * 17, y = 6.0f + i * 34;
                PointF p[3] = {{m, y}, {m - w, y + 58}, {m + w, y + 58}};
                g.FillPolygon(&fill, p, 3);
            }
        }
    }
    g_paper.stamp = px;
    g_paper.stampW = g_paper.stampH = z;
}

static void textStamp(const std::wstring& text, bool bold) {
    g_paper.stamp.clear();
    g_paper.stampW = g_paper.stampH = 0;
    if (text.empty()) return;
    const int h = 120;
    const int w = max(8, min(6000, (int)std::ceil(measure(text, g_d.font, 88, bold).Width) + 24));
    std::vector<unsigned> px((size_t)w * h);
    {
        Bitmap b(w, h, w * 4, PixelFormat32bppPARGB, (BYTE*)px.data());
        Graphics g(&b);
        g.SetTextRenderingHint(TextRenderingHintAntiAlias);
        drawText(g, text, {0, 0, w, h}, g_d.font, 88, bold, Color(255, (BYTE)(g_ink.colour >> 16), (BYTE)(g_ink.colour >> 8), (BYTE)g_ink.colour), 1);
    }
    g_paper.stamp = px;
    g_paper.stampW = w;
    g_paper.stampH = h;
}

// ---- the paper -----------------------------------------------------------------------------
static std::wstring g_paperIs, g_underIs;        // the drawing it holds; what lies under it
static std::vector<unsigned> g_under;            // the bar without the drawing, its buttons pale
static bool g_ghosts = true, g_onion = true;
static int g_zoomed = 2;
static float g_from;                             // the first pixel along the bar that shows
static RECT g_sheet;                             // where the paper is in the window
static RECT g_sheetClip;
static std::vector<unsigned> g_view;
static bool lying() { return g_paper.w >= g_paper.h; }   // a bar at the side is drawn lying down
static int along() { return lying() ? g_paper.w : g_paper.h; }
static int across() { return lying() ? g_paper.h : g_paper.w; }

static std::set<std::wstring> g_made, g_steps;   // drawings of this session; those that were only steps on the way to another
void closePaper(const std::vector<std::wstring>& needed) {
    for (auto& n : g_steps) if (std::find(needed.begin(), needed.end(), n) == needed.end()) deletePicture(n);
}
static void preparePaper() {
    Design d = g_d;
    d.drawing.clear();
    UINT dpi = 96;
    RECT m = {0, 0, 1920, 1080};
    for (size_t i = 0; i < g_monitors.size(); i++) if (!i || g_monitors[i].id == g_target) { m = g_monitors[i].rc; dpi = g_monitors[i].dpi; }
    std::wstring is = designText(d) + std::to_wstring(dpi) + L" " + std::to_wstring(m.right - m.left) + L" " + std::to_wstring(m.bottom - m.top) + (g_ghosts ? L"g" : L"");
    if (is != g_underIs) {
        g_underIs = is;
        BarView v;
        v.d = d;
        v.theme = themeOf(d);
        v.dpi = dpi;
        Scene s = fakeScene(d);
        bool side = d.edge >= 2;
        int thick = max(4, v.px(d.height)), room = min(3840, (int)(side ? m.bottom - m.top : m.right - m.left));
        v.size = {side ? thick : room, side ? room : thick};
        layoutBar(v, s, room);
        v.space = max(1, (int)(side ? v.size.cy : v.size.cx));
        int W = v.size.cx, H = v.size.cy;
        g_under.assign((size_t)W * H, 0);
        for (int i = 0; i < W * H; i++) g_under[i] = ((i % W / 6 + i / W / 6) & 1) ? 0xFF6E7078 : 0xFF84868E;   // shows where the bar is see-through
        std::vector<unsigned> px((size_t)W * H);
        auto add = [&](std::function<void(Graphics&)> f, int percent) {
            std::fill(px.begin(), px.end(), 0);
            {
                Bitmap b(W, H, W * 4, PixelFormat32bppPARGB, (BYTE*)px.data());
                Graphics g(&b);
                g.SetSmoothingMode(SmoothingModeAntiAlias);
                g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
                g.SetPixelOffsetMode(PixelOffsetModeHalf);
                f(g);
            }
            fadePixels(px.data(), px.size(), percent);
            blendOver(g_under.data(), g_under.data(), px.data(), W * H);
        };
        add([&](Graphics& g) { drawBack(g, v, v.size); }, 100);
        if (g_ghosts) {
            settleBar(v, s);
            restBar(v);
            for (size_t i = 0; i < v.acts.size(); i++) { Act& a = v.acts[i]; a.drawn = pictureOf(v, a, (int)i, a.lo, a.hi); }
            add([&](Graphics& g) { drawItems(g, v, s, 0, v.space); }, 40);
        }
        if (W != g_paper.w || H != g_paper.h) {
            g_paper.load(g_d.drawing, W, H);
            g_paperIs = g_d.drawing;
        }
    }
    if (g_paperIs != g_d.drawing && !g_paper.busy()) {   // undone, or another design
        int at = g_paper.at;
        if (g_made.count(g_paperIs) && g_made.count(g_d.drawing)) { g_steps.insert(g_paperIs); g_steps.erase(g_d.drawing); }
        g_paper.load(g_d.drawing, g_paper.w, g_paper.h);
        g_paper.at = min(at, (int)g_paper.frames.size() - 1);
        g_paperIs = g_d.drawing;
    }
}
static void keepPaper() {
    std::wstring name = g_paper.keep();
    if (name.empty() && !g_paper.empty()) { note(L"The drawing could not be saved."); return; }
    if (!name.empty()) {
        if (g_made.count(g_paperIs) && g_paperIs != name) g_steps.insert(g_paperIs);
        g_made.insert(name);
        g_steps.erase(name);
    }
    g_d.drawing = g_paperIs = name;
}
static Point2 onPaper(POINT p) {
    float a = (float)(p.x - g_sheet.left) / g_zoomed + g_from, b = (float)(p.y - g_sheet.top) / g_zoomed;
    return lying() ? Point2{a, b} : Point2{b, a};
}
static void showPaper() {   // into the picture of the window
    int W = g_sheet.right - g_sheet.left, H = g_sheet.bottom - g_sheet.top;
    if (W <= 0 || H <= 0 || g_under.size() != g_paper.frames[g_paper.at].px.size()) return;
    g_view.resize((size_t)W * H);
    static std::vector<unsigned> one, line, before;
    int n = min(along(), W / g_zoomed + 2), first = (int)g_from, start = (int)((g_from - first) * g_zoomed);
    one.assign(n + 1, 0);
    line.assign(n + 1, 0);
    before.assign(n + 1, 0);
    const unsigned *top = g_paper.px(), *old = g_onion && g_paper.at > 0 ? g_paper.frames[g_paper.at - 1].px.data() : nullptr;
    for (int y = 0; y < H; y++) {
        unsigned* to = &g_view[(size_t)y * W];
        if (y % g_zoomed) { memcpy(to, to - W, W * 4); continue; }
        int b = min(across() - 1, y / g_zoomed);
        auto take = [&](const unsigned* from, std::vector<unsigned>& v) {
            for (int i = 0; i < n; i++) { int a = min(along() - 1, first + i); v[i] = lying() ? from[(size_t)b * g_paper.w + a] : from[(size_t)a * g_paper.w + b]; }
        };
        take(g_under.data(), one);
        if (old) { take(old, before); fadePixels(before.data(), before.size(), 25); blendOver(one.data(), one.data(), before.data(), n); }
        take(top, line);
        blendOver(one.data(), one.data(), line.data(), n);
        for (int x = 0; x < W; x++) to[x] = one[min(n - 1, (x + start) / g_zoomed)];
    }
    if (PtInRect(&g_sheet, g_in.p) && g_ink.tool != Tool::Fill) {   // how large the tool is
        float r = max(1.5f, g_ink.size * g_zoomed / 2), cx = (float)(g_in.p.x - g_sheet.left), cy = (float)(g_in.p.y - g_sheet.top);
        for (int y = max(0, (int)(cy - r - 2)); y < min(H, (int)(cy + r + 3)); y++)
            for (int x = max(0, (int)(cx - r - 2)); x < min(W, (int)(cx + r + 3)); x++) {
                float d = std::fabs(std::hypot(x - cx, y - cy) - r);
                if (d < 0.8f) g_view[(size_t)y * W + x] = (x + y) & 2 ? 0xFFFFFFFF : 0xFF000000;
            }
    }
    put(g_sheet, g_view.data(), W, false);
}
bool drawingOn(POINT p) {
    bool draws = g_active == L"paper" && g_paper.busy(), here = PtInRect(&g_sheet, p) && PtInRect(&g_sheetClip, p);
    if (!draws && (g_in.down || !here || !PtInRect(&g_sheet, g_in.p))) return false;
    g_in.p = p;
    if (draws) g_paper.move(onPaper(p), GetKeyState(VK_SHIFT) < 0);
    showNow(g_sheet, g_sheetClip, showPaper);
    return true;
}

// ---- all pictures there are ----------------------------------------------------------------
static BitmapPtr thumb(const std::wstring& name, int w, int h) {
    auto p = openPicture(name);
    std::vector<unsigned> px;
    if (!p) return nullptr;
    if (!isDrawing(name) || !p->rows(0, 0, p->h, px)) return firstFrame(name, max(w, h));
    RECT in = {p->w, p->h, 0, 0};   // a drawing is long and mostly empty: only the part with something on it
    for (int y = 0; y < p->h; y++)
        for (int x = 0; x < p->w; x++) if (px[(size_t)y * p->w + x] >> 24 > 8) { in.left = min(in.left, (LONG)x); in.right = max(in.right, (LONG)x + 1); in.top = min(in.top, (LONG)y); in.bottom = max(in.bottom, (LONG)y + 1); }
    if (in.right <= in.left) return nullptr;
    int W = in.right - in.left, H = in.bottom - in.top;
    float f = min(1.0f, min((float)w / W, (float)h / H));
    auto b = std::make_shared<Bitmap>(max(1, (int)(W * f)), max(1, (int)(H * f)), PixelFormat32bppPARGB);
    Bitmap from(p->w, p->h, p->w * 4, PixelFormat32bppPARGB, (BYTE*)px.data());
    Graphics g(b.get());
    g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
    g.DrawImage(&from, RectF(0, 0, (float)b->GetWidth(), (float)b->GetHeight()), (float)in.left, (float)in.top, (float)W, (float)H, UnitPixel);
    return b;
}
static int allPictures(const RECT& r, int y) {
    static std::vector<KeptPicture> all;
    static std::wstring listed = L"?";
    static std::map<std::wstring, BitmapPtr> small_;
    static bool more = false;
    std::wstring now = g_d.image + g_d.drawing;
    if (listed != now) {
        listed = now;
        all = keptPictures();
        all.erase(std::remove_if(all.begin(), all.end(), [](auto& k) { return g_steps.count(k.name) > 0; }), all.end());
    }
    if (all.empty()) return 0;
    int top = y, gap = px(8), cols = max(2, (int)(r.right - r.left + gap) / px(150)), w = (r.right - r.left - gap * (cols - 1)) / cols, h = px(78), n = (int)all.size();
    y += heading(r, y, L"Your pictures", L"Click one to use it again. A drawing goes over the picture, so both can be on the bar.");
    int show = more ? n : min(n, cols * 2);
    for (int i = 0; i < show; i++) {
        const std::wstring name = all[i].name;
        RECT q = rect(r.left + i % cols * (w + gap), y + i / cols * (h + gap), w, h);
        if (q.bottom < g_clip.top || q.top > g_clip.bottom) continue;
        std::wstring& use = isDrawing(name) ? g_d.drawing : g_d.image;
        bool on = use == name, hot = inside(q);
        RECT x = {q.right - px(24), q.top + px(4), q.right - px(4), q.top + px(24)};
        if (drawn(q)) {
            auto t = small_.find(name);
            if (t == small_.end()) t = small_.emplace(name, thumb(name, w - px(12), px(48))).first;
            box(q, 8, hot ? g_look.cardHot : g_look.card);
            if (t->second) {
                float W = (float)t->second->GetWidth(), H = (float)t->second->GetHeight(), f = min(1.0f, min((w - px(12)) / W, px(48) / H));
                g_g->DrawImage(t->second.get(), RectF(q.left + (w - W * f) / 2, q.top + px(5) + (px(48) - H * f) / 2, W * f, H * f));
            }
            outline(q, 8, on ? g_look.accent : g_look.line, on ? 2 : 1);
            int d = pictureDelay(name);
            say(tr(pictureTitle(name)) + (d ? L" \x25B8" : L""), {q.left + px(8), q.top + px(55), q.right - px(6), q.bottom - px(3)}, g_look.text, 0, 11);
            if (hot) { box(x, 4, inside(x) ? Color(196, 43, 28) : g_look.side); say(L"\x00D7", x, inside(x) ? Color(255, 255, 255) : g_look.text, 1, 14); }
        }
        if (clicked(x)) {
            g_later = [name] {
                bool used = false;
                auto check = [&](const Design& d) { for (auto& p : picturesOf(d)) used |= p == name; };
                check(g_edit.all);
                for (auto& o : g_edit.own) check(o.second);
                for (auto& o : savedDesigns()) check(o.d);
                if (used) { note(L"A design uses it, so it stays."); return; }
                if (MessageBoxW(g_wnd, tr(L"Delete \x201C%1\x201D? The original file is not touched.", tr(pictureTitle(name))).c_str(), APP_TITLE, MB_OKCANCEL | MB_ICONQUESTION) != IDOK) return;
                deletePicture(name);
                small_.erase(name);
                listed = L"?";
            };
        } else if (clicked(q)) use = on ? L"" : name;
    }
    y += (show + cols - 1) / cols * (h + gap);
    if (n > cols * 2) {
        std::wstring t = more ? tr(L"Show fewer") : tr(L"Show all %1", std::to_wstring(n));
        if (button(t, rect(r.left, y, widthOf(t) + px(28), px(30)))) more = !more;
        y += px(36);
    }
    return y - top + px(4);
}

// ---- the page ----------------------------------------------------------------------------------
int customPage(const RECT& r, int y) {
    int top = y, wide = r.right - r.left, gap = px(8), line = px(30);
    std::vector<const Field*> picture, drawing;   // those of the drawing come below it, so that the paper stays in its place
    for (auto* f : fieldsOf(L"Own pictures")) (std::wstring(f->key).compare(0, 7, L"drawing") ? picture : drawing).push_back(f);
    y += heading(r, y, L"Your own picture or animation", L"A photo, a pattern, a GIF, or a video (its first 20 seconds, without sound). You can also drop a file on this window. Multi-bar keeps its own copy.") + px(2);
    int bx = r.left;
    auto press = [&](const wchar_t* t, bool strong = false) {
        RECT q = rect(bx, y, widthOf(t, 13, strong) + px(30), px(32));
        bx = q.right + px(8);
        return button(t, q, strong);
    };
    if (press(L"Choose a picture or animation\x2026", g_d.image.empty())) choosePicture(&Design::image);
    if (press(L"Paste a picture")) pastePicture();
    if (!g_d.image.empty()) {
        if (press(L"Take the colours of the picture")) if (BitmapPtr p = firstFrame(g_d.image, 256)) coloursFrom(p.get(), true);
        if (press(L"Remove it")) g_d.image.clear();
    }
    y += px(42);
    if (!g_d.image.empty()) y += fieldList(r, y, picture);
    y += px(6);
    say(L"Draw on the bar", rect(r.left + px(2), y, px(240), line), g_look.text, 0, 15, true);
    say(L"Shift keeps it straight. A right click takes the colour under the mouse.", rect(r.left + px(150), y, wide - px(150), line), g_look.dim, 0, 12);
    y += line + px(4);
    preparePaper();

    // Tools
    static const std::vector<std::wstring> tools = {L"Pencil", L"Soft brush", L"Neon", L"Spray", L"Eraser", L"Line", L"Box", L"Circle", L"Fill", L"Stamp", L"Text"};
    int hit = segments(tools, rect(r.left, y, min(wide, px(880)), line), (int)g_ink.tool);
    static float other = 28;   // stamps and text have a size of their own
    auto prints = [](Tool t) { return t == Tool::Stamp || t == Tool::Text; };
    if (hit >= 0) {
        if (prints((Tool)hit) != prints(g_ink.tool)) std::swap(other, g_ink.size);
        if ((Tool)hit != g_ink.tool && prints((Tool)hit)) g_paper.stamp.clear();   // the other one's
        g_ink.tool = (Tool)hit;
    }
    y += line + gap;

    // Colours
    static const unsigned colours[] = {0xFFFFFF, 0x9AA0A6, 0x202124, 0xFF3B30, 0xFF7A1A, 0xFFC400, 0x7ED321, 0x10B981, 0x00D5FF, 0x2F6BFF, 0x7C4DFF, 0xFF4FD8, 0x8B5A2B};
    int x = r.left, d = px(26);
    auto swatch = [&](unsigned c, bool on) {
        RECT q = rect(x, y + (line - d) / 2, d, d);
        box(q, 13, Color(255, (BYTE)(c >> 16), (BYTE)(c >> 8), (BYTE)c));
        outline(q, 13, on ? g_look.accent : inside(q) ? g_look.dim : g_look.line, on ? 3 : 1);
        x += d + px(5);
        return clicked(q);
    };
    bool known = false;
    for (unsigned c : colours) {
        bool on = !g_ink.rainbow && c == g_ink.colour;
        known |= on;
        if (swatch(c, on)) { g_ink.colour = c; g_ink.rainbow = false; if (g_ink.tool == Tool::Eraser) g_ink.tool = Tool::Pen; }
    }
    if (!known && !g_ink.rainbow) swatch(g_ink.colour, true);
    if (button(L"Other\x2026", rect(x, y, px(68), line))) g_later = [] {
        static COLORREF own[16];
        CHOOSECOLORW c = {sizeof c};
        c.hwndOwner = g_wnd;
        c.lpCustColors = own;
        c.rgbResult = RGB(g_ink.colour >> 16 & 255, g_ink.colour >> 8 & 255, g_ink.colour & 255);
        c.Flags = CC_FULLOPEN | CC_RGBINIT;
        if (ChooseColorW(&c)) { g_ink.colour = GetRValue(c.rgbResult) << 16 | GetGValue(c.rgbResult) << 8 | GetBValue(c.rgbResult); g_ink.rainbow = false; }
    };
    x += px(68) + gap;
    auto flip = [&](const wchar_t* t, bool& v) {
        RECT q = rect(x, y, widthOf(t, 12) + px(48), line);
        say(t, q, g_look.text, 0, 12);
        if (toggle(q, v)) v = !v;
        x = q.right + px(14);
    };
    flip(L"Rainbow", g_ink.rainbow);
    flip(L"Both halves alike", g_ink.mirror);
    y += line + gap;

    // What only some tools have. The line is always there, so that the paper stays in its place.
    x = r.left;
    if (g_ink.tool == Tool::Box || g_ink.tool == Tool::Round) flip(L"Filled", g_ink.filled);
    else if (g_ink.tool == Tool::Stamp) {
        static int ready = 0;   // -1: one's own picture
        static unsigned in = 1;
        static const std::vector<std::wstring> names = {L"Star", L"Heart", L"Snowflake", L"Tree", L"Moon", L"Lightning", L"Flower", L"Paw", L"Note", L"Cloud"};
        int most = min(px(720), wide - px(112)), hit = segments(names, rect(x, y, most, line), ready);
        x += most + gap;
        if (hit >= 0) ready = hit;
        if (button(L"My picture\x2026", rect(x, y, px(100), line))) { ready = -1; choosePicture(nullptr); }
        if (hit >= 0 || (ready >= 0 && in != g_ink.colour) || (g_paper.stamp.empty() && !g_bringing)) { ready = max(0, ready); readyStamp(ready); in = g_ink.colour; }
    } else if (g_ink.tool == Tool::Text) {
        static std::wstring text = tr(L"Hello"), was;
        static bool bold = true;
        textBox(L"paperText", rect(x, y, px(260), line), text, true, L"What to write");
        x += px(270);
        flip(L"Bold", bold);
        say(L"Click on the bar to place it. The font is the one of the bar.", rect(x, y, wide - (x - r.left), line), g_look.dim, 0, 12);
        std::wstring is = text + L"|" + std::to_wstring(g_ink.colour) + (bold ? L"b" : L"") + g_d.font;
        if (is != was || g_paper.stamp.empty()) { was = is; textStamp(text, bold); }
    } else say(g_ink.tool == Tool::Fill ? L"Click on a closed shape, or on the empty bar." : L"Hold the mouse button and draw.", rect(x + px(2), y, wide, line), g_look.dim, 0, 12);
    y += line + gap;

    // Size, strength and view
    x = r.left;
    auto slide = [&](const wchar_t* t, const wchar_t* id, int& v, int lo, int hi, const wchar_t* unit) {
        int w = widthOf(t, 12) + px(6);
        say(t, rect(x, y, w, line), g_look.dim, 0, 12);
        slider(id, rect(x + w, y, px(120), line), v, lo, hi);
        say(std::to_wstring(v) + unit, rect(x + w + px(126), y, px(52), line), g_look.text, 0, 12);
        x += w + px(182);
    };
    int size = (int)std::lround(g_ink.size);
    slide(L"Size", L"inkSize", size, 1, max(40, across() * 2), L" px");
    g_ink.size = (float)size;
    slide(L"Strength", L"inkPower", g_ink.opacity, 5, 100, L"%");
    say(L"Zoom", rect(x, y, px(38), line), g_look.dim, 0, 12);
    x += px(40);
    float middle = g_from + (float)wide / g_zoomed / 2;
    int most = max(1, px(300) / max(1, across())), was = g_zoomed;
    if (button(L"\x2212", rect(x, y, line, line), false, g_zoomed > 1)) g_zoomed--;
    x += line + px(4);
    if (button(L"+", rect(x, y, line, line), false, g_zoomed < most)) g_zoomed++;
    x += line + px(16);
    g_zoomed = max(1, min(most, g_zoomed));
    if (was != g_zoomed) g_from = middle - (float)wide / g_zoomed / 2;
    flip(L"Show the buttons", g_ghosts);
    if (button(L"Clear", rect(x, y, px(64), line), false, !g_d.drawing.empty())) { g_paper.clear(g_paper.w, g_paper.h); keepPaper(); }
    y += line + gap;

    // The paper itself
    int shows = min(wide, along() * g_zoomed);
    g_from = max(0.0f, min(g_from, along() - (float)shows / g_zoomed));
    g_sheet = rect(r.left + (wide - shows) / 2, y, shows, across() * g_zoomed);
    g_sheetClip = g_clip;
    if (g_in.right && inside(g_sheet)) {
        Point2 p = onPaper(g_in.p);
        size_t i = (size_t)max(0, min(g_paper.h - 1, (int)p.y)) * g_paper.w + max(0, min(g_paper.w - 1, (int)p.x));
        unsigned c = g_paper.px()[i];
        if ((c >> 24) < 128) c = g_under[i];
        unsigned a = max(1u, c >> 24);
        g_ink.colour = min(255u, (c >> 16 & 255) * 255 / a) << 16 | min(255u, (c >> 8 & 255) * 255 / a) << 8 | min(255u, (c & 255) * 255 / a);
        g_ink.rainbow = false;
    }
    if (clicked(g_sheet)) {
        g_active = L"paper";
        g_paper.down(g_ink, onPaper(g_in.p));
        if (g_ink.tool == Tool::Fill) keepPaper();
    }
    if (g_paper.busy()) {
        if (g_in.key == VK_ESCAPE) g_paper.cancel();
        else if (!g_in.down) { g_paper.up(); keepPaper(); }
    }
    if (drawn(g_sheet)) { showPaper(); outline(g_sheet, 0, g_look.line); }
    y = g_sheet.bottom + px(6);
    if (shows < along() * g_zoomed) {   // all of the bar, and which part of it shows above
        int h = max(px(12), min(px(28), across() * wide / along()));
        RECT all = rect(r.left, y, wide, h);
        if (clicked(all)) g_active = L"paperPart";
        if (g_active == L"paperPart") { g_from = (float)(g_in.p.x - all.left) / wide * along() - (float)shows / g_zoomed / 2; g_from = max(0.0f, min(g_from, along() - (float)shows / g_zoomed)); }
        if (drawn(all)) {
            static std::vector<unsigned> small_;
            small_.resize((size_t)wide * h);
            for (int j = 0; j < h; j++)
                for (int i = 0; i < wide; i++) {
                    int a = (int)((long long)i * along() / wide), b = j * across() / h;
                    size_t k = lying() ? (size_t)b * g_paper.w + a : (size_t)a * g_paper.w + b;
                    blendOver(&small_[(size_t)j * wide + i], &g_under[k], &g_paper.px()[k], 1);
                }
            put(all, small_.data(), wide, false);
            int a = (int)(g_from / along() * wide), w = max(px(10), (int)((float)shows / g_zoomed / along() * wide));
            outline(rect(all.left + a, all.top, w, h), 2, g_look.accent, 2);
        }
        y = all.bottom + px(8);
    }

    // More than one picture makes it move
    x = r.left;
    int n = (int)g_paper.frames.size();
    say(n > 1 ? tr(L"Picture %1 of %2", std::to_wstring(g_paper.at + 1), std::to_wstring(n)) : L"To make it move, add a second picture:", rect(x, y, px(230), line), g_look.text, 0, 12);
    x += n > 1 ? px(90) : px(236);
    bool changed = false;
    if (n > 1) {
        if (button(L"\x2039", rect(x, y, line, line))) g_paper.at = (g_paper.at + n - 1) % n;
        x += line + px(4);
        if (button(L"\x203A", rect(x, y, line, line))) g_paper.at = (g_paper.at + 1) % n;
        x += line + gap;
    }
    if (button(L"Add a copy", rect(x, y, px(96), line), false, n < 24)) { g_paper.addFrame(true); changed = true; }
    x += px(96) + px(4);
    if (button(L"Add an empty one", rect(x, y, px(130), line), false, n < 24)) { g_paper.addFrame(false); changed = true; }
    x += px(130) + px(4);
    if (n > 1) {
        if (button(L"Remove", rect(x, y, px(76), line))) { g_paper.dropFrame(); changed = true; }
        x += px(76) + px(12);
        static int each;
        if (g_active != L"paperTime") each = g_paper.frames[0].delay;
        slide(L"Each", L"paperTime", each, 40, 1000, L" ms");
        if (g_active == L"paperTime" && g_in.released) { for (auto& f : g_paper.frames) f.delay = each; changed = true; }
        flip(L"See the one before", g_onion);
    }
    y += line + gap;
    x = r.left;
    say(L"Or let the drawing move by itself:", rect(x, y, px(230), line), g_look.text, 0, 12);
    x += px(236);
    static const wchar_t* lives[] = {L"Wave", L"Pulse", L"Bounce", L"Twinkle", L"Change colours"};
    for (int i = 0; i < 5; i++) {
        int w = widthOf(lives[i], 13) + px(26);
        if (button(lives[i], rect(x, y, w, line), false, !g_d.drawing.empty())) changed |= g_paper.animate((Life)i);
        x += w + px(4);
    }
    if (changed) keepPaper();
    y += line + px(12);
    if (!drawing.empty()) y += fieldList(r, y, drawing) + px(4);
    y += allPictures(r, y);
    return y - top;
}
