//! Port of src/preview.cpp
// The live pictures of an app's windows that appear when the mouse rests on its button.
// Windows draws the pictures itself (DWM thumbnails), so they cost almost nothing.
use crate::common::*;
use windows::Win32::Graphics::Dwm::{DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmSetWindowAttribute, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties, DWMWINDOWATTRIBUTE, DWM_THUMBNAIL_PROPERTIES,
    DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_VISIBLE};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VIRTUAL_KEY, VK_DELETE};
use windows::Win32::UI::Accessibility::ROLE_SYSTEM_PUSHBUTTON;

#[derive(Clone, Copy, Default)]
struct Cell {
    window: HWND,
    thumb: HTHUMBNAIL, // 0: none
    src: SIZE,
    rc: RECT, pic: RECT,
}
const NO_WND: HWND = HWND(std::ptr::null_mut());
static g_wnd: G<HWND> = G::new(NO_WND);
static g_wait: G<HWND> = G::new(NO_WND);
static g_blocked: G<HWND> = G::new(NO_WND);
static g_open: L<Hover> = L::new(Hover::default); // what the preview was opened for
static g_cells: List<Cell> = List::new();
static g_media: L<MediaState> = L::new(MediaState::default); // the player's buttons under the pictures; no id is none
static g_waitSince: G<u64> = G::new(0);
static g_awaySince: G<u64> = G::new(0);
static g_dpi: G<u32> = G::new(96);
static g_tracking: G<bool> = G::new(false);
static g_hot: G<i32> = G::new(-1); // cell under the mouse
static g_hotX: G<bool> = G::new(false);
static g_hotMedia: G<i32> = G::new(-2); // -1 previous, 0 play or pause, 1 next, -2 none
const kHead: i32 = 36;
const kMediaRow: i32 = 36;

fn px(v: i32) -> i32 { mulDiv(v, g_dpi.v() as i32, 96) }
fn xRect(c: &Cell) -> RECT { rc(c.rc.right - px(34), c.rc.top + px(4), c.rc.right - px(4), c.rc.top + px(32)) }
fn mediaRect(button: i32) -> RECT {
    let c = softSize(g_wnd.v());
    let (x, y) = (c.right / 2 + button * px(44), c.bottom - px(kMediaRow));
    rc(x - px(20), y, x + px(20), y + px(30))
}
fn mediaHas(button: i32) -> bool { let m = g_media.get(); !m.id.empty() && (if button < 0 { m.previous } else if button > 0 { m.next } else { m.toggle }) }

pub fn roundCorners(h: HWND) {
    let round: u32 = 2; // DWMWCP_ROUND; older Windows ignores it
    let _ = unsafe { DwmSetWindowAttribute(h, DWMWINDOWATTRIBUTE(33) /* DWMWA_WINDOW_CORNER_PREFERENCE */, &round as *const u32 as *const _, 4) };
}

