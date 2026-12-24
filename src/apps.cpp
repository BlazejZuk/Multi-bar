// Which windows exist, which program each belongs to, its icon, and moving it.
#include "common.h"
#include <appmodel.h>
#include <dwmapi.h>
#include <map>
#include <propkey.h>
#include <propsys.h>
#include <shellscalingapi.h>
#include <shlwapi.h>

std::vector<Win> g_windows;

bool isCloaked(HWND h) {
    DWORD c = 0;
    return SUCCEEDED(DwmGetWindowAttribute(h, DWMWA_CLOAKED, &c, sizeof c)) && c;
}

// The rules Windows uses for giving a window a taskbar button.
bool isAppWindow(HWND h, bool needTitle) {
    if (!IsWindowVisible(h)) return false;
    LONG_PTR ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
    if (!(ex & WS_EX_APPWINDOW)) {
        if (ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)) return false;
        HWND owner = GetWindow(h, GW_OWNER);
        if (owner && IsWindowVisible(owner)) return false;
        if (owner && !IsIconic(h) && !needTitle) return false;
    }
    if (needTitle && !GetWindowTextLengthW(h)) return false;
    if (isCloaked(h)) return false;
    DWORD pid;
    GetWindowThreadProcessId(h, &pid);
    if (pid == GetCurrentProcessId()) return false;
    std::wstring c = className(h);
    return c != L"Progman" && c != L"WorkerW" && c != L"Shell_TrayWnd" && c != L"Shell_SecondaryTrayWnd" &&
           c != L"Windows.UI.Core.CoreWindow";
}

static std::wstring propString(IPropertyStore* ps, const PROPERTYKEY& k) {
    PROPVARIANT v;
    PropVariantInit(&v);
    std::wstring s;
    if (SUCCEEDED(ps->GetValue(k, &v)) && v.vt == VT_LPWSTR && v.pwszVal) s = v.pwszVal;
    PropVariantClear(&v);
    return s;
}

// Taken from shell32 by hand: mingw would look for it in propsys.dll, where Windows does not have it.
static IPropertyStore* windowProps(HWND h) {
    using Fn = HRESULT(WINAPI*)(HWND, REFIID, void**);
    static Fn get = (Fn)(void*)GetProcAddress(GetModuleHandleW(L"shell32.dll"), "SHGetPropertyStoreForWindow");
    IPropertyStore* ps = nullptr;
    return get && SUCCEEDED(get(h, IID_PPV_ARGS(&ps))) ? ps : nullptr;
}

App appOf(HWND h) {
    App a;
    DWORD pid = 0;
    GetWindowThreadProcessId(h, &pid);
    HANDLE p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
    if (p) {
        wchar_t buf[1024];
        DWORD n = 1024;
        if (QueryFullProcessImageNameW(p, 0, buf, &n)) a.target.assign(buf, n);
        using Fn = LONG(WINAPI*)(HANDLE, UINT32*, PWSTR);
        static Fn getId = (Fn)(void*)GetProcAddress(GetModuleHandleW(L"kernel32.dll"), "GetApplicationUserModelId");
        UINT32 len = 1024;
        if (getId && getId(p, &len, buf) == ERROR_SUCCESS) a.aumid = buf;
        CloseHandle(p);
    }
    if (IPropertyStore* ps = windowProps(h)) {
        std::wstring id = propString(ps, PKEY_AppUserModel_ID);
        if (!id.empty()) a.aumid = id;
        // Web apps and browser profiles say how they want to be started again.
        std::wstring cmd = propString(ps, PKEY_AppUserModel_RelaunchCommand);
        if (!cmd.empty() && a.aumid.find(L'!') == std::wstring::npos) {
            size_t end = cmd[0] == L'"' ? cmd.find(L'"', 1) : cmd.find(L' ');
            std::wstring exe = cmd[0] == L'"' ? cmd.substr(1, end == std::wstring::npos ? end : end - 1) : cmd.substr(0, end);
            if (GetFileAttributesW(exe.c_str()) != INVALID_FILE_ATTRIBUTES) {
                size_t rest = end == std::wstring::npos ? cmd.size() : end + 1;
                while (rest < cmd.size() && cmd[rest] == L' ') rest++;
                a.args = cmd.substr(rest);
                if (lower(exe) != lower(a.target)) a.target = exe;
            }
        }
        ps->Release();
    }
    a.dir = dirName(a.target);
    a.name = baseName(a.target);
    size_t dot = a.name.rfind(L'.');
    if (dot != std::wstring::npos) a.name.resize(dot);
    return a;
}

