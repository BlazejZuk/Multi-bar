//! Port of src/bar.cpp, line 848 to the end: dropping, tips, the window procedure, and creating the bars.
use super::{g_inst, *}; // by name: the designer has one too
use crate::common::*;
use std::ffi::c_void;
use windows::core::BOOL;
use windows::Win32::Globalization::{GetDateFormatEx, DATE_LONGDATE};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Controls::{TOOLTIPS_CLASSW, TTF_ABSOLUTE, TTF_TRACK, TTM_ADDTOOLW, TTM_DELTOOLW, TTM_SETMAXTIPWIDTH, TTM_TRACKACTIVATE, TTM_TRACKPOSITION, TTS_ALWAYSTIP, TTS_NOPREFIX, TTTOOLINFOW, WM_MOUSELEAVE};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetDoubleClickTime, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VIRTUAL_KEY, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::Shell::{SHAppBarMessage, ShellExecuteW, ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, ABN_POSCHANGED, APPBARDATA};

// Dropping on the other bar moves (windows) or copies (pins); on the same bar it reorders, pinned or not.
fn dropItem(from: &BarRef, it: Item, screen: POINT) {
    let Some(to) = barAt(screen) else { return };
    let (mon, id) = { let b = to.get(); (b.mon, b.id.clone()) };
    if to != *from {
        if it.kind == Kind::Window { moveWindows(&it, mon); }
        else { pin(&id, &it.app, usize::MAX); }
        return;
    }
    let Some(over) = ({ let b = to.get(); itemAt(&b, onBar(&b, screen)).map(|n| b.items[n].clone()) }) else { return };
    let w = findWin(it.hwnd).map(|w| w.app.clone());
    let ow = findWin(over.hwnd).map(|w| w.app.clone());
    let a = w.clone().unwrap_or_else(|| it.app.clone());
    let o = ow.clone().unwrap_or_else(|| over.app.clone());
    if w.is_none() && it.kind == Kind::Window { return; }
    if over.kind != Kind::Window && over.kind != Kind::Pin { return; }
    fn shift<T>(v: &mut Vec<T>, i: usize, j: usize) { // element i ends up at position j
        if i < j { v[i..=j].rotate_left(1); }
        else { v[j..=i].rotate_right(1); }
    }
    // The whole row of apps as it is on the bar: pins, what stands between them, and then the others.
    struct Spot { app: App, pinned: bool, all: Vec<HWND> }
    let (shown, newestFirst) = { let b = to.get(); (b.scene.apps.clone(), b.d.sort == 1) };
    let mut row: Vec<Spot> = g_cfg.get().barFor(&id).row().into_iter().map(|(a, pinned)| Spot { app: a.clone(), pinned, all: vec![] }).collect();
    let kept = row.len();
    let find = |row: &[Spot], x: &App| row.iter().position(|s| s.pinned && sameApp(&s.app, x)).or_else(|| row.iter().position(|s| !s.pinned && (sameApp(&s.app, x) || sameApp(x, &s.app))));
    for i in shown.iter().filter(|i| i.kind == Kind::Window) {
        let Some(app) = findWin(i.hwnd).map(|w| w.app.clone()) else { continue };
        match find(&row, &app) {
            Some(n) => row[n].all.extend_from_slice(&i.all),
            None => row.push(Spot { app, pinned: false, all: i.all.clone() }),
        }
    }
    let (Some(i), Some(j)) = (find(&row, &a), find(&row, &o)) else { return };
    let mut order: Vec<HWND> = g_windows.all().iter().map(|x| x.hwnd).collect();
    let sort = |order: &[HWND]| g_windows.sortBy(|x| order.iter().position(|&h| h == x.hwnd));
    if i == j { // two windows of one app
        let at = |h: HWND| order.iter().position(|&x| x == h);
        if let (Some(i), Some(j)) = (at(it.hwnd), at(over.hwnd)) { if i != j { shift(&mut order, i, j); sort(&order); } }
        return;
    }
    shift(&mut row, i, j);
    // Up to the last pin the places are kept with the pins. Behind it the order of the windows decides.
    let mut rest = row.split_off(row.iter().rposition(|s| s.pinned).map_or(0, |n| n + 1));
    if min(i, j) < kept {
        let mut c = g_cfg.get();
        c.barFor(&id).setRow(row.into_iter().map(|s| (s.app, s.pinned)).collect());
        c.save();
    }
    if newestFirst { rest.reverse(); }
    // These windows share out the places that they have among all windows, so that nothing moves on other bars.
    let sorted: Vec<HWND> = rest.iter().flat_map(|s| order.iter().copied().filter(|h| s.all.contains(h))).collect();
    let mut next = sorted.iter();
    for h in order.iter_mut() { if sorted.contains(h) { *h = *next.next().unwrap(); } }
    sort(&order);
}
fn itemAt(b: &Bar, p: POINT) -> Option<usize> { usize::try_from(hitItem(b, p)).ok() }

// Windows key + number: the n-th app on the bar, as on the Windows taskbar.
pub fn barsNumber(n: i32, newWindow: bool, mon: HMONITOR) {
    let mut n = n;
    let Some(bar) = barOn(mon) else { return };
    refreshWindows();
    layout(&bar);
    let (mon, id, items) = { let b = bar.get(); (b.mon, b.id.clone(), b.items.clone()) };
    let mut last = App::default();
    let mut any = false;
    let mut found = Item::new();
    let mut windows: Vec<HWND> = vec![];
    for it in &items {
        let w = if it.kind == Kind::Window { findWin(it.hwnd) } else { None };
        if w.is_none() && it.kind != Kind::Pin { continue; }
        let a = match w { Some(w) => w.app.clone(), None => it.app.clone() };
        if !any || !(sameApp(&last, &a) || sameApp(&a, &last)) { n = n.wrapping_sub(1); } // windows of one app count once
        any = true;
        last = a;
        if n < 0 { break; }
        if n == 0 { found = it.clone(); windows.extend_from_slice(&it.all); }
    }
    previewClose();
    if found.kind == Kind::Pin { launchApp(&found.app, mon, None, None); return; }
    if windows.is_empty() { return; }
    if newWindow {
        if let Some(w) = findWin(windows[0]) { launchApp(&startable(&id, &w.app), mon, None, None); }
        return;
    }
    let fg = unsafe { GetForegroundWindow() };
    let mut next = windows[0];
    if let Some(at) = windows.iter().position(|&h| h == fg) {
        if windows.len() == 1 { unsafe { let _ = ShowWindowAsync(fg, SW_MINIMIZE); } return; }
        next = if at + 1 == windows.len() { windows[0] } else { windows[at + 1] }; // pressed again: on to the next window
    } else {
        for &h in &windows {
            if let (Some(x), Some(y)) = (findWin(h).map(|w| w.used), findWin(next).map(|w| w.used)) { if x > y { next = h; } }
        }
    }
    activateWindow(next);
}

// ---- window procedure ----------------------------------------------------
pub(super) fn longDate() -> WString {
    let mut d = [0u16; 96];
    let locale = dateLocale().map(HSTRING::from);
    let name = locale.as_ref().map_or(PCWSTR::null(), |l| PCWSTR(l.as_ptr()));
    unsafe { GetDateFormatEx(name, DATE_LONGDATE, None, PCWSTR::null(), Some(&mut d), PCWSTR::null()); }
    WString::upTo0(&d)
}
fn tipText(bar: &BarRef, n: i32) -> WString {
    let (it, on, previews) = {
        let b = bar.get();
        let Some(it) = b.items.get(max(0, n) as usize) else { return WString::new() };
        if b.dragging || b.d.tips == 0 { return WString::new(); }
        (it.clone(), b.key, b.d.preview != 0)
    };
    if n != on { // under the mouse
        if it.kind == Kind::Window && previews { return WString::new(); } // has a preview instead
        if it.kind == Kind::Icon { return trayTip(it.hwnd, it.id); } // without a text its program can draw one
    }
    nameOf(bar, &it)
}

