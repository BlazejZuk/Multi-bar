//! Port of src/bar.cpp, lines 1 to 847: what is on the bars, their pictures, actions and menus.
// The bars themselves: what is on them, mouse, menus, and their place on the screen.
use super::*;
use crate::common::*;
use windows::core::{s, w as wide, PCSTR};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount64};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, RegisterHotKey, UnregisterHotKey, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VK_DOWN, VK_CONTROL, VK_MENU, VK_SHIFT, VK_TAB, VK_VOLUME_MUTE};

pub static g_theme: G<Theme> = G::new(Theme::new());
pub fn popupFont() -> WString { g_designs.get().all.font.clone() }

fn offset(r: &mut RECT, dx: i32, dy: i32) { r.left += dx; r.right += dx; r.top += dy; r.bottom += dy; } // OffsetRect

pub(super) fn loadTheme() {
    g_theme.set(themeOf(&g_designs.get().all));
    themeMenus(g_theme.v().light);
}

// Menus follow the bar's colours. Windows has this for its own programs only, under a
// number instead of a name; without it the menus just stay light.
fn themeMenus(light: bool) {
    type SetMode = unsafe extern "system" fn(i32) -> i32;
    type Flush = unsafe extern "system" fn();
    static found: L<(Option<SetMode>, Option<Flush>)> = L::new(|| unsafe {
        let ux = LoadLibraryExW(wide!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).unwrap_or_default();
        (std::mem::transmute(GetProcAddress(ux, PCSTR(135 as *const u8))), std::mem::transmute(GetProcAddress(ux, PCSTR(136 as *const u8))))
    });
    let (set, flush) = *found.get();
    unsafe {
        if GetProcAddress(GetModuleHandleW(wide!("ntdll.dll")).unwrap_or_default(), s!("wine_get_version")).is_some() { return; }
        let (Some(set), Some(flush)) = (set, flush) else { return };
        set(if light { 3 } else { 2 });
        flush();
    }
}

fn hasBar(m: HMONITOR) -> bool {
    bars().iter().find(|b| b.get().mon == m).is_some_and(|b| b.get().d.none == 0)
}
fn mainBar() -> HWND { // of the bars that can be seen; null: there is none
    let mut first = HWND::default();
    for b in bars() { let b = b.get(); if b.d.none == 0 && (first.0.is_null() || b.primary) { first = b.wnd; } }
    first
}
pub(super) fn barOf(h: HWND) -> Option<BarRef> { bars().into_iter().find(|b| b.wnd() == h) }
pub(super) fn barAt(screen: POINT) -> Option<BarRef> { bars().into_iter().find(|b| ptIn(&b.get().rc, screen)) }

pub(super) fn onBar(b: &Bar, screen: POINT) -> POINT { pt(screen.x - b.rc.left, screen.y - b.rc.top) }

// Beside a button, on the side of the desktop, and always inside the monitor.
pub fn beside(r: &RECT, edge: i32, mon: HMONITOR, z: SIZE, gap: i32) -> POINT {
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { let _ = GetMonitorInfoW(mon, &mut mi); }
    let m = mi.rcMonitor;
    let mut p = pt((r.left + r.right - z.cx) / 2, (r.top + r.bottom - z.cy) / 2);
    if edge == 0 { p.y = r.top - z.cy - gap; }
    if edge == 1 { p.y = r.bottom + gap; }
    if edge == 2 { p.x = r.right + gap; }
    if edge == 3 { p.x = r.left - z.cx - gap; }
    p.x = max(m.left + 4, min(p.x, m.right - z.cx - 4));
    p.y = max(m.top + 4, min(p.y, m.bottom - z.cy - 4));
    p
}
// A button on the screen, stretched to the bar's own edges so pop-ups line up with the bar.
pub(super) fn onScreen(b: &Bar, r: RECT) -> RECT {
    let mut r = r;
    offset(&mut r, b.rc.left, b.rc.top);
    if b.d.edge < 2 { r.top = b.rc.top; r.bottom = b.rc.bottom; }
    else { r.left = b.rc.left; r.right = b.rc.right; }
    r
}
// The same for one of its buttons, as large as it is under the mouse
pub(super) fn buttonOnScreen(b: &Bar, n: usize) -> RECT {
    let mut r = onScreen(b, b.items[n].rc);
    if n >= b.acts.len() || (b.d.hoverStyle != 1 && b.d.hoverStyle != 4) { return r; }
    let a = &b.acts[n];
    let along = if b.d.fit != 0 { (a.push + (a.size - 1.0) * a.toLen / 2.0) as i32 } else { 0 };
    let more = headroom(b);
    if b.side() { offset(&mut r, 0, along); } else { offset(&mut r, along, 0); }
    if b.d.edge == 0 { r.top -= more; }
    if b.d.edge == 1 { r.bottom += more; }
    if b.d.edge == 2 { r.right += more; }
    if b.d.edge == 3 { r.left -= more; }
    r
}

// ---- what is on a bar ------------------------------------------------------
fn lookOf(it: &Item, px: i32) -> ItemLook {
    let mut k = ItemLook::default();
    if it.kind == Kind::Icon {
        if let Some(t) = findTray(it.hwnd, it.id) { k.icon = t.icon.clone(); }
        return k;
    }
    if it.kind == Kind::Pin {
        k.icon = appIcon(&it.app, px);
        k.count = storeBadge(&it.app);
        k.starting = launchWaits(&it.app, it.mon);
        return k;
    }
    let Some(w) = findWin(it.hwnd) else { return k };
    k.icon = w.icon.clone();
    // Windows' own picture of the app when the window's is too small for this design. For a web app always the one that its pin has.
    if let Some(b) = webAppIcon(&w.app, px) { k.icon = Some(b); }
    else if k.icon.is_none() || (k.icon.as_ref().is_some_and(|i| i.GetWidth() * 5 < px * 4) && !isBrowsersApp(&w.app)) {
        if let Some(big) = appIcon(&w.app, px) { if k.icon.as_ref().map_or(true, |i| big.GetWidth() > i.GetWidth()) { k.icon = Some(big); } }
    }
    k.title = w.title.clone();
    k.minimized = unsafe { IsIconic(w.hwnd) }.as_bool();
    k.active = it.all.contains(&g_lastActive.v());
    for &h in &it.all { // one button can stand for several windows
        if let Some(o) = findWin(h) {
            k.flash |= o.flash;
            if k.badge.is_none() { k.badge = o.badge.clone(); }
            if o.progressState != 0 && k.progressState == 0 { k.progressState = o.progressState; k.progress = o.progress; }
        }
    }
    if k.badge.is_none() { k.count = storeBadge(&w.app); }
    k.starting = launchWaits(&w.app, it.mon);
    k
}