static bool isWebApp(const App& a) { return a.aumid.find(L"_crx_") != std::wstring::npos || a.args.find(L"--app-id=") != std::wstring::npos; }
bool isStoreApp(const App& a) { return a.aumid.find(L'!') != std::wstring::npos; }

bool sameApp(const App& pin, const App& run) {
    if (!pin.aumid.empty() && lower(pin.aumid) == lower(run.aumid)) return true;
    if (isWebApp(pin) || isWebApp(run)) return isWebApp(pin) && isWebApp(run) && pin.args == run.args && !pin.args.empty();
    if (isStoreApp(pin) && isStoreApp(run)) return false;
    std::wstring a = lower(pin.target), b = lower(run.target);
    if (a.empty() || b.empty() || baseName(b) == L"applicationframehost.exe") return false;
    if (a == b) return true;
    // Discord, Slack and similar start through a program one folder above the real one.
    if (baseName(a) == L"update.exe" || (baseName(a) == baseName(b) && dirName(a) == dirName(dirName(b)))) {
        std::wstring d = dirName(a) + L"\\";
        return b.compare(0, d.size(), d) == 0;
    }
    return false;
}

App resolveShortcut(const std::wstring& lnk) {
    App a;
    a.name = baseName(lnk);
    if (a.name.size() > 4) a.name.resize(a.name.size() - 4);
    IShellLinkW* sl = nullptr;
    if (FAILED(CoCreateInstance(CLSID_ShellLink, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&sl)))) return a;
    IPersistFile* pf = nullptr;
    if (SUCCEEDED(sl->QueryInterface(IID_PPV_ARGS(&pf)))) {
        if (SUCCEEDED(pf->Load(lnk.c_str(), STGM_READ))) {
            wchar_t b[2048] = L"";
            if (sl->GetPath(b, 2048, nullptr, 0) == S_OK) a.target = b;
            b[0] = 0;
            if (SUCCEEDED(sl->GetArguments(b, 2048))) a.args = b;
            b[0] = 0;
            if (SUCCEEDED(sl->GetWorkingDirectory(b, 2048))) {
                wchar_t x[2048] = L"";
                ExpandEnvironmentStringsW(b, x, 2048);
                a.dir = x;
            }
            IPropertyStore* ps = nullptr;
            if (SUCCEEDED(sl->QueryInterface(IID_PPV_ARGS(&ps)))) {
                a.aumid = propString(ps, PKEY_AppUserModel_ID);
                ps->Release();
            }
        }
        pf->Release();
    }
    sl->Release();
    // The File Explorer pin points at a shell folder rather than a program.
    if (a.target.empty() && (a.aumid.empty() || lower(a.aumid) == L"microsoft.windows.explorer")) {
        wchar_t w[MAX_PATH] = L"";
        GetWindowsDirectoryW(w, MAX_PATH);
        a.target = std::wstring(w) + L"\\explorer.exe";
        a.args.clear();
    }
    return a;
}