// The preview and the name of what is under the mouse, exactly when they are due
unsafe extern "system" fn hoverDue(h: HWND, _: u32, id: usize, _: u32) {
    let _ = KillTimer(Some(h), id);
    previewTick();
    barsTipTick();
}
pub fn barsHoverTick() {
    const kPreview: usize = 71;
    const kTip: usize = 72;
    if !barsHover().window.0.is_null() { mediaWanted(); } // its preview may have buttons for the player
    let open = if !previewMonitor().0.is_null() { 60 } else { 0 }; // from one button to the next, without a flash of those in between
    if open == 0 { previewTick(); }
    barsTipTick();
    let delay = if open != 0 { open } else if !barsHover().window.0.is_null() { barsHover().delay } else { -1 };
    unsafe {
        if delay >= 0 { SetTimer(Some(g_mainWnd.v()), kPreview, max(10, delay + 1) as u32, Some(hoverDue)); } else { let _ = KillTimer(Some(g_mainWnd.v()), kPreview); }
        SetTimer(Some(g_mainWnd.v()), kTip, 401, Some(hoverDue));
    }
}

static g_tipCount: G<u32> = G::new(0); // the tray pop-up and dragging use the same text box
pub fn showTip(over: &RECT, dpi: u32, text: impl Ws, edge: i32) {
    g_tipCount.set(g_tipCount.v().wrapping_add(1));
    static s_tip: G<HWND> = G::new(HWND(std::ptr::null_mut()));
    static s_font: G<HFONT> = G::new(HFONT(std::ptr::null_mut()));
    static s_fontDpi: G<u32> = G::new(0);
    static s_keep: G<Vec<u16>> = G::new(Vec::new());
    let text = text.ws();
    unsafe {
        if s_tip.v().0.is_null() {
            s_tip.set(CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, TOOLTIPS_CLASSW, PCWSTR::null(),
                WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX), 0, 0, 0, 0, Some(g_mainWnd.v()), None, Some(g_inst.v()), None).unwrap_or_default());
        }
        let tip = s_tip.v();
        let mut ti = TTTOOLINFOW::default();
        ti.cbSize = size_of::<TTTOOLINFOW>() as u32;
        ti.uFlags = TTF_TRACK | TTF_ABSOLUTE;
        ti.hwnd = g_mainWnd.v();
        let send = |msg: u32, wp: usize, lp: isize| { SendMessageW(tip, msg, Some(WPARAM(wp)), Some(LPARAM(lp))); };
        send(TTM_TRACKACTIVATE, 0, &raw mut ti as isize);
        send(TTM_DELTOOLW, 0, &raw mut ti as isize);
        if text.empty() { return; }
        if dpi != s_fontDpi.v() {
            let old = s_font.v();
            s_font.set(CreateFontW(-mulDiv(12, dpi as i32, 96), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, FONT_OUTPUT_PRECISION(0), FONT_CLIP_PRECISION(0), CLEARTYPE_QUALITY, 0, &popupFont().h()));
            send(WM_SETFONT, s_font.v().0 as usize, 0);
            if !old.0.is_null() { let _ = DeleteObject(old.into()); }
            s_fontDpi.set(dpi);
        }
        s_keep.set(text.z());
        ti.lpszText = PWSTR(s_keep.get().as_mut_ptr());
        send(TTM_ADDTOOLW, 0, &raw mut ti as isize);
        send(TTM_SETMAXTIPWIDTH, 0, mulDiv(400, dpi as i32, 96) as isize);
        // Shown first and then placed by its real size, which depends on the text and scaling.
        send(TTM_TRACKPOSITION, 0, (over.left as u32 & 0xFFFF | (over.top as u32 & 0xFFFF) << 16) as isize);
        send(TTM_TRACKACTIVATE, 1, &raw mut ti as isize);
        let mut r = RECT::default();
        let _ = GetWindowRect(tip, &mut r);
        let p = beside(over, edge, MonitorFromRect(over, MONITOR_DEFAULTTONEAREST), sz(r.right - r.left, r.bottom - r.top), mulDiv(6, dpi as i32, 96));
        let _ = SetWindowPos(tip, Some(HWND_TOPMOST), p.x, p.y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

// Names appear after the mouse has rested for a moment.
pub fn barsTipTick() {
    static s_wnd: G<HWND> = G::new(HWND(std::ptr::null_mut()));
    static s_item: G<i32> = G::new(-1);
    static s_since: G<u64> = G::new(0);
    static s_shown: G<bool> = G::new(false);
    static s_count: G<u32> = G::new(0);
    let mut w = HWND::default();
    let mut n = -1;
    let mut at = POINT::default();
    unsafe { let _ = GetCursorPos(&mut at); }
    let mut i = 0;
    while let Some(b) = barNo(i) {
        i += 1;
        let b = &mut *b.get();
        if b.hot >= 0 && b.down < 0 && !ptIn(&b.rc, at) { // the "mouse left" message can get lost after a drag
            mouseOn(b, POINT::default(), false);
            setHot(b, -1);
            b.tracking = false;
        }
    }
    for b in bars() {
        let b = b.get();
        if b.hot >= 0 && b.down < 0 && !g_menuOpen.v() && panelMonitor() != b.mon && trayPopupMonitor() != b.mon { w = b.wnd; n = b.hot; }
        if b.key >= 0 && !g_menuOpen.v() && !smallHas() { w = b.wnd; n = b.key; break; }
    }
    let now = unsafe { GetTickCount64() };
    if w != s_wnd.v() || n != s_item.v() {
        if s_shown.v() && s_count.v() == g_tipCount.v() { showTip(&RECT::default(), 96, "", 0); } // unless it shows something else by now
        s_shown.set(false);
        s_wnd.set(w);
        s_item.set(n);
        s_since.set(unsafe { GetTickCount64() });
    } else if !w.0.is_null() && !s_shown.v() && now - s_since.v() >= 400 {
        let Some(b) = barOf(w) else { return };
        let t = tipText(&b, n);
        let (over, dpi, edge) = { let b = b.get(); if n >= b.items.len() as i32 { return; } (buttonOnScreen(&b, n as usize), b.dpi, b.d.edge) };
        if t.empty() { return; }
        showTip(&over, dpi, t, edge);
        s_shown.set(true);
        s_count.set(g_tipCount.v());
    }
}

// Mouse on a tray icon belongs to the program that owns the icon.
fn iconMouse(bar: &BarRef, p: POINT, msg: u32) -> bool {
    let icon = { let b = bar.get(); itemAt(&b, p).filter(|&n| !b.dragging && b.items[n].kind == Kind::Icon).map(|n| (b.items[n].hwnd, b.items[n].id)) };
    let Some((h, id)) = icon else { return false };
    trayMouse(h, id, msg);
    true
}

pub fn barsHover() -> Hover {
    let mut v = Hover::default();
    for b in bars() {
        let b = b.get();
        if b.hot >= 0 && b.hot < b.items.len() as i32 && b.down < 0 && b.items[b.hot as usize].kind == Kind::Window {
            v = hoverOf(&b, &b.items[b.hot as usize]);
        }
    }
    v
}

fn cancelDrag(bar: &BarRef) {
    { let b = &mut *bar.get(); b.carriedOver = -1; b.down = -1; b.dragging = false; repaint(b); }
    dropTarget(None);
}
fn dropTarget(on: Option<&BarRef>) { // the bar that shows that it would take what the mouse carries
    for o in bars() {
        let is = on == Some(&o);
        let o = &mut *o.get();
        if o.dropTarget != is { o.dropTarget = is; repaint(o); }
    }
}

// ---- things dragged in from other programs --------------------------------
// An app is pinned, a file opens with the app it is dropped on. Resting on a button brings
// its window to the front, so that you can go on and drop the file inside.
const WM_DROPPED: u32 = WM_APP + 4;
fn opensFiles(a: &App) -> bool {
    let e = lower(baseName(&a.target));
    isStoreApp(a) || (!a.target.empty() && e != "update.exe" && e != "applicationframehost.exe")
}
fn appUnder(b: &Bar, n: i32) -> App {
    if n < 0 { return App::default(); }
    let it = &b.items[n as usize];
    let w = if it.kind == Kind::Window { findWin(it.hwnd) } else { None };
    match w { Some(w) => w.app.clone(), None => if it.kind == Kind::Pin { it.app.clone() } else { App::default() } }
}
struct Dropped { on: Item, what: Dragged }
static g_dropped: Parcels<Dropped> = Parcels::new();
struct BarDrops {
    tipBar: G<HWND>,
    tipItem: G<i32>,
    since: G<u64>,
    raised: G<bool>,
}
impl DropSite for BarDrops {
    fn over(&self, h: HWND, s: POINT, d: &Dragged) -> u32 {
        let Some(bar) = barOf(h) else { return 0 };
        let (n, under, a, r, dpi, edge, id) = {
            let b = bar.get();
            let s = onBar(&b, s);
            let n = hitItem(&b, s);
            let under = if n >= 0 { b.items[n as usize].clone() } else { Item::new() };
            (n, under, appUnder(&b, n), onScreen(&b, if n >= 0 { b.items[n as usize].rc } else { rc(s.x, s.y, s.x, s.y) }), b.dpi, b.d.edge, b.id.clone())
        };
        let open = !d.isApp && !d.files.is_empty() && opensFiles(&a);
        let now = unsafe { GetTickCount64() };
        if h != self.tipBar.v() || n != self.tipItem.v() {
            self.tipBar.set(h);
            self.tipItem.set(n);
            self.since.set(now);
            self.raised.set(false);
            bar.get().over = if n >= 0 && (under.kind == Kind::Window || under.kind == Kind::Pin) { n } else { -1 };
            let mut name = a.name.clone();
            for p in g_cfg.get().pinsFor(&id).iter() { if sameApp(p, &a) { name = p.name.clone(); } }
            let text = if d.isApp { tr(if isPinned(&id, &d.app) { "Already on this taskbar" } else { "Pin to this taskbar" }) }
                else if open { tr1("Open with %1", name) } else { WString::new() };
            showTip(&r, dpi, text, edge);
            wake();
        } else if !self.raised.v() && !d.isApp && n >= 0 && under.kind == Kind::Window && now - self.since.v() > 700 {
            self.raised.set(true);
            activateWindow(under.hwnd);
        }
        if d.isApp { !isPinned(&id, &d.app) as u32 } else { open as u32 }
    }
    fn leave(&self, h: HWND) {
        self.tipBar.set(HWND::default());
        showTip(&RECT::default(), 96, "", 0);
        if let Some(b) = barOf(h) { b.get().over = -1; wake(); }
    }
    // Done after the drag has ended, so the other program does not have to wait for us.
    fn drop(&self, h: HWND, s: POINT, d: &Dragged) {
        let Some(b) = barOf(h) else { return };
        let on = { let b = b.get(); itemAt(&b, onBar(&b, s)).map_or(Item::new(), |n| b.items[n].clone()) };
        let _ = g_dropped.post(h, WM_DROPPED, Dropped { on, what: d.clone() });
    }
}
static g_drops: BarDrops = BarDrops { tipBar: G::new(HWND(std::ptr::null_mut())), tipItem: G::new(-1), since: G::new(0), raised: G::new(false) };

fn dropped(mon: HMONITOR, id: &WString, x: &Dropped) {
    let win = if x.on.kind == Kind::Window { findWin(x.on.hwnd) } else { None };
    let has = win.is_some();
    let a = match win { Some(o) => o.app.clone(), None => x.on.app.clone() };
    if x.what.isApp {
        let at = if has || x.on.kind == Kind::Pin { g_cfg.get().pinsFor(id).iter().position(|p| sameApp(p, &a)) } else { None };
        pin(id, &x.what.app, at.unwrap_or(usize::MAX));
        logf!("pinned by dropping: {}", x.what.app.name);
        return;
    }
    if !opensFiles(&a) { return; }
    logf!("open {} dropped file(s) with {}", x.what.files.len() as u32, baseName(&a.target));
    if isStoreApp(&a) { launchApp(&a, mon, Some(&a), Some(&x.what.files)); return; }
    let mut run = a.clone();
    run.args.clear();
    for f in &x.what.files { let quote = if run.args.empty() { "\"" } else { " \"" }; run.args += w(quote) + f + "\""; }
    launchApp(&run, mon, Some(&a), None);
}

// ---- hiding until the mouse is at the edge ---------------------------------
fn slide(bar: &BarRef, in_: bool) {
    let comes = { let b = &mut *bar.get(); b.outTo = if in_ { 1.0 } else { 0.0 }; in_ && b.away };
    if comes {
        { let b = &mut *bar.get(); b.away = false; b.placed = RECT::default(); }
        unsafe { let _ = SetWindowPos(bar.wnd(), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
        bar.get().stale = true;
        frame(bar, seconds(), false);
        unsafe { let _ = ShowWindow(bar.wnd(), SW_SHOWNA); }
    }
    wake();
}
pub fn barsHide() -> bool {
    anyBar(|b| b.d.autoHide != 0 && b.d.none == 0)
}
// Looks where the windows are: some bars hide from them, others are opaque beside a maximized one.
pub fn barsWindows() {
    let mut other = false;
    let windows = g_windows.all();
    for b in bars() {
        let b = &mut *b.get();
        if b.d.hideWhen == 0 && b.d.solid == 0 { continue; }
        let (mut blocked, mut full) = (false, false);
        for w in &windows {
            let mut r = RECT::default();
            if w.mon != b.mon || unsafe { IsIconic(w.hwnd).as_bool() || GetWindowRect(w.hwnd, &mut r).is_err() } { continue; }
            let most = unsafe { IsZoomed(w.hwnd).as_bool() };
            full |= most;
            blocked |= most || (b.d.hideWhen == 1 && intersect(&r, &b.strip).is_some());
        }
        b.blocked = if b.d.hideWhen == 2 { full } else { blocked };
        g_fullOn.get().insert(b.id.clone(), full);
        other |= b.d.solid != 0 && b.clear == full;
        b.clear = !full;
    }
    if other { barsSync(); }
}
pub fn barsAutoHide() {
    if peeking() { return; }
    let mut p = POINT::default();
    unsafe { let _ = GetCursorPos(&mut p); }
    let start = startMenuMonitor();
    let now = unsafe { GetTickCount64() };
    let mut i = 0;
    while let Some(bar) = barNo(i) {
        i += 1;
        let mut lent = bar.get();
        let b = &mut *lent;
        if b.d.autoHide == 0 || b.d.none != 0 { continue; }
        let mut busy = b.down >= 0 || b.mon == start || (g_menuOpen.v() && g_menuMon.v() == b.mon) || previewMonitor() == b.mon ||
            trayPopupMonitor() == b.mon || panelMonitor() == b.mon || b.key >= 0;
        if b.d.hideWhen != 0 && !b.blocked { busy = true; } // nothing is in its way
        for w in g_windows.all() { busy |= w.flash && w.mon == b.mon; } // an app asks for attention
        if b.lowered && b.mon != start && b.key < 0 { busy = false; } // but not over a full-screen app
        let mut edge = b.monRc;
        if b.d.edge == 0 { edge.top = edge.bottom - 2; }
        if b.d.edge == 1 { edge.bottom = edge.top + 2; }
        if b.d.edge == 2 { edge.right = edge.left + 2; }
        if b.d.edge == 3 { edge.left = edge.right - 2; }
        let whole = union(&b.strip, &edge); // with the gap between a floating bar and the edge
        let near_ = ptIn(if b.outTo < 1.0 { &edge } else { &whole }, p) && !b.lowered;
        if !near_ { b.cameAt = 0; }
        else if !busy && b.outTo < 1.0 && b.d.showDelay != 0 {
            if b.cameAt == 0 { b.cameAt = now; }
            if now.wrapping_sub(b.cameAt) < b.d.showDelay as u64 { continue; }
        }
        if busy || near_ {
            b.leftAt = 0;
            if b.outTo < 1.0 { drop(lent); slide(&bar, true); }
        } else if b.outTo > 0.0 {
            if b.leftAt == 0 { b.leftAt = now; }
            else if now.wrapping_sub(b.leftAt) >= b.d.hideDelay as u64 { drop(lent); slide(&bar, false); }
        }
    }
}

/// A tray icon on the bar: its window and number
fn iconNo(b: &Bar, n: i32) -> Option<(HWND, u32)> { b.items.get(usize::try_from(n).ok()?).filter(|i| i.kind == Kind::Icon).map(|i| (i.hwnd, i.id)) }

unsafe extern "system" fn barProc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    const DONE: LRESULT = LRESULT(0);
    const NOTCH: i32 = WHEEL_DELTA as i32;
    let Some(bar) = barOf(h) else { return DefWindowProcW(h, msg, wp, lp) };
    let mut p = pt((lp.0 & 0xFFFF) as i16 as i32, (lp.0 >> 16 & 0xFFFF) as i16 as i32);
    let mut c = RECT::default();
    let _ = GetClientRect(h, &mut c);
    let within = ptIn(&c, p); // with a wheel message it means nothing
    if msg >= WM_MOUSEFIRST && msg <= WM_MOUSELAST { // the window can be larger than the bar: icons may reach over its edge
        if msg != WM_MOUSEWHEEL && msg != WM_MOUSEHWHEEL { let _ = ClientToScreen(h, &mut p); }
        p = onBar(&bar.get(), p);
    }
    let isAppButton = |k: Kind| k == Kind::Window || k == Kind::Pin;
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ACTIVATE => { let r = DefWindowProcW(h, msg, wp, lp); keysActive(h, wp.0 & 0xFFFF != WA_INACTIVE as usize, HWND(lp.0 as *mut c_void)); return r; }
        WM_KEYDOWN => if keysDown(&bar, VIRTUAL_KEY(wp.0 as u16)) { return DONE; },
        WM_CONTEXTMENU => { if lp.0 as i32 == -1 { keysMenu(&bar); } return DONE; }
        WM_SYSCOMMAND | WM_CLOSE => return DONE, // Alt + F4 and the like: a bar does not close
        WM_GETOBJECT => if let Some(a) = accessAnswer(h, wp, lp, &kBarTeller) { return a; },
        WM_MOUSEMOVE => {
            if !{ let b = bar.get(); b.tracking } {
                paceCheck();
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                bar.get().tracking = TrackMouseEvent(&mut t).is_ok();
            }
            let starts = {
                let b = &mut *bar.get();
                let far = b.down >= 0 && !b.dragging && ((p.x - b.downPt.x).abs() > b.px(8) || (p.y - b.downPt.y).abs() > b.px(8));
                let starts = far && b.d.lock == 0 && isAppButton(b.items[b.down as usize].kind);
                if starts { b.dragging = true; b.carriedOver = b.down; }
                starts
            };
            if starts { previewClose(); }
            let (drags, s) = { let b = bar.get(); (b.dragging, pt(p.x + b.rc.left, p.y + b.rc.top)) };
            if drags {
                let over = barAt(s);
                {
                    let b = &mut *bar.get();
                    let n = if over.as_ref() == Some(&bar) { hitItem(b, p) } else { -1 };
                    b.carried = (b.from + if b.side() { p.y } else { p.x }) as f32;
                    b.carriedOver = if n >= 0 && isAppButton(b.items[n as usize].kind) { n } else { b.down };
                }
                wake();
                SetCursor(LoadCursorW(None, if over.is_some() { IDC_HAND } else { IDC_NO }).ok());
                dropTarget(over.as_ref().filter(|o| **o != bar));
            }
            let (n, was, icons) = {
                let b = &mut *bar.get();
                let calm = !b.stirred();
                let n = mouseOn(b, p, within);
                if calm && alive(b) && b.stirred() { wake(); } // it asked for its next picture while more time between them was enough
                if (b.d.follow != 0 && (!b.fxLive || b.fxWait > 0.02)) || b.d.hoverStyle >= 4 || (b.d.faint < 100 && b.near_ < 1.0) { wake(); } // follows the mouse, not only from button to button
                (n, b.hot, [b.hot, n].map(|k| iconNo(b, k)))
            };
            if n >= 0 { iconMouse(&bar, p, msg); }
            if n != was {
                for (on, icon) in icons.into_iter().enumerate() { if let Some((icon, id)) = icon { trayHover(icon, id, on == 1); } }
                setHot(&mut bar.get(), n);
                barsHoverTick();
            }
            return DONE;
        }
        WM_MOUSELEAVE => {
            let icon = { let b = &mut *bar.get(); b.tracking = false; iconNo(b, b.hot) };
            if let Some((icon, id)) = icon { trayHover(icon, id, false); }
            { let b = &mut *bar.get(); mouseOn(b, p, false); setHot(b, -1); }
            barsHoverTick();
            return DONE;
        }
        WM_RBUTTONDOWN | WM_MBUTTONDOWN => { iconMouse(&bar, p, msg); return DONE; }
        WM_LBUTTONDOWN => {
            let (down, several, near_, twice) = {
                let b = &mut *bar.get();
                let n = hitItem(b, p);
                b.down = if iconNo(b, n).is_some() { -1 } else { n };
                (n, n >= 0 && b.items[n as usize].all.len() >= 2, b.px(4), b.d.twice)
            };
            if !several { previewBlock(); } // several windows: the preview is the answer
            if iconMouse(&bar, p, msg) { return DONE; }
            if down < 0 { // empty space
                static s_last: G<u32> = G::new(0);
                static s_where: G<POINT> = G::new(pt(0, 0));
                let now = GetMessageTime() as u32;
                let at = s_where.v();
                let second = now.wrapping_sub(s_last.v()) <= GetDoubleClickTime() && (p.x - at.x).abs() <= near_ && (p.y - at.y).abs() <= near_;
                s_last.set(if second { 0 } else { now });
                s_where.set(p);
                if second {
                    emptyAction(&bar, twice);
                    if barOf(h).is_none() { return DONE; } // starting something can let other messages in, and those can replace the bars
                }
            }
            let mut lent = bar.get();
            let b = &mut *lent;
            if b.down < 0 || b.d.clickButtons != 0 { clickOn(b, p); wake(); }
            b.downPt = p;
            b.dragging = false;
            if b.down >= 0 {
                let along = b.from + if b.side() { p.y } else { p.x };
                let tapAt = if b.side() { pt(p.x, along) } else { pt(along, p.y) };
                let n = b.down as usize;
                let a = &mut b.acts[n];
                a.press = max(a.press, 0.6); // also a quick click can be seen
                a.tap = 0.0;
                a.tapAt = tapAt;
                wake();
            }
            let holds = b.down >= 0;
            drop(lent);
            if holds { SetCapture(h); } // whoever had the mouse is told at once
            return DONE;
        }
        WM_LBUTTONUP => {
            let held = {
                let b = bar.get();
                (b.down >= 0).then(|| {
                    // A hand that clicks fast slips a little, and "show desktop" is only 8 pixels wide. Less than what starts a drag still is a click.
                    let slip = !b.dragging && (p.x - b.downPt.x).abs() <= b.px(8) && (p.y - b.downPt.y).abs() <= b.px(8);
                    (b.items[b.down as usize].clone(), b.dragging, slip || (within && hitItem(&b, p) == b.down), pt(p.x + b.rc.left, p.y + b.rc.top))
                })
            };
            let Some((it, drag, same, s)) = held else { iconMouse(&bar, p, msg); return DONE };
            cancelDrag(&bar);
            let _ = ReleaseCapture();
            if drag { dropItem(&bar, it, s); }
            else if same { clickItem(&bar, &it); }
            else if it.kind == Kind::Desktop { logf!("show desktop: the mouse went away before it was let go"); }
            refreshWindows();
            barsRepaint();
            return DONE;
        }
        WM_CAPTURECHANGED => {
            let down = { let b = bar.get(); usize::try_from(b.down).ok().map(|n| b.items[n].kind) };
            if let Some(kind) = down.filter(|_| HWND(lp.0 as *mut c_void) != h) {
                if kind == Kind::Desktop { logf!("show desktop: something else took the mouse during the click"); }
                cancelDrag(&bar);
            }
            return DONE;
        }
        WM_MBUTTONUP => { // another window of the same app, unless the design says otherwise
            let (it, empty, middle, mon, id) = { let b = bar.get(); (itemAt(&b, p).map(|n| b.items[n].clone()), b.d.emptyMiddle, b.d.middle, b.mon, b.id.clone()) };
            let Some(it) = it else { emptyAction(&bar, empty); return DONE };
            if iconMouse(&bar, p, msg) { return DONE; }
            if it.kind == Kind::Window && middle == 3 { let _ = ShowWindowAsync(it.hwnd, SW_MINIMIZE); }
            if it.kind == Kind::Window && middle == 4 { if let Some(to) = nextMonitor(&bar) { moveWindows(&it, to); } }
            if it.kind == Kind::Window && middle == 1 { let _ = PostMessageW(Some(it.hwnd), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0)); }
            if middle != 0 { return DONE; }
            if it.kind == Kind::Pin { launchApp(&it.app, mon, None, None); }
            else if let Some(w) = if it.kind == Kind::Window { findWin(it.hwnd) } else { None } { launchApp(&startable(&id, &w.app), mon, None, None); }
            return DONE;
        }
        WM_RBUTTONUP => {
            if iconMouse(&bar, p, msg) { return DONE; }
            let (it, at) = { let b = bar.get(); (itemAt(&b, p).map_or(Item::new(), |n| b.items[n].clone()), pt(p.x + b.rc.left, p.y + b.rc.top)) };
            menuFor(&bar, it, at);
            return DONE;
        }
        WM_MOUSEWHEEL => { // the volume over the sound icon, as in Windows; elsewhere what the design says
            static s_rest: G<i32> = G::new(0);
            let (over, wheel, step) = { let b = bar.get(); (itemAt(&b, p).map(|n| (b.items[n].kind, b.items[n].hwnd)), b.d.wheel, b.d.volumeStep) };
            let volume = wheel == 1 || over.is_some_and(|o| o.0 == Kind::Quick);
            if !volume && wheel < 2 { return DONE; }
            s_rest.set(s_rest.v() + (wp.0 >> 16 & 0xFFFF) as i16 as i32);
            let rest = s_rest.v();
            if !volume && wheel == 3 { // up shows the window under the mouse, down minimizes it
                if let Some((_, w)) = over.filter(|o| rest / NOTCH != 0 && o.0 == Kind::Window) {
                    if rest > 0 { if g_lastActive.v() != w || IsIconic(w).as_bool() { activateWindow(w); } } else if !IsIconic(w).as_bool() { let _ = ShowWindowAsync(w, SW_MINIMIZE); }
                }
                s_rest.set(s_rest.v() % NOTCH);
                return DONE;
            }
            if rest / NOTCH != 0 { if volume { turnVolume(rest / NOTCH * if step == 2 { 5 } else { step + 1 }); } else { nextWindow(&bar, -rest / NOTCH); } }
            s_rest.set(s_rest.v() % NOTCH);
            return DONE;
        }
        WM_DROPPED => {
            let Some(x) = g_dropped.take(wp) else { return DONE };
            let (mon, id) = { let b = bar.get(); (b.mon, b.id.clone()) };
            dropped(mon, &id, &x);
            refreshWindows();
            barsRepaint();
            return DONE;
        }
        WM_APPBAR => {
            if wp.0 == ABN_POSCHANGED as usize { SetTimer(Some(g_mainWnd.v()), 3, 500, None); }
            return DONE;
        }
        _ => {}
    }
    DefWindowProcW(h, msg, wp, lp)
}

