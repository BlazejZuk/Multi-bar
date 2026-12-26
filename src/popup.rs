//! Port of src/popup.cpp
//! Our small windows (previews, panels, the hidden icons) come in and leave softly and glide to a new place.
use crate::common::*;
use std::sync::{mpsc, Mutex, OnceLock};
use windows::Win32::Graphics::Dwm::DwmUnregisterThumbnail;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;

#[derive(Clone)]
struct Soft {
    window: HWND,
    from: RECT, to: RECT,
    length: f64,           // seconds
    in_: bool, out: bool,  // it fades in, or out and is gone then
    pictures: Vec<HTHUMBNAIL>,
    wait: i32,             // pictures of the monitor to let pass: Windows needs a moment for a new window
    x: f32,                // how far it is, 0 to 1
    last: f64,
}
static g_soft: G<Vec<Soft>> = G::new(Vec::new());
#[derive(Clone, Copy)]
struct Kept { window: HWND, size: SIZE, dc: HDC, bmp: HBITMAP, old: HGDIOBJ }
impl Kept { const fn new() -> Self { const N: *mut std::ffi::c_void = std::ptr::null_mut(); Kept { window: HWND(N), size: sz(0, 0), dc: HDC(N), bmp: HBITMAP(N), old: HGDIOBJ(N) } } }
static g_kept: G<Kept> = G::new(Kept::new()); // the picture of the one that glides
fn drop() {
    let k = g_kept.v();
    if k.dc.0.is_null() { return; }
    unsafe {
        SelectObject(k.dc, k.old);
        let _ = DeleteObject(k.bmp.into());
        let _ = DeleteDC(k.dc);
    }
    g_kept.set(Kept::new());
}

fn put(h: HWND, r: &RECT, show: bool) {
    unsafe { let _ = SetWindowPos(h, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, if show { SWP_NOACTIVATE | SWP_SHOWWINDOW } else { SWP_NOACTIVATE }); }
}
/// Number i of g_soft. All of it is copied out before Windows is called, because that can come back here.
fn step(i: usize, now: f64) -> bool { // true when it is done
    let s = &mut g_soft.get()[i];
    let passed = min(now - s.last, 1.0 / 55.0); // after a hiccup it goes on where it was, instead of jumping
    s.last = now;
    let waits = s.wait > 0;
    s.wait -= 1;
    if waits { return false; }
    s.x = min(1.0f32, s.x + (passed / s.length) as f32);
    let mut x = s.x;
    let mut k = 1.0 - (1.0 - x) * (1.0 - x) * (1.0 - x);
    if k > 0.998f32 { x = 1.0; k = 1.0; } // nobody would see the rest
    let (window, from, to, in_, out) = (s.window, s.from, s.to, s.in_, s.out);
    unsafe {
        if in_ || out { let _ = SetLayeredWindowAttributes(window, COLORREF(0), (255.0 * (if out { 1.0 - x } else { k }) + 0.5f32) as u8, LWA_ALPHA); }
        if !out {
            let mid = |a: i32, b: i32| (a as f32 + (b - a) as f32 * k).round() as i32;
            let r = rc(mid(from.left, to.left), mid(from.top, to.top), mid(from.right, to.right), mid(from.bottom, to.bottom));
            let mut was = RECT::default();
            let _ = GetWindowRect(window, &mut was);
            if !sameRect(&r, &was) { put(window, &r, false); }
            if r.right - r.left != was.right - was.left || r.bottom - r.top != was.bottom - was.top { let _ = InvalidateRect(Some(window), None, false); }
        }
    }
    x >= 1.0
}
fn leave(s: &Soft) {
    unsafe {
        for t in &s.pictures { let _ = DwmUnregisterThumbnail(*t); }
        let _ = DestroyWindow(s.window);
    }
}
fn forget(h: HWND) {
    g_soft.get().retain(|s| s.window != h);
    if g_kept.v().window == h { drop(); }
}