// ---- icons ---------------------------------------------------------------
// GDI+ wants colours already multiplied by their opacity. Where one is larger than that, drawing
// overflows and leaves pixels in wrong colours at the edges.
static void multiplied(std::vector<DWORD>& px) {
    size_t edges = 0, over = 0;
    for (DWORD c : px) {
        DWORD a = c >> 24, top = max(max(c >> 16 & 255, c >> 8 & 255), c & 255);
        edges += a > 0 && a < 255;
        over += a < 255 && top > a + 12;
    }
    bool plain = over * 5 > edges;   // it was never done
    for (DWORD& c : px) {
        DWORD a = c >> 24, out = a << 24;
        for (int s : {16, 8, 0}) { DWORD v = c >> s & 255; out |= (plain ? (v * a + 127) / 255 : min(v, a)) << s; }
        c = out;
    }
}
static BitmapPtr fromHBitmap(HBITMAP hb) {
    BITMAP bm;
    if (!GetObjectW(hb, sizeof bm, &bm) || bm.bmWidth < 8) return nullptr;
    int w = bm.bmWidth, h = abs(bm.bmHeight);
    BITMAPINFO bi = {};
    bi.bmiHeader = {sizeof(BITMAPINFOHEADER), w, -h, 1, 32, BI_RGB, 0, 0, 0, 0, 0};
    std::vector<DWORD> px(w * h);
    HDC dc = GetDC(nullptr);
    GetDIBits(dc, hb, 0, h, px.data(), &bi, DIB_RGB_COLORS);
    ReleaseDC(nullptr, dc);
    bool alpha = std::any_of(px.begin(), px.end(), [](DWORD c) { return c >> 24; });
    if (!alpha) for (auto& c : px) c |= 0xFF000000;
    multiplied(px);
    auto out = std::make_shared<Gdiplus::Bitmap>(w, h, PixelFormat32bppPARGB);
    Gdiplus::BitmapData d;
    Gdiplus::Rect r(0, 0, w, h);
    if (out->LockBits(&r, Gdiplus::ImageLockModeWrite, PixelFormat32bppPARGB, &d) != Gdiplus::Ok) return nullptr;
    for (int y = 0; y < h; y++) memcpy((BYTE*)d.Scan0 + y * d.Stride, &px[y * w], w * 4);
    out->UnlockBits(&d);
    return out;
}

// Draw on black and on white; the difference between the two is the transparency.
// This handles every icon format, old mask-only ones included.
BitmapPtr iconToBitmap(HICON ic) {
    ICONINFO ii;
    if (!ic || !GetIconInfo(ic, &ii)) return nullptr;
    BITMAP bm = {};
    GetObjectW(ii.hbmColor ? ii.hbmColor : ii.hbmMask, sizeof bm, &bm);
    int w = bm.bmWidth, h = ii.hbmColor ? bm.bmHeight : bm.bmHeight / 2;
    if (ii.hbmColor) DeleteObject(ii.hbmColor);
    DeleteObject(ii.hbmMask);
    if (w <= 0 || h <= 0 || w > 512) return nullptr;
    BITMAPINFO bi = {};
    bi.bmiHeader = {sizeof(BITMAPINFOHEADER), w, -h, 1, 32, BI_RGB, 0, 0, 0, 0, 0};
    DWORD* bits = nullptr;
    HDC dc = CreateCompatibleDC(nullptr);
    HBITMAP dib = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, (void**)&bits, nullptr, 0);
    BitmapPtr out;
    if (dib) {
        HGDIOBJ old = SelectObject(dc, dib);
        std::vector<DWORD> black(w * h);
        memset(bits, 0, w * h * 4);
        DrawIconEx(dc, 0, 0, ic, w, h, 0, nullptr, DI_NORMAL);
        GdiFlush();
        memcpy(black.data(), bits, w * h * 4);
        memset(bits, 0xFF, w * h * 4);
        DrawIconEx(dc, 0, 0, ic, w, h, 0, nullptr, DI_NORMAL);
        GdiFlush();
        for (int i = 0; i < w * h; i++) {
            int diff = max(0, (int)(bits[i] >> 8 & 255) - (int)(black[i] >> 8 & 255));
            black[i] = (black[i] & 0xFFFFFF) | (DWORD)(255 - diff) << 24;
        }
        multiplied(black);
        out = std::make_shared<Gdiplus::Bitmap>(w, h, PixelFormat32bppPARGB);
        Gdiplus::BitmapData d;
        Gdiplus::Rect r(0, 0, w, h);
        if (out->LockBits(&r, Gdiplus::ImageLockModeWrite, PixelFormat32bppPARGB, &d) == Gdiplus::Ok) {
            for (int y = 0; y < h; y++) memcpy((BYTE*)d.Scan0 + y * d.Stride, &black[y * w], w * 4);
            out->UnlockBits(&d);
        }
        SelectObject(dc, old);
        DeleteObject(dib);
    }
    DeleteDC(dc);
    return out;
}