// ---- creating bars -------------------------------------------------------
struct Spec {
    mon: HMONITOR,
    device: WString, id: WString,
    monRc: RECT, strip: RECT,
    dpi: u32,
    primary: bool,
    space: Space,
    d: Design,
}

// The program whose window is in use on that monitor, for designs of single apps.
fn exeOn(m: HMONITOR) -> WString {
    if g_designs.get().all.appDesigns.empty() { return WString::new(); }
    { let mut l = g_lastOn.get(); if l.len() > 20 { l.clear(); } }
    let monitor = |h: HWND| unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) };
    if findWin(g_lastActive.v()).is_some() { g_lastOn.get().insert(monitor(g_lastActive.v()).0 as isize, g_lastActive.v()); }
    let last = g_lastOn.get().get(&(m.0 as isize)).copied();
    let w = last.and_then(findWin);
    match w {
        Some(w) if !unsafe { IsIconic(w.hwnd).as_bool() } && monitor(w.hwnd) == m => lower(baseName(&w.app.target)),
        _ => WString::new(),
    }
}
unsafe extern "system" fn wantedOn(m: HMONITOR, _: HDC, _: *mut RECT, p: LPARAM) -> BOOL {
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if !GetMonitorInfoW(m, &raw mut mi as *mut MONITORINFO).as_bool() { return BOOL(1); }
    let device = WString::upTo0(&mi.szDevice);
    let id = stableId(&device);
    let mut d = g_designs.get().now(&id, &exeOn(m));
    if contrastNow().is_some() { plainDesign(&mut d); }
    if d.solid != 0 && d.opacity < 100 && *g_fullOn.get().entry(id.clone()).or_insert(false) { d.opacity = if blurs(&d) { 99 } else { 100 }; } // without blur Windows would have to make another window
    (*(p.0 as *mut Vec<Spec>)).push(Spec { mon: m, device, id, monRc: mi.monitorInfo.rcMonitor, strip: RECT::default(), dpi: dpiOf(m), primary: mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        space: Space::AppBar, d });
    BOOL(1)
}
fn wanted() -> Vec<Spec> {
    let mut v: Vec<Spec> = vec![];
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(wantedOn), LPARAM(&raw mut v as isize)); }
    let mut any = false;
    for s in &v { any |= s.d.none == 0; }
    for s in v.iter_mut() { // one bar has to stay
        if !any && s.primary { s.d.none = 0; }
        if s.d.none != 0 { s.d.autoHide = 1; } // for everything else it is a bar that hides itself and never comes out
    }
    let bars = windowsTaskbars();
    let autoHide = windowsTaskbarAutoHides();
    for s in v.iter_mut() {
        let m = s.monRc;
        let mut thick = mulDiv(s.d.height, s.dpi as i32, 96);
        let gap = mulDiv(s.d.away, s.dpi as i32, 96);
        let forced = g_needAppbar.get().contains(&s.device);
        let (mut theirs, mut fits) = (false, false);
        for t in &bars {
            let high = t.rc.bottom - t.rc.top;
            if t.mon != s.mon || autoHide || t.rc.bottom != m.bottom || t.rc.left != m.left || t.rc.right != m.right ||
                high >= (m.bottom - m.top) / 3 || high < 24 { continue; }
            theirs = true; // Windows keeps space for its own taskbar at the bottom: sit exactly there if it fits
            if (high - thick).abs() <= 2 { thick = high; fits = s.d.edge == 0 && gap == 0 && s.d.autoHide == 0 && s.d.reserve != 0; }
        }
        s.strip = m;
        if s.d.edge == 0 { s.strip.bottom -= gap; s.strip.top = s.strip.bottom - thick; }
        if s.d.edge == 1 { s.strip.top += gap; s.strip.bottom = s.strip.top + thick; }
        if s.d.edge == 2 { s.strip.left += gap; s.strip.right = s.strip.left + thick; }
        if s.d.edge == 3 { s.strip.right -= gap; s.strip.left = s.strip.right - thick; }
        if theirs && !(forced && fits) { s.space = if fits { Space::InPlace } else { Space::Ours }; }
        else if s.d.autoHide != 0 || s.d.reserve == 0 { s.space = Space::Ours; }
    }
    v
}

