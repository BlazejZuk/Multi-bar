// Draws everything that can move behind the buttons into one picture, and says how long that takes.
// looks.exe shows <folder> [number of only one] [first colour, as ffRRGGBB] [second colour]
// looks.exe designs <folder> writes every ready-made design as a file, for a design.txt.
#include "../src/design.h"
#include <cstdio>
#include <cstdlib>
HWND g_mainWnd;
void requestExit() {}
void paceCheck() {}
using namespace Gdiplus;

static void save(Bitmap& b, const std::wstring& file) {
    CLSID png = {0x557cf406, 0x1a04, 0x11d3, {0x9a, 0x73, 0x00, 0x00, 0xf8, 0x1e, 0xf3, 0x2e}};
    b.Save(file.c_str(), &png, nullptr);
}
static std::wstring split(const std::wstring& t, int n) {
    size_t at = 0;
    while (n-- && at != t.npos) at = t.find(L'|', at) + 1;
    return t.substr(at, t.find(L'|', at) - at);
}
// looks.exe cost x: what one second of a 4K bar with 20 buttons takes on a 240 Hz monitor, in several situations.
static void cost(const std::wstring& dir) {
    FILE* file = dir == L"x" ? nullptr : _wfopen((dir + L"\\cost.raw").c_str(), L"wb");   // one picture of every situation, to compare two versions of the program
    std::vector<BitmapPtr> icons;
    for (int i = 0; i < 20; i++) {
        auto b = std::make_shared<Bitmap>(48, 48, PixelFormat32bppPARGB);
        Graphics g(b.get());
        SolidBrush c(Color(255, 40 + i * 10, 200 - i * 8, 120));
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        g.FillEllipse(&c, 2, 2, 44, 44);
        icons.push_back(b);
    }
    struct Case { const wchar_t* name; int show, hover, rim; bool mouse; };
    for (Case c : {Case{L"at rest, woken for nothing", 0, 0, 0, false}, {L"mouse, highlight", 0, 0, 0, true}, {L"mouse, neighbours grow", 0, 4, 0, true}, {L"mouse, a light", 0, 5, 0, true},
                   {L"flow", 1, 0, 0, false}, {L"northern lights", 2, 0, 0, false}, {L"waves", 3, 0, 0, false}, {L"lava", 8, 0, 0, false}, {L"embers", 12, 0, 0, false}, {L"bubbles", 13, 0, 0, false}, {L"rainbow edge", 0, 0, 3, false}, {L"running light", 0, 0, 1, false},
                   {L"northern lights, mouse", 2, 0, 0, true}, {L"northern lights, mouse, a light", 2, 5, 0, true}, {L"rainbow edge, mouse", 0, 0, 3, true}}) {
        BarView b;
        b.d.show = c.show;
        b.d.hoverStyle = c.hover;
        b.d.rim = c.rim;
        b.d.mode = 1;
        b.dpi = 144;
        b.theme = themeOf(b.d);
        Scene s;
        s.quick.known = true;
        s.now = {2026, 12, 4, 24, 21, 30, 15, 0};
        for (int i = 0; i < 20; i++) { Item it; it.kind = Kind::Window; it.hwnd = (HWND)(INT_PTR)(i + 1); it.all = {it.hwnd}; s.apps.push_back(it); }
        s.look = [&](const Item& it, int) { ItemLook k; int n = (int)(INT_PTR)it.hwnd; k.icon = icons[n - 1]; k.title = L"Window " + std::to_wstring(n); k.active = n == 3; return k; };
        b.size = {3840, 72};
        layoutBar(b, s, 3840);
        b.space = 3840;
        settleBar(b, s);
        BarCanvas canvas;
        for (int i = 0; i < 100; i++) stepBar(b, 0.01);
        canvas.paint(b, s, true);
        double took = 0, showed = 0, most = 0, area = 0;
        const int n = 240;
        int pictures = 0;
        for (int i = -n; i < n; i++) {   // the first second only fills what is kept
            if (!i) took = showed = most = area = pictures = 0;
            double t = (i + n) % n / 240.0, a = seconds();
            if (c.mouse) b.hot = mouseOn(b, {300 + (i + n) % n * 8, 36}, true);
            stepBar(b, 1 / 240.0);
            b.now = 100 + t;
            bool show = (c.show || c.rim) && t - showed >= showPause(b.d, b.near_ > 0) - 0.002;
            if (show) showed = t;
            RECT r = canvas.paint(b, s, show);
            double e = seconds() - a;
            took += e;
            most = max(most, e);
            area += (double)(r.right - r.left) * (r.bottom - r.top);
            pictures += r.right > r.left;
            if (i == 120 && file) fwrite(canvas.pixels(), 4, (size_t)canvas.size().cx * canvas.size().cy, file);
        }
        printf("%-34ls %6.1f ms a second, longest %5.2f, %3d pictures, %5.1f million pixels handed over\n", c.name, took * 1000, most * 1000, pictures, area / 1e6);
    }
    if (file) fclose(file);
    BarView b;
    b.dpi = 144;
    b.size = {3840, 72};
    b.theme = themeOf(b.d);
    Scene s;
    s.quick.known = true;
    s.now = {2026, 12, 4, 24, 21, 30, 15, 0};
    for (int i = 0; i < 40; i++) { Item it; it.kind = Kind::Window; it.hwnd = (HWND)(INT_PTR)(i + 1); it.all = {it.hwnd}; it.slot = L"C:\\Program Files\\Some program\\program.exe||"; s.apps.push_back(it); }
    s.look = [&](const Item& it, int) { ItemLook k; k.icon = icons[0]; k.title = L"Window"; return k; };
    double a = seconds();
    for (int i = 0; i < 1000; i++) { b.size = {3840, 72}; layoutBar(b, s, 3840); settleBar(b, s); }
    printf("finding out what changed, with 40 windows: %.3f ms\n", (seconds() - a));
}
// looks.exe follow <folder> [number of only one]: every effect that follows the mouse, while it moves, when it rests, after it left; and the cost
static void follow(const std::wstring& dir, int only) {
    const Field* f = nullptr;
    for (auto& o : designFields()) if (o.num == &Design::follow) f = &o;
    int n = f->hi, W = 1700, H = 72, rows = 4;
    std::vector<unsigned> px((size_t)W * (H + 4) * n * rows, 0xFF000000);
    for (int k = 1; k <= n; k++) {
        if (only && k != only) continue;
        for (int wide : {1700, 3840}) {
            BarView b;
            b.d.follow = k;
            b.d.mode = 1;
            b.d.back = 0xFF10131C;
            b.d.left = b.d.right = L"";
            if (dir.back() == L'0') b.d.followHue = 0;
            b.dpi = 144;
            b.theme = themeOf(b.d);
            Scene s;
            b.size = {wide, H};
            layoutBar(b, s, wide);
            b.space = wide;
            settleBar(b, s);
            BarCanvas canvas;
            canvas.paint(b, s, true);
            double took = 0, most = 0, area = 0;
            int pictures = 0, row = 0;
            auto run = [&](int i, bool in, float x) {
                double a = seconds();
                mouseOn(b, {(int)x, 34 + (int)(14 * sin(min(i, 124) * 0.05))}, in);
                stepBar(b, 1 / 125.0);
                b.now = 1000 + i / 125.0;
                double next = stepEffects(b, true);
                RECT r = canvas.paint(b, s, false);
                double e = seconds() - a;
                took += e;
                most = max(most, e);
                area += (double)(r.right - r.left) * (r.bottom - r.top);
                pictures += r.right > r.left;
                return next < 1e8;
            };
            auto keep = [&] { if (wide == W) for (int y = 0; y < H; y++) memcpy(&px[(size_t)(((k - 1) * rows + row) * (H + 4) + y) * W], canvas.pixels() + (size_t)y * W, W * 4); row++; };
            int i = 0;
            for (; i < 125; i++) { run(i, true, 300 + i * wide * 0.0045f); if (i == 70 || i == 124) keep(); }
            float end = 300 + 124 * wide * 0.0045f;
            if (wide == 3840) printf("%-24ls moving: %6.1f ms a second, longest %.2f, %5.1f million pixels", split(f->choices, k).c_str(), took * 1000, most * 1000, area / 1e6);
            int rest = 0, gone = 0;
            for (; rest < 3750 && run(i, true, end); i++, rest++) if (rest == 30) keep();
            if (rest <= 30) keep();
            for (; gone < 3750 && run(i, false, end); i++, gone++) if (gone == 18) keep();
            int lo, hi;
            if (wide == 3840) printf(", rests after %.1f s, gone after %.1f s%s\n", rest / 125.0, gone / 125.0, effectsSpan(b, lo, hi) ? " (stays)" : "");
        }
    }
    Bitmap b(W, (H + 4) * n * rows, W * 4, PixelFormat32bppPARGB, (BYTE*)px.data());
    save(b, dir + L"\\follow.png");
}
int wmain(int argc, wchar_t** argv) {
    if (argc < 3) return 1;
    ULONG_PTR token;
    GdiplusStartupInput in;
    GdiplusStartup(&token, &in, nullptr);
    std::wstring what = argv[1], dir = argv[2];
    g_pretendSound = true;
    if (what == L"shows") {
        const Field* f = nullptr;
        for (auto& o : designFields()) if (o.num == &Design::show) f = &o;
        int n = f->hi, W = 1700, H = 72, each = 2, only = argc > 3 ? _wtoi(argv[3]) : 0;
        std::vector<unsigned> px((size_t)W * (H + 6) * n * each, 0xFF000000);
        for (int k = 1; k <= n; k++) {
            if (only && k != only) continue;
            for (int e = 0; e < each; e++) {
                BarView v;
                v.d.show = k;
                v.d.mode = 1;
                v.d.back = 0xFF10131C;
                if (argc > 4) v.d.show1 = (int)wcstoul(argv[4], nullptr, 16);
                if (argc > 5) v.d.show2 = (int)wcstoul(argv[5], nullptr, 16);
                v.theme = themeOf(v.d);
                v.dpi = 144;
                if (e) { v.near_ = 1; v.mouse = W / 3; v.mouseAcross = 30; }   // the second one with the mouse on it
                std::vector<unsigned> one((size_t)W * H);
                { Bitmap c(W, H, W * 4, PixelFormat32bppPARGB, (BYTE*)one.data()); Graphics g(&c); drawBack(g, v, {W, H}); }
                paintShow(v, {one.data(), W, W, H}, 40 + e * 1.3 + k);
                for (int y = 0; y < H; y++) memcpy(&px[(size_t)(((k - 1) * each + e) * (H + 6) + y) * W], &one[(size_t)y * W], W * 4);
            }
            BarView v;   // the time for a bar as long as a 4K monitor
            v.d.show = k;
            v.theme = themeOf(v.d);
            v.dpi = 144;
            v.near_ = 1;
            v.mouse = 900;
            std::vector<unsigned> big(3840 * 72, 0xFF202020);
            double a = seconds();
            for (int i = 0; i < 20; i++) paintShow(v, {big.data(), 3840, 3840, 72}, 50 + i / 60.0);
            printf("show %2d: %.2f ms\n", k, (seconds() - a) * 1000 / 20);
        }
        Bitmap b(W, (H + 6) * n * each, W * 4, PixelFormat32bppPARGB, (BYTE*)px.data());
        save(b, dir + L"\\shows.png");
    }
    if (what == L"follow") follow(dir, argc > 3 ? _wtoi(argv[3]) : 0);
    if (what == L"cost") cost(dir);
    if (what == L"designs")
        for (auto& p : readyDesigns()) {
            std::string t;
            for (wchar_t c : designText(p.d)) t += (char)c;   // plain letters only
            if (FILE* f = _wfopen((dir + L"\\" + p.name + L".txt").c_str(), L"wb")) { fwrite(t.data(), 1, t.size(), f); fclose(f); }
        }
    fflush(stdout);
    ExitProcess(0);
}