// ---- what people chose per app: one line each in a file that the bars and the designer share ----
struct AppChoices {
    const wchar_t* file;
    struct Row { App app; std::wstring value; };
    std::vector<Row> rows;
    bool read = false;
    void load() {
        rows.clear();
        read = true;
        std::wstring t = readText(dataDir() + file);
        for (size_t a = 0, b; (b = t.find(L'\n', a)) != std::wstring::npos; a = b + 1) {
            std::vector<std::wstring> f(1);
            for (size_t i = a; i < b; i++) { if (t[i] == L'\t') f.emplace_back(); else if (t[i] != L'\r') f.back() += t[i]; }
            if (f.size() == 6) rows.push_back({{f[0], f[1], f[2], f[3], f[4]}, f[5]});
        }
    }
    std::wstring of(const App& a) {   // empty: nothing chosen
        if (!read) load();
        for (auto& r : rows) if (sameApp(r.app, a) || sameApp(a, r.app)) return r.value;
        return L"";
    }
    bool set(const App& a, const std::wstring& value) {
        load();
        rows.erase(std::remove_if(rows.begin(), rows.end(), [&](const Row& r) { return sameApp(r.app, a) || sameApp(a, r.app); }), rows.end());
        if (!value.empty()) rows.push_back({a, value});
        std::wstring t;
        for (auto& r : rows) t += r.app.name + L"\t" + r.app.target + L"\t" + r.app.args + L"\t" + r.app.aumid + L"\t" + r.app.dir + L"\t" + r.value + L"\r\n";
        return writeText(dataDir() + file, t);
    }
};
static AppChoices g_ownIcons = {L"\\icons.txt"}, g_homes = {L"\\monitors.txt"}, g_last = {L"\\last.txt"};   // copies of the pictures are in the folder icons
static std::map<std::wstring, BitmapPtr> g_ownPictures;