fn reserve(bar: &BarRef) {
    const edges: [u32; 4] = [ABE_BOTTOM, ABE_TOP, ABE_LEFT, ABE_RIGHT];
    let mut d = APPBARDATA::default();
    d.cbSize = size_of::<APPBARDATA>() as u32;
    d.hWnd = bar.wnd();
    d.uCallbackMessage = WM_APPBAR;
    unsafe { SHAppBarMessage(ABM_NEW, &mut d); }
    let b = bar.get();
    d.uEdge = edges[b.d.edge as usize];
    let mut want = b.strip; // up to the very edge, whatever Explorer suggests
    let gap = b.px(b.d.away);
    if b.d.edge == 0 { want.top -= gap; want.bottom = b.monRc.bottom; }
    if b.d.edge == 1 { want.bottom += gap; want.top = b.monRc.top; }
    if b.d.edge == 2 { want.right += gap; want.left = b.monRc.left; }
    if b.d.edge == 3 { want.left -= gap; want.right = b.monRc.right; }
    d.rc = want;
    drop(b);
    unsafe { SHAppBarMessage(ABM_QUERYPOS, &mut d); }
    d.rc = want;
    unsafe { SHAppBarMessage(ABM_SETPOS, &mut d); }
}

// Blur has no official switch for windows like this one. If Windows ever drops it, the
// bar is simply see-through.
fn blurBehind(wnd: HWND, d: &Design) {
    if !blurs(d) { return; }
    #[repr(C)] struct Policy { state: i32, flags: i32, colour: u32, animation: i32 }
    #[repr(C)] struct Data { what: i32, data: *mut c_void, size: usize }
    type Fn = unsafe extern "system" fn(HWND, *mut Data) -> BOOL;
    static s_set: L<Option<Fn>> = L::new(|| unsafe {
        GetProcAddress(GetModuleHandleW(windows::core::w!("user32.dll")).unwrap_or_default(), windows::core::s!("SetWindowCompositionAttribute")).map(|f| std::mem::transmute::<_, Fn>(f))
    });
    let mut p = Policy { state: 4 /* acrylic */, flags: 0, colour: 0x01000000, animation: 0 };
    let mut a = Data { what: 19 /* accent policy */, data: &raw mut p as *mut c_void, size: size_of::<Policy>() };
    unsafe {
        if let Some(set) = *s_set.get() { let _ = set(wnd, &mut a); }
        // Windows rounds blurred windows only a little, and draws a line around them. So the
        // window is cut to the shape of the design instead.
        let square: u32 = 1 /* DWMWCP_DONOTROUND */;
        let none: u32 = 0xFFFFFFFE /* DWMWA_COLOR_NONE */;
        let _ = DwmSetWindowAttribute(wnd, DWMWINDOWATTRIBUTE(33) /* DWMWA_WINDOW_CORNER_PREFERENCE */, &raw const square as *const c_void, 4);
        let _ = DwmSetWindowAttribute(wnd, DWMWINDOWATTRIBUTE(34) /* DWMWA_BORDER_COLOR */, &raw const none as *const c_void, 4);
    }
}
pub(super) fn cutToShape(b: &mut Bar, z: SIZE) {
    if b.d.corner == 0 || !blurs(&b.d) || (z.cx == b.cut.cx && z.cy == b.cut.cy) { return; }
    b.cut = z;
    let d = min(b.px(b.d.corner) * 2, min(z.cx, z.cy));
    unsafe { SetWindowRgn(b.wnd, Some(CreateRoundRectRgn(0, 0, z.cx + 1, z.cy + 1, d, d)), false); }
}

