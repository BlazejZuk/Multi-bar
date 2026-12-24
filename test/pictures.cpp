// Own pictures: brings files in the way the designer does, and draws them on a bar.
// pictures.exe <folder> [file...]: one line for each file, and <folder>\pictures.png with all of them.
// It is its own helper process, as MultiBar.exe is for the designer.
#include "../src/design.h"
#include "../src/paint.h"
#include <cstdio>
#include <cstdlib>
HWND g_mainWnd;
void requestExit() {}
void paceCheck() {}
using namespace Gdiplus;

static DWORD n_;
int wmain(int argc, wchar_t** argv) {
    if (argc > 3 && !wcscmp(argv[1], L"--picture")) ExitProcess(runPictureHelper((HANDLE)(UINT_PTR)_wcstoui64(argv[2], nullptr, 10), (HANDLE)(UINT_PTR)_wcstoui64(argv[3], nullptr, 10)));
    if (argc < 2) return 1;
    ULONG_PTR token;
    GdiplusStartupInput in;
    GdiplusStartup(&token, &in, nullptr);
    const int W = 1700, H = 72, fits = 5;
    std::vector<std::vector<unsigned>> rows;
    for (int i = 2; i < argc; i++) {
        std::wstring problem;
        double a = seconds();
        std::wstring name = importPicture(argv[i], problem);
        auto p = openPicture(name);
        printf("%ls: %ls, %d x %d, %d frames, %.0f ms, %.0f ms to read %ls\n", baseName(argv[i]).c_str(), p ? L"kept" : L"refused", p ? p->w : 0, p ? p->h : 0, p ? p->frames() : 0,
               p ? p->length * 1000 : 0.0, (seconds() - a) * 1000, problem.c_str());
        if (!p) continue;
        for (int fit = 0; fit < fits; fit++) {
            BarView v;
            v.d.mode = 1;
            v.d.image = name;
            v.d.imageFit = fit;
            v.d.corner = 16;
            v.d.border = 2;
            v.d.borderColour = 0xFFFFFFFF;
            v.d.rim = fit == 4;
            v.d.height = H * 96 / 144;
            v.dpi = 144;
            v.theme = themeOf(v.d);
            v.size = {W, H};
            v.space = W;
            v.len = (float)W;
            Scene s;
            BarCanvas c;
            v.now = 0.3;
            c.paint(v, s, true);
            rows.push_back(std::vector<unsigned>(c.pixels(), c.pixels() + (size_t)W * H));
        }
        for (int width : {1700, 3840}) {   // what a frame costs on a bar
            for (int fit : {0, 2}) {
                PictureLayer l;
                double most = 0, first = 0, sum = 0;
                int n = min(40, p->frames());
                for (int turn = 0; turn < 2; turn++)
                    for (int k = 0; k < n; k++) {
                        double t = 0, b = seconds();
                        for (int q = 0; q < k; q++) t += p->delays[q] / 1000.0;
                        l.paint(name, {fit, 50}, width, H, 144, false, t + 0.001);
                        double took = (seconds() - b) * 1000;
                        if (turn) { sum += took; most = max(most, took); } else first = max(first, took);
                    }
                printf("   %d wide, fit %d: %.2f ms a frame, longest %.2f, first round %.2f\n", width, fit, sum / n, most, first);
            }
        }
    }
    // Damaged files of our own format must be refused or drawn, never crash
    Frame f = {std::vector<unsigned>(50 * 40, 0xFF336699), 100};
    for (int i = 0; i < 50 * 40; i += 7) f.px[i] = 0x80400000u + i;
    std::wstring good = keepPicture(L"test", 50, 40, {f, f, f}), file = dataDir() + L"\\pictures\\" + good.substr(1) + L".mbpic";
    std::vector<unsigned> back;
    printf("own format: %s\n", openPicture(good) && openPicture(good)->rows(1, 0, 40, back) && back == f.px ? "the same comes back" : "WRONG");
    HANDLE h = CreateFileW(file.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING, 0, nullptr);
    std::vector<BYTE> raw(GetFileSize(h, nullptr));
    DWORD n = 0;
    ReadFile(h, raw.data(), (DWORD)raw.size(), &n, nullptr);
    CloseHandle(h);
    int refused = 0, drawn = 0;
    srand(5);
    for (int i = 0; i < 400; i++) {
        auto bad = raw;
        for (int k = 0; k <= i % 4; k++) bad[rand() % (i % 2 ? 80 : bad.size())] = (BYTE)rand();
        if (i % 5 == 0) bad.resize(rand() % bad.size());
        std::wstring name = L":bad " + std::to_wstring(i), path = dataDir() + L"\\pictures\\" + name.substr(1) + L".mbpic";
        HANDLE o = CreateFileW(path.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, 0, nullptr);
        WriteFile(o, bad.data(), (DWORD)bad.size(), &n, nullptr);
        CloseHandle(o);
        auto p = openPicture(name);
        PictureLayer l;
        bool any = false;
        for (int k = 0; p && k < p->frames() && k < 4; k++) any |= l.paint(name, {k, 50}, 300, 48, 96, false, k * 0.1) != nullptr;
        any ? drawn++ : refused++;
        p.reset();
        l = PictureLayer();
        DeleteFileW(path.c_str());
    }
    printf("damaged files: %d refused, %d drawn\n", refused, drawn);
    int ways = 0;
    for (const wchar_t* w : {L":..\\x", L":a/b", L":.x", L"C:\\x", L":", L":a:b", L"\\\\pc\\x"}) ways += isKept(w);
    printf("names that lead elsewhere: %d\n", ways);
    // The short preview of a long bar shows the ends of a drawing, and its middle when there are buttons
    {
        int right = 0;
        for (int side = 0; side < 2; side++) {
            Frame f = {std::vector<unsigned>(2000 * 40), 0};
            for (int i = 0; i < 2000 * 40; i++) {
                int along = side ? i / 40 : i % 2000;
                f.px[i] = along < 500 ? 0xFFFF0000 : along < 1500 ? 0xFF00FF00 : 0xFF0000FF;
            }
            std::wstring name = side ? keepPicture(L"long", 40, 2000, {f}) : keepPicture(L"long", 2000, 40, {f});
            PictureLayer l;
            for (int middle = 0; middle < 2; middle++) {
                const unsigned* p = l.paint(name, {3, 50, 2000, !!middle}, side ? 40 : 600, side ? 600 : 40, 96, !!side, 0);
                auto at = [&](int i) { return side ? p[i * 40 + 20] : p[20 * 600 + i]; };
                right += p && at(0) == 0xFFFF0000 && at(599) == 0xFF0000FF && at(300) == (middle ? 0xFF00FF00 : 0xFFFF0000);
            }
            deletePicture(name);
        }
        printf("short preview: %d of 4\n", right);
    }
    // One that slides along: a dot in a tile of 100, 40 to the left after two seconds at -20; and the changes to its colours
    {
        Frame f = {std::vector<unsigned>(100 * 40, 0xFF400000), 0};
        for (int y = 0; y < 40; y++) f.px[y * 100 + 50] = 0xFFFFFFFF;
        std::wstring name = keepPicture(L"tile", 100, 40, {f});
        PictureLayer l, dark, grey, soft;
        Lay lay = {2, 50};
        lay.drift = -20;
        auto dots = [&](double t) { std::string s; if (auto p = l.paint(name, lay, 300, 40, 96, false, t)) for (int x = 0; x < 300; x++) if (p[x] == 0xFFFFFFFF) s += std::to_string(x) + " "; return s; };
        std::string first = dots(0), later = dots(2), round = dots(5);
        printf("sliding: %s| %s| %s| %s\n", first.c_str(), later.c_str(), round.c_str(), l.changes(5.01) ? "too often" : l.changes(5.06) ? "in time" : "never");
        Lay a = {2, 50}, b = a, c = a;
        a.dark = 50; b.tint = 0xFFFFFFFF; c.blur = 5;
        const unsigned *p = dark.paint(name, a, 300, 40, 96, false, 0), *q = grey.paint(name, b, 300, 40, 96, false, 0), *r = soft.paint(name, c, 300, 40, 96, false, 0);
        printf("changed colours: %08X %08X %s\n", p ? p[50] : 0, q ? q[0] : 0, r && (r[50] >> 8 & 255) > (r[45] >> 8 & 255) && r[45] != 0xFF400000 && r[10] == 0xFF400000 ? "soft" : "WRONG");
        deletePicture(name);
    }
    // Drawing: every tool leaves something, also on the other half, and a drawing moves by itself
    {
        int tools = 0, halves = 0, lives = 0;
        for (int side = 0; side < 2; side++) for (Tool t : {Tool::Pen, Tool::Soft, Tool::Neon, Tool::Spray, Tool::Line, Tool::Box, Tool::Round, Tool::Stamp, Tool::Text}) {
            Paper p;
            p.clear(side ? 48 : 600, side ? 600 : 48);
            p.stamp.assign(40 * 20, 0xFFFFFFFF);
            p.stampW = 40;
            p.stampH = 20;
            Ink ink;
            ink.tool = t;
            ink.mirror = true;
            auto at = [&](float a, float b) { return side ? Point2{b, a} : Point2{a, b}; };
            p.down(ink, at(60, 14));
            p.move(at(90, 30));
            p.move(at(130, 34));
            p.up();
            bool one = false, two = false;
            for (int y = 0; y < p.h; y++) for (int x = 0; x < p.w; x++) if (p.px()[y * p.w + x] >> 24 > 100) ((side ? y : x) < 300 ? one : two) = true;
            tools += one;
            halves += two;
            if (t != Tool::Box) continue;
            for (Life l : {Life::Wave, Life::Pulse, Life::Bounce, Life::Twinkle, Life::Colours}) {
                Paper q = p;
                bool good = q.animate(l) && q.frames.size() == 16 && (q.frames[0].px != q.frames[4].px || l == Life::Colours);   // white has no colour to change
                for (auto& f : q.frames) for (unsigned v : f.px) good &= (v >> 24) >= max(max(v >> 16 & 255, v >> 8 & 255), v & 255);
                lives += good;
            }
        }
        printf("drawing: %d of 18 tools, %d halves, %d of 10 move\n", tools, halves, lives);
    }
    // Letters are dark on a bright picture and white on a dark one, unless a colour is chosen
    {
        std::string s;
        for (unsigned c : {0xFFFFFFFFu, 0xFFE0D0F0u, 0xFF101840u, 0x20FFFFFFu & 0x20202020u}) {
            Design d;
            d.mode = c == 0xFF101840u ? 2 : 1;
            d.image = keepPicture(L"tone", 40, 40, {{std::vector<unsigned>(1600, c), 0}});
            s += themeOf(d).text.GetR() > 128 ? "white " : "dark ";
            d.imageDark = 80;
            s += themeOf(d).text.GetR() > 128 ? "white " : "dark ";
            d.text = (int)0xFF00FF00;
            if (themeOf(d).text.GetG() != 255 || themeOf(d).text.GetR()) s += "WRONG ";
            deletePicture(d.image);
        }
        printf("letters: %s\n", s.c_str());
    }
    // Tray icons as bright as the picture behind them get an edge; and a film that starts dark counts as bright
    {
        std::string seen;
        std::vector<unsigned> sheet;
        for (unsigned back : {0xFFFFFFFFu, 0xFF101010u}) for (unsigned of : {0xFFFFFFFFu, 0xFF181818u, 0xFF2070E0u}) {
            BarView v;
            v.d.mode = 1;
            v.d.right = L"tray";
            v.d.left.clear();
            v.d.image = keepPicture(L"tone", 40, 40, {{std::vector<unsigned>(1600, back), 0}});
            v.theme = themeOf(v.d);
            v.size = {300, 48};
            v.space = 300;
            auto icon = std::make_shared<Bitmap>(16, 16, PixelFormat32bppPARGB);
            { Graphics g(icon.get()); SolidBrush b(Color((ARGB)of)); g.SetSmoothingMode(SmoothingModeAntiAlias); g.FillEllipse(&b, 1, 4, 14, 9); }
            Scene s;
            Item i;
            i.kind = Kind::Icon;
            i.id = 1;
            s.icons.push_back(i);
            s.look = [icon](const Item&, int) { ItemLook k; k.icon = icon; return k; };
            layoutBar(v, s, 300);
            v.space = max(1, (int)v.size.cx);
            settleBar(v, s);
            restBar(v);
            BarCanvas c;
            c.paint(v, s, true);
            RECT r = {};
            for (auto& q : v.items) if (q.kind == Kind::Icon) r = q.rc;
            int most = 0;   // the largest difference from the picture, in light
            for (int y = r.top; y < r.bottom; y++) for (int x = r.left; x < r.right; x++) most = max(most, std::abs((int)(c.pixels()[y * v.space + x] >> 8 & 255) - (int)(back >> 8 & 255)));
            seen += most > 90 ? "seen " : "GONE " + std::to_string(most) + " ";
            deletePicture(v.d.image);
        }
        std::vector<Frame> film(20, {std::vector<unsigned>(1600, 0xFFF0F0F0), 50});
        film[0].px.assign(1600, 0xFF000000);
        Design d;
        d.mode = 1;
        d.image = keepPicture(L"tone", 40, 40, film);
        printf("tray icons: %s%s\n", seen.c_str(), themeOf(d).text.GetR() < 128 ? "dark letters" : "WHITE LETTERS");
        deletePicture(d.image);
    }
    // A design file that carries its pictures, also a broken one
    {
        Design d;
        d.image = good;
        d.drawing = good;
        std::wstring pack = std::wstring(argv[1]) + L"\\pack.multibar", t, other;
        for (wchar_t c : designText(d)) t += c;
        bool saved = savePackage(pack, t, {good});
        DeleteFileW(file.c_str());
        Design n;
        bool opened = openPackage(pack, other) && readDesign(other, n);
        printf("design with pictures: %s\n", saved && opened && n.image == good && n.drawing == good && GetFileAttributesW(file.c_str()) != INVALID_FILE_ATTRIBUTES ? "comes back whole" : "WRONG");
        HANDLE p = CreateFileW(pack.c_str(), GENERIC_READ, 0, nullptr, OPEN_EXISTING, 0, nullptr);
        std::vector<BYTE> all(GetFileSize(p, nullptr));
        ReadFile(p, all.data(), (DWORD)all.size(), &n_, nullptr);
        CloseHandle(p);
        for (int i = 0; i < 200; i++) {
            auto bad = all;
            for (int k = 0; k < 3; k++) bad[rand() % (i % 2 ? 260 : bad.size())] = (BYTE)rand();
            if (i % 3 == 0) bad.resize(rand() % bad.size());
            p = CreateFileW(pack.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, 0, nullptr);
            WriteFile(p, bad.data(), (DWORD)bad.size(), &n_, nullptr);
            CloseHandle(p);
            openPackage(pack, other);
        }
        WIN32_FIND_DATAW fd;
        int temp = 0;
        HANDLE f = FindFirstFileW((dataDir() + L"\\pictures\\*.tmp").c_str(), &fd);
        if (f != INVALID_HANDLE_VALUE) { do temp++; while (FindNextFileW(f, &fd)); FindClose(f); }
        printf("broken design files: survived, %d left behind\n", temp);
    }
    if (!rows.empty()) {
        std::vector<unsigned> px((size_t)W * (H + 6) * rows.size(), 0xFF000000);
        for (size_t i = 0; i < rows.size(); i++) blendOver(&px[i * (H + 6) * W], &px[i * (H + 6) * W], rows[i].data(), W * H);
        Bitmap b(W, (INT)((H + 6) * rows.size()), W * 4, PixelFormat32bppPARGB, (BYTE*)px.data());
        CLSID png = {0x557cf406, 0x1a04, 0x11d3, {0x9a, 0x73, 0x00, 0x00, 0xf8, 0x1e, 0xf3, 0x2e}};
        b.Save((std::wstring(argv[1]) + L"\\pictures.png").c_str(), &png, nullptr);
    }
    fflush(stdout);
    ExitProcess(0);
}