fn sceneOf(b: &Bar) -> Scene {
    let mut s = Scene::default();
    if b.d.labelText == 0 { s.look = Some(Rc::new(lookOf)); }
    else {
        s.look = Some(Rc::new(|i: &Item, px: i32| {
            let mut k = lookOf(i, px);
            if let Some(w) = if i.kind == Kind::Window { findWin(i.hwnd) } else { None } { k.title = appName(&w.app); }
            k
        }));
    }
    s.quick = quickStatus();
    s.fresh = notifyState().fresh;
    if hasPart(&b.d, Kind::Music) { s.media = mediaNow(); }
    if hasPart(&b.d, Kind::Load) || ownUses(&b.d, "{cpu") || ownUses(&b.d, "{memory") { s.load = loadNow(); }
    s.now = unsafe { GetLocalTime() };
    for t in g_trayIcons.all() {
        if t.hidden || !t.promoted { continue; }
        let mut i = Item::new();
        i.kind = Kind::Icon;
        i.hwnd = t.hwnd;
        i.id = t.id;
        s.icons.push(i);
    }
    let windows = g_windows.all();
    // Pinned apps keep their place; their open windows take over the spot.
    // Between them are the apps that somebody put there. Other windows follow, with windows of one app side by side.
    let mut used: Vec<HWND> = Vec::new();
    let more = b.wnd == mainBar(); // the windows of monitors without a bar are on this one
    let mut never: Vec<WString> = Vec::new();
    let list = lower(&b.d.hidden) + ";";
    let mut one = WString::new();
    for &c in list.iter() {
        if c != b';' as u16 && c != b',' as u16 { if c != b' ' as u16 || !one.empty() { one.push(c); } continue; }
        while !one.empty() && one.back() == b' ' as u16 { one.pop_back(); }
        if !one.empty() { never.push(if one.findc('.', 0) == NPOS { &one + ".exe" } else { one.clone() }); }
        one.clear();
    }
    let here = |used: &[HWND], w: &Win| -> bool {
        if !never.is_empty() && never.contains(&lower(baseName(&w.app.target))) { return false; }
        (b.d.allMonitors != 0 || w.mon == b.mon || (more && !hasBar(w.mon))) && !used.contains(&w.hwnd)
    };
    let addWindow = |s: &mut Scene, used: &mut Vec<HWND>, w: &Win, join: bool| {
        used.push(w.hwnd);
        if join {
            let i = s.apps.last_mut().unwrap();
            i.all.push(w.hwnd);
            if let Some(last) = findWin(i.hwnd) { if w.used > last.used { i.hwnd = w.hwnd; } }
            return;
        }
        let mut i = Item::new();
        i.kind = Kind::Window;
        i.hwnd = w.hwnd;
        i.all = vec![w.hwnd];
        i.mon = b.mon;
        s.apps.push(i);
    };
    let mut cfg = g_cfg.get();
    let row = cfg.barFor(&b.id).row();
    let ofPin = |a: &App| row.iter().any(|(p, pinned)| *pinned && sameApp(p, a));
    let addWindowsOf = |s: &mut Scene, used: &mut Vec<HWND>, a: &App, byPin: bool, placed: bool| {
        let mut join = !byPin && b.d.group != 0;
        for w in &windows {
            if here(used, w) && !(placed && ofPin(&w.app)) && (sameApp(a, &w.app) || (!byPin && sameApp(&w.app, a))) {
                addWindow(s, used, w, join);
                join = b.d.group != 0;
            }
        }
    };
    for &(p, pinned) in &row {
        let n = s.apps.len();
        addWindowsOf(&mut s, &mut used, p, true, !pinned);
        if !pinned { continue; } // while it is closed, only its place is known
        if s.apps.len() == n {
            let mut i = Item::new();
            i.kind = Kind::Pin;
            i.app = p.clone();
            i.mon = b.mon;
            s.apps.push(i);
        }
        s.apps[n].slot = &p.target + "|" + &p.aumid + "|" + &p.args;
    }
    let mut rest: Vec<&Win> = Vec::new();
    for w in &windows { if here(&used, w) { rest.push(w); } }
    if b.d.sort == 1 { rest.reverse(); }
    if b.d.sort == 2 { rest.sort_by(|x, y| lower(baseName(&x.app.target)).cmp(&lower(baseName(&y.app.target)))); }
    for w in rest {
        if !here(&used, w) { continue; } // it is behind the button of another one by now
        addWindow(&mut s, &mut used, w, false);
        addWindowsOf(&mut s, &mut used, &w.app, false, false);
    }
    if b.d.labelsFor != 0 {
        for i in s.apps.iter_mut() { if i.kind == Kind::Window { i.wide = i.all.contains(&g_lastActive.v()); } }
    }
    s
}

pub(super) fn layout(bar: &BarRef) {
    let s = sceneOf(&bar.get()); // it asks for the other bars as well
    let mut lent = bar.get();
    let b = &mut *lent;
    let held = b.items.get(max(0, b.key) as usize).filter(|_| b.key >= 0).map(keyOf);
    b.scene = s;
    b.stale = false;
    if b.down < 0 { // what the mouse holds must not change its place in the list
        let side = b.side();
        let room = if side { b.strip.bottom - b.strip.top } else { b.strip.right - b.strip.left };
        b.v.size = sz(b.strip.right - b.strip.left, b.strip.bottom - b.strip.top);
        layoutBar(&mut b.v, &b.scene, room);
        if let Some(held) = &held { keysKeep(&mut b.v, held); }
        b.v.space = room;
        b.v.from = (room - if side { b.v.size.cy } else { b.v.size.cx }) / 2;
        b.rc = b.strip;
        if side { b.rc.top += b.v.from; b.rc.bottom = b.rc.top + b.v.size.cy; }
        else { b.rc.left += b.v.from; b.rc.right = b.rc.left + b.v.size.cx; }
        if b.primary {
            for i in b.v.items.iter() {
                if i.kind == Kind::Icon {
                    let mut screen = i.rc;
                    offset(&mut screen, b.rc.left, b.rc.top);
                    trayPlaced(i.hwnd, i.id, screen);
                }
            }
        }
        if b.hot >= 0 { // buttons can move away under a mouse that rests
            let mut p = POINT::default();
            unsafe { let _ = GetCursorPos(&mut p); }
            if ptIn(&b.rc, p) { b.v.hot = hitItem(&b.v, pt(p.x - b.rc.left, p.y - b.rc.top)); }
        }
    }
    settleBar(&mut b.v, &b.scene);
}

