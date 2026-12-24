// The bars themselves: what is on them, mouse, menus, and their place on the screen.
#include "panel.h"
#include <dwmapi.h>
#include <commctrl.h>
#include <cmath>
#include <shellscalingapi.h>

using namespace Gdiplus;

// How the space for a bar is kept free of maximized windows.
enum class Space {
    InPlace,    // the bar sits exactly where Windows keeps space for its own taskbar
    AppBar,     // Windows has no taskbar on this monitor: ask for space as any docked program would
    Ours,       // the bar is somewhere else or has another size: we say what windows may use
};
struct Bar : BarView {
    HWND wnd = nullptr;
    HMONITOR mon = nullptr;
    std::wstring device, id;
    RECT monRc = {}, strip = {}, rc = {};   // strip: as long as the bar may get; rc: the bar
    bool primary = false, lowered = false, peeking = false, away = false;   // away: hidden until the mouse comes
    Space space_ = Space::InPlace;
    ULONGLONG leftAt = 0, cameAt = 0;    // since when the mouse is away from a bar that hides itself, or at its edge
    bool blocked = false;                // a window is where it wants to be
    bool clear = true;                   // no window is maximized there; see full()
    int gives = 0;       // how often its space was set, so as not to argue with Windows forever
    ULONGLONG gaveAt = 0;
    POINT downPt = {};
    SIZE cut = {};       // the size its rounded shape was made for
    bool dragging = false, tracking = false;
    // The picture
    BarCanvas canvas;
    double fxPause = 1e9;                // until what answers to the mouse needs another picture
    Scene scene;
    bool stale = true, resting = true;   // stale: something may have changed since the last picture; resting: nothing moved in it
    double drawn = 0, showed = 0;        // when the last picture was made, and the last one of what moves behind the buttons
    float out = 1, outTo = 1;            // 0 to 1, how far it has come out of the screen edge
    RECT placed = {};                    // the window
    BYTE strength = 0;                   // how strongly it was drawn last
};
static std::vector<std::unique_ptr<Bar>> g_bars;
static std::vector<std::wstring> g_needAppbar;  // monitors where Windows reserves no space for us
static std::map<std::wstring, RECT> g_given;    // monitors whose space for windows we have set
static HINSTANCE g_inst;
static HWND g_lastActive;
static std::map<HMONITOR, HWND> g_lastOn;       // the window in use on each monitor, or used last there
static ULONGLONG g_peekIdle;
static bool g_menuOpen;
static HMONITOR g_menuMon;
static const UINT WM_APPBAR = WM_APP + 1;
static std::map<std::wstring, bool> g_fullOn;   // monitors where a window is maximized
static bool g_asked, g_soon, g_dark;     // the next picture is on its way; without a pause; nobody can see the bars

Theme g_theme;
std::wstring popupFont() { return g_designs.all.font; }

static void themeMenus(bool light);
static void cutToShape(Bar& b, SIZE z);
static void loadTheme() {
    g_theme = themeOf(g_designs.all);
    themeMenus(g_theme.light);
}