pub fn softPlace(h: HWND, to: &RECT, edge: i32) {
    let to = *to;
    unsafe {
        let first = !IsWindowVisible(h).as_bool();
        for s in g_soft.get().iter() { if s.window == h && sameRect(&s.to, &to) { return; } }
        let mut from = RECT::default();
        let _ = GetWindowRect(h, &mut from);
        if !first && sameRect(&from, &to) { return; }
        let mut in_ = first;
        for s in g_soft.get().iter() { if s.window == h { in_ |= s.in_; } }
        forget(h);
        if !moves(&g_designs.get().all) {
            if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 != 0 { let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA); }
            put(h, &to, true);
            return;
        }
        if first { // from a little nearer to the bar
            let d = max(1, (8 * dpiOf(MonitorFromRect(&to, MONITOR_DEFAULTTONEAREST)) / 96) as i32);
            let (dx, dy) = (if edge == 2 { -d } else if edge == 3 { d } else { 0 }, if edge == 0 { d } else if edge == 1 { -d } else { 0 });
            from = rc(to.left + dx, to.top + dy, to.right + dx, to.bottom + dy);
            SetWindowLongW(h, GWL_EXSTYLE, GetWindowLongW(h, GWL_EXSTYLE) | WS_EX_LAYERED.0 as i32);
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA);
            put(h, &from, true);
            let _ = InvalidateRect(Some(h), None, false);
            let _ = UpdateWindow(h); // the slow part comes before the first step, while nothing can be seen yet
        }
        g_soft.get().push(Soft { window: h, from, to, length: 0.15, in_, out: false, pictures: vec![], wait: if first { 2 } else { 0 }, x: 0.0, last: seconds() });
    }
    frameNext(0.0);
}
pub fn softClose(h: HWND, pictures: &[HTHUMBNAIL]) {
    forget(h);
    let s = Soft { window: h, from: RECT::default(), to: RECT::default(), length: 0.09, in_: false, out: true, pictures: pictures.to_vec(), wait: 0, x: 0.0, last: seconds() };
    unsafe {
        if !moves(&g_designs.get().all) || !IsWindowVisible(h).as_bool() { leave(&s); return; }
        // It is as good as gone: clicks go to what is below.
        SetWindowLongW(h, GWL_EXSTYLE, GetWindowLongW(h, GWL_EXSTYLE) | (WS_EX_LAYERED | WS_EX_TRANSPARENT).0 as i32);
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
    }
    g_soft.get().push(s);
    frameNext(0.0);
}
pub fn softSize(h: HWND) -> RECT {
    for s in g_soft.get().iter() { if s.window == h && !s.out { return rc(0, 0, s.to.right - s.to.left, s.to.bottom - s.to.top); } }
    let mut c = RECT::default();
    unsafe { let _ = GetClientRect(h, &mut c); }
    c
}
pub fn softRedraw(h: HWND) {
    if g_kept.v().window == h { drop(); }
    unsafe { let _ = InvalidateRect(Some(h), None, false); }
}
pub fn softPaint(h: HWND, draw: fn(HDC, &RECT)) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let target = BeginPaint(h, &mut ps);
        let full = softSize(h);
        let mut now = RECT::default();
        let _ = GetClientRect(h, &mut now);
        let k = g_kept.v();
        if k.window != h || k.size.cx != full.right || k.size.cy != full.bottom {
            drop();
            let dc = CreateCompatibleDC(Some(target));
            let bmp = CreateCompatibleBitmap(target, full.right, full.bottom);
            let old = SelectObject(dc, bmp.into());
            g_kept.set(Kept { window: h, size: sz(full.right, full.bottom), dc, bmp, old });
            draw(dc, &full);
        }
        let _ = BitBlt(target, 0, 0, min(now.right, full.right), min(now.bottom, full.bottom), Some(g_kept.v().dc), 0, 0, SRCCOPY);
        if !sameRect(&now, &full) { // on its way it is larger or smaller than the picture
            let rgb = |r: i32, g: i32, b: i32| COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16);
            let back = g_theme.v().bg;
            let bg = CreateSolidBrush(rgb(back.GetR(), back.GetG(), back.GetB()));
            let (right, below) = (rc(full.right - 1, 0, now.right, now.bottom), rc(0, full.bottom - 1, now.right, now.bottom));
            if now.right > full.right { FillRect(target, &right, bg); }
            if now.bottom > full.bottom { FillRect(target, &below, bg); }
            let _ = DeleteObject(bg.into());
            let mix = |c: i32| (c * 165 + 128 * 90) / 255;
            let edge = CreateSolidBrush(rgb(mix(back.GetR()), mix(back.GetG()), mix(back.GetB())));
            FrameRect(target, &now, edge);
            let _ = DeleteObject(edge.into());
        }
        if !softMoves(h) { drop(); }
        let _ = EndPaint(h, &ps);
    }
}
pub fn softMoves(h: HWND) -> bool { g_soft.get().iter().any(|s| s.window == h) }
pub fn softFrame() {
    let now = seconds();
    let mut gone: Vec<Soft> = vec![];
    let mut i = 0;
    while i < g_soft.get().len() {
        if !step(i, now) { i += 1; continue; }
        if i >= g_soft.get().len() { break; } // a window can take itself out while it is moved
        let s = g_soft.get().remove(i);
        if s.out { gone.push(s); }
    }
    for s in &gone { leave(s); }
    if !g_soft.get().is_empty() { frameNext(barsPace()); }
}