fn drawMedia(g: &Graphics, button: i32) {
    let r = mediaRect(button);
    let t = g_theme.v();
    if button == g_hotMedia.v() && mediaHas(button) { fillRound(g, &r, px(5) as f32, t.hover); }
    drawMediaButton(g, button, g_media.get().playing, (r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0, g_dpi.v() as f32 / 96.0, if mediaHas(button) { t.text } else { t.dim });
}

fn paint(dc: HDC, c: &RECT) {
    let theme = g_theme.v();
    let cells = g_cells.all();
    {
        let g = Graphics::fromHDC(dc);
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
        let bg = SolidBrush::new(theme.bg);
        g.FillRectangle(&bg, 0, 0, c.right, c.bottom);
        let edge = Pen::new(g_theme.v().line, 1);
        g.DrawRectangle(&edge, 0, 0, c.right - 1, c.bottom - 1);
        for (i, k) in cells.iter().enumerate() {
            let hot = i as i32 == g_hot.v();
            let icon = findWin(k.window).and_then(|w| w.icon.clone());
            if hot && cells.len() > 1 {
                let r = rc(k.rc.left + px(3), k.rc.top + px(3), k.rc.right - px(3), k.rc.bottom - px(3));
                fillRound(&g, &r, px(5) as f32, theme.hover);
            }
            if let Some(icon) = &icon {
                g.DrawImageF(icon, RectF::new(k.rc.left as f32 + px(10) as f32, k.rc.top as f32 + px(10) as f32, px(16), px(16)));
                if k.thumb == 0 && !isEmpty(&k.pic) { // no live picture: show the icon large
                    let s = min(px(48), k.pic.bottom - k.pic.top);
                    g.DrawImageF(icon, RectF::new((k.pic.left + k.pic.right - s) as f32 / 2.0, (k.pic.top + k.pic.bottom - s) as f32 / 2.0, s, s));
                }
            }
            if cells.len() > 1 && !hot { continue; } // the X only where the mouse is
            let x = xRect(k);
            let over = hot && g_hotX.v();
            if over { fillRound(&g, &x, px(4) as f32, Color::rgb(196, 43, 28)); }
            let pen = Pen::new(if over { Color::rgb(255, 255, 255) } else { theme.text }, px(3) as f32 / 2.0);
            let (cx, cy, d) = ((x.left + x.right) as f32 / 2.0, (x.top + x.bottom) as f32 / 2.0, px(9) as f32 / 2.0);
            g.DrawLine(&pen, cx - d, cy - d, cx + d, cy + d);
            g.DrawLine(&pen, cx - d, cy + d, cx + d, cy - d);
        }
        if !g_media.get().id.empty() { for b in -1..=1 { drawMedia(&g, b); } }
        smallRing(&g, g_wnd.v(), g_dpi.v());
    }
    unsafe {
        let f = CreateFontW(-px(12), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, FONT_OUTPUT_PRECISION(0), FONT_CLIP_PRECISION(0), CLEARTYPE_QUALITY, 0, &popupFont().h());
        let of = SelectObject(dc, f.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, theme.textRef);
        for k in &cells {
            if let Some(w) = findWin(k.window) {
                let mut t = rc(k.rc.left + px(34), k.rc.top, k.rc.right - px(38), k.rc.top + px(kHead));
                let mut title = w.title.clone();
                if !title.empty() { DrawTextW(dc, &mut title.0, &mut t, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX); } // Windows would read the first letter of a text without any
            }
        }
        SelectObject(dc, of);
        let _ = DeleteObject(f.into());
    }
}

fn hoverAt(p: POINT) {
    let (mut hot, mut media, mut x) = (-1, -2, false);
    for (i, c) in g_cells.all().iter().enumerate() {
        if ptIn(&c.rc, p) {
            hot = i as i32;
            x = ptIn(&xRect(c), p);
        }
    }
    if !g_media.get().id.empty() {
        for b in -1..=1 { if ptIn(&mediaRect(b), p) { media = b; } }
    }
    if hot != g_hot.v() || x != g_hotX.v() || media != g_hotMedia.v() { softRedraw(g_wnd.v()); }
    g_hot.set(hot);
    g_hotX.set(x);
    g_hotMedia.set(media);
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let p = pt(lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    if g_wnd.v().0.is_null() || h != g_wnd.v() { return DefWindowProcW(h, msg, wp, lp); } // on its way in or out
    match msg {
        WM_PAINT => { softPaint(h, paint); return LRESULT(0); }
        WM_ERASEBKGND => return LRESULT(1),
        WM_GETOBJECT => if let Some(a) = accessAnswer(h, wp, lp, &kSmallTeller) { return a; },
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSELEAVE => { g_tracking.set(false); hoverAt(pt(-1, -1)); return LRESULT(0); }
        WM_MOUSEMOVE => {
            if !g_tracking.v() {
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                g_tracking.set(TrackMouseEvent(&mut t).is_ok());
            }
            hoverAt(p);
            return LRESULT(0);
        }
        WM_LBUTTONUP | WM_MBUTTONUP => {
            hoverAt(p);
            let button = g_hotMedia.v();
            if button != -2 {
                if msg == WM_LBUTTONUP && mediaHas(button) { let id = g_media.get().id.clone(); mediaPress(&id, button); }
                return LRESULT(0);
            }
            let Some(w) = usize::try_from(g_hot.v()).ok().and_then(|i| g_cells.at(i)).map(|c| c.window) else { return LRESULT(0) };
            let close = msg == WM_MBUTTONUP || g_hotX.v();
            if !close || g_cells.len() == 1 { previewClose(); }
            if close { let _ = PostMessageW(Some(w), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0)); }
            else { activateWindow(w); }
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(h, msg, wp, lp)
}

fn dropThumbs() {
    for c in g_cells.all() { if c.thumb != 0 { let _ = unsafe { DwmUnregisterThumbnail(c.thumb) }; } }
    g_cells.changeAll(|c| c.thumb = 0);
}
fn reset(keep: bool) { // keep: the window, for other pictures
    let pictures: Vec<HTHUMBNAIL> = g_cells.all().iter().filter(|c| c.thumb != 0).map(|c| c.thumb).collect();
    if keep { dropThumbs(); }
    g_cells.clear();
    let w = g_wnd.v();
    g_wnd.set(NO_WND);
    g_wait.set(NO_WND);
    g_open.set(Hover::default());
    g_media.set(MediaState::default());
    g_hot.set(-1);
    g_hotMedia.set(-2);
    g_hotX.set(false);
    g_tracking.set(false);
    if keep { g_wnd.set(w); }
    else if !w.0.is_null() { softClose(w, &pictures); }
}
pub fn previewClose() { if smallIn(g_wnd.v()) { smallLeave(); } reset(false); }
pub fn previewBlock() {
    previewClose();
    g_blocked.set(barsHover().window);
}
pub fn previewMonitor() -> HMONITOR { if g_wnd.v().0.is_null() { HMONITOR::default() } else { g_open.get().mon } } // where a preview is open, or null

fn findMedia(v: &Hover, m: &mut MediaState) -> bool {
    match findWin(v.window) { Some(w) => mediaFor(&w.app, m), None => false }
}

// Side by side with pictures as large as fit, or a plain list when there are too many.
fn arrange(maxW: i32, maxH: i32) -> SIZE {
    let mut cells: Vec<Cell> = g_cells.all().iter().map(|c| (**c).clone()).collect(); // what is worked out goes to the list at the end
    let (n, pad) = (cells.len() as i32, px(8));
    const sizes: [f64; 4] = [0.7, 1.0, 1.5, 2.2];
    let big = sizes[max(0, min(3, g_open.get().size)) as usize];
    for shrink in [1.0f64, 0.8, 0.62, 0.48] {
        let (mut x, mut high) = (0, 0);
        let mut pics: Vec<SIZE> = Vec::new();
        for c in cells.iter() {
            let mut s = sz((px(200) as f64 * shrink) as i32, (px(100) as f64 * shrink) as i32);
            if c.thumb != 0 && c.src.cx > 0 && c.src.cy > 0 {
                let f = min(min(px(260) as f64 * big * shrink / c.src.cx as f64, px(170) as f64 * big * shrink / c.src.cy as f64), 1.0);
                s = sz(max(1, (c.src.cx as f64 * f) as i32), max(1, (c.src.cy as f64 * f) as i32));
            }
            pics.push(s);
            high = max(high, s.cy);
        }
        for (c, pic) in cells.iter_mut().zip(&pics) {
            let w = max(pic.cx, px(if n == 1 { 180 } else { 130 })) + 2 * pad;
            c.rc = rc(x, 0, x + w, px(kHead) + high + pad);
            let (left, top) = (x + (w - pic.cx) / 2, px(kHead) + (high - pic.cy) / 2);
            c.pic = rc(left, top, left + pic.cx, top + pic.cy);
            x += w;
        }
        if x <= maxW { g_cells.set(cells); return sz(x, px(kHead) + high + pad); }
    }
    dropThumbs();
    let rows = max(1, min(n, maxH * 3 / 4 / px(kHead)));
    let cols = (n + rows - 1) / rows;
    let w = min(px(300), maxW / cols);
    for (i, c) in cells.iter_mut().enumerate() {
        let i = i as i32;
        let (x, y) = (i / rows * w, i % rows * px(kHead));
        c.rc = rc(x, y, x + w, y + px(kHead));
        c.pic = RECT::default();
        c.thumb = 0; // see dropThumbs
    }
    g_cells.set(cells);
    sz(cols * w, rows * px(kHead))
}

pub fn previewOpen(v: &Hover) { // now, without waiting for the mouse to rest
    let same = v.mon == g_open.get().mon;
    reset(!g_wnd.v().0.is_null() && !v.window.0.is_null() && same);
    g_awaySince.set(0);
    static reg: G<bool> = G::new(false);
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        if !reg.v() {
            let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: windows::core::w!("RustyBar.Preview"), ..Default::default() };
            reg.set(RegisterClassW(&wc) != 0);
        }
        if v.window.0.is_null() { return; }
        g_dpi.set(v.dpi);
        if g_wnd.v().0.is_null() {
            let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, windows::core::w!("RustyBar.Preview"), &w(APP_TITLE).h(), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst), None).unwrap_or_default();
            g_wnd.set(h);
        }
        if g_wnd.v().0.is_null() { return; }
        g_open.set(v.clone());
        roundCorners(g_wnd.v());
        for &h in &v.windows {
            let mut c = Cell { window: h, ..Default::default() };
            c.thumb = DwmRegisterThumbnail(g_wnd.v(), h).unwrap_or(0);
            if c.thumb != 0 { c.src = DwmQueryThumbnailSourceSize(c.thumb).unwrap_or_default(); }
            g_cells.push(c);
        }
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(v.mon, &mut mi);
        let mut s = arrange(mi.rcMonitor.right - mi.rcMonitor.left - px(16), mi.rcMonitor.bottom - mi.rcMonitor.top - px(80));
        let mut m = MediaState::default();
        let plays = findMedia(v, &mut m);
        g_media.set(m);
        if plays { s.cy += px(kMediaRow); s.cx = max(s.cx, px(148)); }
        for c in g_cells.all() {
            if c.thumb == 0 { continue; }
            let t = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY, rcDestination: c.pic, fVisible: true.into(), opacity: 255, ..Default::default() };
            let _ = DwmUpdateThumbnailProperties(c.thumb, &t);
        }
        let at = beside(&v.button, v.edge, v.mon, s, px(8));
        softRedraw(g_wnd.v());
        softPlace(g_wnd.v(), &rc(at.x, at.y, at.x + s.cx, at.y + s.cy), v.edge);
    }
    if smallIn(g_wnd.v()) { smallLook(); }
}

