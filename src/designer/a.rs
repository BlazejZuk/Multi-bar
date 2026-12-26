//! Port of src/designer.cpp
// The designer: change how the bars look and try the result on a pretend desktop. It runs as
// its own program window, with or without the bars. Every frame runs the same code twice over:
// once for the input it was given, once to draw, so there are no control objects to keep in step.
use super::*;
use crate::ui_h::*;
use std::collections::HashMap;
use std::ffi::c_void;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount64};
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_BACK, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_UP};

// ---- input and drawing basics -------------------------------------------------------
fn pxd(v: f64) -> i32 { lround(v * g_dpi.v() as f64 / 96.0) }
pub fn px(v: impl N) -> i32 { pxd(v.f() as f64) }
/// size * g_dpi / 96 in double, then float: the size of a font in pixels
fn fontPx(size: f64) -> f32 { (size * g_dpi.v() as f64 / 96.0) as f32 }
fn ticks() -> u64 { unsafe { GetTickCount64() } }
// InflateRect and OffsetRect
fn inflate(r: &mut RECT, x: i32, y: i32) { r.left -= x; r.top -= y; r.right += x; r.bottom += y; }
fn offset(r: &mut RECT, x: i32, y: i32) { r.left += x; r.top += y; r.right += x; r.bottom += y; }

pub(super) fn loadLook() {
    let mut light: u32 = 0;
    let mut n = std::mem::size_of::<u32>() as u32;
    unsafe {
        let _ = RegGetValueW(HKEY_CURRENT_USER, windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), windows::core::w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut light as *mut u32 as *mut c_void), Some(&mut n));
    }
    let c = Color::rgb;
    if light != 0 {
        g_look.set(Look { bg: c(246, 246, 248), side: c(236, 237, 241), card: c(255, 255, 255), cardHot: c(244, 246, 252), line: c(222, 223, 228), text: c(28, 29, 33),
                          dim: c(108, 110, 120), accent: c(45, 105, 220), onAccent: c(255, 255, 255), field: c(240, 241, 245), light: true });
    } else {
        g_look.set(Look { bg: c(24, 25, 29), side: c(31, 32, 37), card: c(39, 40, 46), cardHot: c(49, 51, 59), line: c(57, 59, 68), text: c(240, 241, 245),
                          dim: c(154, 157, 168), accent: c(96, 150, 255), onAccent: c(12, 16, 28), field: c(29, 30, 35), light: false });
    }
    let k = contrastNow();
    if let Some(k) = k { // everything is drawn in the colours that somebody chose for high contrast, and the cards get a line around them
        g_look.set(Look { bg: k.back, side: k.back, card: k.back, cardHot: k.tint(), line: k.text, text: k.text, dim: k.text, accent: k.mark, onAccent: k.onMark, field: k.back, light: contrastOf(k.back, c(0, 0, 0)) > 4.5 });
        light = g_look.v().light as u32;
    }
    g_plain.set(k.is_some());
    let dark = windows::core::BOOL((light == 0) as i32);
    unsafe { let _ = DwmSetWindowAttribute(g_wnd.v(), DWMWINDOWATTRIBUTE(20) /* dark title bar */, &dark as *const _ as *const c_void, std::mem::size_of_val(&dark) as u32); }
}

pub fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT { rc(x, y, x + w, y + h) }
pub fn inside(r: &RECT) -> bool {
    if !g_quiet.v() { if let Some(q) = intersect(r, &g_clip.v()) { g_spots.get().push(q); } }
    let p = g_in.get().p;
    ptIn(r, p) && ptIn(&g_clip.v(), p)
}
pub fn drawn(r: &RECT) -> bool { intersect(r, &g_paint.v()).is_some() }
/// The mouse was pressed on it. For what the keyboard has no use for, such as a scroll bar; all else asks `clicked`.
pub fn hit(r: &RECT) -> bool { g_in.get().pressed && inside(r) }
pub fn clicked(r: &RECT) -> bool {
    stop(r, Role::Button, "", "", false); // unless it has said already what it is
    if hit(r) { hold(r, false); return true; }
    pushed(r)
}
/// What of r may be drawn: inside g_clip, g_paint and the picture
fn mayDraw(r: &RECT) -> Option<RECT> {
    let c = intersect(&g_clip.v(), &g_paint.v())?;
    let q = intersect(r, &c)?;
    intersect(&q, &rc(0, 0, g_clientW.v(), g_clientH.v()))
}
// Puts pixels into the picture, as they are or over what is there
#[allow(clippy::not_unsafe_ptr_arg_deref)] // from has to have the size of r
pub fn putPixels(r: &RECT, from: *const u32, stride: i32, over: bool) {
    let Some(q) = mayDraw(r) else { return };
    if let Some(g) = gg() { g.Flush(FlushIntentionSync); }
    let n = q.right - q.left;
    for y in q.top..q.bottom {
        unsafe {
            let to = g_bits.v().offset(y as isize * g_clientW.v() as isize + q.left as isize);
            let p = from.offset((y - r.top) as isize * stride as isize + (q.left - r.left) as isize);
            if over { blendOver(to, to, p, n); }
            else { std::ptr::copy_nonoverlapping(p, to, n as usize); }
        }
    }
}
// A rounded rectangle, or only a line of that width along its edge. Done by hand because GDI+ needs 20 times as long.
fn shape(r: &RECT, rad: f32, c: Color, line: f32) {
    let Some(q) = mayDraw(r) else { return };
    if let Some(g) = gg() { g.Flush(FlushIntentionSync); }
    let (W, H) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let rad = max(0.0f32, min(rad, min(W, H) / 2.0));
    let solid = 0xFF000000u32 | (c.GetR() as u32) << 16 | (c.GetG() as u32) << 8 | c.GetB() as u32;
    let blend = |to: *mut u32, cover: f32| unsafe {
        let a = (cover * c.GetA() as f32 + 0.5) as i32;
        if a <= 0 { return; }
        if a >= 255 { *to = solid; return; }
        let was = *to;
        let mix = |shift: i32, v: i32| -> u32 { (((v * a + (was >> shift & 255) as i32 * (255 - a) + 127) / 255) as u32) << shift };
        *to = mix(24, 255) | mix(16, c.GetR()) | mix(8, c.GetG()) | mix(0, c.GetB());
    };
    let unit = |v: f32| -> f32 { if v < 0.0 { 0.0 } else if v > 1.0 { 1.0 } else { v } };
    let n = max(rad, line).ceil() as i32; // beyond this, a row has only one colour
    for y in q.top..q.bottom {
        let row = unsafe { g_bits.v().offset(y as isize * g_clientW.v() as isize) };
        let fy = (y - r.top) as f32 + 0.5;
        let ry = if fy < rad { rad - fy } else if fy > H - rad { fy - (H - rad) } else { 0.0 };
        let cover = |x: i32| -> f32 {
            let fx = (x - r.left) as f32 + 0.5;
            let rx = if fx < rad { rad - fx } else if fx > W - rad { fx - (W - rad) } else { 0.0 };
            let in_ = if rx > 0.0 && ry > 0.0 { rad - (rx * rx + ry * ry).sqrt() } else { min(min(fx, W - fx), min(fy, H - fy)) }; // how far inside the edge
            if line > 0.0 { unit(in_ + 0.5) - unit(in_ - line + 0.5) } else { unit(in_ + 0.5) }
        };
        let from = max(q.left, min(r.left + n, q.right));
        let to = max(from, min(r.right - n, q.right));
        unsafe {
            for x in q.left..from { blend(row.offset(x as isize), cover(x)); }
            for x in to..q.right { blend(row.offset(x as isize), cover(x)); }
            let mid = if from < to { cover(from) } else { 0.0 };
            if mid >= 1.0 && c.GetA() == 255 { std::slice::from_raw_parts_mut(row.offset(from as isize), (to - from) as usize).fill(solid); }
            else if mid > 0.0 { for x in from..to { blend(row.offset(x as isize), mid); } }
        }
    }
}
pub fn box_(r: &RECT, rad: f64, c: Color) { shape(r, pxd(rad) as f32, c, 0.0); }
pub fn outline(r: &RECT, rad: f64, c: Color, w: f64) { shape(r, pxd(rad) as f32, c, max(1, pxd(w)) as f32); }
fn widthAsIs(t: impl Ws, size: f64, bold: bool) -> i32 { measure(t, "Segoe UI", fontPx(size), bold).Width.ceil() as i32 }
pub fn widthOf(t: impl Ws, size: f64, bold: bool) -> i32 { widthAsIs(tr(t), size, bold) }
// Where the capitals of a font stand in a picture of that height: their top and bottom together. Fonts have
// different room above and below, so this is looked at instead of trusted; then neighbours of any size line up.
fn capitals(size: f64, bold: bool, high: i32) -> i32 {
    static kept: G<BTreeMap<(i32, i32), i32>> = G::new(BTreeMap::new());
    let key = ((size * 10.0) as i32 * 2 + bold as i32, high);
    if let Some(&v) = kept.get().get(&key) { return v; }
    let w = high * 2;
    let (mut from, mut to) = (-1, -1);
    let mut px = vec![0u32; w as usize * high as usize];
    {
        let canvas = Bitmap::over(w, high, w * 4, PixelFormat32bppPARGB, px.as_mut_ptr());
        let g = Graphics::fromImage(&canvas);
        drawText(&g, "H", &rc(0, 0, w, high), "Segoe UI", fontPx(size), bold, Color::rgb(255, 255, 255), 0, false);
        g.Flush(FlushIntentionSync);
    }
    for y in 0..high { for x in 0..w { if px[y as usize * w as usize + x as usize] >> 24 > 127 { if from < 0 { from = y; } to = y + 1; } } }
    let v = if from < 0 { high } else { from + to };
    kept.get().insert(key, v);
    v
}
// Drawing text is the slowest part of a page, so every text is drawn once and kept.
pub fn say(t: impl Ws, r: &RECT, c: Color, align: i32, size: f64, bold: bool, wrap: bool) { sayAsIs(tr(t), r, c, align, size, bold, wrap); }
pub fn sayAsIs(t: impl Ws, r: &RECT, c: Color, align: i32, size: f64, bold: bool, wrap: bool) {
    let t = t.ws();
    if t.empty() || r.right <= r.left || !drawn(r) { return; }
    struct Words { px: Vec<u32>, w: i32, h: i32 }
    static kept: L<HashMap<WString, Words>> = L::new(HashMap::new);
    static used: G<usize> = G::new(0);
    let room = r.right - r.left;
    let mut need = if wrap { room } else { widthAsIs(&t, size, bold) + px(2) };
    let high = if wrap { r.bottom - r.top } else { (size * g_dpi.v() as f64 / 96.0 * 1.7).ceil() as i32 };
    let cut = need > room;
    if cut { need = room; }
    let mut key = &t + ws!("|{}|{}|{}", (size * 10.0) as i32 * 4 + (if bold { 2 } else { 0 }) + (if wrap { 1 } else { 0 }), c.GetValue(), g_dpi.v());
    if cut || wrap { key += ws!("|{}|{}", room, if wrap { high * 4 + align } else { 0 }); }
    if !kept.get().contains_key(&key) {
        if used.v() > 6000000 { kept.get().clear(); used.set(0); }
        let mut n = Words { w: need, h: high, px: vec![0; need as usize * high as usize] };
        used.set(used.v() + n.px.len());
        {
            let canvas = Bitmap::over(need, high, need * 4, PixelFormat32bppPARGB, n.px.as_mut_ptr());
            let g = Graphics::fromImage(&canvas);
            drawText(&g, &t, &rc(0, 0, need, high), "Segoe UI", fontPx(size), bold, c, if wrap { align } else { 0 }, wrap);
        }
        kept.get().insert(key.clone(), n);
    }
    let words = kept.get();
    let Some(n) = words.get(&key) else { return };
    let x = if align == 1 { r.left + (room - if cut || wrap { n.w } else { n.w - px(2) }) / 2 } else if align == 2 { r.right - n.w } else { r.left };
    let q = rect(x, if wrap { r.top } else { (r.top + r.bottom - capitals(size, bold, n.h)) / 2 }, n.w, n.h);
    putPixels(&q, n.px.as_ptr(), n.w, true);
}