// ---- pictures ----------------------------------------------------------------
// Between two pictures of buttons that move. On a monitor with 240 a second every second one is enough:
// nobody can tell, and it halves the work. At 200 and less this leaves out none.
pub fn barsPace() -> f64 { g_pace.v() }
pub(super) fn paceNew() { g_pace.set(if anyBar(|b| b.d.everyTick != 0) { 0.0 } else { 0.0046 }); } // after every change of the bars' designs
pub(super) fn wake() { // the next picture as soon as possible
    if g_asked.v() && g_soon.v() { return; }
    static last: G<f64> = G::new(0.0);
    let now = seconds();
    let idle = now - last.v() > 0.02;
    last.set(now);
    g_soon.set(true);
    g_asked.set(true);
    if idle { unsafe { let _ = PostMessageW(Some(g_mainWnd.v()), WM_FRAME, WPARAM(0), LPARAM(0)); } } // nothing moved yet: no need to wait for the monitor
    else { frameNext(barsPace()); }
}
pub fn barsWake() { wake(); }
pub(super) fn repaint(b: &mut Bar) {
    b.stale = true;
    wake();
}
pub(super) fn setHot(b: &mut Bar, n: i32) {
    b.hot = n;
    wake();
}

fn strengthOf(b: &Bar) -> u8 {
    if b.d.faint >= 100 || b.down >= 0 || b.key >= 0 || previewMonitor() == b.mon || (g_menuOpen.v() && g_menuMon.v() == b.mon) { return 255; }
    lround((255.0f32 * (b.d.faint as f32 + (100 - b.d.faint) as f32 * b.near_) / 100.0) as f64) as u8
}
// Hands the picture to Windows, or only the part of it that is new.
fn present(b: &mut Bar, dirty: &RECT) {
    let side = b.side();
    let bar = b.canvas.bar();
    let mut src = bar;
    let whole = b.canvas.size();
    if side { src.left = 0; src.right = whole.cx; } else { src.top = 0; src.bottom = whole.cy; }
    let all = rc(0, 0, whole.cx, whole.cy);
    src = intersect(&src, &all).unwrap_or_default();
    // On its way in or out, the part beyond the screen edge is left out, so that it
    // cannot show up on a neighbouring monitor.
    let k = b.out * b.out * (3.0 - 2.0 * b.out);
    let travel = lround(((1.0 - k) * (if side { b.size.cx } else { b.size.cy } + b.px(b.d.away)) as f32) as f64);
    let origin = pt(b.strip.left - if side { bar.left } else { 0 }, b.strip.top - if side { 0 } else { bar.top }); // of the picture, on the screen
    let mut at = src;
    offset(&mut at, origin.x + if b.d.edge == 2 { -travel } else if b.d.edge == 3 { travel } else { 0 }, origin.y + if b.d.edge == 0 { travel } else if b.d.edge == 1 { -travel } else { 0 });
    let Some(seen) = intersect(&at, &b.monRc) else { return };
    let to = pt(seen.left, seen.top);
    let from = pt(src.left + seen.left - at.left, src.top + seen.top - at.top);
    let z = sz(seen.right - seen.left, seen.bottom - seen.top);
    let f = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: strengthOf(b), AlphaFormat: AC_SRC_ALPHA as u8 };
    let mut u = UPDATELAYEREDWINDOWINFO { cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32, ..Default::default() };
    u.pptDst = &to;
    u.psize = &z;
    u.hdcSrc = b.canvas.dc();
    u.pptSrc = &from;
    u.pblend = &f;
    u.dwFlags = ULW_ALPHA;
    let mut part = *dirty;
    let window = rc(0, 0, z.cx, z.cy);
    if sameRect(&seen, &b.placed) && f.SourceConstantAlpha == b.strength {
        offset(&mut part, -from.x, -from.y);
        part = match intersect(&part, &window) { Some(p) => p, None => return };
        u.prcDirty = &part;
    }
    b.strength = f.SourceConstantAlpha;
    let start = seconds();
    b.placed = if unsafe { UpdateLayeredWindowIndirect(b.wnd, &u) }.as_bool() { seen } else { RECT::default() };
    g_handed.get().add(seconds() - start);
    if b.out >= 1.0 { cutToShape(b, z); }
}

fn onBattery() -> bool {
    let q = quickStatus();
    q.battery >= 0 && !q.charging
}
// Something behind the buttons moves, and somebody can see it.
fn mayMove(b: &Bar) -> bool { !b.lowered && !b.away && !b.peeking && !g_dark.v() && !(b.d.rest != 0 && onBattery()) && !(b.d.restFull != 0 && g_covered.v()) }
pub(super) fn alive(b: &Bar) -> bool { movesBehind(&b.d) && mayMove(b) }

fn due(b: &Bar, now: f64, early: f64) -> bool { // early: how much of the pause may be left out; 0 where C++ leaves it out
    alive(b) && now - b.showed >= showPause(&b.d, b.stirred()) * (1.0 - early) - 0.002
}
// Returns whether something still moves.
pub(super) fn frame(bar: &BarRef, now: f64, together: bool) -> bool {
    let start = seconds();
    if { let b = bar.get(); b.stale } { layout(bar); }
    let mut lent = bar.get();
    let mut b = &mut *lent;
    let dt = if b.resting { 1.0 / 120.0 } else { min(0.05, now - b.drawn) };
    b.drawn = now;
    let mut moving = stepBar(&mut b.v, dt);
    if b.out != b.outTo {
        let step = if moves(&b.d) { (dt / if b.outTo > b.out { 0.17 } else { 0.2 }) as f32 } else { 1.0 };
        b.out = if b.outTo > b.out { min(b.outTo, b.out + step) } else { max(b.outTo, b.out - step) };
        moving = true;
        b.gentle = false;
        if b.out <= 0.0 {
            b.away = true;
            drop(lent); // hiding a window sends it messages
            unsafe { let _ = ShowWindow(bar.wnd(), SW_HIDE); }
            lent = bar.get();
            b = &mut *lent;
        }
    }
    b.resting = !moving;
    b.fxPause = 1e9;
    if b.away { return false; }
    if b.fxLive || answers(&b.d) { let may = mayMove(b); b.fxPause = stepEffects(&mut b.v, may); }
    if b.acts.iter().any(|a| a.busy >= 0.0 && (a.busy * 4.0).floor() != ((a.busy - dt) * 4.0).floor()) { b.stale = true; } // is it still starting?
    let show = due(b, now, if together { 0.4 } else { 0.0 });
    if show { b.showed = now; }
    let dirty = b.canvas.paint(&mut b.v, &b.scene, show);
    present(b, &dirty);
    g_took.get().add(seconds() - start);
    moving
}
pub fn barsFrame() {
    g_soon.set(false);
    g_asked.set(false);
    let now = seconds();
    let mut pause: f64 = 1e9;
    // Two bars that move show their pictures at the same moment, so that the PC wakes once for both.
    let together = anyBar(|b| due(b, now, 0.0));
    let mut i = 0;
    while let Some(bar) = barNo(i) {
        let moving = frame(&bar, now, together);
        let b = &*bar.get();
        if moving { pause = min(pause, if b.gentle { 1.0 / 62.0 - 0.002 } else { 0.0 }); }
        else if alive(b) { pause = min(pause, b.showed + showPause(&b.d, b.stirred()) - 0.002 - now); }
        pause = min(pause, b.fxPause);
        i += 1;
    }
    if pause > 1e8 { return; }
    g_asked.set(true);
    g_soon.set(pause <= 0.0);
    frameNext(if g_soon.v() { barsPace() } else { pause });
}
pub fn barsRest(on: bool) {
    g_dark.set(on);
    statusRest(on);
    if !on { wake(); }
}

