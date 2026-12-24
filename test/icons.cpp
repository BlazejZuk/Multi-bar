// Saves what the icon code produces, plain and scaled, to look at.
#include "../src/common.h"
using namespace Gdiplus;
int wmain() {
    CoInitialize(0); ULONG_PTR t; GdiplusStartupInput i; GdiplusStartup(&t, &i, 0);
    CLSID png = {0x557cf406, 0x1a04, 0x11d3, {0x9a, 0x73, 0, 0, 0xf8, 0x1e, 0xf3, 0x2e}};
    App a; a.target = L"C:\\windows\\system32\\notepad.exe";
    auto b = appIcon(a, 32);
    wprintf(L"%p\n", b.get()); if (!b) return 1;
    b->Save(L"icon_raw.png", &png, nullptr);
    Bitmap out(200, 60, PixelFormat32bppRGB); Graphics g(&out); g.Clear(Color(90, 90, 90));
    int x = 5;
    for (auto m : {InterpolationModeHighQualityBicubic, InterpolationModeHighQualityBilinear, InterpolationModeBilinear, InterpolationModeNearestNeighbor}) {
        g.SetInterpolationMode(m); g.DrawImage(b.get(), RectF(x, 10, 24, 24)); x += 48; }
    out.Save(L"icon_out.png", &png, nullptr); return 0;
}