/// One sign in the middle of r. A font has different room left and right of a sign and rounds to whole pixels, which shows in a
/// small circle; so it is drawn large, its ink is measured, and that is put into the middle.
pub(super) fn sign(t: &str, r: &RECT, c: Color, size: f64, bold: bool) {
    if !drawn(r) { return; }
    const K: i32 = 8;
    type Key = (String, i32, i32, u32, i32, bool);
    static kept: L<HashMap<Key, Vec<u32>>> = L::new(HashMap::new);
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 { return; }
    let key = (t.to_string(), w, h, c.GetValue(), (fontPx(size) * 10.0) as i32, bold);
    if !kept.get().contains_key(&key) {
        let (W, H) = (w * K, h * K);
        let mut large = vec![0u32; W as usize * H as usize];
        {
            let canvas = Bitmap::over(W, H, W * 4, PixelFormat32bppPARGB, large.as_mut_ptr());
            let g = Graphics::fromImage(&canvas);
            drawText(&g, t, &rc(0, 0, W, H), "Segoe UI", fontPx(size) * K as f32, bold, Color::rgb(255, 255, 255), 1, false);
            g.Flush(FlushIntentionSync);
        }
        let ink = |x: i32, y: i32| if x < 0 || y < 0 || x >= W || y >= H { 0 } else { large[y as usize * W as usize + x as usize] >> 24 };
        let (mut a, mut b) = (pt(W, H), pt(0, 0));
        for y in 0..H { for x in 0..W { if ink(x, y) > 127 { a = pt(min(a.x, x), min(a.y, y)); b = pt(max(b.x, x + 1), max(b.y, y + 1)); } } }
        let (dx, dy) = ((a.x + b.x - W) / 2, (a.y + b.y - H) / 2);
        let small = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| {
            let sum: u32 = (0..K * K).map(|i| ink(x * K + i % K + dx, y * K + i / K + dy)).sum();
            let cover = sum * c.GetA() as u32 / (K * K * 255) as u32;
            let of = |v: i32| (v as u32 * cover + 127) / 255;
            cover << 24 | of(c.GetR()) << 16 | of(c.GetG()) << 8 | of(c.GetB())
        }).collect();
        if kept.get().len() > 200 { kept.get().clear(); }
        kept.get().insert(key.clone(), small);
    }
    if let Some(px) = kept.get().get(&key) { putPixels(r, px.as_ptr(), w, true); }
}

// This part of the page needs another picture soon.
pub fn stir(r: &RECT) {
    g_moving.set(true);
    let Some(mut q) = intersect(r, &g_clip.v()) else { return };
    inflate(&mut q, px(3), px(3));
    g_movingRc.set(union(&g_movingRc.v(), &q));
}

// Moves towards a value over the next pictures. Every control is known by its place on the page.
pub fn eased(r: &RECT, to: f32) -> f32 {
    static kept: G<BTreeMap<(i32, i32), f32>> = G::new(BTreeMap::new());
    let mut all = kept.get();
    if all.len() > 2000 { all.clear(); }
    let v = all.entry((r.left, r.top + g_scrollAt.v() as i32)).or_insert(to);
    if *v == to { return *v; }
    *v += (to - *v) * (1.0 - (-g_dt.v() / 0.04f32).exp());
    if (to - *v).abs() < 0.01 { *v = to; } else { stir(r); }
    *v
}
fn blendOf(a: Color, b: Color, k: f32) -> Color {
    let m = |x: i32, y: i32| -> i32 { (x as f32 + (y - x) as f32 * k + 0.5) as i32 & 255 };
    Color::argb(m(a.GetA(), b.GetA()), m(a.GetR(), b.GetR()), m(a.GetG(), b.GetG()), m(a.GetB(), b.GetB()))
}

pub fn button(t: impl Ws, r: &RECT, strong: bool, enabled: bool) -> bool {
    let hot = enabled && inside(r);
    let l = g_look.v();
    let t = t.ws();
    let was = restingStops(!enabled || restingNow());
    stop(r, Role::Button, &t, "", false);
    restingStops(was);
    box_(r, 6.0, if !enabled { l.side }
                 else if strong { if hot { Color::argb(255, min(255, l.accent.GetR() + 18), min(255, l.accent.GetG() + 18), 255) } else { l.accent } }
                 else if hot { l.cardHot } else { l.card });
    if !strong { outline(r, 6.0, l.line, 1.0); }
    say(&t, r, if !enabled { l.dim } else if strong { l.onAccent } else { l.text }, 1, 13.0, strong, false);
    enabled && clicked(r)
}
pub fn toggle(r: &RECT, on: bool) -> bool { // draws at the right end of r, all of r reacts
    let (w, h) = (px(38), px(20));
    let (x, y) = (r.right - w, (r.top + r.bottom - h) / 2);
    let l = g_look.v();
    stop(r, Role::Switch, "", "", on);
    let way = eased(&rect(x, y, w, h), if on { 1.0 } else { 0.0 });
    box_(&rect(x, y, w, h), 10.0, blendOf(l.field, l.accent, way));
    if way < 0.5 { outline(&rect(x, y, w, h), 10.0, l.dim, 1.0); }
    let d = px(12);
    let k = x + px(4) + lround(((w - d - px(8)) as f32 * way) as f64);
    box_(&rect(k, y + px(4), d, d), 6.0, blendOf(l.dim, l.onAccent, way));
    clicked(r)
}
pub fn segments(names: &[WString], r: &RECT, on: i32) -> i32 { // the one that was clicked, or -1
    let n = names.len() as i32;
    let mut hit = -1;
    let mut size = 12.0;
    let mut need = 0;
    let l = g_look.v();
    for t in names { need = max(need, widthOf(t, size, false) + px(10)); }
    if need * n > r.right - r.left { size = 11.0; }
    box_(r, 6.0, l.field);
    if g_plain.v() { outline(r, 6.0, l.line, 1.0); }
    let _all = together();
    if on >= 0 && on < n {
        let at = eased(r, on as f32);
        let mut q = rc(r.left + ((r.right - r.left) as f32 * at / n as f32) as i32, r.top, r.left + ((r.right - r.left) as f32 * (at + 1.0) / n as f32) as i32, r.bottom);
        inflate(&mut q, -px(2), -px(2));
        box_(&q, 5.0, l.accent);
    }
    for i in 0..n {
        let mut q = rc(r.left + (r.right - r.left) * i / n, r.top, r.left + (r.right - r.left) * (i + 1) / n, r.bottom);
        inflate(&mut q, -px(2), -px(2));
        if i == on {}
        else if inside(&q) { box_(&q, 5.0, l.cardHot); }
        stop(&q, Role::Choice, &names[i as usize], "", i == on);
        say(&names[i as usize], &q, if i == on { l.onAccent } else { l.text }, 1, size, i == on, false);
        if clicked(&q) { hit = i; }
    }
    hit
}

