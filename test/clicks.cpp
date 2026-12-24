// Draws the effects of a click at several moments into one picture, checks that they stay inside the part
// they report and end by themselves, and says how long a picture takes.
// clicks.exe <folder> [number of only one] [edge]
#include "../src/design.h"
#include <cmath>
#include <cstdio>
#include <cstring>
HWND g_mainWnd;
void requestExit() {}
void paceCheck() {}
using namespace Gdiplus;

int wmain(int argc, wchar_t** argv) {
    if (argc < 2) return 1;
    ULONG_PTR token;
    GdiplusStartupInput in;
    GdiplusStartup(&token, &in, nullptr);
    const Field* f = nullptr;
    for (auto& o : designFields()) if (o.num == &Design::clickShow) f = &o;
    int only = argc > 2 ? _wtoi(argv[2]) : 0, edge = argc > 3 ? _wtoi(argv[3]) : 0, bad = 0;
    const int W = edge >= 2 ? 72 : 1150, H = edge >= 2 ? 1150 : 72, moments = 8, n = f->hi - 1;   // the last one is any of the others
    int across = edge >= 2 ? moments : only ? 1 : 2, SW = edge >= 2 ? (W + 6) * moments * n : (W + 6) * across, SH = edge >= 2 ? H : (H + 6) * moments * (only ? 1 : (n + 1) / 2);
    std::vector<unsigned> sheet((size_t)SW * SH, 0xFF000000), one((size_t)W * H), open((size_t)W * H);
    for (int k = 1; k <= n; k++) {
        if (only && k != only) continue;
        BarView v;
        v.d.edge = edge;
        v.d.clickShow = k;
        v.d.mode = 1;
        v.d.accent = 0xFF4CC2FF;
        v.theme = themeOf(v.d);
        v.dpi = 144;
        v.size = {W, H};
        v.space = max(W, H);
        v.at = 0;
        v.len = (float)v.space;
        clickOn(v, edge >= 2 ? POINT{30, 420} : POINT{420, 40});
        double all = 0, spent = 0, most = 0;
        int pictures = 0, outside = 0;
        std::vector<double> when;
        BarView count = v;
        while (stepClicks(count, 0.005) && all < 20) all += 0.005;
        double t = 0, step = 1 / 100.0;
        for (int m = 0; stepClicks(v, step) && t < 20; t += step) {
            int lo = 0, hi = 0;
            if (!clicksSpan(v, lo, hi)) printf("no span\n"), bad++;
            lo = max(lo, 0);
            hi = min(hi, v.space);
            RECT part = edge >= 2 ? RECT{0, lo, W, hi} : RECT{lo, 0, hi, H}, whole = {0, 0, W, H};
            std::fill(one.begin(), one.end(), 0);
            double a = seconds();
            paintEffects(v, one.data(), W, W, H, part);
            double e = seconds() - a;
            spent += e;
            most = max(most, e);
            pictures++;
            std::fill(open.begin(), open.end(), 0);
            paintEffects(v, open.data(), W, W, H, whole);
            for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) outside += one[(size_t)y * W + x] != open[(size_t)y * W + x];
            if (m < moments && t >= all * (m == 0 ? 0.03 : m * 0.125 - 0.03)) {
                int col = edge >= 2 ? (only ? 0 : k - 1) * moments + m : only ? 0 : (k - 1) % 2, line = edge >= 2 ? 0 : (only ? 0 : (k - 1) / 2) * moments + m;
                std::vector<unsigned> back((size_t)W * H);
                { Bitmap c(W, H, W * 4, PixelFormat32bppPARGB, (BYTE*)back.data()); Graphics g(&c); drawBack(g, v, {W, H}); }
                for (int y = 0; y < H; y++) blendOver(&sheet[(size_t)(line * (H + 6) + y) * SW + col * (W + 6)], &back[(size_t)y * W], &one[(size_t)y * W], W);
                m++;
            }
        }
        for (int again = 0; again < 40; again++) {   // other numbers throw everything elsewhere
            v.clicks = Clicks();
            clickOn(v, edge >= 2 ? POINT{30, 420} : POINT{420, 40});
            for (double skip = 0.02; stepClicks(v, skip); skip = all / 12) {
                int lo = 0, hi = 0;
                clicksSpan(v, lo, hi);
                lo = max(lo, 0);
                hi = min(hi, v.space);
                std::fill(open.begin(), open.end(), 0);
                paintEffects(v, open.data(), W, W, H, {0, 0, W, H});
                for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) outside += open[(size_t)y * W + x] && ((edge >= 2 ? y : x) < lo || (edge >= 2 ? y : x) >= hi);
            }
        }
        printf("click %2d: %.2f s, a picture takes %.2f ms, the longest %.2f, %d points outside\n", k, all, spent / pictures * 1000, most * 1000, outside);
        bad += outside > 0 || all > 6;
    }
    BarView v;   // many clicks at once
    v.d.clickShow = f->hi;
    v.dpi = 144;
    v.size = {3840, 72};
    v.space = 3840;
    v.len = 3840;
    v.theme = themeOf(v.d);
    for (int i = 0; i < 40; i++) clickOn(v, {100 + i * 90, 30});
    if (v.clicks.n != Clicks::kMost) printf("%d clicks are kept\n", v.clicks.n), bad++;
    std::vector<unsigned> big(3840 * 72);
    double spent = 0, most = 0;
    int pictures = 0;
    while (stepClicks(v, 0.01)) {
        double a = seconds();
        std::fill(big.begin(), big.end(), 0);
        paintEffects(v, big.data(), 3840, 3840, 72, {0, 0, 3840, 72});
        double e = seconds() - a;
        spent += e;
        most = max(most, e);
        pictures++;
    }
    printf("%d of 40 quick clicks at once: %.2f ms, the longest %.2f\n%s\n", Clicks::kMost, spent / max(1, pictures) * 1000, most * 1000, bad ? "FAIL" : "ok");
    CLSID png = {0x557cf406, 0x1a04, 0x11d3, {0x9a, 0x73, 0x00, 0x00, 0xf8, 0x1e, 0xf3, 0x2e}};
    Bitmap b(SW, SH, SW * 4, PixelFormat32bppPARGB, (BYTE*)sheet.data());
    b.Save((std::wstring(argv[1]) + L"\\clicks.png").c_str(), &png, nullptr);
    fflush(stdout);
    ExitProcess(bad ? 1 : 0);
}