void appChoicesLoad() {
    g_ownIcons.load();
    g_homes.load();
    g_ownPictures.clear();
}
std::vector<App> appsWithChoices() {
    std::vector<App> v;
    for (AppChoices* c : {&g_ownIcons, &g_homes}) {
        if (!c->read) c->load();
        for (auto& r : c->rows) v.push_back(r.app);
    }
    return v;
}
std::wstring homeOf(const App& a) { return g_homes.of(a); }
void setHome(const App& a, const std::wstring& monitor) { g_homes.set(a, monitor); }
std::wstring lastMonitorOf(const App& a) { return g_last.of(a); }
void setLastMonitor(App a, const std::wstring& id) {
    if (!isWebApp(a)) a.args.clear();   // what was opened is nobody's business
    a.name.clear();
    if (g_last.of(a) == id) return;
    if (g_last.rows.size() > 200) g_last.rows.erase(g_last.rows.begin());
    g_last.set(a, id);
}
bool anyHome(const wchar_t* monitor) {
    if (!g_homes.read) g_homes.load();
    return std::any_of(g_homes.rows.begin(), g_homes.rows.end(), [&](const AppChoices::Row& r) { return r.value.compare(0, wcslen(monitor), monitor) == 0; });
}
bool hasOwnIcon(const App& a) { return !g_ownIcons.of(a).empty(); }
static BitmapPtr iconFromFile(const std::wstring& file, int px) {
    std::wstring e = lower(PathFindExtensionW(file.c_str()));
    if (e == L".ico" || e == L".exe" || e == L".dll") {
        HICON ic = nullptr;
        if (PrivateExtractIconsW(file.c_str(), 0, px, px, &ic, nullptr, 1, 0) < 1 || !ic) return nullptr;
        BitmapPtr b = iconToBitmap(ic);
        DestroyIcon(ic);
        return b;
    }
    Gdiplus::Bitmap in(file.c_str());
    if (in.GetLastStatus() != Gdiplus::Ok || !in.GetWidth() || !in.GetHeight()) return nullptr;
    auto out = std::make_shared<Gdiplus::Bitmap>(px, px, PixelFormat32bppPARGB);
    Gdiplus::Graphics g(out.get());
    g.SetInterpolationMode(Gdiplus::InterpolationModeHighQualityBicubic);
    g.SetPixelOffsetMode(Gdiplus::PixelOffsetModeHalf);
    float f = min((float)px / in.GetWidth(), (float)px / in.GetHeight()), w = in.GetWidth() * f, h = in.GetHeight() * f;
    g.DrawImage(&in, Gdiplus::RectF((px - w) / 2, (px - h) / 2, w, h));
    return out;
}
static BitmapPtr ownIcon(const App& a, int px) {
    std::wstring file = g_ownIcons.of(a);
    if (file.empty()) return nullptr;
    std::wstring key = std::to_wstring(px) + file;
    auto it = g_ownPictures.find(key);
    if (it == g_ownPictures.end()) it = g_ownPictures.emplace(key, iconFromFile(file, px)).first;
    return it->second;
}
bool setOwnIcon(const App& a, const std::wstring& from) {
    std::wstring file = from;
    if (!from.empty()) {
        if (!iconFromFile(from, 32)) return false;
        std::wstring e = lower(PathFindExtensionW(from.c_str()));
        if (e != L".exe" && e != L".dll") {   // a copy, so that the picture may be moved or deleted
            std::wstring dir = dataDir() + L"\\icons";
            CreateDirectoryW(dir.c_str(), nullptr);
            file = dir + L"\\" + std::to_wstring(GetTickCount64()) + e;
            if (!CopyFileW(from.c_str(), file.c_str(), TRUE)) return false;
        }
    }
    appChoicesLoad();
    std::wstring old = g_ownIcons.of(a), ours = dataDir() + L"\\icons\\";
    if (old.compare(0, ours.size(), ours) == 0) DeleteFileW(old.c_str());   // only our copy
    return g_ownIcons.set(a, file);
}

std::wstring appName(const App& a) {
    // A name somebody chose for the pin is best. Programs such as Steam show their windows from a helper further down in the folder.
    const App* near_ = nullptr;
    std::wstring target = lower(a.target);
    for (auto& m : g_cfg.pins)
        for (auto& p : m.apps) {
            if (p.name.empty()) continue;
            if (sameApp(p, a)) return p.name;
            std::wstring dir = lower(dirName(p.target)) + L"\\";
            if (!near_ && dir.size() > 8 && p.aumid.empty() && p.args.empty() && dir.find(L"\\windows\\") == std::wstring::npos && target.compare(0, dir.size(), dir) == 0) near_ = &p;
        }
    static std::map<std::wstring, std::wstring> cache;
    std::wstring key = a.target + L"|" + a.aumid;
    auto it = cache.find(key);
    if (it != cache.end()) return it->second;
    if (cache.size() > 500) cache.clear();
    std::wstring out;
    static const PROPERTYKEY about = {{0x0CEF7D53, 0xFA64, 0x11D1, {0xA2, 0x03, 0x00, 0x00, 0xF8, 0x1F, 0xED, 0xEE}}, 3};   // what the program file says it is
    for (int k = 0; k < 2 && out.empty(); k++) {
        if ((k ? a.target : a.aumid).empty()) continue;
        IShellItem2* item = nullptr;
        if (FAILED(SHCreateItemFromParsingName((k ? a.target : L"shell:AppsFolder\\" + a.aumid).c_str(), nullptr, IID_PPV_ARGS(&item)))) continue;
        wchar_t* t = nullptr;
        if (SUCCEEDED(k ? item->GetString(about, &t) : item->GetDisplayName(SIGDN_NORMALDISPLAY, &t)) && t) out = t;
        CoTaskMemFree(t);
        if (k && (out.size() < 4 || lower(out) == lower(a.name) || lower(out).find(L".exe") != std::wstring::npos)) {   // "fm" says less than the name of the product
            static const PROPERTYKEY product = {about.fmtid, 7};
            t = nullptr;
            if (SUCCEEDED(item->GetString(product, &t)) && t && lstrlenW(t) > 3) out = t;
            CoTaskMemFree(t);
        }
        item->Release();
    }
    if (out.empty() || out.size() > 60) out = a.name;
    if (near_ && baseName(target) != baseName(lower(near_->target)) && lower(out).find(L"helper") != std::wstring::npos) out = near_->name;
    return cache[key] = out;
}
BitmapPtr appIcon(const App& a, int px) {
    if (BitmapPtr own = ownIcon(a, px)) return own;
    static std::map<std::wstring, BitmapPtr> cache;
    std::wstring key = a.target + L"|" + a.aumid + L"|" + std::to_wstring(px);
    auto it = cache.find(key);
    if (it != cache.end()) return it->second;
    BitmapPtr out;
    // Installed apps are looked up by app ID first, which gives the right icon
    // for store apps, web apps and apps started through an updater.
    for (auto& p : {a.aumid.empty() ? L"" : L"shell:AppsFolder\\" + a.aumid, a.target}) {
        if (p.empty() || out) continue;
        IShellItemImageFactory* f = nullptr;
        if (FAILED(SHCreateItemFromParsingName(p.c_str(), nullptr, IID_PPV_ARGS(&f)))) continue;
        HBITMAP hb = nullptr;
        if (SUCCEEDED(f->GetImage({px, px}, SIIGBF_ICONONLY, &hb)) && hb) {
            out = fromHBitmap(hb);
            DeleteObject(hb);
        }
        f->Release();
    }
    if (!out && !a.target.empty()) {
        SHFILEINFOW fi = {};
        if (SHGetFileInfoW(a.target.c_str(), 0, &fi, sizeof fi, SHGFI_ICON | SHGFI_LARGEICON) && fi.hIcon) {
            out = iconToBitmap(fi.hIcon);
            DestroyIcon(fi.hIcon);
        }
    }
    return cache[key] = out;
}