// Text box. Returns true when Enter was pressed or the box was left with a new text.
static g_anchor: G<usize> = G::new(0); // what is selected goes from there to g_caret
static g_cut: G<bool> = G::new(false); // the next picture takes it out
fn selection() -> (usize, usize) { let n = g_typed.get().size(); (min(n, min(g_anchor.v(), g_caret.v())), min(n, max(g_anchor.v(), g_caret.v()))) }
fn dropSelected() -> bool {
    let (from, to) = selection();
    if from == to { return false; }
    g_typed.get().erase(from, to - from);
    g_caret.set(from);
    g_anchor.set(from);
    true
}
/// What is selected in the text box; cut: and takes it out
pub(super) fn selectedText(cut: bool) -> WString {
    let (from, to) = selection();
    let t = g_typed.get().substrn(from, to - from);
    if cut { g_cut.set(true); }
    t
}
/// The keyboard goes into a text box with that text. all: the next key replaces it, as after a click in an address bar
pub(super) fn typeIn(id: &str, text: &WString, all: bool) {
    g_focus.set(id.ws());
    g_typed.set(text.clone());
    g_caret.set(text.size());
    g_anchor.set(if all { 0 } else { text.size() });
    g_cut.set(false);
}
fn wordEdge(t: &WString, at: usize, by: i32) -> usize { // the start of the word before, or of the one after
    let gap = |i: usize| t[i] == b' ' as u16;
    let mut i = at;
    if by < 0 { while i > 0 && gap(i - 1) { i -= 1; } while i > 0 && !gap(i - 1) { i -= 1; } }
    else { while i < t.size() && !gap(i) { i += 1; } while i < t.size() && gap(i) { i += 1; } }
    i
}
pub fn textBox(id: impl Ws, r: &RECT, value: &mut WString, live: bool, hint: impl Ws, align: i32) -> bool {
    let id = id.ws();
    let hint = hint.ws();
    let mut align = align;
    let mut mine = *g_focus.get() == id;
    let mut done = false;
    stop(r, Role::Edit, &hint, if mine { g_typed.get().clone() } else { value.clone() }, false);
    let first = hit(r) && !mine;
    let begins = !mine && holds(r) && (g_enter.v() || (g_focus.get().empty() && g_in.get().chars.iter().any(|&c| c > 32)));
    if first || begins {
        typeIn(&id.text(), value, !live || begins);
        hold(r, false);
        mine = true;
        g_again.set(true);
    } else if mine && (g_leave.v() || (g_in.get().pressed && !inside(r))) {
        done = *value != *g_typed.get();
        *value = g_typed.get().clone();
        g_focus.get().clear();
        mine = false;
    }
    if mine {
        hold(r, false);
        let was = g_typed.copy();
        if g_cut.take() { dropSelected(); }
        let chars = g_in.get().chars.clone();
        for &c in chars.iter() {
            if c < 32 { continue; }
            dropSelected();
            let at = g_caret.v();
            if g_typed.get().size() < 300 { g_typed.get().0.insert(at, c); g_caret.set(at + 1); g_anchor.set(at + 1); }
        }
        let key = VIRTUAL_KEY(g_in.get().key as u16);
        if key != VIRTUAL_KEY(0) {
            let (ctrl, shift) = (g_in.get().ctrl, g_in.get().shift);
            let (typed, caret) = (g_typed.copy(), g_caret.v());
            let (from, to) = selection();
            let back = |at: usize| if ctrl { wordEdge(&typed, at, -1) } else { at.saturating_sub(1) };
            let on = |at: usize| if ctrl { wordEdge(&typed, at, 1) } else { min(at + 1, typed.size()) };
            let some = from != to;
            let goes = match key {
                VK_LEFT => Some(if some && !shift { from } else { back(caret) }),
                VK_RIGHT => Some(if some && !shift { to } else { on(caret) }),
                VK_HOME => Some(0),
                VK_END => Some(typed.size()),
                _ => None,
            };
            if key == VIRTUAL_KEY(b'A' as u16) && ctrl { g_anchor.set(0); g_caret.set(typed.size()); }
            if let Some(to) = goes { g_caret.set(to); if !shift { g_anchor.set(to); } }
            if key == VK_BACK && !dropSelected() { g_anchor.set(back(caret)); dropSelected(); }
            if key == VK_DELETE && !dropSelected() { g_anchor.set(on(caret)); dropSelected(); }
            if key == VK_ESCAPE { g_focus.get().clear(); return false; }
            if key == VK_RETURN { *value = typed; g_focus.get().clear(); done = true; }
        }
        let typed = g_typed.copy();
        if live && was != typed { *value = typed.clone(); done = true; }
        if was != typed { stopSays(r, &typed); }
    }
    let l = g_look.v();
    box_(r, 5.0, l.field);
    outline(r, 5.0, if mine { l.accent } else if inside(r) { l.dim } else { l.line }, 1.0);
    let q = rc(r.left + px(8), r.top, r.right - px(8), r.bottom);
    let shown: WString = if mine { g_typed.get().clone() } else { value.clone() };
    if shown.empty() && !mine { say(&hint, &q, l.dim, align, 12.0, false, false); }
    let w = widthAsIs(&shown, 12.0, false);
    let upTo = |n: usize| widthAsIs(shown.substrn(0, n), 12.0, false);
    // A long text moves along with the place where one types
    let over = if mine && w > q.right - q.left { max(0, min(w - (q.right - q.left), upTo(g_caret.v()) - (q.right - q.left) * 3 / 4)) } else { 0 };
    let long = mine && w > q.right - q.left;
    let mut t = q;
    if long { t.left -= over; align = 0; t.right = t.left + w + px(20); }
    let x = if align == 1 { (q.left + q.right - w) / 2 } else { t.left };
    if mine { // the mouse selects as well
        if hit(r) && (live || !first) { g_active.set(&id + "|text"); }
        if *g_active.get() == &id + "|text" && (g_in.get().down || g_in.get().pressed) {
            let p = g_in.get().p.x;
            let mut at = 0;
            while at < shown.size() && x + (upTo(at) + upTo(at + 1)) / 2 < p { at += 1; }
            if g_in.get().pressed && !g_in.get().shift { g_anchor.set(at); }
            g_caret.set(at);
        }
    }
    let Some(g) = gg() else { return done }; // C++ has no picture without it either
    let old = Region::new();
    g.GetClip(&old);
    g.IntersectClip(Rect::new(q.left, q.top, q.right - q.left, q.bottom - q.top));
    let (from, to) = if mine { selection() } else { (0, 0) };
    if from != to {
        let (from, to) = (x + upTo(from), x + upTo(to));
        let b = SolidBrush::new(Color::argb(90, l.accent.GetR(), l.accent.GetG(), l.accent.GetB()));
        g.FillRectangle(&b, from, q.top + px(5), to - from, q.bottom - q.top - px(10));
    }
    sayAsIs(&shown, &t, l.text, align, 12.0, false, false);
    if mine {
        let b = SolidBrush::new(l.text);
        g.FillRectangle(&b, x + upTo(g_caret.v()), q.top + px(6), max(1, px(1)), (q.bottom - q.top) - px(12));
    }
    g.SetClipRegion(&old);
    done
}

pub fn slider(id: impl Ws, r: &RECT, v: &mut i32, lo: i32, hi: i32) -> bool {
    let id = id.ws();
    stop(r, Role::Slider, "", ws!("{}", *v), false);
    if hit(r) { hold(r, false); g_active.set(id.clone()); }
    let (a, b, was) = (r.left + px(7), r.right - px(7), *v);
    let mine = *g_active.get() == id;
    let key = keyOn(r);
    let to = match key { // a tenth at a time with the page keys
        VK_LEFT | VK_DOWN => *v - 1,
        VK_RIGHT | VK_UP => *v + 1,
        VK_PRIOR => *v + max(1, (hi - lo) / 10),
        VK_NEXT => *v - max(1, (hi - lo) / 10),
        VK_HOME => lo,
        VK_END => hi,
        _ => *v,
    };
    if key != VIRTUAL_KEY(0) && (to != *v || key == VK_HOME || key == VK_END) { // one step for undo, until the key comes up
        *v = max(lo, min(hi, to));
        g_active.set(id.clone());
        g_sliding.set(true);
        keyDone();
    } else if mine && !g_sliding.v() && (g_in.get().down || g_in.get().released) {
        *v = max(lo, min(hi, lo + lround((g_in.get().p.x - a) as f64 / max(1, b - a) as f64 * (hi - lo) as f64)));
    }
    let l = g_look.v();
    let (y, x) = ((r.top + r.bottom) / 2, a + mulDiv(b - a, *v - lo, max(1, hi - lo)));
    box_(&rc(a, y - px(2), b, y + px(2)), 2.0, l.line);
    box_(&rc(a, y - px(2), x, y + px(2)), 2.0, l.accent);
    let d = px(if mine || inside(r) { 8 } else { 7 });
    box_(&rc(x - d, y - d, x + d, y + d), 8.0, l.accent);
    box_(&rc(x - px(3), y - px(3), x + px(3), y + px(3)), 3.0, l.card);
    *v != was
}

// ---- what is being designed -----------------------------------------------------------
pub fn note(t: impl Ws) {
    let t = t.ws();
    if t == *g_note.get() && ticks() + 3000 < g_noteUntil.v() { return; }
    g_note.set(t);
    g_noteUntil.set(ticks() + 3500);
    g_again.set(true);
    unsafe { SetTimer(Some(g_wnd.v()), 2, 3520, None); }
}