pub fn barsHave(k: Kind) -> bool {
    anyBar(|b| hasPart(&b.d, k))
}
pub fn barsShowSeconds() -> bool {
    anyBar(|b| (b.d.time != 0 && b.d.seconds != 0 && hasPart(&b.d, Kind::Clock)) || ownUses(&b.d, ":ss"))
}

pub fn barsShowLoad() -> bool {
    anyBar(|b| hasPart(&b.d, Kind::Load) || ownUses(&b.d, "{cpu") || ownUses(&b.d, "{memory"))
}

pub fn barsRepaint() {
    unsafe {
        let fg = GetForegroundWindow();
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid != GetCurrentProcessId() {
            if fg != g_lastActive.v() { changeWin(fg, |w| w.used = GetTickCount64()); }
            let other = fg != g_lastActive.v();
            g_lastActive.set(fg);
            if !fg.0.is_null() && findWin(fg).is_none() { // a dialog lights up the button of its main window
                let root = GetAncestor(fg, GA_ROOTOWNER);
                if findWin(root).is_some() { g_lastActive.set(root); }
            }
            if other && !g_designs.get().all.appDesigns.empty() { let _ = PostMessageW(Some(g_mainWnd.v()), WM_TIMER, WPARAM(3), LPARAM(0)); } // T_SYNC: a design can belong to that app
        }
    }
    for b in bars() { repaint(&mut b.get()); }
}

// ---- actions -------------------------------------------------------------
// All of these take the monitor's own name, Bar::id.
pub(super) fn isPinned(monitor: &WString, a: &App) -> bool { g_cfg.get().pinsFor(monitor).iter().any(|p| sameApp(p, a)) }
pub(super) fn pin(monitor: &WString, a: &App, at: usize) { // before which pin; usize::MAX: where it is, or behind the others
    if isPinned(monitor, a) { return; }
    let mut c = g_cfg.get();
    c.barFor(monitor).pin(a, at);
    c.save();
}
fn unpin(monitor: &WString, a: &App) {
    let mut c = g_cfg.get();
    c.barFor(monitor).unpin(a);
    c.save();
}
// Prefer the pin's own way of starting: it carries the right arguments.
pub(super) fn startable(monitor: &WString, a: &App) -> App { g_cfg.get().pinsFor(monitor).iter().find(|p| sameApp(p, a)).unwrap_or(a).clone() }

// A way to reach anything that only the Windows taskbar has.
pub(super) fn peek(on: bool) {
    let mut i = 0;
    while let Some(b) = barNo(i) {
        i += 1;
        let (primary, was, away) = { let b = b.get(); (b.primary, b.peeking, b.away) };
        if !primary || was == on { continue; }
        b.get().peeking = on;
        unsafe { let _ = ShowWindow(b.wnd(), if on || away { SW_HIDE } else { SW_SHOWNA }); }
        wake();
    }
    if on {
        unsafe {
            g_peekIdle.set(GetTickCount64() + 5000);
            for t in windowsTaskbars() {
                if t.primary { let _ = SetWindowPos(t.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS); }
            }
        }
    } else { hideWindowsTaskbars(); }
}
pub(super) fn peeking() -> bool { anyBar(|b| b.peeking) }

pub(super) fn hoverOf(b: &Bar, it: &Item) -> Hover {
    let mut v = Hover::default();
    v.window = it.all.first().copied().unwrap_or_default();
    v.windows = it.all.clone();
    v.mon = b.mon;
    v.dpi = b.dpi;
    v.button = match b.items.iter().position(|i| std::ptr::eq(i, it)) { Some(n) => buttonOnScreen(b, n), None => onScreen(b, it.rc) }; // it can be a copy
    v.edge = b.d.edge;
    v.size = b.d.previewSize;
    v.delay = if b.d.preview != 0 { b.d.previewDelay } else { -1 };
    v
}