// ---- without a mouse: the windows, then the player's buttons
fn mediaParts() -> Vec<i32> { if g_media.get().id.empty() { vec![] } else { (-1..=1).filter(|&b| mediaHas(b)).collect() } }
fn parts() -> Vec<Told> {
    let button = |rc: RECT, name: WString| Told { rc, role: ROLE_SYSTEM_PUSHBUTTON, state: ABLE, name, does: "Press", ..Told::default() };
    let title = |h: HWND| findWin(h).map_or(WString::new(), |w| if w.title.empty() { w.app.name.clone() } else { w.title.clone() });
    let mut all: Vec<Told> = g_cells.all().iter().map(|c| Told { about: tr("Delete closes it"), ..button(c.rc, title(c.window)) }).collect();
    for b in mediaParts() { all.push(button(mediaRect(b), tr(if b < 0 { "Previous" } else if b > 0 { "Next" } else if g_media.get().playing { "Pause" } else { "Play" }))); }
    all
}
fn go(i: i32) {
    let (i, n) = (i as usize, g_cells.len());
    if let Some(c) = g_cells.at(i) { let r = c.rc; hoverAt(pt(r.left + px(4), (r.top + r.bottom) / 2)); }
    else if let Some(&b) = mediaParts().get(i - n) { let r = mediaRect(b); hoverAt(pt((r.left + r.right) / 2, (r.top + r.bottom) / 2)); }
}
fn press(i: i32, menu: bool) {
    let (i, n) = (i as usize, g_cells.len());
    if menu { return; }
    if let Some(c) = g_cells.at(i) { previewClose(); activateWindow(c.window); }
    else if let Some(&b) = mediaParts().get(i - n) { let id = g_media.get().id.clone(); mediaPress(&id, b); }
}
fn key(i: i32, key: VIRTUAL_KEY) -> bool {
    if key != VK_DELETE { return false; }
    let Some(w) = g_cells.at(i as usize).map(|c| c.window) else { return false };
    if g_cells.len() == 1 { previewClose(); }
    unsafe { let _ = PostMessageW(Some(w), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0)); }
    true
}
pub static kSmallPreview: Small = Small { wnd: || g_wnd.v(), name: || tr("Windows of this app"), parts, go, key, press };