pub(super) fn sameAll(a: &Designs, b: &Designs) -> bool {
    if !same(&a.all, &b.all) || a.own.len() != b.own.len() { return false; }
    for (id, d) in &a.own { match b.own.get(id) { Some(o) if same(d, o) => {} _ => return false } }
    true
}
pub fn barsWindow() -> HWND { unsafe { FindWindowW(windows::core::w!("RustyBar.Main"), None).unwrap_or_default() } }
pub fn tellBars() {
    let w = barsWindow();
    if !w.0.is_null() { unsafe { let _ = PostMessageW(Some(w), RegisterWindowMessageW(windows::core::w!("RustyBar.DesignChanged")), WPARAM(0), LPARAM(0)); } }
}
pub(super) fn apply(quiet: bool) {
    catchUp();
    if !g_edit.get().save() { notSaved("The design could not be saved."); return; }
    g_saved.set(g_edit.get().clone());
    g_live.set(false);
    endPreview();
    let w = !barsWindow().0.is_null();
    tellBars();
    let saved = g_saved.get();
    let other = saved.all.daily != 0 || !saved.all.nightDesign.empty();
    if !quiet {
        note(if w && other && !same(&saved.now(&g_target.get(), &WString::new()), saved.of(&g_target.get())) { "Saved. Your bars show the design of the day or night now, see Behaviour." }
             else if w { "Your bars now look like this." } else { "Saved. RustyBar uses it the next time it starts." });
    }
}
pub(super) fn take() { let d = if g_target.get().empty() { g_edit.get().all.clone() } else { g_edit.get().of(&g_target.get()).clone() }; g_d.set(d); }
pub(super) fn putDesign() { // a monitor gets a design of its own with its first change
    let mut e = g_edit.get();
    if g_target.get().empty() { e.all = g_d.get().clone(); }
    else if e.own.contains_key(&g_target.get()) || !same(&g_d.get(), &e.all) { e.own.insert(g_target.get().clone(), g_d.get().clone()); }
}
// The preview: the bars show what is being designed, and nothing is saved. Switched off, or without this window, they go back.
fn sendPreview() {
    if !g_edit.get().savePreview() { note("The preview could not be shown."); g_live.set(false); }
    tellBars();
}
pub fn setPreview(on: bool) {
    putDesign();
    g_live.set(on);
    if on { sendPreview(); note("Your bars show this design until you stop the preview."); }
    else { endPreview(); tellBars(); note("Your bars have their previous design again."); }
}
/// Something could not be saved, and why
pub fn notSaved(what: &str) { note(if keptAnyBusy() { "Another program is using your settings. They can be changed as soon as it lets go of them." } else { what }); }
/// Settings that could not be read are there again
pub fn catchUp() {
    if !keptAnyBusy() || !keptFree() { return; }
    g_cfg.get().load();
    appChoicesLoad();
    rulesLoad();
    takeChanges();
    g_again.set(true);
}
// The bars changed something themselves, from their menu
pub(super) fn takeChanges() {
    let mut now = Designs::default();
    if !now.load() { return; }
    if g_unread.v() { // everything up to here was a change of the defaults, and becomes one of the real designs
        g_unread.set(false);
        for s in g_undo.get().iter_mut().chain(g_redo.get().iter_mut()) { s.d = brought(&g_saved.get(), &now, &s.d); }
    }
    if sameAll(&now, &g_saved.get()) { return; }
    putDesign();
    let was = g_saved.copy();
    let (edit, done) = (brought(&was, &now, &g_edit.get()), brought(&was, &now, &g_done.get()));
    g_edit.set(edit);
    g_done.set(done);
    g_saved.set(now);
    take();
    if g_live.v() { sendPreview(); }
}
// Outside the designer a change counts at once, but only that change: a design somebody is still trying out
// stays where it is. What differs between the first two is brought over to what is saved.
fn carry(from: &Designs, to: &Designs) {
    let next = brought(from, to, &g_saved.get());
    if sameAll(&next, &g_saved.get()) { return; }
    if !next.save() { notSaved("The settings could not be saved."); return; }
    g_saved.set(next);
    tellBars();
}
fn brought(from: &Designs, to: &Designs, into: &Designs) -> Designs {
    let differs = |f: &Field, a: &Design, b: &Design| -> bool { if let Some(n) = f.num { a.num(n) != b.num(n) } else if let Some(s) = f.str { a.txt(s) != b.txt(s) } else { false } };
    let copy = |f: &Field, a: &mut Design, b: &Design| { if let Some(n) = f.num { *a.numMut(n) = b.num(n); } else if let Some(s) = f.str { *a.txtMut(s) = b.txt(s).clone(); } };
    let mut next = into.clone();
    for f in designFields() { if differs(f, &from.all, &to.all) { copy(f, &mut next.all, &to.all); } }
    for (id, m) in &to.own {
        let d = next.own.entry(id.clone()).or_insert_with(|| into.all.clone());
        for f in designFields() { if differs(f, from.of(id), m) { copy(f, d, m); } }
    }
    for id in from.own.keys() { if !to.own.contains_key(id) { next.own.remove(id); } }
    next
}
// Chosen for all monitors, so it goes to every one that is here. What is kept for a monitor that is away waits for it.
fn isHere(id: &WString) -> bool { g_monitors.get().iter().any(|m| m.id == *id) }
// A whole design: monitors with one of their own go back to the shared one. Only what a design leaves alone stays theirs:
// what clicks do, own parts, hidden icons, and no bar at all. Says whether that changed the look of one.
pub(super) fn toEvery(to: &mut Designs, was: &Design) -> bool {
    let all = to.all.clone();
    let mut changed = false;
    to.own.retain(|id, m| {
        if !isHere(id) { return true; }
        let mut d = all.clone();
        for f in designFields() {
            let own = f.num == Some(num!(none)) || f.str == Some(txt!(hidden));
            let habit = f.page == "Mouse and clicks" || (f.page == "Own parts" && f.str.is_some());
            if !own && (!habit || forAll(f)) { continue; }
            if let Some(n) = f.num { if own || all.num(n) == was.num(n) { *d.numMut(n) = m.num(n); } }
            if let Some(s) = f.str { if own || all.txt(s) == was.txt(s) { *d.txtMut(s) = m.txt(s).clone(); } }
        }
        changed |= !same(&d, m);
        *m = d;
        !same(m, &all)
    });
    changed
}
pub fn commit() { commitChange(true, None); }
fn commitChange(follow: bool, files: Option<Files>) { // one undo step per finished change
    catchUp();
    putDesign();
    if files.is_none() && sameAll(&g_edit.get(), &g_done.get()) { return; }
    let design = g_section.v() == Section::Designer;
    if follow && g_target.get().empty() { // a setting for all monitors counts for those with a design of their own too
        let (mut edit, done) = (g_edit.get(), g_done.get());
        let (Designs { all, own }, done) = (&mut *edit, &done.all);
        for (id, m) in own.iter_mut() {
            let here = isHere(id);
            for f in designFields() {
                if f.num == Some(num!(none)) || f.str == Some(txt!(hidden)) { continue; }
                // one that is away follows only where it had the same, and never the designer
                if let Some(n) = f.num { if all.num(n) != done.num(n) && (here || (!design && m.num(n) == done.num(n))) { *m.numMut(n) = all.num(n); } }
                if let Some(s) = f.str { if all.txt(s) != done.txt(s) && (here || (!design && m.txt(s) == done.txt(s))) { *m.txtMut(s) = all.txt(s).clone(); } }
            }
        }
    }
    if !design { carry(&g_done.get(), &g_edit.get()); }
    g_again.set(true); // what the page says about it was drawn before
    g_undo.get().push(Step { d: g_done.get().clone(), files });
    if g_undo.get().len() > 200 { g_undo.get().remove(0); }
    g_redo.get().clear();
    g_done.set(g_edit.get().clone());
    g_before.set(false);
    if g_live.v() { sendPreview(); }
}
pub fn replaceDesigns(d: &Designs) { replaceWith(d, None); }
fn replaceWith(d: &Designs, files: Option<Files>) {
    let d = d.clone(); // it may be g_edit or a part of it
    g_edit.set(d);
    take();
    commitChange(false, files); // it says itself what each monitor has
    g_again.set(true);
}
// Everything at once, also over a design that is still being tried out
static g_tried: G<Vec<Designs>> = G::new(Vec::new()); // those: undo brings them back into the designer, but not onto the bars
/// files: other settings as they were before, which undo brings back too. false: the designs could not be saved
pub fn loadDesigns(d: &Designs, files: Option<Files>) -> bool {
    catchUp();
    putDesign();
    if !sameAll(&g_edit.get(), &g_saved.get()) { // that one gets an undo step of its own, below what the bars have
        g_undo.get().push(Step { d: g_edit.get().clone(), files: None });
        g_tried.get().push(g_edit.get().clone());
        g_done.set(g_saved.get().clone());
        g_edit.set(g_saved.get().clone());
    }
    if !d.save() { notSaved("The settings could not be saved."); take(); return false; }
    replaceWith(d, files);
    g_saved.set(d.clone());
    tellBars();
    true
}
pub(super) fn step(from: &G<Vec<Step>>, to: &G<Vec<Step>>) {
    catchUp();
    let Some(Step { d: back, files }) = from.get().pop() else { return };
    let mut now = None;
    if let Some(files) = &files { // these count at once, wherever undo is pressed
        now = filesNow(files.iter().map(|f| f.0.clone()));
        if now.is_none() || !filesPut(files) {
            if let Some(now) = &now { filesPut(now); }
            from.get().push(Step { d: back, files: Some(files.clone()) });
            notSaved("The settings could not be saved.");
            return;
        }
    }
    to.get().push(Step { d: g_edit.get().clone(), files: now });
    if files.is_some() || (g_section.v() != Section::Designer && !g_tried.get().iter().any(|t| sameAll(t, &back))) { carry(&g_edit.get(), &back); }
    g_done.set(back.clone());
    g_edit.set(back);
    if files.is_some() { settingsReplaced(); }
    take();
    g_focus.get().clear();
    g_before.set(false);
    if g_live.v() { sendPreview(); }
}

// ---- the pretend desktop ----------------------------------------------------------------
static g_pins: G<Vec<i32>> = G::new(Vec::new());
static g_canvas: L<BarCanvas> = L::new(BarCanvas::default);
static g_scene: L<Scene> = L::new(Scene::default);
static g_opening: G<i32> = G::new(-1); // the app that is just starting
static g_opensAt: G<f64> = G::new(0.0);
static g_shown: G<f32> = G::new(1.0); // of a bar that hides itself
static g_leftBar: G<u64> = G::new(0);
pub(super) fn zoneOf(d: &mut Design, z: i32) -> &mut WString { if z == 0 { &mut d.left } else if z == 1 { &mut d.centre } else { &mut d.right } }
pub(super) fn partLabel(k: Kind) -> WString {
    let own = ownIndex(k);
    let t = if own < 0 { WString::new() } else { g_d.get().txt(ownPart(own).text).clone() };
    if !t.empty() { return if t.size() > 22 { t.substrn(0, 20) + "\u{2026}" } else { t }; }
    for p in parts() { if p.kind == k { return w(p.label); } }
    WString::new()
}
pub(super) fn holdPart(k: Kind, zone: i32, at: i32, grab: POINT, size: SIZE) { // it leaves its place at once
    let mut h = g_held.get();
    h.kind = k;
    h.fromZone = zone;
    h.fromAt = at;
    h.zone = -1;
    h.grab = grab;
    h.size = size;
    g_active.set(w("part"));
    if zone < 0 { return; }
    let mut v = partsOf(zoneOf(&mut g_d.get(), zone));
    if at < v.len() as i32 { v.remove(at as usize); }
    *zoneOf(&mut g_d.get(), zone) = zoneText(&v);
}
fn dropPart(zone: i32, at: i32) {
    let mut v = partsOf(zoneOf(&mut g_d.get(), zone));
    let n = v.len() as i32;
    v.insert(max(0, min(at, n)) as usize, g_held.get().kind);
    *zoneOf(&mut g_d.get(), zone) = zoneText(&v);
}
pub(super) fn heldPart() { // after everything else, so that it lies on top
    let h = g_held.copy();
    if h.kind == Kind::None { return; }
    if !g_in.get().down {
        if h.zone >= 0 { dropPart(h.zone, h.at); }
        else if h.zone == -1 && h.fromZone >= 0 { dropPart(h.fromZone, h.fromAt); } // dropped beside everything: back it goes
        g_held.get().kind = Kind::None;
        g_again.set(true);
        return;
    }
    let p = g_in.get().p;
    let q = rect(p.x - h.grab.x, p.y - h.grab.y, h.size.cx, h.size.cy);
    box_(&q, 6.0, g_look.v().accent);
    say(partLabel(h.kind), &q, g_look.v().onAccent, 1, 12.0, false, false);
}
static g_press: G<i32> = G::new(-1); // the bar button the mouse went down on
static g_pressAt: G<POINT> = G::new(pt(0, 0));
static g_dragWin: G<i32> = G::new(-1);
static g_dragX: G<f64> = G::new(0.0);
static g_dragY: G<f64> = G::new(0.0);
static g_desk: G<RECT> = G::new(rc(0, 0, 0, 0));
static g_barRc: G<RECT> = G::new(rc(0, 0, 0, 0));