// Menus follow the bar's colours. Windows has this for its own programs only, under a
// number instead of a name; without it the menus just stay light.
static void themeMenus(bool light) {
    static HMODULE ux = LoadLibraryExW(L"uxtheme.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    using SetMode = int(WINAPI*)(int);
    using Flush = void(WINAPI*)();
    static SetMode set = (SetMode)(void*)GetProcAddress(ux, MAKEINTRESOURCEA(135));
    static Flush flush = (Flush)(void*)GetProcAddress(ux, MAKEINTRESOURCEA(136));
    if (GetProcAddress(GetModuleHandleW(L"ntdll.dll"), "wine_get_version") || !set || !flush) return;
    set(light ? 3 : 2);
    flush();
}

static bool hasBar(HMONITOR m) {
    for (auto& b : g_bars) if (b->mon == m) return !b->d.none;
    return false;
}
static Bar* mainBar() {   // of the bars that can be seen
    Bar* first = nullptr;
    for (auto& b : g_bars) if (!b->d.none && (!first || b->primary)) first = b.get();
    return first;
}
static Bar* barOf(HWND h) {
    for (auto& b : g_bars) if (b->wnd == h) return b.get();
    return nullptr;
}
static Bar* barAt(POINT screen) {
    for (auto& b : g_bars) if (PtInRect(&b->rc, screen)) return b.get();
    return nullptr;
}

static POINT onBar(const Bar& b, POINT screen) { return {screen.x - b.rc.left, screen.y - b.rc.top}; }

// Beside a button, on the side of the desktop, and always inside the monitor.
POINT beside(const RECT& r, int edge, HMONITOR mon, SIZE z, int gap) {
    MONITORINFO mi = {sizeof mi};
    GetMonitorInfoW(mon, &mi);
    const RECT& m = mi.rcMonitor;
    POINT p = {(r.left + r.right - z.cx) / 2, (r.top + r.bottom - z.cy) / 2};
    if (edge == 0) p.y = r.top - z.cy - gap;
    if (edge == 1) p.y = r.bottom + gap;
    if (edge == 2) p.x = r.right + gap;
    if (edge == 3) p.x = r.left - z.cx - gap;
    p.x = max(m.left + 4, min(p.x, m.right - z.cx - 4));
    p.y = max(m.top + 4, min(p.y, m.bottom - z.cy - 4));
    return p;
}
// A button on the screen, stretched to the bar's own edges so pop-ups line up with the bar.
static RECT onScreen(const Bar& b, RECT r) {
    OffsetRect(&r, b.rc.left, b.rc.top);
    if (b.d.edge < 2) { r.top = b.rc.top; r.bottom = b.rc.bottom; }
    else { r.left = b.rc.left; r.right = b.rc.right; }
    return r;
}
// The same for one of its buttons, as large as it is under the mouse
static RECT buttonOnScreen(const Bar& b, size_t n) {
    RECT r = onScreen(b, b.items[n].rc);
    if (n >= b.acts.size() || (b.d.hoverStyle != 1 && b.d.hoverStyle != 4)) return r;
    const Act& a = b.acts[n];
    int along = b.d.fit ? (int)(a.push + (a.size - 1) * a.toLen / 2) : 0, more = headroom(b);
    if (b.side()) OffsetRect(&r, 0, along); else OffsetRect(&r, along, 0);
    if (b.d.edge == 0) r.top -= more;
    if (b.d.edge == 1) r.bottom += more;
    if (b.d.edge == 2) r.right += more;
    if (b.d.edge == 3) r.left -= more;
    return r;
}

// ---- what is on a bar ------------------------------------------------------
static ItemLook lookOf(const Item& it, int px) {
    ItemLook k;
    if (it.kind == Kind::Icon) {
        if (TrayIcon* t = findTray(it.hwnd, it.id)) k.icon = t->icon;
        return k;
    }
    if (it.kind == Kind::Pin) {
        k.icon = appIcon(it.app, px);
        k.count = storeBadge(it.app);
        k.starting = launchWaits(it.app, it.mon);
        return k;
    }
    Win* w = findWin(it.hwnd);
    if (!w) return k;
    k.icon = w->icon;
    // Windows' own picture of the app when the window's is too small for this design.
    if (!k.icon || (int)k.icon->GetWidth() * 5 < px * 4)
        if (BitmapPtr big = appIcon(w->app, px)) if (!k.icon || big->GetWidth() > k.icon->GetWidth()) k.icon = big;
    k.title = w->title;
    k.minimized = IsIconic(w->hwnd);
    k.active = std::find(it.all.begin(), it.all.end(), g_lastActive) != it.all.end();
    for (HWND h : it.all)   // one button can stand for several windows
        if (Win* o = findWin(h)) {
            k.flash |= o->flash;
            if (!k.badge) k.badge = o->badge;
            if (o->progressState && !k.progressState) { k.progressState = o->progressState; k.progress = o->progress; }
        }
    if (!k.badge) k.count = storeBadge(w->app);
    k.starting = launchWaits(w->app, it.mon);
    return k;
}

static Scene sceneOf(const Bar& b) {
    Scene s;
    if (!b.d.labelText) s.look = lookOf;
    else s.look = [](const Item& i, int px) {
        ItemLook k = lookOf(i, px);
        if (Win* w = i.kind == Kind::Window ? findWin(i.hwnd) : nullptr) k.title = appName(w->app);
        return k;
    };
    s.quick = quickStatus();
    s.fresh = notifyState().fresh;
    if (hasPart(b.d, Kind::Music)) s.media = mediaNow();
    if (hasPart(b.d, Kind::Load) || ownUses(b.d, L"{cpu") || ownUses(b.d, L"{memory")) s.load = loadNow();
    GetLocalTime(&s.now);
    for (auto& t : g_trayIcons) {
        if (t.hidden || !t.promoted) continue;
        Item i;
        i.kind = Kind::Icon;
        i.hwnd = t.hwnd;
        i.id = t.id;
        s.icons.push_back(i);
    }
    // Pinned apps keep their place; their open windows take over the spot.
    // Other windows follow, with windows of one app side by side.
    std::vector<HWND> used;
    bool more = &b == mainBar();   // the windows of monitors without a bar are on this one
    std::vector<std::wstring> never;
    std::wstring list = lower(b.d.hidden) + L";", one;
    for (wchar_t c : list) {
        if (c != L';' && c != L',') { if (c != L' ' || !one.empty()) one += c; continue; }
        while (!one.empty() && one.back() == L' ') one.pop_back();
        if (!one.empty()) never.push_back(one.find(L'.') == std::wstring::npos ? one + L".exe" : one);
        one.clear();
    }
    auto here = [&](const Win& w) {
        if (!never.empty() && std::find(never.begin(), never.end(), lower(baseName(w.app.target))) != never.end()) return false;
        return (b.d.allMonitors || w.mon == b.mon || (more && !hasBar(w.mon))) && std::find(used.begin(), used.end(), w.hwnd) == used.end();
    };
    auto addWindow = [&](const Win& w, bool join) {
        used.push_back(w.hwnd);
        if (join) {
            Item& i = s.apps.back();
            i.all.push_back(w.hwnd);
            Win* last = findWin(i.hwnd);
            if (last && w.used > last->used) i.hwnd = w.hwnd;
            return;
        }
        Item i;
        i.kind = Kind::Window;
        i.hwnd = w.hwnd;
        i.all = {w.hwnd};
        i.mon = b.mon;
        s.apps.push_back(i);
    };
    auto addWindowsOf = [&](const App& a, bool byPin) {
        bool join = !byPin && b.d.group;
        for (auto& w : g_windows)
            if (here(w) && (sameApp(a, w.app) || (!byPin && sameApp(w.app, a)))) {
                addWindow(w, join);
                join = b.d.group;
            }
    };
    for (auto& p : g_cfg.pinsFor(b.id)) {
        size_t n = s.apps.size();
        addWindowsOf(p, true);
        if (s.apps.size() == n) {
            Item i;
            i.kind = Kind::Pin;
            i.app = p;
            i.mon = b.mon;
            s.apps.push_back(i);
        }
        s.apps[n].slot = p.target + L"|" + p.aumid + L"|" + p.args;
    }
    std::vector<const Win*> rest;
    for (auto& w : g_windows) if (here(w)) rest.push_back(&w);
    if (b.d.sort == 1) std::reverse(rest.begin(), rest.end());
    if (b.d.sort == 2) std::stable_sort(rest.begin(), rest.end(), [](const Win* x, const Win* y) { return lower(baseName(x->app.target)) < lower(baseName(y->app.target)); });
    for (auto* w : rest) {
        if (!here(*w)) continue;   // it is behind the button of another one by now
        addWindow(*w, false);
        addWindowsOf(w->app, false);
    }
    if (b.d.labelsFor)
        for (auto& i : s.apps) if (i.kind == Kind::Window) i.wide = std::find(i.all.begin(), i.all.end(), g_lastActive) != i.all.end();
    return s;
}

static void layout(Bar& b) {
    b.scene = sceneOf(b);
    b.stale = false;
    if (b.down < 0) {   // what the mouse holds must not change its place in the list
        bool side = b.side();
        int room = side ? b.strip.bottom - b.strip.top : b.strip.right - b.strip.left;
        b.size = {b.strip.right - b.strip.left, b.strip.bottom - b.strip.top};
        layoutBar(b, b.scene, room);
        b.space = room;
        b.from = (room - (side ? b.size.cy : b.size.cx)) / 2;
        b.rc = b.strip;
        if (side) { b.rc.top += b.from; b.rc.bottom = b.rc.top + b.size.cy; }
        else { b.rc.left += b.from; b.rc.right = b.rc.left + b.size.cx; }
        if (b.primary)
            for (auto& i : b.items)
                if (TrayIcon* t = i.kind == Kind::Icon ? findTray(i.hwnd, i.id) : nullptr) {
                    t->screen = i.rc;
                    OffsetRect(&t->screen, b.rc.left, b.rc.top);
                }
        if (b.hot >= 0) {   // buttons can move away under a mouse that rests
            POINT p;
            GetCursorPos(&p);
            if (PtInRect(&b.rc, p)) b.hot = hitItem(b, {p.x - b.rc.left, p.y - b.rc.top});
        }
    }
    settleBar(b, b.scene);
}

// ---- pictures ----------------------------------------------------------------
// Between two pictures of buttons that move. On a monitor with 240 a second every second one is enough:
// nobody can tell, and it halves the work. At 200 and less this leaves out none.
double barsPace() {
    for (auto& b : g_bars) if (b->d.everyTick) return 0;
    return 0.0046;
}
static void wake() {   // the next picture as soon as possible
    if (g_asked && g_soon) return;
    static double last;
    double now = seconds();
    bool idle = now - last > 0.02;
    last = now;
    g_asked = g_soon = true;
    if (idle) PostMessageW(g_mainWnd, WM_FRAME, 0, 0);   // nothing moved yet: no need to wait for the monitor
    else frameNext(barsPace());
}
static void repaint(Bar& b) {
    b.stale = true;
    wake();
}
static void setHot(Bar& b, int n) {
    b.hot = n;
    wake();
}

static BYTE strengthOf(const Bar& b) {
    if (b.d.faint >= 100 || b.down >= 0 || previewMonitor() == b.mon || (g_menuOpen && g_menuMon == b.mon)) return 255;
    return (BYTE)std::lround(255 * (b.d.faint + (100 - b.d.faint) * b.near_) / 100);
}
static Took g_took, g_handed;   // whole pictures; the part of it that Windows takes to put them on the screen
// Hands the picture to Windows, or only the part of it that is new.
static void present(Bar& b, const RECT& dirty) {
    bool side = b.side();
    RECT bar = b.canvas.bar(), src = bar, seen;
    SIZE whole = b.canvas.size();
    if (side) { src.left = 0; src.right = whole.cx; } else { src.top = 0; src.bottom = whole.cy; }
    RECT all = {0, 0, whole.cx, whole.cy};
    IntersectRect(&src, &src, &all);
    // On its way in or out, the part beyond the screen edge is left out, so that it
    // cannot show up on a neighbouring monitor.
    float k = b.out * b.out * (3 - 2 * b.out);
    int travel = (int)std::lround((1 - k) * ((side ? b.size.cx : b.size.cy) + b.px(b.d.away)));
    POINT origin = {b.strip.left - (side ? bar.left : 0), b.strip.top - (side ? 0 : bar.top)};   // of the picture, on the screen
    RECT at = src;
    OffsetRect(&at, origin.x + (b.d.edge == 2 ? -travel : b.d.edge == 3 ? travel : 0), origin.y + (b.d.edge == 0 ? travel : b.d.edge == 1 ? -travel : 0));
    if (!IntersectRect(&seen, &at, &b.monRc)) return;
    POINT to = {seen.left, seen.top}, from = {src.left + seen.left - at.left, src.top + seen.top - at.top};
    SIZE z = {seen.right - seen.left, seen.bottom - seen.top};
    BLENDFUNCTION f = {AC_SRC_OVER, 0, strengthOf(b), AC_SRC_ALPHA};
    UPDATELAYEREDWINDOWINFO u = {sizeof u};
    u.pptDst = &to;
    u.psize = &z;
    u.hdcSrc = b.canvas.dc();
    u.pptSrc = &from;
    u.pblend = &f;
    u.dwFlags = ULW_ALPHA;
    RECT part = dirty, window = {0, 0, z.cx, z.cy};
    if (sameRect(seen, b.placed) && f.SourceConstantAlpha == b.strength) {
        OffsetRect(&part, -from.x, -from.y);
        if (!IntersectRect(&part, &part, &window)) return;
        u.prcDirty = &part;
    }
    b.strength = f.SourceConstantAlpha;
    double start = seconds();
    b.placed = UpdateLayeredWindowIndirect(b.wnd, &u) ? seen : RECT{};
    g_handed.add(seconds() - start);
    if (b.out >= 1) cutToShape(b, z);
}

static bool onBattery() {
    QuickStatus q = quickStatus();
    return q.battery >= 0 && !q.charging;
}
static bool somethingFull() {
    for (auto& b : g_bars) if (b->lowered) return true;
    return false;
}
// Something behind the buttons moves, and somebody can see it.
static bool mayMove(const Bar& b) { return !b.lowered && !b.away && !b.peeking && !g_dark && !(b.d.rest && onBattery()) && !(b.d.restFull && somethingFull()); }
static bool alive(const Bar& b) { return movesBehind(b.d) && mayMove(b); }

// Returns whether something still moves.
static bool due(const Bar& b, double now, double early = 0) {   // early: how much of the pause may be left out
    return alive(b) && now - b.showed >= showPause(b.d, b.stirred()) * (1 - early) - 0.002;
}
static bool frame(Bar& b, double now, bool together = false) {
    double start = seconds();
    if (b.stale) layout(b);
    double dt = b.resting ? 1 / 120.0 : min(0.05, now - b.drawn);
    b.drawn = now;
    bool moving = stepBar(b, dt);
    if (b.out != b.outTo) {
        float step = moves(b.d) ? (float)(dt / (b.outTo > b.out ? 0.17 : 0.2)) : 1;
        b.out = b.outTo > b.out ? min(b.outTo, b.out + step) : max(b.outTo, b.out - step);
        moving = true;
        b.gentle = false;
        if (b.out <= 0) {
            b.away = true;
            ShowWindow(b.wnd, SW_HIDE);
        }
    }
    b.resting = !moving;
    b.fxPause = 1e9;
    if (b.away) return false;
    if (b.fxLive || answers(b.d)) b.fxPause = stepEffects(b, mayMove(b));
    for (auto& a : b.acts) if (a.busy >= 0 && std::floor(a.busy * 4) != std::floor((a.busy - dt) * 4)) b.stale = true;   // is it still starting?
    bool show = due(b, now, together ? 0.4 : 0);
    if (show) b.showed = now;
    present(b, b.canvas.paint(b, b.scene, show));
    g_took.add(seconds() - start);
    return moving;
}
void barsFrame() {
    g_asked = g_soon = false;
    double now = seconds(), pause = 1e9;
    // Two bars that move show their pictures at the same moment, so that the PC wakes once for both.
    bool together = std::any_of(g_bars.begin(), g_bars.end(), [&](const std::unique_ptr<Bar>& b) { return due(*b, now); });
    for (size_t i = 0; i < g_bars.size(); i++) {
        Bar& b = *g_bars[i];
        if (frame(b, now, together)) pause = min(pause, b.gentle ? 1 / 62.0 - 0.002 : 0);
        else if (alive(b)) pause = min(pause, b.showed + showPause(b.d, b.stirred()) - 0.002 - now);
        pause = min(pause, b.fxPause);
    }
    if (pause > 1e8) return;
    g_asked = true;
    g_soon = pause <= 0;
    frameNext(g_soon ? barsPace() : pause);
}
void barsRest(bool on) {
    g_dark = on;
    statusRest(on);
    if (!on) wake();
}

bool barsHave(Kind k) {
    for (auto& b : g_bars) if (hasPart(b->d, k)) return true;
    return false;
}
bool barsShowSeconds() {
    for (auto& b : g_bars) if ((b->d.time && b->d.seconds && hasPart(b->d, Kind::Clock)) || ownUses(b->d, L":ss")) return true;
    return false;
}

bool barsShowLoad() {
    for (auto& b : g_bars) if (hasPart(b->d, Kind::Load) || ownUses(b->d, L"{cpu") || ownUses(b->d, L"{memory")) return true;
    return false;
}

void barsRepaint() {
    HWND fg = GetForegroundWindow();
    DWORD pid = 0;
    GetWindowThreadProcessId(fg, &pid);
    if (pid != GetCurrentProcessId()) {
        if (fg != g_lastActive) if (Win* w = findWin(fg)) w->used = GetTickCount64();
        bool other = fg != g_lastActive;
        g_lastActive = fg;
        if (fg && !findWin(fg)) {   // a dialog lights up the button of its main window
            HWND root = GetAncestor(fg, GA_ROOTOWNER);
            if (findWin(root)) g_lastActive = root;
        }
        if (other && !g_designs.all.appDesigns.empty()) PostMessageW(g_mainWnd, WM_TIMER, 3, 0);   // T_SYNC: a design can belong to that app
    }
    for (auto& b : g_bars) repaint(*b);
}

// ---- actions -------------------------------------------------------------
static bool isPinned(Bar& b, const App& a) {
    for (auto& p : g_cfg.pinsFor(b.id)) if (sameApp(p, a)) return true;
    return false;
}
static void pin(Bar& b, const App& a, size_t at = SIZE_MAX) {
    if (isPinned(b, a)) return;
    auto& v = g_cfg.pinsFor(b.id);
    v.insert(v.begin() + min(at, v.size()), a);
    g_cfg.save();
}
static void unpin(Bar& b, const App& a) {
    auto& v = g_cfg.pinsFor(b.id);
    v.erase(std::remove_if(v.begin(), v.end(), [&](const App& p) { return sameApp(p, a) || sameApp(a, p); }), v.end());
    g_cfg.save();
}
// Prefer the pin's own way of starting: it carries the right arguments.
static App startable(Bar& b, const App& a) {
    for (auto& p : g_cfg.pinsFor(b.id)) if (sameApp(p, a)) return p;
    return a;
}

// A way to reach anything that only the Windows taskbar has.
static void peek(bool on) {
    for (auto& b : g_bars) {
        if (b->primary && b->peeking != on) {
            b->peeking = on;
            ShowWindow(b->wnd, on || b->away ? SW_HIDE : SW_SHOWNA);
            wake();
        }
    }
    if (on) {
        g_peekIdle = GetTickCount64() + 5000;
        for (auto& t : windowsTaskbars())
            if (t.primary) SetWindowPos(t.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS);
    } else hideWindowsTaskbars();
}
static bool peeking() {
    for (auto& b : g_bars) if (b->peeking) return true;
    return false;
}

static Hover hoverOf(const Bar& b, const Item& it) {
    Hover v;
    v.window = it.all.empty() ? nullptr : it.all[0];
    v.windows = it.all;
    v.mon = b.mon;
    v.dpi = b.dpi;
    size_t n = &it - b.items.data();
    v.button = n < b.items.size() ? buttonOnScreen(b, n) : onScreen(b, it.rc);
    v.edge = b.d.edge;
    v.size = b.d.previewSize;
    v.delay = b.d.preview ? b.d.previewDelay : -1;
    return v;
}

// "Show desktop" for one monitor: minimizes its windows, and brings the same ones back the next time.
static void clearMonitor(Bar& b) {
    static std::map<std::wstring, std::vector<HWND>> gone;
    std::vector<HWND> now;
    for (auto& w : g_windows) if (w.mon == b.mon && !IsIconic(w.hwnd)) now.push_back(w.hwnd);
    auto& was = gone[b.id];
    if (now.empty()) {
        for (HWND h : was) if (IsWindow(h) && IsIconic(h) && monitorOf(h) == b.mon) ShowWindowAsync(h, SW_SHOWNOACTIVATE);
        was.clear();
        return;
    }
    for (HWND h : now) ShowWindowAsync(h, SW_SHOWMINNOACTIVE);
    was = now;
}
static void moveAll(Bar& b) {
    size_t at = 0;
    while (at < g_bars.size() && g_bars[at].get() != &b) at++;
    HMONITOR to = g_bars[(at + 1) % g_bars.size()]->mon;
    std::vector<HWND> v;
    for (auto& w : g_windows) if (w.mon == b.mon) v.push_back(w.hwnd);
    if (to != b.mon) for (HWND h : v) { launchForget(h); moveToMonitor(h, to); }
}
static void clickItem(Bar& b, const Item& it) {
    if (it.kind != Kind::Tray) trayPopupClose();
    if (it.kind != Kind::Quick && it.kind != Kind::Clock) panelClose();
    switch (it.kind) {
    case Kind::Start: openStart(b.mon); break;
    case Kind::Pin: launchApp(it.app, b.mon); break;
    case Kind::Search: openSearch(b.mon); break;
    case Kind::TaskView: pressWinKey(VK_TAB); break;
    case Kind::Widgets: pressWinKey('W'); break;
    case Kind::Window:
        if (it.all.size() > 1 && b.d.groupClick) {
            size_t at = std::find(it.all.begin(), it.all.end(), g_lastActive) - it.all.begin();
            HWND to = b.d.groupClick == 1 && at < it.all.size() ? it.all[(at + 1) % it.all.size()] : it.hwnd;   // it.hwnd is the one used last
            if (b.d.groupClick == 2 && to == g_lastActive && !IsIconic(to)) { if (!b.d.click) ShowWindowAsync(to, SW_MINIMIZE); }
            else { previewBlock(); activateWindow(to); }
        }
        else if (it.all.size() > 1) { if (!previewMonitor()) previewOpen(hoverOf(b, it)); }
        else if (IsWindow(it.hwnd)) {
            if (g_lastActive == it.hwnd && !IsIconic(it.hwnd)) { if (!b.d.click) ShowWindowAsync(it.hwnd, SW_MINIMIZE); }
            else activateWindow(it.hwnd);
        }
        break;
    case Kind::Tray: trayPopupToggle(b.mon, b.dpi, onScreen(b, it.rc), b.d.edge); break;
    case Kind::Quick:
        if (b.d.panel == 2 || (b.d.panel == 0 && !quickFits(b.mon))) panelToggle(kSoundPanel, b.mon, b.dpi, onScreen(b, it.rc), b.d.edge);
        else openQuick(b.mon);
        break;
    case Kind::Clock:
        // Windows shows its calendar and the notifications on the main monitor only.
        if (b.d.calendar == 2 || (b.d.calendar == 0 && b.mon != MonitorFromPoint({0, 0}, MONITOR_DEFAULTTOPRIMARY))) {
            panelToggle(kCalendarPanel, b.mon, b.dpi, onScreen(b, it.rc), b.d.edge);
            break;
        }
        [[fallthrough]];
    case Kind::Bell: panelClose(); notifySeen(); pressWinKey('N'); break;
    case Kind::Desktop: if (b.d.desktopOne) clearMonitor(b); else pressWinKey('D'); break;
    case Kind::Music: { MediaState m = mediaNow(); if (!m.id.empty()) mediaPress(m.id, (int)it.id - 1); break; }
    case Kind::Load: launchTaskManager(b.mon); break;
    case Kind::Own1: case Kind::Own2: case Kind::Own3: ownOpen(b.d.*ownPart(ownIndex(it.kind)).open, b.mon); break;
    default: break;
    }
}

static void nextWindow(Bar& b, int steps) {   // among the windows with a button on this bar, in their order
    std::vector<HWND> v;
    for (auto& i : b.items) if (i.kind == Kind::Window) for (HWND h : i.all) if (!IsIconic(h)) v.push_back(h);
    if (v.empty()) return;
    int n = (int)v.size(), at = (int)(std::find(v.begin(), v.end(), g_lastActive) - v.begin());
    if (at == n) at = steps > 0 ? -1 : 0;
    HWND h = v[((at + steps) % n + n) % n];
    if (h != g_lastActive) activateWindow(h);
}

static void emptyAction(Bar& b, int what) {   // kEmpty in design.cpp has their names
    switch (what) {
    case 1: pressWinKey('D'); break;
    case 2: launchTaskManager(b.mon); break;
    case 3: openDesigner(b.id); break;
    case 4: openDesigner(b.id, true); break;
    case 5: openStart(b.mon); break;
    case 6: LockWorkStation(); break;
    case 7: Sleep(300); PostMessageW(g_mainWnd, WM_SYSCOMMAND, SC_MONITORPOWER, 2); break;   // a hand on its way off the mouse would wake them
    case 9: moveAll(b); break;
    case 10: clearMonitor(b); break;
    case 11: {
        size_t at = 0;
        while (at < g_bars.size() && g_bars[at].get() != &b) at++;
        if (g_bars.size() < 2 || !findWin(g_lastActive)) break;
        for (size_t i = 0; i < g_bars.size(); i++) if (g_bars[i]->mon == MonitorFromWindow(g_lastActive, MONITOR_DEFAULTTONEAREST)) at = i;   // counted from where the window is
        launchForget(g_lastActive);
        moveToMonitor(g_lastActive, g_bars[(at + 1) % g_bars.size()]->mon);
        break;
    }
    case 8: keybd_event(VK_VOLUME_MUTE, 0, 0, 0); keybd_event(VK_VOLUME_MUTE, 0, KEYEVENTF_KEYUP, 0); break;
    }
}

static int Design::*const kKeys[] = {&Design::key1, &Design::key2, &Design::key3};
void barsOwnKey(int n) {
    int what = g_designs.all.*kKeys[n];
    if (g_bars.empty() || !what) return;
    Bar* b = nullptr;   // the bar beside the window in use
    HMONITOR mon = g_lastActive ? MonitorFromWindow(g_lastActive, MONITOR_DEFAULTTONEAREST) : nullptr;
    for (auto& o : g_bars) if (o->mon == mon || !b) b = o.get();
    if (what == 7) Sleep(700);   // letting go of the keys would wake the monitors
    for (int vk : {VK_SHIFT, VK_MENU, VK_CONTROL}) keybd_event((BYTE)vk, 0, KEYEVENTF_KEYUP, 0);   // they are still held, and would change what we press
    emptyAction(*b, what);
}
static void keysSync() {   // a key is taken from other programs only while it does something
    static bool have[3];
    for (int i = 0; i < 3 && g_mainWnd; i++) {
        bool want = g_designs.all.*kKeys[i] != 0;
        if (want == have[i]) continue;
        have[i] = want;
        if (!want) UnregisterHotKey(g_mainWnd, HOTKEY_OWN + i);
        else if (!RegisterHotKey(g_mainWnd, HOTKEY_OWN + i, MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, '1' + i)) logf(L"key %d is taken by another program: %lu", i + 1, GetLastError());
    }
}

static int popup(HMENU m, Bar& b, POINT at) {
    HWND prev = GetForegroundWindow();
    g_menuOpen = true;
    g_menuMon = b.mon;
    barsTipTick();
    SetForegroundWindow(g_mainWnd);   // so that clicking elsewhere closes the menu
    TPMPARAMS ex = {sizeof ex, b.rc};
    static const UINT side[] = {TPM_BOTTOMALIGN | TPM_VERTICAL, TPM_TOPALIGN | TPM_VERTICAL, TPM_LEFTALIGN | TPM_BOTTOMALIGN, TPM_RIGHTALIGN | TPM_BOTTOMALIGN};
    if (b.d.edge < 2) at.y = b.d.edge ? b.rc.bottom : b.rc.top;
    else at.x = b.d.edge == 2 ? b.rc.right : b.rc.left;
    int c = TrackPopupMenuEx(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | side[b.d.edge], at.x, at.y, g_mainWnd, &ex);
    PostMessageW(g_mainWnd, WM_NULL, 0, 0);
    g_menuOpen = false;
    if (GetForegroundWindow() == g_mainWnd && prev) SetForegroundWindow(prev);
    DestroyMenu(m);
    return c;
}

static std::wstring monitorName(const Bar& b) {
    std::wstring n = monitorLabel(b.mon);
    return tr(n.compare(0, 8, L"monitor ") ? L"Move to the %1" : L"Move to %1", n);
}

static void moveWindows(const Item& it, HMONITOR to) {
    for (HWND h : it.all) { launchForget(h); moveToMonitor(h, to); }
    activateWindow(it.hwnd);
}

void barsIconsChanged() {
    appChoicesLoad();
    rulesLoad();
    for (auto& w : g_windows) w.icon = nullptr;
    refreshWindows();
    barsRepaint();
}
static void chooseIcon(Bar& b, const App& app) {
    std::wstring p;
    if (!pickFile(b.wnd, false, kIcons, L"", p)) return;   // the bars can be rebuilt meanwhile
    if (setOwnIcon(app, p)) barsIconsChanged();
    else MessageBoxW(nullptr, tr(L"There is no picture in that file that Multi-bar can use."), APP_TITLE, MB_ICONINFORMATION | MB_TOPMOST);
}

static void menuFor(Bar& bar, Item it, POINT at) {
    previewBlock();
    trayPopupClose();
    panelClose();
    HWND self = bar.wnd;   // the bars can be rebuilt while a menu is open
    HMENU m = CreatePopupMenu();
    enum { New = 1, Pin_, Unpin_, Min_, Max_, Close_, Labels, Group, Centre, Hide, Search_, TaskView_, Widgets_, Bell_, Picture_, Plain_, Home, Auto, Icons, TaskMgr, Peek, Settings_, Design_, Options_, Exit_, Strict, Room = 50, Size_ = 80, Move = 100, Look = 200, Jump = 1000 };
    std::vector<NamedDesign> looks;
    std::vector<HMONITOR> mons;
    Win* w = it.kind == Kind::Window ? findWin(it.hwnd) : nullptr;
    App app = w ? w->app : it.app;
    if (it.kind == Kind::Start) {
        DestroyMenu(m);
        pressWinKey('X');
        return;
    }
    if (it.kind == Kind::Window && !w) { DestroyMenu(m); return; }
    bool many = it.all.size() > 1;
    std::vector<std::pair<std::wstring, std::wstring>> rooms;   // the monitors a rule can name
    auto home = [&] {
        std::wstring h = ruleOf(app).monitor;
        if (g_bars.size() > 1 || h == bar.id) AppendMenuW(m, h == bar.id ? MF_CHECKED : 0, Home, tr(L"Always open on this monitor"));
        AppRule r = ruleOf(app);
        HMENU how = CreatePopupMenu();
        auto option = [&](int id, bool on, const std::wstring& text) { AppendMenuW(how, on ? MF_CHECKED : 0, id, text.c_str()); };
        rooms = {{L"", tr(L"Anywhere")}};
        for (auto& o : g_bars) rooms.push_back({o->id, trOnMonitor(monitorLabel(o->mon))});
        rooms.push_back({L"main", tr(L"On the main monitor, whichever it is")});
        rooms.push_back({L"mouse", tr(L"On the monitor with the mouse")});
        rooms.push_back({L"last", tr(L"Where it was last")});
        for (size_t i = 0; i < rooms.size(); i++)
            if (g_bars.size() > 1 || !i || r.monitor == rooms[i].first) option(Room + (int)i, r.monitor == rooms[i].first, rooms[i].second);
        option(Strict, r.strict, tr(L"Also when I open it from another bar"));
        if (r.monitor.empty()) EnableMenuItem(how, Strict, MF_GRAYED);
        AppendMenuW(how, MF_SEPARATOR, 0, nullptr);
        std::wstring t = tr(appPlaces());
        for (int i = 0; i >= 0; i++) {
            size_t bar = t.find(L'|');
            option(Size_ + i, r.place == i, i ? t.substr(0, bar) : tr(L"As large as the app likes"));
            if (bar == std::wstring::npos) break;
            t = t.substr(bar + 1);
        }
        AppendMenuW(m, MF_POPUP, (UINT_PTR)how, tr(L"How it opens"));
    };
    if (w) {
        for (auto& o : g_bars)
            if (o.get() != &bar) {
                mons.push_back(o->mon);
                AppendMenuW(m, 0, Move + mons.size() - 1, g_bars.size() == 2 ? many ? tr(L"Move all to other monitor") : tr(L"Move to other monitor") : monitorName(*o).c_str());
            }
        home();
        if (GetMenuItemCount(m) > 0) AppendMenuW(m, MF_SEPARATOR, 0, nullptr);
        AppendMenuW(m, 0, New, tr(L"Open new window here"));
        AppendMenuW(m, 0, isPinned(bar, app) ? Unpin_ : Pin_, isPinned(bar, app) ? tr(L"Unpin from this taskbar") : tr(L"Pin to this taskbar"));
        AppendMenuW(m, 0, Picture_, tr(L"Choose another icon\x2026"));
        if (hasOwnIcon(app)) AppendMenuW(m, 0, Plain_, tr(L"Its own icon again"));
        AppendMenuW(m, MF_SEPARATOR, 0, nullptr);
        if (!many) {
            AppendMenuW(m, 0, Min_, IsIconic(w->hwnd) ? tr(L"Restore") : tr(L"Minimize"));
            AppendMenuW(m, 0, Max_, IsZoomed(w->hwnd) ? tr(L"Restore size") : tr(L"Maximize"));
        }
        AppendMenuW(m, 0, Close_, many ? tr(L"Close all windows") : tr(L"Close window"));
    } else if (it.kind == Kind::Pin) {
        AppendMenuW(m, 0, New, tr(L"Open %1", app.name).c_str());
        home();
        AppendMenuW(m, 0, Unpin_, tr(L"Unpin from this taskbar"));
        AppendMenuW(m, 0, Picture_, tr(L"Choose another icon\x2026"));
        if (hasOwnIcon(app)) AppendMenuW(m, 0, Plain_, tr(L"Its own icon again"));
    } else {
        const Design& d = bar.d;
        HMENU look = CreatePopupMenu();
        auto option = [&](int id, bool on, const wchar_t* text) { AppendMenuW(look, on ? MF_CHECKED : 0, id, text); };
        option(Labels, d.labels, tr(L"Show window titles"));
        option(Group, d.group, tr(L"One button per app"));
        option(Centre, appsCentred(d), tr(L"Centre the buttons"));
        option(Hide, d.autoHide, tr(L"Hide the bar until the mouse is at the edge"));
        AppendMenuW(look, MF_SEPARATOR, 0, nullptr);
        option(Search_, hasPart(d, Kind::Search), tr(L"Search button"));
        option(TaskView_, hasPart(d, Kind::TaskView), tr(L"Task view button"));
        option(Widgets_, hasPart(d, Kind::Widgets), tr(L"Widgets button"));
        option(Bell_, hasPart(d, Kind::Bell), tr(L"Notification bell"));
        AppendMenuW(m, 0, Options_, tr(APP_TITLE L" settings\x2026"));
        AppendMenuW(m, 0, Design_, tr(L"Design this bar\x2026"));
        HMENU list = CreatePopupMenu();
        looks = readyDesigns();
        auto own = savedDesigns();
        size_t ready = looks.size();
        looks.insert(looks.end(), own.begin(), own.end());
        for (size_t i = 0; i < looks.size() && i < 300; i++) {
            if (i == ready) AppendMenuW(list, MF_SEPARATOR, 0, nullptr);
            if (i < ready) looks[i].d = dressed(looks[i].d, d);   // one's own designs are complete
            std::wstring t;
            for (wchar_t ch : tr(looks[i].name)) { t += ch; if (ch == L'&') t += ch; }
            AppendMenuW(list, same(looks[i].d, d) ? MF_CHECKED : 0, Look + i, t.c_str());
        }
        AppendMenuW(m, MF_POPUP, (UINT_PTR)list, tr(L"Use another design"));
        AppendMenuW(m, MF_POPUP, (UINT_PTR)look, tr(L"Buttons and layout"));
        AppendMenuW(m, startsWithWindows() ? MF_CHECKED : 0, Auto, tr(L"Start with Windows"));
        AppendMenuW(m, MF_SEPARATOR, 0, nullptr);
        AppendMenuW(m, 0, TaskMgr, tr(L"Task Manager"));
        AppendMenuW(m, 0, Icons, tr(L"Choose which tray icons stay visible"));
        AppendMenuW(m, 0, Settings_, tr(L"Windows display settings"));
        AppendMenuW(m, 0, Peek, tr(L"Show Windows taskbar for a moment"));
        AppendMenuW(m, MF_SEPARATOR, 0, nullptr);
        AppendMenuW(m, 0, Exit_, tr(L"Exit " APP_TITLE L" %1 (brings the Windows taskbar back)", APP_VERSION).c_str());
    }
    HWND target = w ? w->hwnd : nullptr;
    std::vector<JumpItem> jump;
    if (it.kind == Kind::Window || it.kind == Kind::Pin) {
        jump = jumpList(startable(bar, app));
        if (jump.empty() && !app.aumid.empty()) jump = jumpList(app);
        int at = 0;   // above our own commands, as in Windows
        for (size_t i = 0; i < jump.size(); i++) {
            JumpItem& j = jump[i];
            if (j.kind == JumpItem::Header && at) InsertMenuW(m, at++, MF_BYPOSITION | MF_SEPARATOR, 0, nullptr);
            if (j.kind == JumpItem::Separator) { InsertMenuW(m, at++, MF_BYPOSITION | MF_SEPARATOR, 0, nullptr); continue; }
            std::wstring t;
            for (wchar_t ch : j.title.substr(0, 60)) { t += ch; if (ch == L'&') t += ch; }
            if (j.title.size() > 60) t += L"\x2026";
            InsertMenuW(m, at++, MF_BYPOSITION | (j.kind == JumpItem::Header ? MF_GRAYED : 0), Jump + i, t.c_str());
        }
        if (at) InsertMenuW(m, at, MF_BYPOSITION | MF_SEPARATOR, 0, nullptr);
    }
    int c = popup(m, bar, at);
    Bar* b = barOf(self);
    if (!c || !b) return;
    if (c >= Jump) {
        JumpItem& j = jump[c - Jump];
        App run = j.run, owner = startable(*b, app);
        std::wstring exe = lower(baseName(owner.target));
        // Open files with the app whose button it was, not whatever is the default.
        // Store apps and apps with a separate starter can only go through the default.
        if (j.document && !owner.target.empty() && owner.aumid.find(L'!') == std::wstring::npos && exe != L"update.exe" &&
            exe != L"applicationframehost.exe") {
            run = owner;
            run.args = L"\"" + j.run.target + L"\"";
        }
        launchApp(run, b->mon, &owner);
    } else if (c >= Move && c < Look) moveWindows(it, mons[c - Move]);
    else if ((c >= Room && c < Move) || c == Strict) {
        AppRule r = ruleOf(app);
        if (c == Strict) r.strict = !r.strict;
        else if (c >= Size_) r.place = c - Size_;
        else r.monitor = rooms[c - Room].first;
        setRule(app, r);
        return;
    }
    Design& d = g_designs.edit(b->id);
    Design was = d;
    auto part = [&](Kind k) { setPart(d, k, !hasPart(d, k)); };
    switch (c) {
    case New: launchApp(startable(*b, app), b->mon); break;
    case Pin_: pin(*b, app); break;
    case Unpin_: unpin(*b, app); break;
    case Min_: if (IsIconic(target)) activateWindow(target); else ShowWindowAsync(target, SW_MINIMIZE); break;
    case Max_: ShowWindowAsync(target, IsZoomed(target) ? SW_RESTORE : SW_MAXIMIZE); break;
    case Close_: for (HWND h : it.all) PostMessageW(h, WM_SYSCOMMAND, SC_CLOSE, 0); break;
    case Home: { AppRule r = ruleOf(app); r.monitor = r.monitor == b->id ? L"" : b->id; setRule(app, r); return; }
    case Picture_: chooseIcon(*b, app); return;
    case Plain_: setOwnIcon(app, L""); barsIconsChanged(); return;
    case Labels: d.labels = !d.labels; break;
    case Group: d.group = !d.group; break;
    case Centre: centreApps(d); break;
    case Search_: part(Kind::Search); break;
    case TaskView_: part(Kind::TaskView); break;
    case Widgets_: part(Kind::Widgets); break;
    case Bell_: part(Kind::Bell); break;
    case Hide: d.autoHide = !d.autoHide; break;
    case Options_: openDesigner(b->id, true); break;
    case Design_: openDesigner(b->id); break;
    case Auto: setStartsWithWindows(!startsWithWindows()); break;
    case TaskMgr: launchTaskManager(b->mon); break;
    case Icons: launchSettings(L"ms-settings:taskbar", b->mon); break;
    case Settings_: launchSettings(L"ms-settings:display", b->mon); break;
    case Peek: peek(true); break;
    case Exit_: requestExit(); return;
    default: if (c >= Look && c < Jump) { d = looks[c - Look].d; keepWhole(d, was); }
    }
    if (!same(d, was)) { g_designs.save(); barsDesignChanged(); return; }
    refreshWindows();
    barsRepaint();
}

// Dropping on the other bar moves (windows) or copies (pins); on the same bar it reorders.
static void drop(Bar& from, Item it, POINT screen) {
    Bar* to = barAt(screen);
    if (!to) return;
    if (to != &from) {
        if (it.kind == Kind::Window) moveWindows(it, to->mon);
        else pin(*to, it.app);
        return;
    }
    int n = hitItem(from, onBar(from, screen));
    if (n < 0) return;
    Item& over = from.items[n];
    Win* w = findWin(it.hwnd);
    Win* ow = findWin(over.hwnd);
    App a = w ? w->app : it.app, o = ow ? ow->app : over.app;
    if (!w && it.kind == Kind::Window) return;
    if (over.kind != Kind::Window && over.kind != Kind::Pin) return;
    auto shift = [](auto& v, size_t i, size_t j) {   // element i ends up at position j
        if (i < j) std::rotate(v.begin() + i, v.begin() + i + 1, v.begin() + j + 1);
        else std::rotate(v.begin() + j, v.begin() + i, v.begin() + i + 1);
    };
    auto& pins = g_cfg.pinsFor(from.id);
    auto find = [&](const App& x) {
        for (size_t i = 0; i < pins.size(); i++) if (sameApp(pins[i], x)) return (int)i;
        return -1;
    };
    int i = find(a), j = find(o);
    if (i >= 0 && j >= 0 && i != j) { shift(pins, i, j); g_cfg.save(); return; }
    if (!w || !ow || w == ow) return;
    if (!from.d.group) { shift(g_windows, w - &g_windows[0], ow - &g_windows[0]); return; }
    // The order of the buttons follows the first window of each app, so move all of them.
    bool right = it.rc.left < over.rc.left || it.rc.top < over.rc.top;
    auto inside = [](const Item& i, const Win& x) { return std::find(i.all.begin(), i.all.end(), x.hwnd) != i.all.end(); };
    std::vector<Win> moving, rest;
    for (auto& x : g_windows) (inside(it, x) ? moving : rest).push_back(x);
    size_t to_ = 0;
    for (size_t k = 0; k < rest.size(); k++)
        if (inside(over, rest[k])) { to_ = k + (right ? 1 : 0); if (!right) break; }
    rest.insert(rest.begin() + to_, moving.begin(), moving.end());
    g_windows = rest;
}

// Windows key + number: the n-th app on the bar, as on the Windows taskbar.
void barsNumber(int n, bool newWindow, HMONITOR mon) {
    Bar* b = nullptr;
    for (auto& o : g_bars) if (o->mon == mon || !b) b = o.get();
    if (!b) return;
    refreshWindows();
    layout(*b);
    App last;
    bool any = false;
    Item found;
    std::vector<HWND> windows;
    for (auto& it : b->items) {
        Win* w = it.kind == Kind::Window ? findWin(it.hwnd) : nullptr;
        if (!w && it.kind != Kind::Pin) continue;
        App a = w ? w->app : it.app;
        if (!any || !(sameApp(last, a) || sameApp(a, last))) n--;   // windows of one app count once
        any = true;
        last = a;
        if (n < 0) break;
        if (n == 0) { found = it; windows.insert(windows.end(), it.all.begin(), it.all.end()); }
    }
    previewClose();
    if (found.kind == Kind::Pin) { launchApp(found.app, b->mon); return; }
    if (windows.empty()) return;
    Win* w = findWin(windows[0]);
    if (newWindow) { if (w) launchApp(startable(*b, w->app), b->mon); return; }
    HWND fg = GetForegroundWindow(), next = windows[0];
    auto at = std::find(windows.begin(), windows.end(), fg);
    if (at != windows.end()) {
        if (windows.size() == 1) { ShowWindowAsync(fg, SW_MINIMIZE); return; }
        next = at + 1 == windows.end() ? windows[0] : at[1];   // pressed again: on to the next window
    } else {
        for (HWND h : windows) if (findWin(h) && findWin(next) && findWin(h)->used > findWin(next)->used) next = h;
    }
    activateWindow(next);
}

// ---- window procedure ----------------------------------------------------
static std::wstring longDate() {
    wchar_t d[96] = L"";
    GetDateFormatEx(dateLocale(), DATE_LONGDATE, nullptr, nullptr, d, 96, nullptr);
    return d;
}
static std::wstring tipText(Bar& b) {
    if (b.hot < 0 || b.hot >= (int)b.items.size() || b.dragging || !b.d.tips) return L"";
    Item& it = b.items[b.hot];
    switch (it.kind) {
    case Kind::Start: return tr(L"Start");
    case Kind::Search: return tr(L"Search");
    case Kind::TaskView: return tr(L"Task view");
    case Kind::Widgets: return tr(L"Widgets");
    case Kind::Bell: {
        int n = notifyState().fresh;
        return n ? trCount(n, L"%1 new notification|%1 new notifications") : tr(L"Notifications");
    }
    case Kind::Pin: return it.app.name;
    case Kind::Window: {   // usually has a preview instead
        Win* w = b.d.preview ? nullptr : findWin(it.hwnd);
        return !w ? L"" : it.all.size() > 1 ? trCount((int)it.all.size(), L"%1 window|%1 windows") : w->title;
    }
    case Kind::Tray: return tr(L"Show hidden tray icons");
    case Kind::Icon: return trayTip(it.hwnd, it.id);
    case Kind::Quick: return quickText(quickStatus());
    case Kind::Clock: return longDate();
    case Kind::Desktop: return tr(L"Show desktop");
    case Kind::Music: return tr(it.id == 0 ? L"Previous" : it.id == 1 ? (mediaNow().playing ? L"Pause" : L"Play") : L"Next");
    case Kind::Own1: case Kind::Own2: case Kind::Own3: {
        const std::wstring& open = b.d.*ownPart(ownIndex(it.kind)).open;
        return open.empty() ? L"" : tr(L"Open %1", open.find(L"://") == std::wstring::npos && open[0] != L'"' ? baseName(open) : open);
    }
    case Kind::Load: { LoadState l = loadNow(); return tr(L"Processor %1%, memory %2%", std::to_wstring(l.cpu), std::to_wstring(l.memory)); }
    default: return L"";
    }
}

// The preview and the name of what is under the mouse, exactly when they are due
static void CALLBACK hoverDue(HWND h, UINT, UINT_PTR id, DWORD) {
    KillTimer(h, id);
    previewTick();
    barsTipTick();
}
void barsHoverTick() {
    static const UINT_PTR kPreview = 71, kTip = 72;
    if (barsHover().window) mediaWanted();   // its preview may have buttons for the player
    int open = previewMonitor() ? 60 : 0;   // from one button to the next, without a flash of those in between
    if (!open) previewTick();
    barsTipTick();
    int delay = open ? open : barsHover().window ? barsHover().delay : -1;
    if (delay >= 0) SetTimer(g_mainWnd, kPreview, max(10, delay + 1), hoverDue); else KillTimer(g_mainWnd, kPreview);
    SetTimer(g_mainWnd, kTip, 401, hoverDue);
}

static unsigned g_tipCount;   // the tray pop-up and dragging use the same text box
void showTip(const RECT& over, UINT dpi, const std::wstring& text, int edge) {
    g_tipCount++;
    static HWND tip;
    static HFONT font;
    static UINT fontDpi;
    static std::wstring keep;
    if (!tip) tip = CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, TOOLTIPS_CLASSW, nullptr,
                                    WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX, 0, 0, 0, 0, g_mainWnd, nullptr, g_inst, nullptr);
    TOOLINFOW ti = {};
    ti.cbSize = sizeof ti;
    ti.uFlags = TTF_TRACK | TTF_ABSOLUTE;
    ti.hwnd = g_mainWnd;
    SendMessageW(tip, TTM_TRACKACTIVATE, FALSE, (LPARAM)&ti);
    SendMessageW(tip, TTM_DELTOOLW, 0, (LPARAM)&ti);
    if (text.empty()) return;
    if (dpi != fontDpi) {
        HFONT old = font;
        font = CreateFontW(-MulDiv(12, dpi, 96), 0, 0, 0, FW_NORMAL, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, popupFont().c_str());
        SendMessageW(tip, WM_SETFONT, (WPARAM)font, FALSE);
        if (old) DeleteObject(old);
        fontDpi = dpi;
    }
    keep = text;
    ti.lpszText = &keep[0];
    SendMessageW(tip, TTM_ADDTOOLW, 0, (LPARAM)&ti);
    SendMessageW(tip, TTM_SETMAXTIPWIDTH, 0, MulDiv(400, dpi, 96));
    // Shown first and then placed by its real size, which depends on the text and scaling.
    SendMessageW(tip, TTM_TRACKPOSITION, 0, MAKELPARAM(over.left, over.top));
    SendMessageW(tip, TTM_TRACKACTIVATE, TRUE, (LPARAM)&ti);
    RECT r;
    GetWindowRect(tip, &r);
    POINT p = beside(over, edge, MonitorFromRect(&over, MONITOR_DEFAULTTONEAREST), {r.right - r.left, r.bottom - r.top}, MulDiv(6, dpi, 96));
    SetWindowPos(tip, HWND_TOPMOST, p.x, p.y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
}

// Names appear after the mouse has rested for a moment.
void barsTipTick() {
    static HWND wnd;
    static int item = -1;
    static ULONGLONG since;
    static bool shown;
    static unsigned count;
    HWND w = nullptr;
    int n = -1;
    POINT at;
    GetCursorPos(&at);
    for (auto& b : g_bars)
        if (b->hot >= 0 && b->down < 0 && !PtInRect(&b->rc, at)) {   // the "mouse left" message can get lost after a drag
            mouseOn(*b, {}, false);
            setHot(*b, -1);
            b->tracking = false;
        }
    for (auto& b : g_bars)
        if (b->hot >= 0 && b->down < 0 && !g_menuOpen && panelMonitor() != b->mon && trayPopupMonitor() != b->mon) { w = b->wnd; n = b->hot; }
    if (w != wnd || n != item) {
        if (shown && count == g_tipCount) showTip({}, 96, L"");   // unless it shows something else by now
        shown = false;
        wnd = w;
        item = n;
        since = GetTickCount64();
    } else if (w && !shown && GetTickCount64() - since >= 400) {
        Bar* b = barOf(w);
        if (!b || n >= (int)b->items.size()) return;
        std::wstring t = tipText(*b);
        if (t.empty()) return;
        showTip(buttonOnScreen(*b, n), b->dpi, t, b->d.edge);
        shown = true;
        count = g_tipCount;
    }
}

// Mouse on a tray icon belongs to the program that owns the icon.
static bool iconMouse(Bar& b, POINT p, UINT msg) {
    int n = hitItem(b, p);
    if (n < 0 || b.dragging || b.items[n].kind != Kind::Icon) return false;
    trayMouse(b.items[n].hwnd, b.items[n].id, msg);
    return true;
}

Hover barsHover() {
    Hover v;
    for (auto& b : g_bars)
        if (b->hot >= 0 && b->hot < (int)b->items.size() && b->down < 0 && b->items[b->hot].kind == Kind::Window)
            v = hoverOf(*b, b->items[b->hot]);
    return v;
}

static void cancelDrag(Bar& b) {
    b.down = b.carriedOver = -1;
    b.dragging = false;
    repaint(b);
    for (auto& o : g_bars)
        if (o->dropTarget) { o->dropTarget = false; repaint(*o); }
}

// ---- things dragged in from other programs --------------------------------
// An app is pinned, a file opens with the app it is dropped on. Resting on a button brings
// its window to the front, so that you can go on and drop the file inside.
static const UINT WM_DROPPED = WM_APP + 4;
static bool opensFiles(const App& a) {
    std::wstring e = lower(baseName(a.target));
    return isStoreApp(a) || (!a.target.empty() && e != L"update.exe" && e != L"applicationframehost.exe");
}
static App appUnder(Bar& b, int n) {
    if (n < 0) return App();
    Win* w = b.items[n].kind == Kind::Window ? findWin(b.items[n].hwnd) : nullptr;
    return w ? w->app : b.items[n].kind == Kind::Pin ? b.items[n].app : App();
}
struct Dropped { Item on; Dragged what; };
struct BarDrops : DropSite {
    HWND tipBar = nullptr;
    int tipItem = -1;
    ULONGLONG since = 0;
    bool raised = false;
    DWORD over(HWND h, POINT s, const Dragged& d) override {
        Bar* b = barOf(h);
        if (!b) return 0;
        s = onBar(*b, s);
        int n = hitItem(*b, s);
        App a = appUnder(*b, n);
        bool open = !d.isApp && !d.files.empty() && opensFiles(a);
        if (h != tipBar || n != tipItem) {
            tipBar = h;
            tipItem = n;
            since = GetTickCount64();
            raised = false;
            b->over = n >= 0 && (b->items[n].kind == Kind::Window || b->items[n].kind == Kind::Pin) ? n : -1;
            RECT r = onScreen(*b, n >= 0 ? b->items[n].rc : RECT{s.x, s.y, s.x, s.y});
            std::wstring name = a.name;
            for (auto& p : g_cfg.pinsFor(b->id)) if (sameApp(p, a)) name = p.name;
            showTip(r, b->dpi, d.isApp ? std::wstring(tr(isPinned(*b, d.app) ? L"Already on this taskbar" : L"Pin to this taskbar"))
                               : open ? tr(L"Open with %1", name) : L"", b->d.edge);
            setHot(*b, b->hot);
        } else if (!raised && !d.isApp && n >= 0 && b->items[n].kind == Kind::Window && GetTickCount64() - since > 700) {
            raised = true;
            activateWindow(b->items[n].hwnd);
        }
        return d.isApp ? !isPinned(*b, d.app) : open;
    }
    void leave(HWND h) override {
        tipBar = nullptr;
        showTip({}, 96, L"");
        if (Bar* b = barOf(h)) { b->over = -1; setHot(*b, b->hot); }
    }
    // Done after the drag has ended, so the other program does not have to wait for us.
    void drop(HWND h, POINT s, const Dragged& d) override {
        Bar* b = barOf(h);
        if (!b) return;
        int n = hitItem(*b, onBar(*b, s));
        auto* x = new Dropped{n < 0 ? Item() : b->items[n], d};
        if (!PostMessageW(h, WM_DROPPED, 0, (LPARAM)x)) delete x;
    }
};
static BarDrops g_drops;

static void dropped(Bar& b, const Dropped& x) {
    Win* w = x.on.kind == Kind::Window ? findWin(x.on.hwnd) : nullptr;
    App a = w ? w->app : x.on.app;
    if (x.what.isApp) {
        auto& pins = g_cfg.pinsFor(b.id);
        size_t at = 0;
        while (at < pins.size() && !((w || x.on.kind == Kind::Pin) && sameApp(pins[at], a))) at++;
        pin(b, x.what.app, at);
        logf(L"pinned by dropping: %ls", x.what.app.name.c_str());
        return;
    }
    if (!opensFiles(a)) return;
    logf(L"open %u dropped file(s) with %ls", (unsigned)x.what.files.size(), baseName(a.target).c_str());
    if (isStoreApp(a)) { launchApp(a, b.mon, &a, &x.what.files); return; }
    App run = a;
    run.args.clear();
    for (auto& f : x.what.files) run.args += (run.args.empty() ? L"\"" : L" \"") + f + L"\"";
    launchApp(run, b.mon, &a);
}

// ---- hiding until the mouse is at the edge ---------------------------------
static void slide(Bar& b, bool in) {
    b.outTo = in ? 1.0f : 0.0f;
    if (in && b.away) {
        b.away = false;
        b.placed = {};
        SetWindowPos(b.wnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        b.stale = true;
        frame(b, seconds());
        ShowWindow(b.wnd, SW_SHOWNA);
    }
    wake();
}
bool barsHide() {
    for (auto& b : g_bars) if (b->d.autoHide && !b->d.none) return true;
    return false;
}
// Looks where the windows are: some bars hide from them, others are opaque beside a maximized one.
void barsWindows() {
    bool other = false;
    for (auto& b : g_bars) {
        if (!b->d.hideWhen && !b->d.solid) continue;
        bool blocked = false, full = false;
        for (auto& w : g_windows) {
            RECT r, both;
            if (w.mon != b->mon || IsIconic(w.hwnd) || !GetWindowRect(w.hwnd, &r)) continue;
            bool most = IsZoomed(w.hwnd);
            full |= most;
            blocked |= most || (b->d.hideWhen == 1 && IntersectRect(&both, &r, &b->strip));
        }
        b->blocked = b->d.hideWhen == 2 ? full : blocked;
        g_fullOn[b->id] = full;
        other |= b->d.solid && b->clear == full;
        b->clear = !full;
    }
    if (other) barsSync();
}
void barsAutoHide() {
    if (peeking()) return;
    POINT p;
    GetCursorPos(&p);
    HMONITOR start = startMenuMonitor();
    ULONGLONG now = GetTickCount64();
    for (auto& b : g_bars) {
        if (!b->d.autoHide || b->d.none) continue;
        bool busy = b->down >= 0 || b->mon == start || (g_menuOpen && g_menuMon == b->mon) || previewMonitor() == b->mon ||
                    trayPopupMonitor() == b->mon || panelMonitor() == b->mon;
        if (b->d.hideWhen && !b->blocked) busy = true;                  // nothing is in its way
        for (auto& w : g_windows) busy |= w.flash && w.mon == b->mon;   // an app asks for attention
        if (b->lowered && b->mon != start) busy = false;                // but not over a full-screen app
        RECT edge = b->monRc;
        if (b->d.edge == 0) edge.top = edge.bottom - 2;
        if (b->d.edge == 1) edge.bottom = edge.top + 2;
        if (b->d.edge == 2) edge.right = edge.left + 2;
        if (b->d.edge == 3) edge.left = edge.right - 2;
        RECT whole;   // with the gap between a floating bar and the edge
        UnionRect(&whole, &b->strip, &edge);
        bool near_ = PtInRect(b->outTo < 1 ? &edge : &whole, p) && !b->lowered;
        if (!near_) b->cameAt = 0;
        else if (!busy && b->outTo < 1 && b->d.showDelay) {
            if (!b->cameAt) b->cameAt = now;
            if (now - b->cameAt < (ULONGLONG)b->d.showDelay) continue;
        }
        if (busy || near_) {
            b->leftAt = 0;
            if (b->outTo < 1) slide(*b, true);
        } else if (b->outTo > 0) {
            if (!b->leftAt) b->leftAt = now;
            else if (now - b->leftAt >= (ULONGLONG)b->d.hideDelay) slide(*b, false);
        }
    }
}

static LRESULT CALLBACK barProc(HWND h, UINT msg, WPARAM wp, LPARAM lp) {
    Bar* b = barOf(h);
    if (!b) return DefWindowProcW(h, msg, wp, lp);
    POINT p = {GET_X_LPARAM(lp), GET_Y_LPARAM(lp)};
    RECT c;
    GetClientRect(h, &c);
    bool within = PtInRect(&c, p);   // with a wheel message it means nothing
    if (msg >= WM_MOUSEFIRST && msg <= WM_MOUSELAST) {   // the window can be larger than the bar: icons may reach over its edge
        if (msg != WM_MOUSEWHEEL && msg != WM_MOUSEHWHEEL) ClientToScreen(h, &p);
        p = onBar(*b, p);
    }
    switch (msg) {
    case WM_MOUSEACTIVATE: return MA_NOACTIVATE;
    case WM_MOUSEMOVE: {
        if (!b->tracking) {
            paceCheck();
            TRACKMOUSEEVENT t = {sizeof t, TME_LEAVE, h, 0};
            b->tracking = TrackMouseEvent(&t);
        }
        if (b->down >= 0 && !b->dragging && (abs(p.x - b->downPt.x) > b->px(8) || abs(p.y - b->downPt.y) > b->px(8))) {
            Kind k = b->items[b->down].kind;
            if (!b->d.lock && (k == Kind::Window || k == Kind::Pin)) { b->dragging = true; b->carriedOver = b->down; previewClose(); }
        }
        if (b->dragging) {
            POINT s = {p.x + b->rc.left, p.y + b->rc.top};
            Bar* over = barAt(s);
            int n = over == b ? hitItem(*b, p) : -1;
            b->carried = (float)(b->from + (b->side() ? p.y : p.x));
            b->carriedOver = n >= 0 && (b->items[n].kind == Kind::Window || b->items[n].kind == Kind::Pin) ? n : b->down;
            wake();
            SetCursor(LoadCursorW(nullptr, over ? IDC_HAND : IDC_NO));
            for (auto& o : g_bars) {
                bool t = o.get() == over && over != b;
                if (o->dropTarget != t) { o->dropTarget = t; repaint(*o); }
            }
        }
        bool calm = !b->stirred();
        int n = mouseOn(*b, p, within);
        if (calm && alive(*b) && b->stirred()) wake();   // it asked for its next picture while more time between them was enough
        if ((b->d.follow && (!b->fxLive || b->fxWait > 0.02)) || b->d.hoverStyle >= 4 || (b->d.faint < 100 && b->near_ < 1)) wake();   // follows the mouse, not only from button to button
        if (n >= 0) iconMouse(*b, p, msg);
        if (n != b->hot) {
            for (int k : {b->hot, n})
                if (k >= 0 && k < (int)b->items.size() && b->items[k].kind == Kind::Icon) trayHover(b->items[k].hwnd, b->items[k].id, k == n);
            setHot(*b, n);
            barsHoverTick();
        }
        return 0;
    }
    case WM_MOUSELEAVE:
        b->tracking = false;
        if (b->hot >= 0 && b->hot < (int)b->items.size() && b->items[b->hot].kind == Kind::Icon)
            trayHover(b->items[b->hot].hwnd, b->items[b->hot].id, false);
        mouseOn(*b, p, false);
        setHot(*b, -1);
        barsHoverTick();
        return 0;
    case WM_RBUTTONDOWN: case WM_MBUTTONDOWN: iconMouse(*b, p, msg); return 0;
    case WM_LBUTTONDOWN:
        b->down = hitItem(*b, p);
        if (b->down < 0 || b->items[b->down].all.size() < 2) previewBlock();   // several windows: the preview is the answer
        if (b->down >= 0 && b->items[b->down].kind == Kind::Icon) { b->down = -1; iconMouse(*b, p, msg); return 0; }
        if (b->down < 0) {   // empty space
            static DWORD last;
            static POINT where;
            DWORD now = GetMessageTime();
            bool second = now - last <= GetDoubleClickTime() && abs(p.x - where.x) <= b->px(4) && abs(p.y - where.y) <= b->px(4);
            last = second ? 0 : now;
            where = p;
            if (second) emptyAction(*b, b->d.twice);
        }
        if (b->down < 0 || b->d.clickButtons) { clickOn(*b, p); wake(); }
        b->downPt = p;
        b->dragging = false;
        if (b->down >= 0) {
            SetCapture(h);
            Act& a = b->acts[b->down];
            a.press = max(a.press, 0.6f);   // also a quick click can be seen
            a.tap = 0;
            int along = b->from + (b->side() ? p.y : p.x);
            a.tapAt = b->side() ? POINT{p.x, along} : POINT{along, p.y};
            wake();
        }
        return 0;
    case WM_LBUTTONUP: {
        if (b->down < 0) { iconMouse(*b, p, msg); return 0; }
        Item it = b->items[b->down];
        bool drag = b->dragging, same = within && hitItem(*b, p) == b->down;
        cancelDrag(*b);
        ReleaseCapture();
        if (drag) drop(*b, it, {p.x + b->rc.left, p.y + b->rc.top});
        else if (same) clickItem(*b, it);
        refreshWindows();
        barsRepaint();
        return 0;
    }
    case WM_CAPTURECHANGED:
        if ((HWND)lp != h && b->down >= 0) cancelDrag(*b);
        return 0;
    case WM_MBUTTONUP: {   // another window of the same app, unless the design says otherwise
        int n = hitItem(*b, p);
        if (n < 0) { emptyAction(*b, b->d.emptyMiddle); return 0; }
        if (iconMouse(*b, p, msg)) return 0;
        Item it = b->items[n];
        if (it.kind == Kind::Window && b->d.middle == 3) ShowWindowAsync(it.hwnd, SW_MINIMIZE);
        if (it.kind == Kind::Window && b->d.middle == 4) {
            size_t at = 0;
            while (at < g_bars.size() && g_bars[at].get() != b) at++;
            moveWindows(it, g_bars[(at + 1) % g_bars.size()]->mon);
        }
        if (it.kind == Kind::Window && b->d.middle == 1) PostMessageW(it.hwnd, WM_SYSCOMMAND, SC_CLOSE, 0);
        if (b->d.middle) return 0;
        if (it.kind == Kind::Pin) launchApp(it.app, b->mon);
        else if (Win* w = it.kind == Kind::Window ? findWin(it.hwnd) : nullptr) launchApp(startable(*b, w->app), b->mon);
        return 0;
    }
    case WM_RBUTTONUP: {
        if (iconMouse(*b, p, msg)) return 0;
        int n = hitItem(*b, p);
        Item it = n < 0 ? Item() : b->items[n];
        menuFor(*b, it, {p.x + b->rc.left, p.y + b->rc.top});
        return 0;
    }
    case WM_MOUSEWHEEL: {   // the volume over the sound icon, as in Windows; elsewhere what the design says
        static int rest = 0;
        int n = hitItem(*b, p);
        bool volume = b->d.wheel == 1 || (n >= 0 && b->items[n].kind == Kind::Quick);
        if (!volume && b->d.wheel < 2) return 0;
        rest += GET_WHEEL_DELTA_WPARAM(wp);
        if (!volume && b->d.wheel == 3) {   // up shows the window under the mouse, down minimizes it
            if (rest / WHEEL_DELTA && n >= 0 && b->items[n].kind == Kind::Window) {
                HWND w = b->items[n].hwnd;
                if (rest > 0) { if (g_lastActive != w || IsIconic(w)) activateWindow(w); } else if (!IsIconic(w)) ShowWindowAsync(w, SW_MINIMIZE);
            }
            rest %= WHEEL_DELTA;
            return 0;
        }
        if (rest / WHEEL_DELTA) { if (volume) turnVolume(rest / WHEEL_DELTA * (b->d.volumeStep == 2 ? 5 : b->d.volumeStep + 1)); else nextWindow(*b, -rest / WHEEL_DELTA); }
        rest %= WHEEL_DELTA;
        return 0;
    }
    case WM_DROPPED: {
        std::unique_ptr<Dropped> x((Dropped*)lp);
        dropped(*b, *x);
        refreshWindows();
        barsRepaint();
        return 0;
    }
    case WM_APPBAR:
        if (wp == ABN_POSCHANGED) SetTimer(g_mainWnd, 3, 500, nullptr);
        return 0;
    }
    return DefWindowProcW(h, msg, wp, lp);
}

// ---- creating bars -------------------------------------------------------
struct Spec {
    HMONITOR mon;
    std::wstring device, id;
    RECT monRc, strip;
    UINT dpi;
    bool primary;
    Space space;
    Design d;
};

// The program whose window is in use on that monitor, for designs of single apps.
static std::wstring exeOn(HMONITOR m) {
    if (g_designs.all.appDesigns.empty()) return L"";
    if (g_lastOn.size() > 20) g_lastOn.clear();
    if (findWin(g_lastActive)) g_lastOn[MonitorFromWindow(g_lastActive, MONITOR_DEFAULTTONEAREST)] = g_lastActive;
    auto it = g_lastOn.find(m);
    Win* w = it == g_lastOn.end() ? nullptr : findWin(it->second);
    return !w || IsIconic(w->hwnd) || MonitorFromWindow(w->hwnd, MONITOR_DEFAULTTONEAREST) != m ? L"" : lower(baseName(w->app.target));
}
static std::vector<Spec> wanted() {
    std::vector<Spec> v;
    EnumDisplayMonitors(nullptr, nullptr, [](HMONITOR m, HDC, LPRECT, LPARAM p) -> BOOL {
        MONITORINFOEXW mi;
        mi.cbSize = sizeof mi;
        if (!GetMonitorInfoW(m, &mi)) return TRUE;
        std::wstring id = stableId(mi.szDevice);
        ((std::vector<Spec>*)p)->push_back({m, mi.szDevice, id, mi.rcMonitor, {}, dpiOf(m), !!(mi.dwFlags & MONITORINFOF_PRIMARY),
                                            Space::AppBar, g_designs.now(id, exeOn(m))});
        Design& d = ((std::vector<Spec>*)p)->back().d;
        if (d.solid && d.opacity < 100 && g_fullOn[id]) d.opacity = blurs(d) ? 99 : 100;   // without blur Windows would have to make another window
        return TRUE;
    }, (LPARAM)&v);
    bool any = false;
    for (auto& s : v) any |= !s.d.none;
    for (auto& s : v) {   // one bar has to stay
        if (!any && s.primary) s.d.none = 0;
        if (s.d.none) s.d.autoHide = 1;   // for everything else it is a bar that hides itself and never comes out
    }
    auto bars = windowsTaskbars();
    bool autoHide = windowsTaskbarAutoHides();
    for (auto& s : v) {
        const RECT& m = s.monRc;
        int thick = MulDiv(s.d.height, s.dpi, 96), gap = MulDiv(s.d.away, s.dpi, 96);
        bool forced = std::find(g_needAppbar.begin(), g_needAppbar.end(), s.device) != g_needAppbar.end();
        bool theirs = false, fits = false;
        for (auto& t : bars) {
            int high = t.rc.bottom - t.rc.top;
            if (t.mon != s.mon || autoHide || t.rc.bottom != m.bottom || t.rc.left != m.left || t.rc.right != m.right ||
                high >= (m.bottom - m.top) / 3 || high < 24) continue;
            theirs = true;   // Windows keeps space for its own taskbar at the bottom: sit exactly there if it fits
            if (abs(high - thick) <= 2) { thick = high; fits = s.d.edge == 0 && !gap && !s.d.autoHide && s.d.reserve; }
        }
        s.strip = m;
        if (s.d.edge == 0) { s.strip.bottom -= gap; s.strip.top = s.strip.bottom - thick; }
        if (s.d.edge == 1) { s.strip.top += gap; s.strip.bottom = s.strip.top + thick; }
        if (s.d.edge == 2) { s.strip.left += gap; s.strip.right = s.strip.left + thick; }
        if (s.d.edge == 3) { s.strip.right -= gap; s.strip.left = s.strip.right - thick; }
        if (theirs && !(forced && fits)) s.space = fits ? Space::InPlace : Space::Ours;
        else if (s.d.autoHide || !s.d.reserve) s.space = Space::Ours;
    }
    return v;
}

static void reserve(Bar& b) {
    static const UINT edges[] = {ABE_BOTTOM, ABE_TOP, ABE_LEFT, ABE_RIGHT};
    APPBARDATA d = {sizeof d};
    d.hWnd = b.wnd;
    d.uCallbackMessage = WM_APPBAR;
    SHAppBarMessage(ABM_NEW, &d);
    d.uEdge = edges[b.d.edge];
    RECT want = b.strip;   // up to the very edge, whatever Explorer suggests
    int gap = b.px(b.d.away);
    if (b.d.edge == 0) { want.top -= gap; want.bottom = b.monRc.bottom; }
    if (b.d.edge == 1) { want.bottom += gap; want.top = b.monRc.top; }
    if (b.d.edge == 2) { want.right += gap; want.left = b.monRc.left; }
    if (b.d.edge == 3) { want.left -= gap; want.right = b.monRc.right; }
    d.rc = want;
    SHAppBarMessage(ABM_QUERYPOS, &d);
    d.rc = want;
    SHAppBarMessage(ABM_SETPOS, &d);
}

// Blur has no official switch for windows like this one. If Windows ever drops it, the
// bar is simply see-through.
static void blurBehind(Bar& b) {
    if (!blurs(b.d)) return;
    struct Policy { int state, flags; DWORD colour; int animation; } p = {4 /* acrylic */, 0, 0x01000000, 0};
    struct Data { int what; void* data; SIZE_T size; } a = {19 /* accent policy */, &p, sizeof p};
    using Fn = BOOL(WINAPI*)(HWND, Data*);
    static Fn set = (Fn)(void*)GetProcAddress(GetModuleHandleW(L"user32.dll"), "SetWindowCompositionAttribute");
    if (set) set(b.wnd, &a);
    // Windows rounds blurred windows only a little, and draws a line around them. So the
    // window is cut to the shape of the design instead.
    DWORD square = 1 /* DWMWCP_DONOTROUND */, none = 0xFFFFFFFE /* DWMWA_COLOR_NONE */;
    DwmSetWindowAttribute(b.wnd, 33 /* DWMWA_WINDOW_CORNER_PREFERENCE */, &square, sizeof square);
    DwmSetWindowAttribute(b.wnd, 34 /* DWMWA_BORDER_COLOR */, &none, sizeof none);
}
static void cutToShape(Bar& b, SIZE z) {
    if (!b.d.corner || !blurs(b.d) || (z.cx == b.cut.cx && z.cy == b.cut.cy)) return;
    b.cut = z;
    int d = min(b.px(b.d.corner) * 2, (int)min(z.cx, z.cy));
    SetWindowRgn(b.wnd, CreateRoundRectRgn(0, 0, z.cx + 1, z.cy + 1, d, d), FALSE);
}

static void create(const Spec& s) {
    auto b = std::make_unique<Bar>();
    Bar* p = b.get();
    p->mon = s.mon;
    p->device = s.device;
    p->id = s.id;
    p->monRc = s.monRc;
    p->strip = p->rc = s.strip;
    p->dpi = s.dpi;
    p->primary = s.primary;
    p->space_ = s.space;
    p->d = s.d;
    p->theme = themeOf(s.d);
    g_bars.push_back(std::move(b));
    p->wnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED, L"MultiBar.Bar", APP_NAME, WS_POPUP,
                             s.strip.left, s.strip.top, s.strip.right - s.strip.left, s.strip.bottom - s.strip.top, nullptr, nullptr, g_inst, nullptr);
    if (s.space == Space::AppBar) reserve(*p);
    acceptDrops(p->wnd, &g_drops);
    blurBehind(*p);
    if (s.d.none) { p->out = p->outTo = 0; p->away = true; }
    else {
        p->out = moves(p->d) ? 0.05f : 1;   // it slides in
        frame(*p, seconds());
        ShowWindow(p->wnd, SW_SHOWNA);
        wake();
    }
    static const wchar_t* how[] = {L"in place of the Windows taskbar", L"own space", L"space set by us"};
    logf(L"bar on %ls: %ld,%ld-%ld,%ld dpi %u%ls (%ls%ls)", s.device.c_str(), p->rc.left, p->rc.top, p->rc.right, p->rc.bottom, s.dpi,
         s.primary ? L" main" : L"", how[(int)s.space], s.d.none ? L", not shown" : s.d.autoHide ? L", hides itself" : L"");
}

void barsDestroy() {
    if (g_took.n) logf(L"bar pictures: %d, %.2f ms each, longest %.1f (picture %d); of that Windows: %d, %.2f ms each", g_took.n, g_took.each(), g_took.most * 1000, g_took.which, g_handed.n, g_handed.each());
    g_took = g_handed = Took();
    previewClose();
    trayPopupClose();
    panelClose();
    auto old = std::move(g_bars);
    g_bars.clear();
    for (auto& b : old) {
        if (b->space_ == Space::AppBar) {
            APPBARDATA d = {sizeof d};
            d.hWnd = b->wnd;
            SHAppBarMessage(ABM_REMOVE, &d);
        }
        refuseDrops(b->wnd);
        DestroyWindow(b->wnd);
    }
}

static bool onlyOpacity(const Design& a, Design b) { bool both = blurs(a) && blurs(b); b.opacity = a.opacity; return both && same(a, b); }
void barsSync() {
    keysSync();
    auto v = wanted();
    bool still = v.size() == g_bars.size();
    for (size_t i = 0; still && i < v.size(); i++) {
        Bar& b = *g_bars[i];
        still = b.mon == v[i].mon && b.device == v[i].device && b.dpi == v[i].dpi && b.primary == v[i].primary &&
               b.space_ == v[i].space && sameRect(b.monRc, v[i].monRc) && sameRect(b.strip, v[i].strip) && same(b.d, v[i].d);
    }
    if (still || v.empty()) return;
    // Only another design or another place on the same monitors: the windows stay, and everything moves over.
    bool keep = v.size() == g_bars.size();
    for (size_t i = 0; keep && i < v.size(); i++) {
        Bar& b = *g_bars[i];
        keep = b.mon == v[i].mon && b.device == v[i].device && b.dpi == v[i].dpi && b.primary == v[i].primary && (b.space_ == v[i].space || (b.space_ != Space::AppBar && v[i].space != Space::AppBar)) &&
               sameRect(b.monRc, v[i].monRc) && ((!blurs(b.d) && !blurs(v[i].d)) || onlyOpacity(b.d, v[i].d)) && b.d.edge == v[i].d.edge && b.d.autoHide == v[i].d.autoHide && b.d.none == v[i].d.none && b.down < 0;
    }
    if (keep) {
        for (size_t i = 0; i < v.size(); i++) {
            Bar& b = *g_bars[i];
            bool moved = !sameRect(b.strip, v[i].strip) || b.d.away != v[i].d.away;
            b.strip = v[i].strip;
            b.space_ = v[i].space;
            b.d = v[i].d;
            b.theme = themeOf(b.d);
            b.gives = 0;
            if (moved && b.space_ == Space::AppBar) reserve(b);
            repaint(b);
        }
        logf(L"another design");
        return;
    }
    barsDestroy();
    refreshWindows();
    for (auto& s : v) create(s);
    if (!peeking()) hideWindowsTaskbars();
    barsRepaint();
}
void barsDesignChanged() {
    languageLoad();
    g_designs.load();
    loadTheme();
    barsSync();
    barsRepaint();
}
void openDesigner(const std::wstring& monitor, bool settings) {
    wchar_t exe[MAX_PATH];
    GetModuleFileNameW(nullptr, exe, MAX_PATH);
    std::wstring args = (settings ? L"--settings \"" : L"--design \"") + monitor + L"\"";
    ShellExecuteW(nullptr, nullptr, exe, args.c_str(), nullptr, SW_SHOWNORMAL);
}
void barsRebuild() {
    loadTheme();
    g_needAppbar.clear();
    barsDestroy();
    barsSync();
}

// A video or game that fills a monitor must cover that monitor's bar, and only that one.
// On which bars' monitors the front window fills the screen. One look at all windows does for all bars.
static void barsBelow(HMONITOR start) {
    struct Look { Bar* b; bool full, done; };
    struct Ctx { std::vector<Look> all; size_t left; } c;
    for (auto& b : g_bars) if (b->mon != start) c.all.push_back({b.get(), false, false});   // the bar comes back while Start is open over a game
    c.left = c.all.size();
    if (c.left) EnumWindows([](HWND h, LPARAM p) -> BOOL {   // front to back
        Ctx& c = *(Ctx*)p;
        if (!IsWindowVisible(h)) return TRUE;
        RECT r;
        GetWindowRect(h, &r);
        HMONITOR mon = nullptr;
        int app = -1;   // not known yet
        for (auto& l : c.all) {
            if (l.done) continue;
            const RECT& m = l.b->monRc;
            // "Show desktop" does not minimize every game: it puts the desktop in front of it.
            RECT both;
            if (IntersectRect(&both, &r, &m) && sameRect(both, m)) {
                std::wstring k = className(h);
                if ((k == L"Progman" || k == L"WorkerW") && !isCloaked(h)) { l.done = true; c.left--; continue; }
            }
            if (app < 0) app = !IsIconic(h) && (mon = MonitorFromWindow(h, MONITOR_DEFAULTTONULL)) && isAppWindow(h, false);
            if (!app || mon != l.b->mon) continue;
            l.full = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
            // Beside a bar that hides itself, an ordinary maximized window is just as large.
            if (IsZoomed(h) && GetWindowLongPtrW(h, GWL_STYLE) & WS_THICKFRAME) l.full = false;
            l.done = true;   // only the front window counts
            c.left--;
        }
        return c.left > 0;
    }, (LPARAM)&c);
    for (auto& b : g_bars) {
        bool full = std::any_of(c.all.begin(), c.all.end(), [&](const Look& l) { return l.b == b.get() && l.full; });
        if (full == b->lowered) continue;
        b->lowered = full;
        wake();   // what moves behind the buttons may go on
        logf(L"the bar on the %ls %ls", monitorLabel(b->mon, true).c_str(), full ? L"makes room for a full screen" : L"is back in front");
        SetWindowPos(b->wnd, full ? HWND_BOTTOM : HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}
void barsFullscreen() { barsBelow(startMenuMonitor()); }

// What windows may use when the bar is not where Windows keeps space. Space that other
// docked programs took stays theirs.
static void keepSpace(Bar& b, const RECT& now) {
    RECT want = b.monRc;
    auto last = g_given.find(b.device);
    LONG RECT::*sides[] = {&RECT::left, &RECT::top, &RECT::right};
    for (auto s : sides) if (last == g_given.end() || now.*s != last->second.*s) want.*s = now.*s;
    if (b.d.reserve && !b.d.autoHide) {
        int gap = b.px(b.d.away);
        if (b.d.edge == 0) want.bottom = b.strip.top - gap;
        if (b.d.edge == 1) want.top = max(want.top, b.strip.bottom + gap);
        if (b.d.edge == 2) want.left = max(want.left, b.strip.right + gap);
        if (b.d.edge == 3) want.right = min(want.right, b.strip.left - gap);
    }
    ULONGLONG t = GetTickCount64();
    if (sameRect(want, now) || (b.gives >= 5 && t - b.gaveAt < 30000)) return;
    b.gives++;
    b.gaveAt = t;
    g_given[b.device] = want;
    setWorkArea(want);
}

void barsTick() {
    if (peeking()) {
        POINT p;
        GetCursorPos(&p);
        ULONGLONG now = GetTickCount64();
        for (auto& b : g_bars)
            if (b->peeking && p.y >= b->rc.top - b->px(300) && PtInRect(&b->monRc, p)) g_peekIdle = now + 3000;
        if (now > g_peekIdle) peek(false);
    } else hideWindowsTaskbars();

    barsFullscreen();
    static int misses = 0;
    bool miss = false;
    for (auto& b : g_bars) {
        MONITORINFO mi = {sizeof mi};
        GetMonitorInfoW(b->mon, &mi);
        if (b->space_ == Space::Ours) keepSpace(*b, mi.rcWork);
        else if (g_given.count(b->device)) {   // back to the usual place: so is the space
            g_given.erase(b->device);
            RECT r = b->monRc;
            r.bottom = b->strip.top;
            if (b->space_ == Space::InPlace) setWorkArea(r);
        } else if (b->space_ == Space::InPlace && mi.rcWork.bottom > b->strip.top) {
            // Hiding the Windows taskbar should leave its space reserved. If not, reserve our own.
            miss = true;
            if (misses >= 3) g_needAppbar.push_back(b->device);
        }
    }
    misses = miss ? misses + 1 : 0;
}

void barsInit(HINSTANCE inst) {
    g_inst = inst;
    WNDCLASSW wc = {};
    wc.lpfnWndProc = barProc;
    wc.hInstance = inst;
    wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    wc.lpszClassName = L"MultiBar.Bar";
    RegisterClassW(&wc);
    loadTheme();
}

void barsReport() {
    std::wstring t;
    wchar_t l[200];
    auto place = [&](const RECT& r) { _snwprintf(l, 200, L"%ld\t%ld\t%ld\t%ld", r.left, r.top, r.right, r.bottom); t += l; };
    for (auto& b : g_bars) {
        if (b->stale) layout(*b);
        t += L"bar\t";
        place(b->rc);
        t += L"\t" + std::to_wstring(b->dpi) + (b->away ? L"\taway\n" : L"\tshown\n");
        for (auto& i : b->items) {
            Win* w = i.kind == Kind::Window ? findWin(i.hwnd) : nullptr;
            RECT r = i.rc;
            OffsetRect(&r, b->rc.left, b->rc.top);
            t += L"item\t";
            place(r);
            t += L"\t" + std::to_wstring((int)i.kind) + L"\t" + baseName(w ? w->app.target : i.app.target) + L"\t" + std::to_wstring(i.all.size()) + L"\n";
        }
    }
    writeText(dataDir() + L"\\report.txt", t);
}