fn create(s: &Spec) {
    let mut b = Bar::default();
    b.mon = s.mon;
    b.device = s.device.clone();
    b.id = s.id.clone();
    b.monRc = s.monRc;
    b.strip = s.strip;
    b.rc = s.strip;
    b.dpi = s.dpi;
    b.primary = s.primary;
    b.space_ = s.space;
    b.d = s.d.clone();
    b.theme = themeOf(&s.d);
    if s.d.none != 0 { b.out = 0.0; b.outTo = 0.0; b.away = true; }
    else { b.out = if moves(&b.d) { 0.05 } else { 1.0 }; } // it slides in
    b.wnd = unsafe { CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED, windows::core::w!("RustyBar.Bar"), &HSTRING::from(APP_NAME), WS_POPUP,
        s.strip.left, s.strip.top, s.strip.right - s.strip.left, s.strip.bottom - s.strip.top, None, None, Some(g_inst.v()), None).unwrap_or_default() };
    let bar = BarRef::new(b);
    barAdd(bar.clone());
    paceNew();
    if s.space == Space::AppBar { reserve(&bar); }
    acceptDrops(bar.wnd(), &g_drops);
    blurBehind(bar.wnd(), &s.d);
    if s.d.none == 0 {
        frame(&bar, seconds(), false);
        unsafe { let _ = ShowWindow(bar.wnd(), SW_SHOWNA); }
        wake();
    }
    let r = bar.get().rc;
    const how: [&str; 3] = ["in place of the Windows taskbar", "own space", "space set by us"];
    logf!("bar on {}: {},{}-{},{} dpi {}{} ({}{})", s.device, r.left, r.top, r.right, r.bottom, s.dpi,
        if s.primary { " main" } else { "" }, how[s.space as usize], if s.d.none != 0 { ", not shown" } else if s.d.autoHide != 0 { ", hides itself" } else { "" });
}