fn spotifyIcon() -> BitmapPtr {
    let p = Arc::new(Bitmap::new(96, 96, PixelFormat32bppPARGB));
    {
        let g = Graphics::fromImage(&p);
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        g.FillEllipse(&SolidBrush::new(Color::rgb(30, 215, 96)), 4, 4, 88, 88);
        for (x, y, w, h, thick) in [(18, 29, 62, 40, 8.0f32), (22, 43, 53, 34, 7.0), (26, 56, 44, 28, 5.5)] {
            let pen = Pen::new(Color::rgb(18, 18, 18), thick);
            pen.SetStartCap(2); // round
            pen.SetEndCap(2);
            g.DrawArc(&pen, x, y, w, h, 212, 122);
        }
    }
    Some(p)
}
// A web page that a browser shows as an app: its shortcut starts the browser, but does not have its name
fn isWebPage(a: &App) -> bool {
    let (exe, name) = (lower(baseName(&a.target)), lower(&a.name));
    for (browser, own) in [("firefox", "firefox"), ("chrome", "chrome"), ("msedge", "edge"), ("brave", "brave"), ("opera", "opera"), ("vivaldi", "vivaldi")] {
        if exe.starts(browser) { return name.find(own, 0) == NPOS && name.find("browser", 0) == NPOS; }
    }
    false
}
fn letterIcon(letter: &str, a: Color, b: Color) -> BitmapPtr {
    let p = Arc::new(Bitmap::new(96, 96, PixelFormat32bppPARGB));
    {
        let g = Graphics::fromImage(&p);
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        let q = GraphicsPath::new();
        for k in 0..4 { q.AddArc(if k == 1 || k == 2 { 48 } else { 6 }, if k > 1 { 48 } else { 6 }, 42, 42, 180.0f32 + (90 * k) as f32, 90); }
        q.CloseFigure();
        let br = LinearGradientBrush::new(PointF::new(0, 0), PointF::new(96, 96), a, b);
        g.FillPath(&br, &q);
        drawText(&g, letter, &rc(0, 0, 96, 94), "Segoe UI", 54.0, true, Color::rgb(255, 255, 255), 1, false);
    }
    Some(p)
}
pub(super) fn loadApps() {
    const kSpotify: usize = 4;
    static made: [(&str, &str, u32, u32); 8] = [ // name, letter, a, b
        ("Files", "F", 0xFFF6B73C, 0xFFE8892B), ("Browser", "B", 0xFF3FA7F5, 0xFF2563EB),
        ("Mail", "M", 0xFF38BDF8, 0xFF0E7490), ("Chat", "C", 0xFF8B8CF8, 0xFF5B45E0),
        ("Spotify", "", 0, 0), ("Photos", "P", 0xFFF472B6, 0xFFBE2A76),
        ("Code", "<", 0xFF5EA1F7, 0xFF274690), ("Game", "G", 0xFFFB7185, 0xFFB91C3C)];
    let example = |n: usize| -> FakeApp {
        let (name, letter, a, b) = made[n];
        FakeApp { app: App { name: tr(name), target: w("pretend\\") + name, ..Default::default() }, icon: if n == kSpotify { spotifyIcon() } else { letterIcon(letter, colourOf(a as i32), colourOf(b as i32)) } }
    };
    let mut spotify = false;
    // The person's own pins when there are any, so the preview looks like their PC. Pages of a browser are not apps that others know:
    // Spotify is in place of the first one.
    for m in g_cfg.get().pins.iter() {
        if !g_apps.get().is_empty() { break; }
        for p in m.apps.iter() {
            if g_apps.get().len() >= 7 { break; }
            if isWebPage(p) { if !spotify { spotify = true; g_apps.get().push(example(kSpotify)); } continue; }
            let i = appIcon(p, 96);
            spotify |= i.is_some() && lower(&p.name).find("spotify", 0) != NPOS;
            if i.is_some() { g_apps.get().push(FakeApp { app: p.clone(), icon: i }); }
        }
    }
    g_pins.get().clear();
    let own = g_apps.get().len();
    if own > 0 && !spotify { spotify = true; g_apps.get().push(example(kSpotify)); }
    for n in 0..made.len() {
        if g_apps.get().len() >= 8 && own >= 5 { break; }
        if n != kSpotify || !spotify { g_apps.get().push(example(n)); }
    }
    for i in 0..min(5, g_apps.get().len() as i32) { g_pins.get().push(i); }
}
fn newId() -> HWND { static n: G<usize> = G::new(1000); n.set(n.v() + 1); HWND(n.v() as *mut c_void) }
pub(super) fn openWindow(app: i32, title: impl Ws, x: f64, y: f64, w: f64, h: f64) -> HWND {
    let id = newId();
    g_wins.push(FakeWindow { id, app, title: title.ws(), x, y, w, h, ..Default::default() });
    id
}
fn openSmall(app: i32, title: impl Ws, x: f64, y: f64, w: f64, h: f64) -> HWND { let id = openWindow(app, title, x, y, w, h); changeFake(id, |w| w.min = true); id }
pub(super) fn fillDesktop() {
    g_wins.clear();
    let n = g_apps.get().len() as i32;
    let name = |i: i32| -> WString { g_apps.get()[(i % n) as usize].app.name.clone() };
    if g_crowd.v() >= 1 {
        openWindow(1 % n, name(1), 0.06, 0.10, 0.42, 0.58);
        openWindow(0, tr("Documents"), 0.52, 0.08, 0.36, 0.48);
        let id = openWindow(n - 1, name(n - 1), 0.34, 0.26, 0.40, 0.50);
        if g_extras.v() { changeFake(id, |w| w.badge = 3); }
    }
    if g_crowd.v() >= 2 {
        openSmall(1 % n, tr1("%1 - second window", name(1)), 0.12, 0.2, 0.4, 0.5);
        openSmall(1 % n, tr1("%1 - third window", name(1)), 0.2, 0.15, 0.4, 0.5);
        openSmall(0, tr("Downloads"), 0.5, 0.3, 0.36, 0.4);
        for i in 2..n - 1 { let id = openWindow(i, name(i), 0.1 + i as f64 * 0.05, 0.12 + i as f64 * 0.03, 0.38, 0.5); changeFake(id, |w| w.min = i % 2 != 0); }
    }
    if g_crowd.v() >= 1 && g_extras.v() {
        g_wins.changeAt(1, |w| w.progress = 40000);
        let last = openSmall(3 % n, name(3), 0.2, 0.3, 0.3, 0.4);
        changeFake(last, |w| w.flash = true);
    }
    let far_ = openSmall(2 % n, tr1("%1 (other monitor)", name(2)), 0.2, 0.2, 0.4, 0.5);
    changeFake(far_, |w| w.other = true);
    g_front.set(HWND::default());
    for w in g_wins.all() { if !w.min { g_front.set(w.id); } }
}
fn fake(h: HWND) -> Option<Rc<FakeWindow>> { g_wins.find(|w| w.id == h) }
fn changeFake(h: HWND, how: impl FnOnce(&mut FakeWindow)) { g_wins.change(|w| w.id == h, how); }
fn toFront(h: HWND) {
    if let Some(w) = g_wins.placeOf(|w| w.id == h).and_then(|i| g_wins.remove(i)) { g_wins.push(FakeWindow { min: false, flash: false, ..(*w).clone() }); }
    g_front.set(h);
}
fn nextFront() { g_front.set(HWND::default()); for w in g_wins.all() { if !w.min && !w.other { g_front.set(w.id); } } }
fn sameTarget(a: &App, b: &App) -> bool { a.target == b.target && a.aumid == b.aumid }

pub(super) fn fakeLook(it: &Item, _size: i32) -> ItemLook {
    let mut k = ItemLook::default();
    let apps = g_apps.get();
    if it.kind == Kind::Icon { k.icon = apps[it.id as usize % apps.len()].icon.clone(); return k; }
    if it.kind == Kind::Pin { for a in apps.iter() { if sameTarget(&a.app, &it.app) { k.icon = a.icon.clone(); } } return k; }
    let Some(w) = fake(it.hwnd) else { return k };
    k.icon = apps[w.app as usize].icon.clone();
    k.title = w.title.clone();
    k.minimized = w.min;
    for &h in it.all.iter() {
        if let Some(o) = fake(h) {
            k.active |= h == g_front.v();
            k.flash |= o.flash;
            if o.badge != 0 { k.count = ws!("{}", o.badge); }
            if o.progress != 0 { k.progress = o.progress; k.progressState = 2; }
        }
    }
    // never so, since pins have returned already; as in C++
    if it.kind == Kind::Pin && g_opening.v() >= 0 { k.starting = sameTarget(&apps[g_opening.v() as usize].app, &it.app); }
    k
}
pub fn fakeScene(d: &Design) -> Scene {
    let mut s = Scene::default();
    s.look = Some(Rc::new(fakeLook));
    if d.labelText != 0 {
        s.look = Some(Rc::new(|i: &Item, px: i32| -> ItemLook {
            let mut k = fakeLook(i, px);
            if let Some(w) = if i.kind == Kind::Window { fake(i.hwnd) } else { None } { k.title = g_apps.get()[w.app as usize].app.name.clone(); }
            k
        }));
    }
    s.quick.known = true;
    s.quick.internet = true;
    s.quick.net = Net::Wireless;
    s.quick.bars = 4;
    s.quick.volume = 45;
    s.quick.battery = 80;
    s.fresh = if g_extras.v() { 2 } else { 0 };
    s.media.id = w("player");
    s.media.playing = g_playing.v();
    s.media.previous = true;
    s.media.next = true;
    s.media.toggle = true;
    s.load.cpu = 23;
    s.load.memory = 58;
    for i in 0..30 { s.load.past.push_back(18 + (i * 37 % 29) + (if i > 11 && i < 17 { 40 } else { 0 })); }
    s.now = unsafe { GetLocalTime() };
    let mut order: Vec<i32> = g_pins.get().clone();
    let mut wins = g_wins.all();
    wins.sort_by_key(|w| w.id.0 as usize); // buttons keep their order
    for w in &wins { if !order.contains(&w.app) { order.push(w.app); } }
    for &a in &order {
        let mut any = false;
        let first = s.apps.len();
        for w in &wins {
            if w.app != a || (w.other && d.allMonitors == 0) { continue; }
            if any && d.group != 0 {
                if let Some(i) = s.apps.last_mut() {
                    i.all.push(w.id);
                    if !w.min { i.hwnd = w.id; }
                }
                continue;
            }
            let mut i = Item::new();
            i.kind = Kind::Window;
            i.hwnd = w.id;
            i.all = vec![w.id];
            s.apps.push(i);
            any = true;
        }
        if !any && d.pins != 0 && g_pins.get().contains(&a) {
            let mut i = Item::new();
            i.kind = Kind::Pin;
            i.app = g_apps.get()[a as usize].app.clone();
            s.apps.push(i);
        }
        if first < s.apps.len() { s.apps[first].slot = ws!("{}", a); }
    }
    if d.labelsFor != 0 {
        for i in s.apps.iter_mut() { if i.kind == Kind::Window { i.wide = i.all.contains(&g_front.v()); } }
    }
    for k in 0..2usize {
        let mut i = Item::new();
        i.kind = Kind::Icon;
        i.hwnd = HWND((10 + k) as *mut c_void);
        i.id = g_apps.get().len().wrapping_sub(1 + k) as u32;
        s.icons.push(i);
    }
    s
}