static BitmapPtr windowIcon(HWND h, const App& a, const BitmapPtr& now, DWORD_PTR& is) {   // now: made from is, and kept if the window still has that one
    DWORD_PTR was = is;
    is = 0;
    if (BitmapPtr own = ownIcon(a, 256)) return own;
    if (!isStoreApp(a)) {
        DWORD_PTR r = 0;
        for (WPARAM kind : {ICON_BIG, ICON_SMALL2}) {
            if (SendMessageTimeoutW(h, WM_GETICON, kind, 0, SMTO_ABORTIFHUNG | SMTO_BLOCK, 60, &r) && r) break;
            r = 0;
        }
        if (!r) r = GetClassLongPtrW(h, GCLP_HICON);
        if (!r) r = GetClassLongPtrW(h, GCLP_HICONSM);
        if (r && r == was && now) { is = r; return now; }
        if (r)
            if (auto b = iconToBitmap((HICON)r)) { is = r; return b; }
    }
    return appIcon(a, 32);
}

// ---- window list ---------------------------------------------------------
Win* findWin(HWND h) {
    for (auto& w : g_windows) if (w.hwnd == h) return &w;
    return nullptr;
}
void setFlash(HWND h, bool on) { if (Win* w = findWin(h)) w->flash = on; }
void forgetIcon(HWND h) { if (Win* w = findWin(h)) w->iconOld = true; }

HMONITOR monitorOf(HWND h) {
    WINDOWPLACEMENT wp = {sizeof wp};
    RECT r;
    // Minimized windows are far off at the top left, and stay there for a moment when they come back.
    bool away = IsIconic(h) || (GetWindowRect(h, &r) && r.left <= -30000 && r.top <= -30000);
    if (!away || !GetWindowPlacement(h, &wp)) return MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
    return MonitorFromRect(&wp.rcNormalPosition, MONITOR_DEFAULTTONEAREST);
}