pub fn barsDestroy() {
    let (took, handed) = (g_took.v(), g_handed.v());
    if took.n != 0 { logf!("bar pictures: {}, {:.2} ms each, longest {:.1} (picture {}); of that Windows: {}, {:.2} ms each", took.n, took.each(), took.most * 1000.0, took.which, handed.n, handed.each()); }
    g_took.set(Took::new());
    g_handed.set(Took::new());
    previewClose();
    trayPopupClose();
    panelClose();
    let old = barsTake(); // they stay whole until the last function that uses one is done
    g_covered.set(false);
    for b in &old {
        if { let b = b.get(); b.space_ == Space::AppBar } {
            let mut d = APPBARDATA::default();
            d.cbSize = size_of::<APPBARDATA>() as u32;
            d.hWnd = b.wnd();
            unsafe { SHAppBarMessage(ABM_REMOVE, &mut d); }
        }
        refuseDrops(b.wnd());
        unsafe { let _ = DestroyWindow(b.wnd()); }
    }
}

/// In the middle of a click, which would be lost with the windows of the bars. The button that went down or up can still wait
/// behind the message that is being answered, so it is not enough to ask whether it is down now.
fn clickWaits() -> bool {
    static s_up: G<u64> = G::new(0); // since when no button is down any more, though a bar has not heard of it
    unsafe {
        if (GetQueueStatus(QS_MOUSEBUTTON) >> 16) & QS_MOUSEBUTTON.0 != 0 { return true; }
        if !anyBar(|b| b.down >= 0) { s_up.set(0); return false; }
        let now = GetTickCount64();
        if (GetAsyncKeyState(VK_LBUTTON.0 as i32) | GetAsyncKeyState(VK_RBUTTON.0 as i32)) as u16 & 0x8000 != 0 { s_up.set(0); return true; } // the right one is the left one for some people
        if s_up.v() == 0 { s_up.set(now); }
        now - s_up.v() < 500 // it will not come any more
    }
}