pub(super) fn wallpaper() -> BitmapPtr {
    static own: G<BitmapPtr> = G::new(None);
    static looked: G<bool> = G::new(false);
    if g_wall.v() != 0 { return None; }
    if !looked.v() {
        looked.set(true);
        let mut f = [0u16; MAX_PATH as usize];
        unsafe { let _ = SystemParametersInfoW(SPI_GETDESKWALLPAPER, MAX_PATH, Some(f.as_mut_ptr() as *mut c_void), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
        let raw = Bitmap::fromFile(&WString::upTo0(&f));
        if f[0] != 0 && raw.GetLastStatus() == Ok_ && raw.GetWidth() != 0 {
            let k = min(1.0, 1600.0 / raw.GetWidth() as f64);
            let made = Arc::new(Bitmap::new((raw.GetWidth() as f64 * k) as i32, max(1, (raw.GetHeight() as f64 * k) as i32), PixelFormat32bppPARGB));
            {
                let g = Graphics::fromImage(&made);
                g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
                g.DrawImage(&raw, 0, 0, made.GetWidth(), made.GetHeight());
            }
            own.set(Some(made));
        }
    }
    own.get().clone()
}
fn drawWall(g: &Graphics, r: &RECT) { // drawn once per size, then copied
    static kept: G<Option<Bitmap>> = G::new(None);
    static kind: G<i32> = G::new(-1);
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 { return; }
    let good = match &*kept.get() { Some(b) => kind.v() == g_wall.v() && b.GetWidth() == w && b.GetHeight() == h, None => false };
    if !good {
        let b = Bitmap::new(w, h, PixelFormat32bppPARGB);
        kind.set(g_wall.v());
        {
            let k = Graphics::fromImage(&b);
            k.SetSmoothingMode(SmoothingModeAntiAlias);
            k.SetInterpolationMode(InterpolationModeHighQualityBicubic);
            drawWallNow(&k, &rc(0, 0, w, h));
        }
        kept.set(Some(b));
    }
    let wall = kept.get();
    let Some(b) = &*wall else { return };
    let st = g.Save();
    g.SetInterpolationMode(InterpolationModeNearestNeighbor);
    g.SetCompositingMode(CompositingModeSourceCopy);
    g.DrawImage(b, r.left, r.top, w, h);
    g.Restore(st);
}
pub(super) fn drawWallNow(g: &Graphics, r: &RECT) {
    let f = RectF::new(r.left, r.top, r.right - r.left, r.bottom - r.top);
    if let Some(w) = wallpaper() {
        let k = max(f.Width / w.GetWidth() as f32, f.Height / w.GetHeight() as f32);
        let (sw, sh) = (f.Width / k, f.Height / k);
        g.DrawImagePart(&w, f, (w.GetWidth() as f32 - sw) / 2.0, (w.GetHeight() as f32 - sh) / 2.0, sw, sh, None);
        return;
    }
    let light = g_wall.v() == 1;
    let b = LinearGradientBrush::new(PointF::new(f.X - 1.0, f.Y - 1.0), PointF::new(f.X + f.Width, f.Y + f.Height), if light { Color::rgb(222, 233, 248) } else { Color::rgb(18, 30, 62) },
                                     if light { Color::rgb(246, 226, 214) } else { Color::rgb(76, 32, 92) });
    g.FillRectangleF(&b, f);
    for i in 0..4 { // soft shapes, so that see-through bars have something behind them
        let s = SolidBrush::new(if light { Color::argb(60, 255, 255 - i * 14, 255 - i * 30) } else { Color::argb(38, 90 + i * 40, 120, 255 - i * 34) });
        let z = f.Width * (0.24f32 + 0.07f32 * i as f32);
        g.FillEllipse(&s, f.X + f.Width * (0.04f32 + 0.25f32 * i as f32) - z / 4.0, f.Y + f.Height * (0.75f32 - 0.17f32 * (i % 3) as f32), z, z);
    }
}

fn workArea(desk: &RECT, strip: &RECT, d: &Design, gap: i32) -> RECT {
    let mut r = *desk;
    if d.reserve == 0 || d.autoHide != 0 || d.none != 0 { return r; }
    if d.edge == 0 { r.bottom = strip.top - gap; }
    if d.edge == 1 { r.top = strip.bottom + gap; }
    if d.edge == 2 { r.left = strip.right + gap; }
    if d.edge == 3 { r.right = strip.left - gap; }
    r
}
fn windowRect(w: &FakeWindow, work: &RECT) -> RECT {
    if w.max { return *work; }
    let (W, H) = ((work.right - work.left) as f64, (work.bottom - work.top) as f64);
    rect(work.left + (w.x * W) as i32, work.top + (w.y * H) as i32, (w.w * W) as i32, (w.h * H) as i32)
}

fn drawWindows(g: &Graphics, work: &RECT, u: f32) {
    let c = Color::rgb;
    for w in g_wins.all() {
        if w.min || w.other { continue; }
        let r = windowRect(&w, work);
        let front = w.id == g_front.v();
        if !w.max { let mut s = r; inflate(&mut s, (3.0 * u) as i32, (3.0 * u) as i32); offset(&mut s, 0, (2.0 * u) as i32); fillRound(g, &s, 9.0 * u, Color::argb(if front { 70 } else { 36 }, 0, 0, 0)); }
        fillRound(g, &r, if w.max { 0.0 } else { 7.0 * u }, if front { c(250, 251, 253) } else { c(233, 235, 240) });
        let t = rc(r.left + (32.0 * u) as i32, r.top, r.right - (64.0 * u) as i32, r.top + (30.0 * u) as i32);
        if let Some(i) = &g_apps.get()[w.app as usize].icon { g.DrawImageF(i, RectF::new(r.left as f32 + 9.0 * u, r.top as f32 + 7.0 * u, 16.0 * u, 16.0 * u)); }
        drawText(g, &w.title, &t, "Segoe UI", 12.0 * u, false, if front { c(30, 32, 38) } else { c(130, 134, 145) }, 0, false);
        let p = Pen::new(if front { c(70, 74, 84) } else { c(160, 164, 174) }, max(1.0f32, 1.2f32 * u));
        let (x, y) = (r.right as f32 - 18.0 * u, r.top as f32 + 15.0 * u);
        g.DrawLine(&p, x - 4.0 * u, y - 4.0 * u, x + 4.0 * u, y + 4.0 * u);
        g.DrawLine(&p, x - 4.0 * u, y + 4.0 * u, x + 4.0 * u, y - 4.0 * u);
        g.DrawRectangle(&p, x - 28.0 * u, y - 4.0 * u, 8.0 * u, 8.0 * u);
        let b = SolidBrush::new(if front { c(226, 230, 238) } else { c(220, 223, 230) });
        let (left, wide) = (r.left as f32 + 16.0 * u, (r.right - r.left) as f32 - 32.0 * u);
        for i in 0..8 {
            let ly = r.top as f32 + (46 + i * 22) as f32 * u;
            if ly + 12.0 * u > r.bottom as f32 - 8.0 * u { break; }
            g.FillRectangle(&b, left, ly, wide * (0.95f32 - 0.12f32 * ((i * 5 + w.app) % 5) as f32), 10.0 * u);
        }
    }
}

static g_panel: G<Option<&'static PanelKind>> = G::new(None); // the one that opened last
static g_panelWas: G<Option<&'static PanelKind>> = G::new(None); // the one that was open when the mouse went down
fn openPanel(kind: &'static PanelKind, it: &Item, about: &str) {
    if let Some(was) = g_panelWas.v() { if std::ptr::eq(was, kind) { return; } } // a second click only closes it
    let mut r = it.rc;
    offset(&mut r, g_barRc.v().left, g_barRc.v().top);
    let mut two = [pt(r.left, r.top), pt(r.right, r.bottom)];
    unsafe { MapWindowPoints(Some(g_wnd.v()), None, &mut two); }
    let r = rc(two[0].x, two[0].y, two[1].x, two[1].y);
    if !about.is_empty() { note(about); }
    g_later.set(Some(Box::new(move || {
        static first: G<bool> = G::new(true); // the names of apps and the state of the network, which the bars always know
        if first.v() { statusStart(); }
        first.set(false);
        refreshWindows();
        g_theme.set(g_bar.get().theme);
        g_panel.set(Some(kind));
        panelToggle(kind, unsafe { MonitorFromWindow(g_wnd.v(), MONITOR_DEFAULTTONEAREST) }, g_dpi.v(), &r, g_bar.get().d.edge);
    })));
}

pub(super) fn preview(area: &RECT) -> bool { // true when the mouse is over it
    let mut b = g_bar.take(); // a click can do anything, so nobody else finds the bar half changed
    let over = previewOf(*area, &mut b);
    g_bar.set(b);
    over
}
fn previewOf(area: RECT, b: &mut BarView) -> bool {
    let mut d = g_d.copy(); // taken again where something may have changed it
    let (W, H) = (area.right - area.left, area.bottom - area.top);
    // Actual size: a piece of screen as large as this area. Whole screen: all of the monitor, scaled down.
    let mut m: Option<Monitor> = None;
    for o in g_monitors.get().iter() { if o.id == *g_target.get() || m.is_none() { m = Some(o.clone()); } }
    let mut shrink = 1.0f64;
    let dpi = g_dpi.v() as f64;
    g_desk.set(area);
    if g_zoom.v() != 0 {
        if let Some(m) = &m {
            let (mw, mh) = ((m.rc.right - m.rc.left) as f64 * 96.0 / m.dpi as f64, (m.rc.bottom - m.rc.top) as f64 * 96.0 / m.dpi as f64);
            shrink = min(W as f64 / mw, H as f64 / mh) * 96.0 / dpi;
            let (w, h) = ((mw * shrink * dpi / 96.0) as i32, (mh * shrink * dpi / 96.0) as i32);
            g_desk.set(rect(area.left + (W - w) / 2, area.top + (H - h) / 2, w, h));
        }
    }
    let k = g_desk.v();
    let side = d.edge >= 2;
    if g_opening.v() >= 0 && g_now.v() > g_opensAt.v() { // an app takes a moment to start, so that its icon can show it
        let o = (g_wins.len() % 6) as f64 * 0.05;
        let app = g_opening.v();
        g_opening.set(-1);
        let id = openWindow(app, &g_apps.get()[app as usize].app.name, 0.14 + o, 0.08 + o, 0.42, 0.52);
        toFront(id);
    }
    if b.d.edge != d.edge { b.acts.clear(); b.bodyLen = 0.0; }
    b.d = d.clone();
    b.theme = themeOf(&d);
    g_scene.set(fakeScene(&d));
    let dpiWas = b.dpi;
    let room = if side { k.bottom - k.top } else { k.right - k.left };
    let (mut thick, mut gap);
    let mut strip;
    loop { // a piece of screen is too low for a bar at the side: smaller until its buttons fit
        b.dpi = max(8, (dpi * shrink) as i32) as u32;
        thick = max(4, b.px(d.height));
        gap = b.px(d.away);
        strip = k;
        if d.edge == 0 { strip.bottom -= gap; strip.top = strip.bottom - thick; }
        if d.edge == 1 { strip.top += gap; strip.bottom = strip.top + thick; }
        if d.edge == 2 { strip.left += gap; strip.right = strip.left + thick; }
        if d.edge == 3 { strip.right -= gap; strip.left = strip.right - thick; }
        b.size = sz(strip.right - strip.left, strip.bottom - strip.top);
        layoutBar(b, &g_scene.get(), room);
        let mut squeezed = false;
        for i in b.items.iter() { squeezed |= (i.kind == Kind::Pin || i.kind == Kind::Window) && i.rc.bottom - i.rc.top < b.px(d.button); }
        if !side || g_zoom.v() != 0 || !squeezed || shrink < 0.35 { break; }
        shrink *= 0.9;
    }
    let u = b.dpi as f32 / 96.0;
    if dpiWas != b.dpi || b.space != room { b.acts.clear(); b.bodyLen = 0.0; }
    b.space = room;
    b.realLength = 0;
    if let Some(m) = &m {
        if g_zoom.v() == 0 && d.fit == 0 { // this piece of screen is shorter than the monitor
            let all = mulDiv(if side { m.rc.bottom - m.rc.top } else { m.rc.right - m.rc.left }, b.dpi as i32, m.dpi as i32);
            if all > room { b.realLength = (if side { b.size.cy } else { b.size.cx }) + (all - room) * d.length / 100; }
        }
    }
    b.from = (room - (if side { b.size.cy } else { b.size.cx })) / 2;
    settleBar(b, &g_scene.get());
    let mut barRc = strip;
    if side { barRc.top += (room - b.size.cy) / 2; barRc.bottom = barRc.top + b.size.cy; }
    else { barRc.left += (room - b.size.cx) / 2; barRc.right = barRc.left + b.size.cx; }
    g_barRc.set(barRc);
    let work = workArea(&k, &strip, &d, gap);

    // --- the mouse on the pretend desktop
    let here = inside(&k);
    let mouseAt = g_in.get().p;
    let (pressed, down) = (g_in.get().pressed, g_in.get().down);
    let at = pt(mouseAt.x - barRc.left, mouseAt.y - barRc.top);
    let mut reach = strip;
    if d.edge == 0 { reach.bottom = k.bottom; }
    if d.edge == 1 { reach.top = k.top; }
    if d.edge == 2 { reach.left = k.left; }
    if d.edge == 3 { reach.right = k.right; }
    let mut edge = reach;
    if g_shown.v() < 0.5 {
        if d.edge == 0 { edge.top = k.bottom - px(5); }
        if d.edge == 1 { edge.bottom = k.top + px(5); }
        if d.edge == 2 { edge.right = k.left + px(5); }
        if d.edge == 3 { edge.left = k.right - px(5); }
    }
    let now = ticks();
    let mut wantBar = !g_full.v() && d.none == 0 && (d.autoHide == 0 || (here && ptIn(&edge, mouseAt)) || g_startOpen.v());
    if g_full.v() && g_startOpen.v() && d.none == 0 { wantBar = true; }
    if wantBar { g_leftBar.set(now); }
    static drawnAt: G<f64> = G::new(0.0);
    let dt: f32 = if g_barMoves.v() { min(0.05, g_now.v() - drawnAt.v()) as f32 } else { 1.0 / 120.0f32 };
    drawnAt.set(g_now.v());
    let goal: f32 = if wantBar || (!g_full.v() && d.none == 0 && now.wrapping_sub(g_leftBar.v()) < d.hideDelay as u64) { 1.0 } else { 0.0 };
    g_barMoves.set(false);
    if g_shown.v() != goal {
        let step = if moves(&d) { dt / 0.18f32 } else { 1.0 };
        g_shown.set(if goal > g_shown.v() { min(goal, g_shown.v() + step) } else { max(goal, g_shown.v() - step) });
        g_barMoves.set(true);
    }
    if !wantBar && goal > 0.0 { g_barMoves.set(true); }
    let overBar = here && g_shown.v() > 0.9 && ptIn(&barRc, mouseAt);
    let hot = mouseOn(b, at, overBar && g_dragWin.v() < 0 && g_held.get().kind == Kind::None);
    b.hot = hot;
    if pressed && here && !overBar {
        let inMenu = g_startOpen.v();
        g_startOpen.set(false);
        for w in g_wins.all().into_iter().rev() {
            if inMenu || g_full.v() { break; }
            let r = windowRect(&w, &work);
            if w.min || w.other || !ptIn(&r, mouseAt) { continue; }
            let x = rc(r.right - (32.0 * u) as i32, r.top, r.right, r.top + (30.0 * u) as i32);
            let big = rc(x.left - (28.0 * u) as i32, x.top, x.left, x.bottom);
            let id = w.id;
            if ptIn(&x, mouseAt) { g_wins.keep(|o| o.id != id); nextFront(); break; }
            if ptIn(&big, mouseAt) { changeFake(id, |w| w.max = !w.max); }
            else if (mouseAt.y as f32) < r.top as f32 + 30.0 * u && !w.max {
                g_active.set(crate::base::w("window"));
                g_dragX.set(w.x - mouseAt.x as f64 / (work.right - work.left) as f64);
                g_dragY.set(w.y - mouseAt.y as f64 / (work.bottom - work.top) as f64);
                g_dragWin.set(1);
            }
            toFront(id);
            break;
        }
        g_again.set(true);
    }
    if g_dragWin.v() >= 0 {
        changeFake(g_front.v(), |w| {
            w.x = min(0.95, max(-0.3, g_dragX.v() + mouseAt.x as f64 / (work.right - work.left) as f64));
            w.y = min(0.95, max(0.0, g_dragY.v() + mouseAt.y as f64 / (work.bottom - work.top) as f64));
        });
        if !down { g_dragWin.set(-1); }
    }
    if pressed { g_panelWas.set(if !panelMonitor().0.is_null() { g_panel.v() } else { None }); panelClose(); }
    // panelClose destroys a window, and what comes of that may have changed the input
    let mouseAt = g_in.get().p;
    let (pressed, released, down, right) = (g_in.get().pressed, g_in.get().released, g_in.get().down, g_in.get().right);
    if pressed && overBar && (hot < 0 || d.clickButtons != 0) { clickOn(b, at); }
    if pressed && overBar && hot >= 0 {
        g_press.set(hot);
        g_pressAt.set(mouseAt);
        g_active.set(w("bar"));
        let from = b.from;
        let a = &mut b.acts[hot as usize];
        a.press = max(a.press, 0.6f32);
        a.tap = 0.0;
        a.tapAt = if side { pt(at.x, at.y + from) } else { pt(at.x + from, at.y) };
    }
    if g_press.v() >= b.items.len() as i32 { g_press.set(-1); }
    if g_press.v() >= 0 && down && ((mouseAt.x - g_pressAt.v().x).abs() > px(6) || (mouseAt.y - g_pressAt.v().y).abs() > px(6)) {
        let it = b.items[g_press.v() as usize].clone();
        let kind = if it.kind == Kind::Pin || it.kind == Kind::Window { Kind::Apps } else if it.kind == Kind::Icon { Kind::Tray } else { it.kind };
        let z = sz(widthOf(partLabel(kind), 12.0, false) + px(22), px(34));
        holdPart(kind, it.zone, it.part, pt(z.cx / 2, z.cy / 2), z);
        d = g_d.copy(); // the part is no longer in it
        g_press.set(-1);
        g_startOpen.set(false);
        g_again.set(true);
    }
    let act = g_press.v() >= 0 && released && overBar && hot == g_press.v();
    if released { g_press.set(-1); }
    b.down = g_press.v();
    let mut dropMark = RECT::default();
    if g_held.get().kind != Kind::None && here && g_shown.v() > 0.9 && ptIn(&reach, mouseAt) {
        // The area whose parts are under the mouse, or else the nearest third of the bar
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        let (mouse, whole) = if side { (at.y, b.size.cy) } else { (at.x, b.size.cx) };
        let mut zone = -1;
        for i in b.items.iter() {
            let z = i.zone as usize;
            lo[z] = min(lo[z], if side { i.rc.top } else { i.rc.left });
            hi[z] = max(hi[z], if side { i.rc.bottom } else { i.rc.right });
        }
        for z in 0..3 { if mouse >= lo[z] - px(12) && mouse <= hi[z] + px(12) { zone = z as i32; } }
        if zone < 0 && d.fit != 0 {
            let mut best = i32::MAX;
            for z in 0..3 { if lo[z] <= hi[z] { let far_ = if mouse < lo[z] { lo[z] - mouse } else { mouse - hi[z] }; if far_ < best { best = far_; zone = z as i32; } } }
        }
        if zone < 0 { zone = max(0, min(2, mouse * 3 / max(1, whole))); }
        let (mut to, mut x) = (0, -1); // before the first part whose middle is beyond the mouse
        let mut places: BTreeMap<i32, (i32, i32)> = BTreeMap::new();
        for i in b.items.iter() {
            if i.zone != zone { continue; }
            let (a, e) = if side { (i.rc.top, i.rc.bottom) } else { (i.rc.left, i.rc.right) };
            places.entry(i.part).and_modify(|r| *r = (min(a, r.0), max(e, r.1))).or_insert((a, e));
        }
        for (&part, r) in &places {
            if (r.0 + r.1) / 2 >= mouse { if x < 0 { x = r.0; } break; }
            to = part + 1;
            let next = places.range(part + 1..).next();
            x = match next { None => r.1, Some((_, n)) => n.0 };
            if let Some((_, n)) = next { if (n.0 + n.1) / 2 < mouse { x = -1; } }
        }
        if places.is_empty() { x = if zone == 0 { b.px(d.inset) } else if zone == 2 { whole - b.px(d.inset) } else { whole / 2 }; }
        g_held.get().zone = zone;
        g_held.get().at = to;
        dropMark = if side { rect(barRc.left + px(2), barRc.top + x - px(1), b.size.cx - px(4), px(3)) }
                   else { rect(barRc.left + x - px(1), barRc.top + px(2), px(3), b.size.cy - px(4)) };
    }
    if act {
        let it = b.items[hot as usize].clone();
        let mut start = false;
        match it.kind {
            Kind::Start => start = !g_startOpen.v(),
            Kind::Pin => {
                for (i, a) in g_apps.get().iter().enumerate() {
                    if sameTarget(&a.app, &it.app) {
                        g_opening.set(i as i32);
                        g_opensAt.set(g_now.v() + if moves(&d) && d.starting != 3 { 1.2 } else { 0.0 });
                        break;
                    }
                }
            }
            Kind::Window => {
                let in_ = it.all.iter().position(|&h| h == g_front.v());
                if it.all.len() > 1 { toFront(match in_ { Some(n) if n + 1 < it.all.len() => it.all[n + 1], _ => it.all[0] }); }
                else if in_.is_some() { if d.click == 0 { changeFake(g_front.v(), |w| w.min = true); nextFront(); } }
                else { toFront(it.hwnd); }
            }
            Kind::Desktop => {
                let any = g_wins.find(|w| !w.min && !w.other).is_some();
                g_wins.changeAll(|w| if !w.other { w.min = any; });
                nextFront();
            }
            Kind::Music => if it.id == 1 { g_playing.set(!g_playing.v()); },
            Kind::Load => note("Opens Task Manager on the real bar."),
            Kind::Own1 | Kind::Own2 | Kind::Own3 => {
                let open = d.txt(ownPart(ownIndex(it.kind)).open).clone();
                note(if open.empty() { w("A right click leads to its settings.") } else { tr1("On the real bar this opens %1", open) });
            }
            // These panels are ours, so the preview opens the real ones.
            Kind::Quick => {
                if d.panel == 1 { note("Opens Windows' quick settings on the real bar."); }
                else { openPanel(&kSoundPanel, &it, if d.panel != 0 { "This is the real panel: it changes your volume." } else { "The real panel, for monitors where Windows cannot show its own." }); }
            }
            Kind::Clock => {
                if d.calendar == 1 { note("Opens Windows' calendar on the real bar."); }
                else { openPanel(&kCalendarPanel, &it, if d.calendar != 0 { "" } else { "The main monitor opens Windows' own calendar instead." }); }
            }
            Kind::Icon | Kind::Tray | Kind::Bell | Kind::Search | Kind::TaskView | Kind::Widgets => {
                for p in parts() { if p.kind == (if it.kind == Kind::Icon { Kind::Tray } else { it.kind }) { note(tr1("%1 opens on the real bar.", tr(p.label))); } }
            }
            _ => {}
        }
        g_startOpen.set(start);
        g_again.set(true);
    }

    if right && here { // straight to the settings of what is under the mouse
        let mut page = if overBar { pageOf("Background") } else { -1 };
        if hot >= 0 {
            page = match b.items[hot as usize].kind {
                Kind::Pin | Kind::Window => pageOf("App buttons"),
                Kind::Clock => pageOf("Clock"),
                Kind::Start => pageOf("Start button"),
                Kind::Icon | Kind::Tray | Kind::Quick | Kind::Bell | Kind::Load => pageOf("Tray and extras"),
                Kind::Own1 | Kind::Own2 | Kind::Own3 => pageOf("Own parts"),
                _ => pageOf("Layout"),
            };
        }
        if page >= 0 { openPage(page); d = g_d.copy(); }
    }

    if stepBar(b, dt as f64) { g_barMoves.set(true); }
    if b.fxLive || answers(&d) { if stepEffects(b, true) < 1e8 { g_barMoves.set(true); } }
    if g_opening.v() >= 0 { g_barMoves.set(true); }

    // --- drawing it
    if !drawn(&area) { return here; }
    static g_deskPx: G<Vec<u32>> = G::new(Vec::new()); // the pretend desktop without the bar, drawn when something on it changes
    static deskIs: G<String> = G::new(String::new());
    let mut desk = g_deskPx.get();
    let (kw, kh) = (k.right - k.left, k.bottom - k.top);
    if kw <= 0 || kh <= 0 { return here; }
    let mut start = RECT::default();
    for i in b.items.iter() { if i.kind == Kind::Start { start = i.rc; } }
    let mut is = format!("{} {} {} {:.6} {} {} {} {}{}", kw, kh, g_wall.v(), u, work.left - k.left, work.top - k.top,
                         work.right - k.left, work.bottom - k.top, if g_full.v() { " full" } else { "" });
    if g_startOpen.v() { is += &format!(" start {} {} {}{}", barRc.left + start.left, barRc.top + start.top, d.edge, if b.theme.light { "l" } else { "d" }); }
    for w in g_wins.all() {
        if !w.min && !w.other { is += &format!("|{} {:.6} {:.6}{}{}", w.id.0 as usize, w.x, w.y, if w.max { "m" } else { "" }, if w.id == g_front.v() { "f" } else { "" }); }
    }
    let newDesk = is != *deskIs.get() || desk.len() != kw as usize * kh as usize;
    if newDesk {
        deskIs.set(is);
        desk.clear();
        desk.resize(kw as usize * kh as usize, 0);
        let canvas = Bitmap::over(kw, kh, kw * 4, PixelFormat32bppPARGB, desk.as_mut_ptr());
        let g = Graphics::fromImage(&canvas);
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
        g.TranslateTransform(-k.left, -k.top);
        drawWall(&g, &k);
        if !g_full.v() { drawWindows(&g, &work, u); }
        else {
            let br = SolidBrush::new(Color::rgb(10, 12, 16));
            g.FillRectangle(&br, k.left, k.top, k.right - k.left, k.bottom - k.top);
            drawText(&g, tr("A full-screen game or video"), &k, "Segoe UI", 20.0 * u, false, Color::rgb(120, 128, 145), 1, false);
        }
        if g_startOpen.v() {
            let (w, h) = ((360.0 * u) as i32, min((380.0 * u) as i32, (k.bottom - k.top) * 7 / 10));
            let mut by = if start.right != 0 { start } else { rc(0, 0, barRc.right - barRc.left, barRc.bottom - barRc.top) };
            offset(&mut by, barRc.left, barRc.top);
            let (mut x, mut y, o) = ((by.left + by.right - w) / 2, (by.top + by.bottom - h) / 2, (10.0 * u) as i32);
            if d.edge == 0 { y = barRc.top - h - o; }
            if d.edge == 1 { y = barRc.bottom + o; }
            if d.edge == 2 { x = barRc.right + o; }
            if d.edge == 3 { x = barRc.left - w - o; }
            x = max(k.left + o, min(x, k.right - w - o));
            y = max(k.top + o, min(y, k.bottom - h - o));
            let r = rect(x, y, w, h);
            fillRound(&g, &r, 10.0 * u, if b.theme.light { Color::rgb(248, 248, 250) } else { Color::rgb(38, 40, 48) });
            let c = if b.theme.light { Color::rgb(40, 42, 50) } else { Color::rgb(235, 236, 240) };
            drawText(&g, "Start", &rc(r.left + 2 * o, r.top + o, r.right, r.top + 4 * o), "Segoe UI", 15.0 * u, true, c, 0, false);
            for (i, a) in g_apps.get().iter().enumerate() {
                let i = i as i32;
                if let Some(icon) = &a.icon { g.DrawImageF(icon, RectF::new(r.left as f32 + (24 + i % 4 * 82) as f32 * u, r.top as f32 + (56 + i / 4 * 84) as f32 * u, 40.0 * u, 40.0 * u)); }
            }
        }
    }

    // The bar as it is now, and where it lies while it slides in or out
    let mut canvas = g_canvas.get();
    let shown = g_shown.v();
    let alive = movesBehind(&d) && shown > 0.01;
    let show = alive && g_now.v() - g_showed.v() >= showPause(&d, b.stirred()) - 0.002;
    if show { g_showed.set(g_now.v()); }
    let mut part = RECT::default();
    if shown > 0.01 { part = canvas.paint(b, &g_scene.get(), show); }
    let z = canvas.size();
    let out = shown * shown * (3.0 - 2.0 * shown);
    let travel = ((1.0 - out) * (thick + gap) as f32) as i32;
    let dx = if d.edge == 2 { -travel } else if d.edge == 3 { travel } else { 0 };
    let dy = if d.edge == 0 { travel } else if d.edge == 1 { -travel } else { 0 };
    let inPic = canvas.bar();
    let mut pic = rect(strip.left - (if side { inPic.left } else { 0 }) + dx, strip.top - (if side { 0 } else { inPic.top }) + dy, z.cx, z.cy);
    if shown <= 0.01 { pic = RECT::default(); }
    static picWas: G<RECT> = G::new(rc(0, 0, 0, 0));
    static markWas: G<RECT> = G::new(rc(0, 0, 0, 0));
    static hintWas: G<bool> = G::new(false);
    let hint = shown <= 0.01 && !g_full.v();
    let mut dirty = part;
    if !isEmpty(&part) { offset(&mut dirty, pic.left, pic.top); }
    if !sameRect(&pic, &picWas.v()) { dirty = union(&dirty, &pic); dirty = union(&dirty, &picWas.v()); }
    if !sameRect(&dropMark, &markWas.v()) { dirty = union(&dirty, &dropMark); dirty = union(&dirty, &markWas.v()); }
    if newDesk || hint != hintWas.v() { dirty = k; }
    static strengthWas: G<i32> = G::new(100);
    let strength = if d.faint >= 100 || g_held.get().kind != Kind::None { 100 } else { lround((d.faint as f32 + (100 - d.faint) as f32 * b.near_) as f64) };
    if strength != strengthWas.v() { dirty = union(&dirty, &pic); strengthWas.set(strength); }
    picWas.set(pic);
    markWas.set(dropMark);
    hintWas.set(hint);
    g_changed.set(intersect(&dirty, &k).unwrap_or_default());
    let (was, clip) = (g_paint.v(), g_clip.v());
    if g_only.v() { g_paint.set(g_changed.v()); } // the rest of the window stays as it is
    if isEmpty(&g_paint.v()) { g_paint.set(was); return here; }
    g_clip.set(k);
    putPixels(&k, desk.as_ptr(), kw, false);
    if shown > 0.01 && blurs(&d) { // a rough stand-in for the blur Windows does
        if let Some(g) = gg() {
            let mut r = inPic;
            offset(&mut r, pic.left, pic.top);
            let (rw, rh) = (r.right - r.left, r.bottom - r.top);
            let (sw, sh) = (max(2, rw / 14), max(2, rh / 14));
            let small_ = Bitmap::new(sw, sh, PixelFormat32bppPARGB);
            let whole = Bitmap::over(kw, kh, kw * 4, PixelFormat32bppPARGB, desk.as_mut_ptr());
            {
                let s = Graphics::fromImage(&small_);
                s.SetInterpolationMode(InterpolationModeHighQualityBilinear);
                let a = ImageAttributes::new();
                a.SetWrapMode(WrapModeTileFlipXY);
                s.DrawImagePart(&whole, RectF::new(0, 0, sw, sh), r.left - k.left, r.top - k.top, rw, rh, Some(&a));
            }
            let p = GraphicsPath::new();
            let c = max(1.0f32, min(b.px(d.corner) as f32 * 2.0, min(rw, rh) as f32));
            p.AddArc(r.left, r.top, c, c, 180, 90);
            p.AddArc(r.right as f32 - c, r.top, c, c, 270, 90);
            p.AddArc(r.right as f32 - c, r.bottom as f32 - c, c, c, 0, 90);
            p.AddArc(r.left, r.bottom as f32 - c, c, c, 90, 90);
            p.CloseFigure();
            let st = g.Save();
            let q = g_paint.v();
            g.SetClipRect(Rect::new(q.left, q.top, q.right - q.left, q.bottom - q.top), CombineModeReplace);
            g.SetClipPath(&p, CombineModeIntersect);
            g.SetInterpolationMode(InterpolationModeHighQualityBilinear);
            let a = ImageAttributes::new();
            a.SetWrapMode(WrapModeTileFlipXY);
            g.DrawImagePart(&small_, RectF::new(r.left, r.top, rw, rh), 0, 0, sw, sh, Some(&a));
            g.Restore(st);
        }
    }
    if shown > 0.01 && strength < 100 {
        static g_weak: G<Vec<u32>> = G::new(Vec::new());
        let mut weak = g_weak.get();
        weak.clear();
        if !canvas.pixels().is_null() { weak.extend_from_slice(unsafe { std::slice::from_raw_parts(canvas.pixels(), z.cx as usize * z.cy as usize) }); }
        let by = (strength * 256 / 100) as u32;
        for c in weak.iter_mut() { *c = ((*c & 0xFF00FF).wrapping_mul(by) >> 8 & 0xFF00FF) | ((*c >> 8 & 0xFF00FF).wrapping_mul(by) & 0xFF00FF00); }
        putPixels(&pic, weak.as_ptr(), z.cx, true);
    } else if shown > 0.01 { putPixels(&pic, canvas.pixels(), z.cx, true); }
    if hint { // an empty preview would look broken
        let t = if d.none != 0 { "No bar here. The windows of this monitor are on the main bar." } else { "The bar is hidden. Move the mouse to this edge." };
        let (w, h, o) = (widthOf(t, 13.0, false) + px(28), px(28), px(10));
        let x = if d.edge == 2 { k.left + o } else if d.edge == 3 { k.right - o - w } else { (k.left + k.right - w) / 2 };
        let y = if d.edge == 0 { k.bottom - o - h } else if d.edge == 1 { k.top + o } else { (k.top + k.bottom - h) / 2 };
        box_(&rect(x, y, w, h), 14.0, Color::argb(215, 20, 22, 28));
        say(t, &rect(x, y, w, h), Color::rgb(235, 236, 240), 1, 13.0, false, false);
    }
    if dropMark.right != 0 { box_(&dropMark, 1.0, g_look.v().accent); }
    outline(&k, 0.0, g_look.v().line, 1.0);
    g_paint.set(was);
    g_clip.set(clip);
    here
}
