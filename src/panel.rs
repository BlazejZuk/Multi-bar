//! Port of src/panel.cpp
//! The window for panels beside a button of the bar, such as the one for sound and the calendar. Windows' own
//! only open on the main monitor, and cut themselves off when moved to one with other scaling.
use crate::common::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};

static g_wnd: G<HWND> = G::new(HWND(std::ptr::null_mut()));
static g_kind: G<Option<&'static PanelKind>> = G::new(None);
static g_mon: G<HMONITOR> = G::new(HMONITOR(std::ptr::null_mut()));
static g_dpi: G<u32> = G::new(96);
static g_anchor: G<RECT> = G::new(rc(0, 0, 0, 0));
static g_edge: G<i32> = G::new(0);
static g_tracking: G<bool> = G::new(false);
static g_mouse: G<POINT> = G::new(pt(-1, -1));
const WM_CLICKED: u32 = WM_APP + 2;

fn wnd() -> Option<HWND> { let h = g_wnd.v(); if h.0.is_null() { None } else { Some(h) } }

pub fn panelPx(v: i32) -> i32 { mulDiv(v, g_dpi.v() as i32, 96) }
pub fn panelMouse() -> POINT { g_mouse.v() } // -1,-1 when it is elsewhere
pub fn panelPaint() { if let Some(h) = wnd() { softRedraw(h); } }
pub fn panelGlyph(g: &Graphics, c: u16, r: &RECT, size: f32, col: Color) {
    if haveGlyphs() { drawText(g, WString(vec![c]), r, glyphFont(), size, false, col, 1, false); return; }
    let p = Pen::new(col, panelPx(3) as f32 / 2.0);
    g.DrawEllipse(&p, ((r.left + r.right) as f32 - size * 0.6) / 2.0, ((r.top + r.bottom) as f32 - size * 0.6) / 2.0, size * 0.6, size * 0.6);
}
pub fn panelPlace() {
    if wnd().is_none() { return; }
    let z = match g_kind.v().and_then(|k| k.build) { Some(build) => build(), None => return };
    let at = beside(&g_anchor.v(), g_edge.v(), g_mon.v(), z, panelPx(10));
    panelPaint();
    let h = g_wnd.v();
    let mut was = RECT::default();
    unsafe {
        let _ = GetWindowRect(h, &mut was);
        if was.left != at.x || was.top != at.y || was.right - was.left != z.cx || was.bottom - was.top != z.cy || !IsWindowVisible(h).as_bool() {
            softPlace(h, &rc(at.x, at.y, at.x + z.cx, at.y + z.cy), g_edge.v());
        }
    }
    if smallIn(h) { smallLook(); }
}