fn onlyOpacity(a: &Design, b: &Design) -> bool { let both = blurs(a) && blurs(b); let mut b = b.clone(); b.opacity = a.opacity; both && same(a, &b) }
pub fn barsSync() {
    keysSync();
    let v = wanted();
    let all = bars();
    let every = |is: &dyn Fn(&Bar, &Spec) -> bool| v.len() == all.len() && all.iter().zip(&v).all(|(b, s)| is(&b.get(), s));
    let still = every(&|b, s|
        b.mon == s.mon && b.device == s.device && b.dpi == s.dpi && b.primary == s.primary &&
        b.space_ == s.space && sameRect(&b.monRc, &s.monRc) && sameRect(&b.strip, &s.strip) && same(&b.d, &s.d));
    if still || v.is_empty() { return; }
    if clickWaits() { unsafe { SetTimer(Some(g_mainWnd.v()), 3, 30, None); } return; } // a little later is soon enough
    // Only another design or another place on the same monitors: the windows stay, and everything moves over.
    let keep = every(&|b, s|
        b.mon == s.mon && b.device == s.device && b.dpi == s.dpi && b.primary == s.primary && (b.space_ == s.space || (b.space_ != Space::AppBar && s.space != Space::AppBar)) &&
        sameRect(&b.monRc, &s.monRc) && ((!blurs(&b.d) && !blurs(&s.d)) || onlyOpacity(&b.d, &s.d)) && b.d.edge == s.d.edge && b.d.autoHide == s.d.autoHide && b.d.none == s.d.none && b.down < 0);
    if keep {
        for (i, s) in v.iter().enumerate() {
            let Some(bar) = barNo(i) else { break };
            let moved = {
                let b = &mut *bar.get();
                let moved = !sameRect(&b.strip, &s.strip) || b.d.away != s.d.away;
                b.strip = s.strip;
                b.space_ = s.space;
                b.d = s.d.clone();
                b.theme = themeOf(&b.d);
                b.gives = 0;
                moved
            };
            if moved && s.space == Space::AppBar { reserve(&bar); }
            repaint(&mut bar.get());
        }
        paceNew();
        logf!("another design");
        return;
    }
    barsDestroy();
    refreshWindows();
    for s in &v { create(s); }
    if !peeking() { hideWindowsTaskbars(); }
    barsRepaint();
}
pub fn barsDesignChanged() {
    languageLoad();
    looksForget();
    g_designs.get().loadShown();
    loadTheme();
    barsSync();
    barsRepaint();
}
pub fn barsPreviewCheck() { if g_previewing.v() && designerWindow().0.is_null() { logf!("the designer is gone, its preview ends"); endPreview(); barsDesignChanged(); } }
pub fn openDesigner(monitor: &WString, settings: bool) {
    let args = w(if settings { "--settings \"" } else { "--design \"" }) + monitor + "\"";
    unsafe { ShellExecuteW(None, PCWSTR::null(), &exePath().h(), &args.h(), PCWSTR::null(), SW_SHOWNORMAL); }
}
pub fn barsRebuild() {
    if clickWaits() { rebuildSoon(30); return; }
    loadTheme();
    g_needAppbar.get().clear();
    barsDestroy();
    barsSync();
}