// ---- a click anywhere else closes the small windows that stay open ---------------------------
// While Windows tells us about the mouse, every movement waits for the thread that listens. So that is one of
// its own, as for the Windows key, and a busy bar cannot hold up the mouse.
static g_toTell: Mutex<Vec<(usize, u32)>> = Mutex::new(Vec::new()); // the windows, and the message that each of them wants
unsafe extern "system" fn mouseHook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && matches!(wp.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
        let p = (*(lp.0 as *const MSLLHOOKSTRUCT)).pt;
        for &(h, msg) in g_toTell.lock().unwrap().iter() { let _ = PostMessageW(Some(HWND(h as *mut _)), msg, WPARAM(p.x as isize as usize), LPARAM(p.y as isize)); }
    }
    CallNextHookEx(None, code, wp, lp)
}
fn listen() { // begins or ends it, whatever the list asks for
    static thread: OnceLock<u32> = OnceLock::new();
    let id = *thread.get_or_init(|| {
        let (tell, ready) = mpsc::channel();
        std::thread::spawn(move || unsafe {
            let mut m = MSG::default();
            let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE); // from here on it can be sent messages
            let _ = tell.send(GetCurrentThreadId());
            let mut hook: Option<HHOOK> = None;
            while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                let want = !g_toTell.lock().unwrap().is_empty();
                if want && hook.is_none() { hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouseHook), Some(HINSTANCE(GetModuleHandleW(None).unwrap_or_default().0)), 0).ok(); }
                else if !want { if let Some(h) = hook.take() { let _ = UnhookWindowsHookEx(h); } }
            }
        });
        ready.recv().unwrap_or(0)
    });
    unsafe { let _ = PostThreadMessageW(id, WM_APP, WPARAM(0), LPARAM(0)); }
}
/// From now on that window gets this message for every mouse button that goes down anywhere, with the place in wp and lp
pub fn clicksTell(h: HWND, msg: u32) { clicksForgotten(h); g_toTell.lock().unwrap().push((h.0 as usize, msg)); listen(); }
pub fn clicksForget(h: HWND) { clicksForgotten(h); listen(); }
fn clicksForgotten(h: HWND) { g_toTell.lock().unwrap().retain(|w| w.0 != h.0 as usize); }