// Some windows change monitors by themselves. The log shows which, to find out why: all that were
// not dragged by the mouse or moved by us, with the time since the last key, click or mouse movement.
static void logJump(const Win& w, HMONITOR to) {
    MONITORINFO was = {sizeof was}, now = {sizeof now};
    if (!GetMonitorInfoW(w.mon, &was) || !GetMonitorInfoW(to, &now)) return;   // a monitor came or went
    if (GetAsyncKeyState(VK_LBUTTON) & 0x8000 || (w.moved && GetTickCount64() - w.moved < 4000)) return;
    LASTINPUTINFO in = {sizeof in};
    GetLastInputInfo(&in);
    logf(L"%ls went to the %ls%ls, last input %lu ms ago", baseName(w.app.target).c_str(), monitorLabel(to, true).c_str(),
         IsIconic(w.hwnd) ? L" while minimized" : L"", GetTickCount() - in.dwTime);
}

bool refreshWindows() {
    std::vector<HWND> live;
    EnumWindows([](HWND h, LPARAM p) -> BOOL {
        if (isAppWindow(h, true)) ((std::vector<HWND>*)p)->push_back(h);
        return TRUE;
    }, (LPARAM)&live);
    bool changed = false;
    size_t before = g_windows.size();
    g_windows.erase(std::remove_if(g_windows.begin(), g_windows.end(), [&](const Win& w) {
        return std::find(live.begin(), live.end(), w.hwnd) == live.end();
    }), g_windows.end());
    changed |= before != g_windows.size();
    std::reverse(live.begin(), live.end());   // oldest first
    for (HWND h : live) {
        Win* w = findWin(h);
        if (!w) {
            Win n;
            n.hwnd = h;
            n.app = appOf(h);
            g_windows.push_back(n);
            w = &g_windows.back();
            changed = true;
        }
        wchar_t t[256] = L"";
        GetWindowTextW(h, t, 256);
        if (w->title != t) { w->title = t; changed = true; }
        HMONITOR m = monitorOf(h);
        if (w->mon != m) {
            if (w->mon) logJump(*w, m);
            w->mon = m;
            changed = true;
        }
        // Asking a window for its icon means waiting for its answer, so not every time its title changes.
        if ((!w->icon || (w->iconOld && GetTickCount64() - w->iconAt > 1500)) && !IsHungAppWindow(h)) {
            BitmapPtr was = w->icon;
            w->iconOld = false;
            w->iconAt = GetTickCount64();
            w->icon = windowIcon(h, w->app, was, w->iconIs);
            changed |= w->icon != was;
        }
    }
    return changed;
}