// A video or game that fills a monitor must cover that monitor's bar, and only that one.
// On which bars' monitors the front window fills the screen. One look at all windows does for all bars.
struct Below { wnd: HWND, mon: HMONITOR, monRc: RECT, full: bool, done: bool } // wnd: the bar's
struct Ctx { all: Vec<Below>, left: usize }
unsafe extern "system" fn lookBelow(h: HWND, p: LPARAM) -> BOOL { // front to back
    let c = &mut *(p.0 as *mut Ctx);
    if !IsWindowVisible(h).as_bool() { return BOOL(1); }
    let mut r = RECT::default();
    let _ = GetWindowRect(h, &mut r);
    let mut mon = HMONITOR::default();
    let mut app: Option<bool> = None; // not known yet
    for l in c.all.iter_mut() {
        if l.done { continue; }
        let m = l.monRc;
        // "Show desktop" does not minimize every game: it puts the desktop in front of it.
        if intersect(&r, &m).is_some_and(|both| sameRect(&both, &m)) {
            let k = className(h);
            if (k == "Progman" || k == "WorkerW") && !isCloaked(h) { l.done = true; c.left -= 1; continue; }
        }
        if app.is_none() {
            app = Some(!IsIconic(h).as_bool() && { mon = MonitorFromWindow(h, MONITOR_DEFAULTTONULL); !mon.0.is_null() } && isAppWindow(h, false));
        }
        if app != Some(true) || mon != l.mon { continue; }
        l.full = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
        // Beside a bar that hides itself, an ordinary maximized window is just as large.
        if IsZoomed(h).as_bool() && GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0 { l.full = false; }
        l.done = true; // only the front window counts
        c.left -= 1;
    }
    BOOL((c.left > 0) as i32)
}
fn barsBelow(start: HMONITOR) {
    let mut c = Ctx { all: vec![], left: 0 };
    for b in bars() { let b = b.get(); if b.mon != start && b.key < 0 { c.all.push(Below { wnd: b.wnd, mon: b.mon, monRc: b.monRc, full: false, done: false }); } } // the bar comes back while Start is open over a game, or for the keyboard
    c.left = c.all.len();
    if c.left != 0 { unsafe { let _ = EnumWindows(Some(lookBelow), LPARAM(&raw mut c as isize)); } }
    let mut i = 0;
    while let Some(b) = barNo(i) {
        i += 1;
        let full = c.all.iter().any(|l| l.wnd == b.wnd() && l.full);
        let (was, mon) = { let b = b.get(); (b.lowered, b.mon) };
        if full == was { continue; }
        b.get().lowered = full;
        g_covered.set(anyBar(|b| b.lowered));
        wake(); // what moves behind the buttons may go on
        logf!("the bar on the {} {}", monitorLabel(mon, true), if full { "makes room for a full screen" } else { "is back in front" });
        unsafe { let _ = SetWindowPos(b.wnd(), Some(if full { HWND_BOTTOM } else { HWND_TOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
    }
}
// Another program's window over the bar takes its clicks. One that is only a thin strip, such as a hidden one along the
// edge of the screen, belongs to nothing that a person can see, so the bar goes in front of it again. pressed: the mouse
// button has just gone down there, and "show desktop" does what that click was meant for.
pub fn barsCovered(pressed: bool) {
    static told: G<BTreeSet<WString>> = G::new(BTreeSet::new());
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
        let Some(bar) = bars().into_iter().find(|b| { let b = b.get(); ptIn(&b.rc, p) && !b.lowered && !b.away && !b.peeking && b.out >= 1.0 && b.down < 0 }) else { return };
        let h = GetAncestor(WindowFromPoint(p), GA_ROOT);
        let (mut pid, mut r) = (0u32, RECT::default());
        GetWindowThreadProcessId(h, Some(&mut pid));
        if h.0.is_null() || pid == GetCurrentProcessId() || GetWindowRect(h, &mut r).is_err() { return; }
        let (it, thin, mon, on) = {
            let b = bar.get();
            (itemAt(&b, onBar(&b, p)).map(|n| b.items[n].clone()), min(r.right - r.left, r.bottom - r.top) <= b.px(12), b.mon, b.monRc)
        };
        let what = className(h) + " of " + baseName(&appOf(h).target);
        let new = { let mut t = told.get(); t.len() < 40 && t.insert(what.clone()) };
        if new {
            logf!("over the bar on the {} at {},{}: {}, {}x{}", monitorLabel(mon, true), p.x - on.right, p.y - on.bottom, what, r.right - r.left, r.bottom - r.top);
        }
        if !thin { return; }
        let _ = SetWindowPos(bar.wnd(), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        if let Some(it) = it.filter(|i| pressed && i.kind == Kind::Desktop) { clickItem(&bar, &it); }
    }
}
pub fn barsFullscreen() { barsBelow(startMenuMonitor()); }

// What windows may use when the bar is not where Windows keeps space. Space that other
// docked programs took stays theirs.
fn keepSpace(bar: &BarRef, now: &RECT) {
    let mut lent = bar.get();
    let b = &mut *lent;
    let mut want = b.monRc;
    let last = g_given.get().get(&b.device).copied();
    if last.is_none_or(|l| now.left != l.left) { want.left = now.left; }
    if last.is_none_or(|l| now.top != l.top) { want.top = now.top; }
    if last.is_none_or(|l| now.right != l.right) { want.right = now.right; }
    if b.d.reserve != 0 && b.d.autoHide == 0 {
        let gap = b.px(b.d.away);
        if b.d.edge == 0 { want.bottom = b.strip.top - gap; }
        if b.d.edge == 1 { want.top = max(want.top, b.strip.bottom + gap); }
        if b.d.edge == 2 { want.left = max(want.left, b.strip.right + gap); }
        if b.d.edge == 3 { want.right = min(want.right, b.strip.left - gap); }
    }
    let t = unsafe { GetTickCount64() };
    if sameRect(&want, now) || (b.gives >= 5 && t.wrapping_sub(b.gaveAt) < 30000) { return; }
    b.gives += 1;
    b.gaveAt = t;
    g_given.get().insert(b.device.clone(), want);
    drop(lent);
    setWorkArea(&want); // every window hears of it
}

pub fn barsTick() {
    if peeking() {
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); }
        let now = unsafe { GetTickCount64() };
        for b in bars() {
            let b = b.get();
            if b.peeking && p.y >= b.rc.top - b.px(300) && ptIn(&b.monRc, p) { g_peekIdle.set(now + 3000); }
        }
        if now > g_peekIdle.v() { peek(false); }
    } else { hideWindowsTaskbars(); }

    barsFullscreen();
    clearedLook();
    static s_misses: G<i32> = G::new(0);
    let mut miss = false;
    let mut i = 0;
    while let Some(b) = barNo(i) {
        i += 1;
        let (mon, space, device, r) = { let b = b.get(); (b.mon, b.space_, b.device.clone(), rc(b.monRc.left, b.monRc.top, b.monRc.right, b.strip.top)) };
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe { let _ = GetMonitorInfoW(mon, &mut mi); }
        if space == Space::Ours { keepSpace(&b, &mi.rcWork); }
        else if g_given.get().remove(&device).is_some() { // back to the usual place: so is the space
            if space == Space::InPlace { setWorkArea(&r); }
        } else if space == Space::InPlace && mi.rcWork.bottom > r.bottom {
            // Hiding the Windows taskbar should leave its space reserved. If not, reserve our own.
            miss = true;
            if s_misses.v() >= 3 { g_needAppbar.get().push(device); }
        }
    }
    s_misses.set(if miss { s_misses.v() + 1 } else { 0 });
}

pub fn barsInit(inst: HINSTANCE) {
    g_inst.set(inst);
    let mut wc = WNDCLASSW::default();
    wc.lpfnWndProc = Some(barProc);
    wc.hInstance = inst;
    unsafe {
        wc.hCursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        wc.lpszClassName = windows::core::w!("RustyBar.Bar");
        RegisterClassW(&wc);
    }
    loadTheme();
}

pub fn barsReport() {
    let mut t = WString::new();
    let place = |r: &RECT| ws!("{}\t{}\t{}\t{}", r.left, r.top, r.right, r.bottom);
    let mut n = 0;
    while let Some(bar) = barNo(n) {
        n += 1;
        if { let b = bar.get(); b.stale } { layout(&bar); }
        let b = bar.get();
        t += "bar\t";
        t += place(&b.rc);
        t += ws!("\t{}", b.dpi) + if b.away { "\taway\n" } else { "\tshown\n" };
        for i in &b.items {
            let w = if i.kind == Kind::Window { findWin(i.hwnd) } else { None };
            let r = rc(i.rc.left + b.rc.left, i.rc.top + b.rc.top, i.rc.right + b.rc.left, i.rc.bottom + b.rc.top);
            t += "item\t";
            t += place(&r);
            t += ws!("\t{}\t", i.kind as i32) + baseName(match &w { Some(w) => &w.app.target, None => &i.app.target }) + ws!("\t{}\n", i.all.len());
        }
    }
    writeText(dataDir() + "\\report.txt", t);
}