// "Show desktop" for one monitor: minimizes its windows, and brings the same ones back the next time.
struct Cleared { h: HWND, most: bool, went: bool } // most: it was maximized. went: it has been minimized since, which not every window allows
static g_cleared: G<BTreeMap<WString, Vec<Cleared>>> = G::new(BTreeMap::new());
pub(super) fn clearedLook() { for v in g_cleared.get().values_mut() { for c in v { c.went |= unsafe { IsIconic(c.h) }.as_bool(); } } }
fn clearMonitor(mon: HMONITOR, id: &WString) {
    refreshWindows(); // one that has just opened goes too
    unsafe {
        let mut here: Vec<(u64, HWND)> = g_windows.all().iter().filter(|w| w.mon == mon && !IsIconic(w.hwnd).as_bool()).map(|w| (w.used, w.hwnd)).collect();
        here.sort_by_key(|w| w.0); // the one used last comes back last, on top of the others
        let was = g_cleared.get().remove(id).unwrap_or_default();
        // One that did not go away the last time, such as Task Manager, does not keep the others from coming back.
        let now: Vec<Cleared> = here.iter().filter(|w| !was.iter().any(|c| c.h == w.1 && !c.went)).map(|w| Cleared { h: w.1, most: IsZoomed(w.1).as_bool(), went: false }).collect();
        logf!("show desktop on the {}: {}", monitorLabel(mon, true), if now.is_empty() { "windows come back" } else { "windows go away" });
        if now.is_empty() {
            for &Cleared { h, most, .. } in was.iter() {
                if !IsWindow(Some(h)).as_bool() || !IsIconic(h).as_bool() { continue; }
                // SW_SHOWNOACTIVATE would forget that a window was maximized, and it came back small.
                let _ = ShowWindowAsync(h, if most { SW_SHOWMAXIMIZED } else { SW_SHOWNOACTIVATE });
            }
            return;
        }
        for c in &now { let _ = ShowWindowAsync(c.h, SW_SHOWMINNOACTIVE); }
        g_cleared.get().insert(id.clone(), now);
    }
}
/// The monitor of the bar behind that one, or of the first
pub(super) fn nextMonitor(bar: &BarRef) -> Option<HMONITOR> {
    let all = bars();
    let at = all.iter().position(|b| b == bar).unwrap_or(all.len());
    all.get((at + 1) % max(1, all.len())).map(|b| b.get().mon)
}
fn moveAll(bar: &BarRef) {
    let mon = bar.get().mon;
    let Some(to) = nextMonitor(bar).filter(|&m| m != mon) else { return };
    let v: Vec<HWND> = g_windows.all().iter().filter(|w| w.mon == mon).map(|w| w.hwnd).collect();
    for h in v {
        let low = unsafe { IsIconic(h) }.as_bool(); // moving brings it up, and nobody asked to see it
        launchForget(h);
        moveToMonitor(h, to);
        if low { let _ = unsafe { ShowWindowAsync(h, SW_SHOWMINNOACTIVE) }; }
    }
}
/// it: a copy, so that the bar can change meanwhile. Nothing here lends the bar for longer than a line.
pub(super) fn clickItem(bar: &BarRef, it: &Item) {
    let (mon, dpi, edge, button) = { let b = bar.get(); (b.mon, b.dpi, b.d.edge, onScreen(&b, it.rc)) };
    let set = |f: fn(&Design) -> i32| f(&bar.get().d); // a setting of its design
    if it.kind != Kind::Tray { trayPopupClose(); }
    if it.kind != Kind::Quick && it.kind != Kind::Clock && it.kind != Kind::Bell { panelClose(); }
    match it.kind {
        Kind::Start => openStart(mon),
        Kind::Pin => launchApp(&it.app, mon, None, None),
        Kind::Search => openSearch(mon),
        Kind::TaskView => pressWinKey(VK_TAB.0),
        Kind::Widgets => pressWinKey(b'W' as u16),
        Kind::Window => unsafe {
            let group = set(|d| d.groupClick);
            if it.all.len() > 1 && group != 0 {
                let at = it.all.iter().position(|&h| h == g_lastActive.v()).unwrap_or(it.all.len());
                let to = if group == 1 && at < it.all.len() { it.all[(at + 1) % it.all.len()] } else { it.hwnd }; // it.hwnd is the one used last
                if group == 2 && to == g_lastActive.v() && !IsIconic(to).as_bool() { if set(|d| d.click) == 0 { let _ = ShowWindowAsync(to, SW_MINIMIZE); } }
                else { previewBlock(); activateWindow(to); }
            }
            else if it.all.len() > 1 { if previewMonitor().0.is_null() { let v = hoverOf(&bar.get(), it); previewOpen(&v); } }
            else if IsWindow(Some(it.hwnd)).as_bool() {
                if g_lastActive.v() == it.hwnd && !IsIconic(it.hwnd).as_bool() { if set(|d| d.click) == 0 { let _ = ShowWindowAsync(it.hwnd, SW_MINIMIZE); } }
                else { activateWindow(it.hwnd); }
            }
        },
        Kind::Tray => trayPopupToggle(mon, dpi, &button, edge),
        Kind::Quick => {
            let panel = set(|d| d.panel);
            if panel == 2 || (panel == 0 && !quickFits(mon)) { panelToggle(&kSoundPanel, mon, dpi, &button, edge); }
            else { openQuick(mon); }
        }
        Kind::Bell => notesOpen(set(|d| d.calendar) == 1, mon, dpi, &button, edge),
        Kind::Clock => {
            // Windows shows its calendar on the main monitor only.
            let calendar = set(|d| d.calendar);
            if calendar == 2 || (calendar == 0 && mon != unsafe { MonitorFromPoint(pt(0, 0), MONITOR_DEFAULTTOPRIMARY) }) {
                panelToggle(&kCalendarPanel, mon, dpi, &button, edge);
                return; // nothing follows the switch
            }
            panelClose();
            notifySeen();
            pressWinKey(b'N' as u16);
        }
        Kind::Desktop => if set(|d| d.desktopOne) != 0 && unsafe { GetSystemMetrics(SM_CMONITORS) } > 1 { let id = bar.get().id.clone(); clearMonitor(mon, &id); } else { showDesktop(); },
        Kind::Music => { let m = mediaNow(); if !m.id.empty() { mediaPress(&m.id, it.id as i32 - 1); } }
        Kind::Load => launchTaskManager(mon),
        Kind::Own1 | Kind::Own2 | Kind::Own3 => { let what = bar.get().d.txt(ownPart(ownIndex(it.kind)).open).clone(); ownOpen(&what, mon) }
        _ => {}
    }
}

pub(super) fn nextWindow(bar: &BarRef, steps: i32) { // among the windows with a button on this bar, in their order
    let mut v: Vec<HWND> = Vec::new();
    for i in bar.get().items.iter() { if i.kind == Kind::Window { for &h in &i.all { if !unsafe { IsIconic(h) }.as_bool() { v.push(h); } } } }
    if v.is_empty() { return; }
    let n = v.len() as i32;
    let mut at = v.iter().position(|&h| h == g_lastActive.v()).unwrap_or(v.len()) as i32;
    if at == n { at = if steps > 0 { -1 } else { 0 }; }
    let h = v[(((at + steps) % n + n) % n) as usize];
    if h != g_lastActive.v() { activateWindow(h); }
}

/// Turns the monitors off in that many ms: a hand on its way off the mouse or the keys would wake them
fn darkIn(ms: u32) {
    unsafe extern "system" fn now(h: HWND, _: u32, id: usize, _: u32) {
        let _ = KillTimer(Some(h), id);
        let _ = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(SC_MONITORPOWER as usize), LPARAM(2));
    }
    const kDark: usize = 73; // beside those of barsHoverTick
    unsafe { SetTimer(Some(g_mainWnd.v()), kDark, ms, Some(now)); }
}
pub(super) fn emptyAction(bar: &BarRef, what: i32) { // kEmpty in design.rs has their names
    let (mon, id) = { let b = bar.get(); (b.mon, b.id.clone()) };
    unsafe {
        match what {
            1 => showDesktop(),
            2 => launchTaskManager(mon),
            3 => openDesigner(&id, false),
            4 => openDesigner(&id, true),
            5 => openStart(mon),
            6 => { let _ = LockWorkStation(); }
            7 => darkIn(300),
            9 => moveAll(bar),
            10 => clearMonitor(mon, &id),
            11 => {
                let h = g_lastActive.v();
                if barsCount() < 2 || findWin(h).is_none() { return; }
                let on = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST); // counted from where the window is
                let from = bars().into_iter().rfind(|b| b.get().mon == on).unwrap_or(bar.clone());
                let Some(to) = nextMonitor(&from) else { return };
                launchForget(h);
                moveToMonitor(h, to);
            }
            8 => { keybd_event(VK_VOLUME_MUTE.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0); keybd_event(VK_VOLUME_MUTE.0 as u8, 0, KEYEVENTF_KEYUP, 0); }
            _ => {}
        }
    }
}