fn paint(dc: HDC, c: &RECT) {
    let g = Graphics::fromHDC(dc);
    g.SetSmoothingMode(SmoothingModeAntiAlias);
    g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
    g.SetTextRenderingHint(TextRenderingHintClearTypeGridFit);
    let bg = SolidBrush::new(g_theme.get().bg);
    g.FillRectangle(&bg, 0, 0, c.right, c.bottom);
    let edge = Pen::new(g_theme.v().line, 1.0);
    g.DrawRectangle(&edge, 0, 0, c.right - 1, c.bottom - 1);
    if let Some(f) = g_kind.v().and_then(|k| k.paint) { f(&g, c); }
    smallRing(&g, g_wnd.v(), g_dpi.v());
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let mut p = pt(lp.0 as u16 as i16 as i32, (lp.0 >> 16) as u16 as i16 as i32);
    if wnd() != Some(h) { return DefWindowProcW(h, msg, wp, lp); } // on its way in or out
    match msg {
        WM_PAINT => { softPaint(h, paint); return LRESULT(0); }
        WM_ERASEBKGND => return LRESULT(1),
        WM_GETOBJECT => if let Some(a) = accessAnswer(h, wp, lp, &kSmallTeller) { return a; },
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_SOUND_CHANGED => { if softMoves(h) { SetTimer(Some(h), 1, 60, None); } else if GetCapture() != h { panelPlace(); } return LRESULT(0); } // it takes a while: not while it fades in
        WM_TIMER => { let _ = KillTimer(Some(h), wp.0); let _ = PostMessageW(Some(h), WM_SOUND_CHANGED, WPARAM(0), LPARAM(0)); return LRESULT(0); }
        WM_CLICKED => {
            let mut pid = 0u32;
            GetWindowThreadProcessId(WindowFromPoint(pt(wp.0 as i32, lp.0 as i32)), Some(&mut pid));
            if pid != GetCurrentProcessId() { panelClose(); } // the bars decide for themselves
            return LRESULT(0);
        }
        WM_MOUSELEAVE => { g_tracking.set(false); g_mouse.set(pt(-1, -1)); panelPaint(); return LRESULT(0); }
        WM_MOUSEMOVE => {
            if !g_tracking.v() {
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                g_tracking.set(TrackMouseEvent(&mut t).is_ok());
            }
            g_mouse.set(p);
            if let Some(f) = g_kind.v().and_then(|k| k.move_) { f(p); }
            panelPaint();
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            let _ = ScreenToClient(h, &mut p);
            static rest: G<i32> = G::new(0); // touchpads and some mice send small parts of a step
            rest.set(rest.v() + (wp.0 >> 16) as u16 as i16 as i32);
            let steps = rest.v() / WHEEL_DELTA as i32;
            rest.set(rest.v() % WHEEL_DELTA as i32);
            if steps != 0 { if let Some(f) = g_kind.v().and_then(|k| k.wheel) { f(p, steps); } }
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => { SetCapture(h); if let Some(f) = g_kind.v().and_then(|k| k.down) { f(p); } return LRESULT(0); }
        WM_LBUTTONUP => { let _ = ReleaseCapture(); if let Some(f) = g_kind.v().and_then(|k| k.up) { f(p); } return LRESULT(0); }
        _ => {}
    }
    DefWindowProcW(h, msg, wp, lp)
}

pub fn panelClose() {
    if wnd().is_none() { return; }
    smallLeave();
    if let Some(f) = g_kind.v().and_then(|k| k.close) { f(); }
    let h = g_wnd.v();
    clicksForget(h);
    g_wnd.set(HWND::default());
    g_tracking.set(false);
    softClose(h, &[]);
}
fn parts() -> Vec<Told> { g_kind.v().map_or(vec![], |k| (k.parts)()) }
fn go(i: i32) { // the mouse is there, as far as the panel knows
    let Some(r) = parts().get(max(0, i) as usize).map(|t| t.rc) else { return };
    g_mouse.set(pt((r.left + r.right) / 2, (r.top + r.bottom) / 2));
    panelPaint();
}
fn press(i: i32, menu: bool) {
    if menu { return; }
    go(i);
    let (Some(k), p) = (g_kind.v(), g_mouse.v()) else { return };
    if let Some(f) = k.down { f(p); }
    if let Some(f) = k.up { f(p); }
}
pub static kSmallPanel: Small = Small { wnd: || g_wnd.v(), name: || g_kind.v().map_or(WString::new(), |k| tr(k.name)), parts, go, key: |i, key| g_kind.v().is_some_and(|k| (k.key)(i, key)), press };
pub fn panelNotes() { // our list of notifications in place of what is open, if it opens there
    let (mon, dpi, anchor, edge) = (g_mon.v(), g_dpi.v(), g_anchor.v(), g_edge.v());
    notesOpen(false, mon, dpi, &anchor, edge);
}
pub fn panelMonitor() -> HMONITOR { if wnd().is_some() { g_mon.v() } else { HMONITOR::default() } } // where it is open, or null
pub fn panelToggle(kind: &'static PanelKind, mon: HMONITOR, dpi: u32, anchor: &RECT, edge: i32) {
    let anchor = *anchor;
    let again = wnd().is_some() && g_mon.v() == mon && g_kind.v().is_some_and(|k| std::ptr::eq(k, kind));
    panelClose();
    if again { return; }
    static reg: G<bool> = G::new(false);
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let class = w("RustyBar.Panel").z();
        if !reg.v() {
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: inst,
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: PCWSTR(class.as_ptr()),
                ..Default::default()
            };
            reg.set(RegisterClassW(&wc) != 0);
        }
        g_kind.set(Some(kind));
        g_mon.set(mon);
        g_dpi.set(dpi);
        g_anchor.set(anchor);
        g_edge.set(edge);
        g_mouse.set(pt(-1, -1));
        let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, PCWSTR(class.as_ptr()), &w(APP_TITLE).h(), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst), None).unwrap_or_default();
        g_wnd.set(h);
        roundCorners(h);
        clicksTell(h, WM_CLICKED);
    }
    if let Some(f) = kind.open { f(g_wnd.v()); }
}