// Windows can open and close, and music can start, while the preview is up.
fn keepCurrent() {
    let left: Vec<HWND> = g_open.get().windows.iter().copied().filter(|&h| findWin(h).is_some() && unsafe { IsWindow(Some(h)) }.as_bool()).collect();
    if left.is_empty() { previewClose(); return; }
    mediaWanted();
    let mut m = MediaState::default();
    findMedia(&g_open.copy(), &mut m);
    let had = g_media.copy();
    if left.len() != g_open.get().windows.len() || m.id != had.id {
        let mut v = g_open.get().clone();
        v.window = left[0];
        v.windows = left;
        previewOpen(&v);
    } else if m.playing != had.playing || m.next != had.next || m.previous != had.previous || m.toggle != had.toggle {
        g_media.set(m);
        softRedraw(g_wnd.v());
    }
}

pub fn previewTick() {
    if smallIn(g_wnd.v()) { keepCurrent(); return; } // the keyboard decides how long it stays
    let v = barsHover();
    let now = unsafe { GetTickCount64() };
    let some = !v.window.0.is_null();
    if v.window != g_blocked.v() { g_blocked.set(NO_WND); }
    if some && v.window == g_blocked.v() { return; }
    if !g_wnd.v().0.is_null() {
        keepCurrent();
        if g_wnd.v().0.is_null() { return; }
        let other = v.windows != g_open.get().windows || v.mon != g_open.get().mon;
        if some && other && v.delay >= 0 { previewOpen(&v); return; }
        let (mut p, mut r) = (POINT::default(), RECT::default());
        unsafe {
            let _ = GetCursorPos(&mut p);
            let _ = GetWindowRect(g_wnd.v(), &mut r);
            let _ = InflateRect(&mut r, px(4), px(4));
        }
        if (some && !other) || ptIn(&r, p) { g_awaySince.set(0); return; }
        // A moment's grace, to cross the gap between the button and the picture.
        if g_awaySince.v() == 0 { g_awaySince.set(now); }
        else if now.wrapping_sub(g_awaySince.v()) >= 300 { previewClose(); g_awaySince.set(0); }
        return;
    }
    if v.window != g_wait.v() { g_wait.set(v.window); g_waitSince.set(now); }
    else if some && v.delay >= 0 && now.wrapping_sub(g_waitSince.v()) >= v.delay as u64 { previewOpen(&v); }
}