pub(super) fn barOn(mon: HMONITOR) -> Option<BarRef> { let all = bars(); all.iter().rfind(|b| b.get().mon == mon).or(all.first()).cloned() } // or the first
fn keys() -> [Num; 3] { [num!(key1), num!(key2), num!(key3)] } // kKeys
pub fn barsOwnKey(n: i32) { // Ctrl + Alt + Shift + 1 is number 0
    let what = g_designs.get().all.num(keys()[n as usize]);
    if what == 0 { return; }
    unsafe {
        let mon = if !g_lastActive.v().0.is_null() { MonitorFromWindow(g_lastActive.v(), MONITOR_DEFAULTTONEAREST) } else { HMONITOR::default() };
        let Some(bar) = barOn(mon) else { return }; // the one beside the window in use
        if what == 7 { darkIn(1000); return; } // nothing is pressed here, so the keys may still be held
        for vk in [VK_SHIFT, VK_MENU, VK_CONTROL] { keybd_event(vk.0 as u8, 0, KEYEVENTF_KEYUP, 0); } // they are still held, and would change what we press
        emptyAction(&bar, what);
    }
}
pub(super) fn keysSync() { // a key is taken from other programs only while it does something
    static have: G<[bool; 3]> = G::new([false; 3]);
    for i in 0..3usize {
        if g_mainWnd.v().0.is_null() { break; }
        let want = g_designs.get().all.num(keys()[i]) != 0;
        if want == have.v()[i] { continue; }
        have.get()[i] = want;
        unsafe {
            if !want { let _ = UnregisterHotKey(Some(g_mainWnd.v()), HOTKEY_OWN + i as i32); }
            else if let Err(e) = RegisterHotKey(Some(g_mainWnd.v()), HOTKEY_OWN + i as i32, MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, b'1' as u32 + i as u32) {
                logf!("key {} is taken by another program: {}", i + 1, e.code().0 as u32 & 0xFFFF); // GetLastError, out of the HRESULT that the crate made of it
            }
        }
    }
}

fn popup(m: HMENU, bar: &BarRef, at: POINT) -> i32 {
    let mut at = at;
    unsafe {
        let prev = GetForegroundWindow();
        g_menuOpen.set(true);
        g_menuMon.set(bar.get().mon);
        barsTipTick();
        let _ = SetForegroundWindow(g_mainWnd.v()); // so that clicking elsewhere closes the menu
        let (bar, edge, keys) = { let b = bar.get(); (b.rc, b.d.edge, b.key >= 0) };
        let ex = TPMPARAMS { cbSize: std::mem::size_of::<TPMPARAMS>() as u32, rcExclude: bar };
        let side = [TPM_BOTTOMALIGN | TPM_VERTICAL, TPM_TOPALIGN | TPM_VERTICAL, TPM_LEFTALIGN | TPM_BOTTOMALIGN, TPM_RIGHTALIGN | TPM_BOTTOMALIGN];
        if edge < 2 { at.y = if edge != 0 { bar.bottom } else { bar.top }; }
        else { at.x = if edge == 2 { bar.right } else { bar.left }; }
        if keys { let _ = PostMessageW(Some(g_mainWnd.v()), WM_KEYDOWN, WPARAM(VK_DOWN.0 as usize), LPARAM(1)); } // with the first entry chosen
        let c = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_RIGHTBUTTON | side[edge as usize]).0, at.x, at.y, g_mainWnd.v(), Some(&ex)).0;
        let _ = PostMessageW(Some(g_mainWnd.v()), WM_NULL, WPARAM(0), LPARAM(0));
        g_menuOpen.set(false);
        if GetForegroundWindow() == g_mainWnd.v() && !prev.0.is_null() { let _ = SetForegroundWindow(prev); }
        let _ = DestroyMenu(m);
        c
    }
}

fn monitorName(mon: HMONITOR) -> WString {
    let n = monitorLabel(mon, false);
    tr1(if !n.isAt(0, 8, "monitor ") { "Move to the %1" } else { "Move to %1" }, &n)
}

pub(super) fn moveWindows(it: &Item, to: HMONITOR) {
    for &h in &it.all { launchForget(h); moveToMonitor(h, to); }
    activateWindow(it.hwnd);
}

/// Another program, mostly our settings window, changed the files, or one can be read again
pub fn barsSettingsAgain() {
    g_cfg.get().load(); // the pins: a copy of the settings brings its own
    barsIconsChanged();
    barsDesignChanged();
}
pub fn barsIconsChanged() {
    appChoicesLoad();
    rulesLoad();
    g_windows.changeAll(|w| w.icon = None);
    refreshWindows();
    barsRepaint();
}
fn chooseIcon(over: HWND, app: &App) {
    let mut p = WString::new();
    if !pickFile(over, false, kIcons, "", &mut p) { return; }
    setOwnIcon(app, &p, Box::new(|good| {
        if good { barsIconsChanged(); }
        else { unsafe { MessageBoxW(None, &tr("There is no picture in that file that RustyBar can use.").h(), &w(APP_TITLE).h(), MB_ICONINFORMATION | MB_TOPMOST); } }
    }));
}

// AppendMenuW and InsertMenuW for the menu below
const PLAIN: MENU_ITEM_FLAGS = MENU_ITEM_FLAGS(0);
fn checked(on: bool) -> MENU_ITEM_FLAGS { if on { MF_CHECKED } else { PLAIN } }
fn append(m: HMENU, flags: MENU_ITEM_FLAGS, id: usize, text: impl Ws) { let t = text.ws().z(); unsafe { let _ = AppendMenuW(m, flags, id, PCWSTR(t.as_ptr())); } }
fn appendLine(m: HMENU) { unsafe { let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null()); } }
fn insertLine(m: HMENU, at: i32) { unsafe { let _ = InsertMenuW(m, at as u32, MF_BYPOSITION | MF_SEPARATOR, 0, PCWSTR::null()); } }
fn newMenu() -> HMENU { unsafe { CreatePopupMenu() }.unwrap_or_default() }
fn twoAnds(text: &[u16]) -> WString { // a single & would underline the letter after it
    let mut t = WString::new();
    for &ch in text { t.push(ch); if ch == b'&' as u16 { t.push(ch); } }
    t
}