// ---- moving --------------------------------------------------------------
UINT dpiOf(HMONITOR m) {
    UINT x = 96, y = 96;
    GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &x, &y);
    return x;
}
// Keep the same relative place: centred stays centred, right-aligned stays right-aligned.
RECT placeOn(const RECT& r, const RECT& from, const RECT& to, UINT dpiFrom, UINT dpiTo, bool resize) {
    int w = r.right - r.left, h = r.bottom - r.top, bw = to.right - to.left, bh = to.bottom - to.top;
    int nw = resize ? min(MulDiv(w, dpiTo, dpiFrom), bw) : w, nh = resize ? min(MulDiv(h, dpiTo, dpiFrom), bh) : h;
    auto place = [](int pos, int start, int span, int size, int start2, int span2, int size2) {
        double f = span > size ? (double)(pos - start) / (span - size) : 0;
        f = min(1.0, max(0.0, f));
        return start2 + (int)(f * max(0, span2 - size2));
    };
    int x = place(r.left, from.left, from.right - from.left, w, to.left, bw, nw);
    int y = place(r.top, from.top, from.bottom - from.top, h, to.top, bh, nh);
    return {x, y, x + nw, y + nh};
}
std::wstring monitorLabel(HMONITOR m, bool forLog) {
    auto in = [forLog](const wchar_t* t) { return std::wstring(forLog ? t : tr(t)); };
    struct Mon { HMONITOR h; RECT r; };
    std::vector<Mon> v;
    EnumDisplayMonitors(nullptr, nullptr, [](HMONITOR h, HDC, LPRECT r, LPARAM p) -> BOOL { ((std::vector<Mon>*)p)->push_back({h, *r}); return TRUE; }, (LPARAM)&v);
    MONITORINFOEXW mi;
    mi.cbSize = sizeof mi;
    if (!GetMonitorInfoW(m, &mi)) return in(L"monitor");
    std::wstring main = v.size() > 1 && mi.dwFlags & MONITORINFOF_PRIMARY ? L" (" + in(L"main") + L")" : L"", d = mi.szDevice;
    // Rows from top to bottom, and in every row from left to right
    std::sort(v.begin(), v.end(), [](const Mon& x, const Mon& y) { return x.r.top + x.r.bottom < y.r.top + y.r.bottom; });
    std::vector<std::vector<Mon>> rows;
    for (auto& x : v) {
        const RECT* o = rows.empty() ? nullptr : &rows.back()[0].r;
        LONG same = o ? min(o->bottom, x.r.bottom) - max(o->top, x.r.top) : 0;
        if (o && same * 2 > min(o->bottom - o->top, x.r.bottom - x.r.top)) rows.back().push_back(x); else rows.push_back({x});
    }
    static const wchar_t* high[] = {L"upper", L"middle", L"lower"}, *across[] = {L"left", L"middle", L"right"}, *four[] = {L"far left", L"left", L"right", L"far right"};
    for (size_t i = 0; i < rows.size() && rows.size() <= 3; i++) {
        auto& w = rows[i];
        std::sort(w.begin(), w.end(), [](const Mon& x, const Mon& y) { return x.r.left < y.r.left; });
        std::wstring name = rows.size() == 1 ? L"" : in(high[rows.size() == 2 ? i * 2 : i]);
        for (size_t k = 0; k < w.size() && w.size() <= 4; k++) {
            if (w[k].h != m) continue;
            const wchar_t* part = w.size() == 1 ? L"" : w.size() == 4 ? four[k] : across[w.size() == 2 ? k * 2 : k];
            if (name.empty() && !*part) break;   // there is only this one
            return name + (*part && !name.empty() ? L" " : L"") + (*part ? in(part) : L"") + L" " + in(L"monitor") + main;
        }
    }
    return in(L"monitor") + L" " + (d.size() > 11 ? d.substr(11) : d) + main;   // \\.\DISPLAY2
}
bool moveToMonitor(HWND h, HMONITOR to) {
    HMONITOR from = monitorOf(h);
    if (from == to) return true;
    if (IsHungAppWindow(h)) return false;
    if (Win* w = findWin(h)) w->moved = GetTickCount64();
    MONITORINFO a = {sizeof a}, b = {sizeof b};
    if (!GetMonitorInfoW(from, &a) || !GetMonitorInfoW(to, &b)) return false;
    WINDOWPLACEMENT wp = {sizeof wp};
    GetWindowPlacement(h, &wp);
    bool maxed = wp.showCmd == SW_SHOWMAXIMIZED ||
                 (wp.showCmd == SW_SHOWMINIMIZED && (wp.flags & WPF_RESTORETOMAXIMIZED));
    if (wp.showCmd == SW_SHOWMAXIMIZED || wp.showCmd == SW_SHOWMINIMIZED) ShowWindow(h, SW_SHOWNOACTIVATE);
    if (maxed && IsZoomed(h)) ShowWindow(h, SW_RESTORE);
    RECT r;
    GetWindowRect(h, &r);

    RECT n = placeOn(r, a.rcWork, b.rcWork, dpiOf(from), dpiOf(to), GetWindowLongPtrW(h, GWL_STYLE) & WS_THICKFRAME);
    BOOL ok = TRUE;
    // Twice: crossing to a screen with other scaling makes the app resize itself.
    for (int i = 0; i < 2; i++) ok = SetWindowPos(h, nullptr, n.left, n.top, n.right - n.left, n.bottom - n.top, SWP_NOZORDER | SWP_NOACTIVATE);
    if (maxed) ShowWindow(h, SW_MAXIMIZE);
    bool done = ok && MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) == to;
    logf(L"move %ls to other monitor: %ls (error %lu)", baseName(appOf(h).target).c_str(), done ? L"ok" : L"FAILED",
         ok ? 0 : GetLastError());
    return done;
}