pub(super) fn menuFor(bar: &BarRef, it: Item, at: POINT) {
    previewBlock();
    trayPopupClose();
    panelClose();
    let (mon, id, design) = { let b = bar.get(); (b.mon, b.id.clone(), b.d.clone()) };
    let others: Vec<HMONITOR> = bars().iter().filter(|b| *b != bar).map(|b| b.get().mon).collect();
    let names: Vec<(WString, HMONITOR)> = bars().iter().map(|b| { let b = b.get(); (b.id.clone(), b.mon) }).collect();
    let m = newMenu();
    const New: i32 = 1; const Pin_: i32 = 2; const Unpin_: i32 = 3; const Min_: i32 = 4; const Max_: i32 = 5; const Close_: i32 = 6; const Labels: i32 = 7;
    const Group: i32 = 8; const Centre: i32 = 9; const Hide: i32 = 10; const Search_: i32 = 11; const TaskView_: i32 = 12; const Widgets_: i32 = 13; const Bell_: i32 = 14;
    const Picture_: i32 = 15; const Plain_: i32 = 16; const Home: i32 = 17; const Auto: i32 = 18; const Icons: i32 = 19; const TaskMgr: i32 = 20; const Peek: i32 = 21;
    const Settings_: i32 = 22; const Design_: i32 = 23; const Options_: i32 = 24; const Exit_: i32 = 25; const Strict: i32 = 26;
    const Room: i32 = 50; const Size_: i32 = 80; const Move: i32 = 100; const Look: i32 = 200; const Jump: i32 = 1000;
    let mut looks: Vec<NamedDesign> = Vec::new();
    let w = if it.kind == Kind::Window { findWin(it.hwnd) } else { None };
    let app: App = if let Some(w) = &w { w.app.clone() } else { it.app.clone() };
    if it.kind == Kind::Start {
        unsafe { let _ = DestroyMenu(m); }
        pressWinKey(b'X' as u16);
        return;
    }
    if it.kind == Kind::Window && w.is_none() { unsafe { let _ = DestroyMenu(m); } return; }
    let many = it.all.len() > 1;
    let mut rooms: Vec<(WString, WString)> = Vec::new(); // the monitors a rule can name
    let home = |rooms: &mut Vec<(WString, WString)>| {
        let h = ruleOf(&app).monitor;
        if names.len() > 1 || h == id { append(m, checked(h == id), Home as usize, tr("Always open on this monitor")); }
        let r = ruleOf(&app);
        let how = newMenu();
        let option = |id: i32, on: bool, text: WString| append(how, checked(on), id as usize, text);
        *rooms = vec![(WString::new(), tr("Anywhere"))];
        for (id, mon) in &names { rooms.push((id.clone(), trOnMonitor(monitorLabel(*mon, false)))); }
        rooms.push((ws!("main"), tr("On the main monitor, whichever it is")));
        rooms.push((ws!("mouse"), tr("On the monitor with the mouse")));
        rooms.push((ws!("last"), tr("Where it was last")));
        for i in 0..rooms.len() {
            if names.len() > 1 || i == 0 || r.monitor == rooms[i].0 { option(Room + i as i32, r.monitor == rooms[i].0, rooms[i].1.clone()); }
        }
        option(Strict, r.strict, tr("Also when I open it from another bar"));
        if r.monitor.empty() { unsafe { let _ = EnableMenuItem(how, Strict as u32, MF_GRAYED); } }
        appendLine(how);
        let mut t = tr(appPlaces());
        let mut i = 0;
        loop {
            let bar = t.findc('|', 0);
            option(Size_ + i, r.place == i, if i != 0 { t.substrn(0, bar) } else { tr("As large as the app likes") });
            if bar == NPOS { break; }
            t = t.substr(bar + 1);
            i += 1;
        }
        append(m, MF_POPUP, how.0 as usize, tr("How it opens"));
    };
    if let Some(w) = &w {
        for (i, &o) in others.iter().enumerate() {
            append(m, PLAIN, Move as usize + i, if others.len() == 1 { if many { tr("Move all to other monitor") } else { tr("Move to other monitor") } } else { monitorName(o) });
        }
        home(&mut rooms);
        if unsafe { GetMenuItemCount(Some(m)) } > 0 { appendLine(m); }
        append(m, PLAIN, New as usize, tr("Open new window here"));
        let pinned = isPinned(&id, &app);
        append(m, PLAIN, if pinned { Unpin_ } else { Pin_ } as usize, if pinned { tr("Unpin from this taskbar") } else { tr("Pin to this taskbar") });
        append(m, PLAIN, Picture_ as usize, tr("Choose another icon\u{2026}"));
        if hasOwnIcon(&app) { append(m, PLAIN, Plain_ as usize, tr("Its own icon again")); }
        appendLine(m);
        if !many {
            append(m, PLAIN, Min_ as usize, if unsafe { IsIconic(w.hwnd) }.as_bool() { tr("Restore") } else { tr("Minimize") });
            append(m, PLAIN, Max_ as usize, if unsafe { IsZoomed(w.hwnd) }.as_bool() { tr("Restore size") } else { tr("Maximize") });
        }
        append(m, PLAIN, Close_ as usize, if many { tr("Close all windows") } else { tr("Close window") });
    } else if it.kind == Kind::Pin {
        append(m, PLAIN, New as usize, tr1("Open %1", &app.name));
        home(&mut rooms);
        append(m, PLAIN, Unpin_ as usize, tr("Unpin from this taskbar"));
        append(m, PLAIN, Picture_ as usize, tr("Choose another icon\u{2026}"));
        if hasOwnIcon(&app) { append(m, PLAIN, Plain_ as usize, tr("Its own icon again")); }
    } else {
        let d = &design;
        let look = newMenu();
        let option = |id: i32, on: bool, text: WString| append(look, checked(on), id as usize, text);
        option(Labels, d.labels != 0, tr("Show window titles"));
        option(Group, d.group != 0, tr("One button per app"));
        option(Centre, appsCentred(d), tr("Centre the buttons"));
        option(Hide, d.autoHide != 0, tr("Hide the bar until the mouse is at the edge"));
        appendLine(look);
        option(Search_, hasPart(d, Kind::Search), tr("Search button"));
        option(TaskView_, hasPart(d, Kind::TaskView), tr("Task view button"));
        option(Widgets_, hasPart(d, Kind::Widgets), tr("Widgets button"));
        option(Bell_, hasPart(d, Kind::Bell), tr("Notification bell"));
        append(m, PLAIN, Options_ as usize, tr("RustyBar settings\u{2026}"));
        append(m, PLAIN, Design_ as usize, tr("Design this bar\u{2026}"));
        let list = newMenu();
        looks = readyDesigns().to_vec();
        let own = savedDesigns();
        let ready = looks.len();
        looks.extend(own);
        for i in 0..looks.len() {
            if i >= 300 { break; }
            if i == ready { appendLine(list); }
            if i < ready { looks[i].d = dressed(&looks[i].d, d); } // one's own designs are complete
            let t = twoAnds(&tr(&looks[i].name));
            append(list, checked(same(&looks[i].d, d)), Look as usize + i, t);
        }
        append(m, MF_POPUP, list.0 as usize, tr("Use another design"));
        append(m, MF_POPUP, look.0 as usize, tr("Buttons and layout"));
        append(m, checked(startsWithWindows()), Auto as usize, tr("Start with Windows"));
        appendLine(m);
        append(m, PLAIN, TaskMgr as usize, tr("Task Manager"));
        append(m, PLAIN, Icons as usize, tr("Choose which tray icons stay visible"));
        append(m, PLAIN, Settings_ as usize, tr("Windows display settings"));
        append(m, PLAIN, Peek as usize, tr("Show Windows taskbar for a moment"));
        appendLine(m);
        append(m, PLAIN, Exit_ as usize, tr1("Exit RustyBar %1 (brings the Windows taskbar back)", APP_VERSION));
    }
    let target = w.map_or(HWND::default(), |w| w.hwnd);
    let mut jump: Vec<JumpItem> = Vec::new();
    if it.kind == Kind::Window || it.kind == Kind::Pin {
        jump = jumpList(&startable(&id, &app));
        if jump.is_empty() && !app.aumid.empty() { jump = jumpList(&app); }
        let mut at = 0; // above our own commands, as in Windows
        for (i, j) in jump.iter().enumerate() {
            if j.kind == JumpKind::Header && at != 0 { insertLine(m, at); at += 1; }
            if j.kind == JumpKind::Separator { insertLine(m, at); at += 1; continue; }
            let mut t = twoAnds(&j.title.substrn(0, 60));
            if j.title.size() > 60 { t += "\u{2026}"; }
            let t = t.z();
            unsafe { let _ = InsertMenuW(m, at as u32, MF_BYPOSITION | if j.kind == JumpKind::Header { MF_GRAYED } else { PLAIN }, Jump as usize + i, PCWSTR(t.as_ptr())); }
            at += 1;
        }
        if at != 0 { insertLine(m, at); }
    }
    let c = popup(m, bar, at);
    if c == 0 || barOf(bar.wnd()).is_none() { return; } // the bars can be rebuilt while a menu is open
    if c >= Jump {
        let j = &jump[(c - Jump) as usize];
        let mut run = j.run.clone();
        let owner = startable(&id, &app);
        let exe = lower(baseName(&owner.target));
        // Open files with the app whose button it was, not whatever is the default.
        // Store apps and apps with a separate starter can only go through the default.
        if j.document && !owner.target.empty() && owner.aumid.findc('!', 0) == NPOS && exe != "update.exe" &&
            exe != "applicationframehost.exe" {
            run = owner.clone();
            run.args = w_("\"") + &j.run.target + "\"";
        }
        launchApp(&run, mon, Some(&owner), None);
    } else if c >= Move && c < Look { moveWindows(&it, others[(c - Move) as usize]); }
    else if (c >= Room && c < Move) || c == Strict {
        let mut r = ruleOf(&app);
        if c == Strict { r.strict = !r.strict; }
        else if c >= Size_ { r.place = c - Size_; }
        else { r.monitor = rooms[(c - Room) as usize].0.clone(); }
        setRule(&app, &r);
        return;
    }
    let mut all = Designs::default(); // the saved ones, also while the bars show a preview
    all.load();
    let d: &mut Design = all.edit(&id);
    let was = d.clone();
    let part = |d: &mut Design, k: Kind| { let on = !hasPart(d, k); setPart(d, k, on); };
    let not = |v: i32| (v == 0) as i32;
    match c {
        New => launchApp(&startable(&id, &app), mon, None, None),
        Pin_ => pin(&id, &app, usize::MAX),
        Unpin_ => unpin(&id, &app),
        Min_ => unsafe { if IsIconic(target).as_bool() { activateWindow(target); } else { let _ = ShowWindowAsync(target, SW_MINIMIZE); } },
        Max_ => unsafe { let _ = ShowWindowAsync(target, if IsZoomed(target).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); },
        Close_ => for &h in &it.all { unsafe { let _ = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0)); } },
        Home => { let mut r = ruleOf(&app); r.monitor = if r.monitor == id { WString::new() } else { id.clone() }; setRule(&app, &r); return; }
        Picture_ => { chooseIcon(bar.wnd(), &app); return; }
        Plain_ => { plainIcon(&app); barsIconsChanged(); return; }
        Labels => d.labels = not(d.labels),
        Group => d.group = not(d.group),
        Centre => centreApps(d),
        Search_ => part(d, Kind::Search),
        TaskView_ => part(d, Kind::TaskView),
        Widgets_ => part(d, Kind::Widgets),
        Bell_ => part(d, Kind::Bell),
        Hide => d.autoHide = not(d.autoHide),
        Options_ => openDesigner(&id, true),
        Design_ => openDesigner(&id, false),
        Auto => setStartsWithWindows(!startsWithWindows()),
        TaskMgr => launchTaskManager(mon),
        Icons => launchSettings("ms-settings:taskbar", mon),
        Settings_ => launchSettings("ms-settings:display", mon),
        Peek => peek(true),
        Exit_ => { requestExit(); return; }
        _ => if c >= Look && c < Jump { *d = looks[(c - Look) as usize].d.clone(); keepWhole(d, &was); }
    }
    if !same(d, &was) {
        all.save();
        barsDesignChanged();
        let open = designerWindow(); // it shows the same settings
        if !open.0.is_null() { unsafe { let _ = PostMessageW(Some(open), RegisterWindowMessageW(windows::core::w!("RustyBar.DesignChanged")), WPARAM(0), LPARAM(0)); } }
        return;
    }
    refreshWindows();
    barsRepaint();
}
fn w_(t: &str) -> WString { t.ws() } // base's w(), where a local variable has that name
