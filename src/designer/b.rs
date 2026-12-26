//! Port of src/designer.cpp
use super::*;
use crate::ui_h::*;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount64};
use windows::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OPENFILENAMEW};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP};

/// g_g-> where C++ does not ask whether it is there: a picture is being drawn
fn gfx() -> &'static Graphics { gg().unwrap() }
fn is(f: &Field, n: Num) -> bool { f.num == Some(n) }
fn argb(c: Color) -> i32 { ((c.GetA() as u32) << 24 | (c.GetR() as u32) << 16 | (c.GetG() as u32) << 8 | c.GetB() as u32) as i32 }
fn inflate(r: &mut RECT, dx: i32, dy: i32) { r.left -= dx; r.top -= dy; r.right += dx; r.bottom += dy; }

// HatchBrush is not in gdip.rs
#[link(name = "gdiplus")]
extern "system" {
    fn GdipCreateHatchBrush(style: i32, fore: u32, back: u32, out: *mut *mut std::ffi::c_void) -> Status;
    fn GdipDeleteBrush(b: *mut std::ffi::c_void) -> Status;
}
const HatchStyleLargeCheckerBoard: i32 = 50;
struct HatchBrush { p: *mut std::ffi::c_void }
impl HatchBrush { fn new(style: i32, fore: Color, back: Color) -> Self { let mut p = std::ptr::null_mut(); unsafe { GdipCreateHatchBrush(style, fore.0, back.0, &mut p); } Self { p } } }
impl Brush for HatchBrush { fn raw(&self) -> *mut std::ffi::c_void { self.p } }
impl Drop for HatchBrush { fn drop(&mut self) { unsafe { if !self.p.is_null() { GdipDeleteBrush(self.p); } } } }

// ---- pop-ups: lists and the colour picker ------------------------------------------------
static g_popField: G<Option<&'static Field>> = G::new(None);
static g_popList: G<Vec<WString>> = G::new(Vec::new());
static g_popPick: G<Option<Box<dyn Fn(i32)>>> = G::new(None);
pub(super) static g_popScroll: G<i32> = G::new(0);
static g_popOn: G<i32> = G::new(0); // the entry that is chosen now
static g_hue: G<f64> = G::new(0.0);
static g_sat: G<f64> = G::new(0.0);
static g_val: G<f64> = G::new(0.0);
static g_alpha: G<i32> = G::new(0);

pub(super) fn openPop(p: Pop, by: &RECT, w: i32, h: i32) {
    g_pop.set(p);
    let x = min(by.left, g_clientW.v() - w - px(8));
    let mut y = by.bottom + px(4);
    if y + h > g_clientH.v() - px(8) { y = max(px(8), by.top - h - px(4)); }
    g_popRc.set(rect(max(px(8), x), y, w, min(h, g_clientH.v() - px(16))));
    g_popScroll.set(0);
    g_popNew.set(true); // the click that opened it does not count for it
    g_focus.get().clear();
}
pub fn openList(by: &RECT, names: Vec<WString>, current: i32, pick: Box<dyn Fn(i32)>) {
    g_popList.set(names);
    g_popPick.set(Some(pick));
    let mut wide = max(by.right - by.left, px(200));
    for n in g_popList.get().iter() { wide = max(wide, min(widthOf(n, 13.0, true) + px(42), px(420))); } // long names are not cut
    // As tall as there is room for; when some do not fit, half an entry at the end says that there are more.
    let row = px(28);
    let all = g_popList.get().len() as i32 * row + px(8);
    let room = max(g_clientH.v() - by.bottom, by.top) - px(14);
    let mut high = min(all, min(room, 16 * row + px(8)));
    if high < all { high = max(4, (high - px(8) - row / 2) / row) * row + row / 2 + px(8); }
    openPop(Pop::List, by, wide, high);
    g_popOn.set(current);
    g_popScroll.set(if high < all { max(0, current * row - (high - px(8)) / 2 + row / 2) } else { 0 });
}
fn fromHsv(h: f64, s: f64, v: f64, a: i32) -> Color {
    let f = h * 6.0 - (h * 6.0).floor();
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let i = ((h * 6.0).floor() as i32 % 6) as usize;
    let c: [[f64; 3]; 6] = [[v, t, p], [q, v, p], [p, v, t], [p, q, v], [t, p, v], [v, p, q]];
    Color::argb(a, (c[i][0] * 255.0 + 0.5) as i32, (c[i][1] * 255.0 + 0.5) as i32, (c[i][2] * 255.0 + 0.5) as i32)
}
fn toHsv(c: Color) {
    let (r, g, b) = (c.GetR() as f64 / 255.0, c.GetG() as f64 / 255.0, c.GetB() as f64 / 255.0);
    let hi = max(max(r, g), b);
    let lo = min(min(r, g), b);
    let d = hi - lo;
    g_val.set(hi);
    g_sat.set(if hi > 0.0 { d / hi } else { 0.0 });
    if d > 0.0 {
        let h = if hi == r { (g - b) / d } else if hi == g { 2.0 + (b - r) / d } else { 4.0 + (r - g) / d };
        g_hue.set(h / 6.0 + if h < 0.0 { 1.0 } else { 0.0 });
    }
    g_alpha.set(c.GetA());
}
fn hasAlpha(f: &Field) -> bool {
    is(f, num!(hover)) || is(f, num!(active)) || is(f, num!(flash)) || is(f, num!(borderColour))
}
fn autoColour(f: &Field) -> Color { // what "automatic" means right now
    let mut d = g_d.get().clone();
    if let Some(n) = f.num { *d.numMut(n) = 0; }
    let t = themeOf(&d);
    if is(f, num!(back)) { return t.bg; }
    if is(f, num!(back2)) { return t.bg2; }
    if is(f, num!(accent)) || is(f, num!(markColour)) || is(f, num!(startColour)) { return t.accent; }
    if is(f, num!(hover)) { return t.hover; }
    if is(f, num!(active)) { return t.active; }
    if is(f, num!(flash)) { return t.flash; }
    if is(f, num!(badge)) { return t.badge; }
    if is(f, num!(borderColour)) { return t.border; }
    if is(f, num!(show1)) || is(f, num!(show2)) { return showColour(&d, &t, is(f, num!(show2)) as i32); }
    if is(f, num!(rimColour)) { return t.accent; }
    t.text
}
fn setColour(c: Color) {
    if let Some(n) = g_popField.v().and_then(|f| f.num) {
        *g_d.get().numMut(n) = ((max(c.GetA(), 1) as u32) << 24 | (c.GetR() as u32) << 16 | (c.GetG() as u32) << 8 | c.GetB() as u32) as i32;
    }
}
/// What somebody who can't see it would call it
pub fn colourName(c: Color) -> WString {
    let (r, g, b) = (c.GetR() as f64, c.GetG() as f64, c.GetB() as f64);
    let (hi, lo) = (max(max(r, g), b), min(min(r, g), b));
    if hi - lo < 28.0 { return tr(if hi > 235.0 { "White" } else if hi > 165.0 { "Light grey" } else if hi > 75.0 { "Grey" } else if hi > 20.0 { "Dark grey" } else { "Black" }); }
    let d = hi - lo;
    let h = 60.0 * if hi == r { (g - b) / d } else if hi == g { 2.0 + (b - r) / d } else { 4.0 + (r - g) / d };
    let h = if h < 0.0 { h + 360.0 } else { h };
    if hi < 90.0 { return tr(if h > 180.0 && h < 290.0 { "Dark blue" } else { "Dark colour" }); }
    if d / hi < 0.5 && hi < 190.0 && (h < 45.0 || h > 340.0) { return tr("Brown"); }
    tr(if h < 14.0 { "Red" } else if h < 38.0 { "Orange" } else if h < 65.0 { "Yellow" } else if h < 160.0 { "Green" } else if h < 190.0 { "Turquoise" } else if h < 215.0 { "Light blue" }
       else if h < 245.0 { "Blue" } else if h < 290.0 { "Violet" } else if h < 345.0 { "Pink" } else { "Red" })
}
fn chequer(r: &RECT) {
    let b = HatchBrush::new(HatchStyleLargeCheckerBoard, Color::rgb(190, 190, 190), Color::rgb(240, 240, 240));
    gfx().FillRectangle(&b, r.left, r.top, r.right - r.left, r.bottom - r.top);
}

fn colourPop(r: &RECT) {
    let Some(f) = g_popField.v() else { return };
    let Some(num) = f.num else { return };
    let pad = px(12);
    let w = r.right - r.left - 2 * pad;
    let x = r.left + pad;
    let mut y = r.top + pad;
    let held = || g_in.get().down || g_in.get().released;
    let sv = rect(x, y, w, px(120));
    let percent = |v: f64| lround(v * 100.0);
    label(f.label, "");
    called("Strength of the colour and how bright it is");
    stop(&sv, Role::Area, "", ws!("{}%, {}%", percent(g_sat.v()), percent(g_val.v())), false);
    if hit(&sv) { hold(&sv, false); g_active.set("sv".ws()); }
    let step = if g_in.get().shift { 0.1 } else { 0.02 };
    let (dx, dy) = match keyOn(&sv) { VK_LEFT => (-step, 0.0), VK_RIGHT => (step, 0.0), VK_UP => (0.0, step), VK_DOWN => (0.0, -step), _ => (0.0, 0.0) };
    if dx != 0.0 || dy != 0.0 {
        g_sat.set(min(1.0, max(0.0, g_sat.v() + dx)));
        g_val.set(min(1.0, max(0.0, g_val.v() + dy)));
        setColour(fromHsv(g_hue.v(), g_sat.v(), g_val.v(), g_alpha.v()));
        keyDone();
    }
    if *g_active.get() == "sv" && held() {
        g_sat.set(min(1.0, max(0.0, (g_in.get().p.x - sv.left) as f64 / w as f64)));
        g_val.set(1.0 - min(1.0, max(0.0, (g_in.get().p.y - sv.top) as f64 / px(120) as f64)));
        setColour(fromHsv(g_hue.v(), g_sat.v(), g_val.v(), g_alpha.v()));
    }
    let hue = SolidBrush::new(fromHsv(g_hue.v(), 1.0, 1.0, 255));
    let sr = Rect::new(sv.left, sv.top, w, px(120));
    gfx().FillRectangle(&hue, sr.X, sr.Y, sr.Width, sr.Height);
    let white = LinearGradientBrush::new(PointF::new(sv.left - 1, 0), PointF::new(sv.right, 0), Color::argb(255, 255, 255, 255), Color::argb(0, 255, 255, 255));
    gfx().FillRectangle(&white, sr.X, sr.Y, sr.Width, sr.Height);
    let black = LinearGradientBrush::new(PointF::new(0, sv.top - 1), PointF::new(0, sv.bottom), Color::argb(0, 0, 0, 0), Color::argb(255, 0, 0, 0));
    gfx().FillRectangle(&black, sr.X, sr.Y, sr.Width, sr.Height);
    let cx = (sv.left as f64 + g_sat.v() * w as f64) as f32;
    let cy = (sv.top as f64 + (1.0 - g_val.v()) * px(120) as f64) as f32;
    let ring = Pen::new(Color::rgb(255, 255, 255), px(2));
    let ring2 = Pen::new(Color::rgb(0, 0, 0), px(1));
    gfx().DrawEllipse(&ring, cx - px(6) as f32, cy - px(6) as f32, px(12), px(12));
    gfx().DrawEllipse(&ring2, cx - px(7) as f32, cy - px(7) as f32, px(14), px(14));
    y += px(130);
    let hr = rect(x, y, w, px(14));
    called("Hue");
    stop(&hr, Role::Area, "", ws!("{}\u{B0}", lround(g_hue.v() * 360.0)), false);
    if hit(&hr) { hold(&hr, false); g_active.set("hue".ws()); }
    let turn = match keyOn(&hr) { VK_LEFT | VK_DOWN => -1.0, VK_RIGHT | VK_UP => 1.0, _ => 0.0 } * if g_in.get().shift { 10.0 } else { 1.0 } / 360.0;
    if turn != 0.0 { keyDone(); }
    if turn != 0.0 || (*g_active.get() == "hue" && held()) {
        g_hue.set(min(0.9999, max(0.0, if turn != 0.0 { g_hue.v() + turn } else { (g_in.get().p.x - hr.left) as f64 / w as f64 })));
        if g_sat.v() < 0.02 { g_sat.set(0.7); } // on grey the hue would seem to do nothing
        if g_val.v() < 0.05 { g_val.set(0.7); }
        setColour(fromHsv(g_hue.v(), g_sat.v(), g_val.v(), g_alpha.v()));
    }
    let mut i = 0;
    while i < w {
        let b = SolidBrush::new(fromHsv(min(0.9999, i as f64 / w as f64), 1.0, 1.0, 255));
        gfx().FillRectangle(&b, x + i, y, 2, px(14));
        i += 2;
    }
    let hx = x + (g_hue.v() * w as f64) as i32;
    box_(&rc(hx - px(3), y - px(2), hx + px(3), y + px(16)), 3.0, Color::rgb(255, 255, 255));
    outline(&rc(hx - px(3), y - px(2), hx + px(3), y + px(16)), 3.0, Color::rgb(60, 60, 60), 1.0);
    y += px(24);
    if hasAlpha(f) {
        say("Strength", &rect(x, y, px(70), px(22)), g_look.get().dim, 0, 12.0, false, false);
        let mut v = mulDiv(g_alpha.v(), 100, 255);
        called("Strength");
        if slider("alpha", &rect(x + px(66), y, w - px(66), px(22)), &mut v, 1, 100) { g_alpha.set(mulDiv(v, 255, 100)); setColour(fromHsv(g_hue.v(), g_sat.v(), g_val.v(), g_alpha.v())); }
        y += px(28);
    }
    const swatch: [u32; 16] = [0xFFFFFFFF, 0xFFC8CCD4, 0xFF7B8190, 0xFF202020, 0xFF000000, 0xFFE5484D, 0xFFF76B15, 0xFFFFC53D,
                               0xFF46A758, 0xFF12A594, 0xFF0090FF, 0xFF3E63DD, 0xFF6E56CF, 0xFFD6409F, 0xFF8D6E63, 0xFF0B1026];
    let cell = w / 8;
    let all = together();
    for i in 0..16i32 {
        let q = rect(x + i % 8 * cell + px(2), y + i / 8 * px(24) + px(2), cell - px(4), px(20));
        let c = colourOf(swatch[i as usize] as i32);
        box_(&q, 4.0, c);
        outline(&q, 4.0, if inside(&q) { g_look.get().accent } else { g_look.get().line }, 1.0);
        called(colourName(c));
        if clicked(&q) { let a = g_alpha.v(); toHsv(c); g_alpha.set(if hasAlpha(f) { a } else { 255 }); setColour(fromHsv(g_hue.v(), g_sat.v(), g_val.v(), g_alpha.v())); }
    }
    drop(all);
    y += px(56);
    called("Colour as a number");
    let now = if g_d.get().num(num) != 0 { colourOf(g_d.get().num(num)) } else { autoColour(f) };
    let mut t = ws!("#{:02X}{:02X}{:02X}", now.GetR(), now.GetG(), now.GetB());
    if textBox("hex", &rect(x, y, px(92), px(28)), &mut t, false, "", 0) {
        let s = t.find_first_not_of("# ", 0);
        let mut h = if s == NPOS { WString::new() } else { t.substr(s) };
        if h.size() == 3 { h = WString(vec![h[0], h[0], h[1], h[1], h[2], h[2]]); }
        if h.size() == 6 && h.find_first_not_of("0123456789abcdefABCDEF", 0) == NPOS {
            let v = wcstoll(&h, 16).0 as u32;
            let c = Color::argb(g_alpha.v(), (v >> 16 & 255) as i32, (v >> 8 & 255) as i32, (v & 255) as i32);
            toHsv(c);
            setColour(Color::argb(g_alpha.v(), (v >> 16 & 255) as i32, (v >> 8 & 255) as i32, (v & 255) as i32));
        }
    }
    if button("Automatic", &rect(x + px(100), y, w - px(100), px(28)), false, true) { *g_d.get().numMut(num) = 0; toHsv(autoColour(f)); }
}
fn listPop(r: &RECT) {
    let row = px(28);
    let all = g_popList.get().len() as i32 * row;
    let high = r.bottom - r.top - px(8);
    if inside(r) { *g_popScroll.get() -= g_in.get().wheel * row * 2 / WHEEL_DELTA as i32; }
    g_popScroll.set(max(0, min(g_popScroll.v(), all - high)));
    let track = rc(r.right - px(11), r.top + px(6), r.right - px(4), r.bottom - px(6));
    let dragged = || *g_active.get() == "poplist";
    if all > high {
        let th = track.bottom - track.top;
        let bh = max(px(24), th * high / all);
        let by = track.top + mulDiv(th - bh, g_popScroll.v(), all - high);
        static grabbed: G<i32> = G::new(0);
        let grab = rc(track.left - px(3), track.top, r.right, track.bottom);
        let mut bar = rc(track.left, by, track.right - px(1), by + bh);
        if hit(&grab) { g_active.set("poplist".ws()); let y = g_in.get().p.y; grabbed.set(if y >= by && y < by + bh { y - by } else { bh / 2 }); }
        if dragged() {
            g_popScroll.set(max(0, min(mulDiv(g_in.get().p.y - grabbed.v() - track.top, all - high, max(1, th - bh)), all - high)));
            bar.top = track.top + mulDiv(th - bh, g_popScroll.v(), all - high);
            bar.bottom = bar.top + bh;
            *g_again.get() |= g_in.get().down;
        }
        box_(&bar, 3.0, if dragged() || inside(&grab) { g_look.get().dim } else { g_look.get().line });
    }
    let right = r.right - if all > high { px(14) } else { px(4) };
    let old = Region::new();
    gfx().GetClip(&old);
    gfx().IntersectClip(Rect::new(r.left, r.top + px(4), r.right - r.left, high));
    let mut chosen = -1;
    let _all = together();
    let mut i = 0;
    while i < g_popList.get().len() as i32 {
        let q = rect(r.left + px(4), r.top + px(4) + i * row - g_popScroll.v(), right - r.left - px(4), row);
        if away(&q) { i += 1; continue; }
        stop(&q, Role::Item, &g_popList.get()[i as usize], "", i == g_popOn.v());
        if inside(&q) && !dragged() { box_(&q, 4.0, g_look.get().cardHot); }
        if i == g_popOn.v() { box_(&rect(q.left, (q.top + q.bottom) / 2 - px(8), px(3), px(16)), 1.0, g_look.get().accent); }
        let t = rc(q.left + px(8), q.top, q.right - px(8), q.bottom);
        say(&g_popList.get()[i as usize], &t, g_look.get().text, 0, 13.0, i == g_popOn.v(), false);
        if clicked(&q) && !dragged() { chosen = i; }
        i += 1;
    }
    gfx().SetClipRegion(&old);
    // taken out, because it may open the next list; openList puts in a new one every time
    if chosen >= 0 { g_pop.set(Pop::None); let pick = g_popPick.take(); if let Some(pick) = pick { pick(chosen); } g_again.set(true); }
}
pub(super) fn popFrame() {
    let r = g_popRc.v();
    for (out, dark) in [(5, 14), (3, 20), (1, 30)] { // a soft shadow
        let mut shade = r;
        inflate(&mut shade, px(out), px(out));
        box_(&shade, 8.0 + out as f64, Color::argb(dark, 0, 0, 0));
    }
    box_(&r, 8.0, g_look.get().card);
    outline(&r, 8.0, g_look.get().line, 1.0);
    g_clip.set(r);
    g_inPop.set(true);
    match g_pop.v() { Pop::Colour => colourPop(&r), Pop::Help => helpPop(&r), _ => listPop(&r) }
    g_inPop.set(false);
}

// ---- pages ----------------------------------------------------------------------------------
pub(super) fn pageOf(name: &str) -> i32 {
    for i in 0..kPageCount { if kPages[i as usize] == name { return i; } }
    0
}
fn plain(s: impl Ws) -> WString { // spelling should not matter
    let mut s = lower(s);
    for r in [("color", "colour"), ("center", "centre"), ("gray", "grey")] {
        let mut a = 0;
        loop {
            a = s.find(r.0, a);
            if a == NPOS { break; }
            s.replace(a, r.0.len(), r.1);
            a += r.1.len();
        }
    }
    let marked = w("ąćęłńóśźż"); // nor whether somebody types the Polish letters
    let simple = w("acelnoszz");
    for c in s.0.iter_mut() { if let Some(p) = marked.iter().position(|m| m == c) { *c = simple[p]; } }
    s
}
pub fn finds(text: impl Ws) -> bool { // every word somebody looks for is somewhere in there
    let all = plain(text);
    let q = plain(g_find.get()) + " ";
    let mut a = 0;
    loop {
        let b = q.findc(' ', a);
        if b == NPOS { break; }
        if all.find(q.substrn(a, b - a), 0) == NPOS { return false; }
        a = b + 1;
    }
    true
}
fn found(f: &Field, byPage: bool, byHelp: bool) -> bool { // every word has to be somewhere in its texts
    let more: [(Num, &str); 33] = [
        (num!(opacity), "transparent transparency see-through glass"), (num!(height), "height size"), (num!(length), "width"),
        (num!(away), "floating gap margin"), (num!(gradient), "gradient"), (num!(appBox), "border frame tile card button style"), (num!(hoverStyle), "hover animation zoom"),
        (num!(smooth), "animation"), (num!(group), "combine group"), (num!(mark), "indicator underline"), (num!(autoHide), "autohide auto-hide"),
        (num!(border), "border"), (num!(mode), "theme"), (num!(hours), "am pm"), (num!(percent), "percent"), (num!(labels), "labels text"),
        (num!(show), "animated background moving wallpaper aurora matrix equalizer music visualizer stars space christmas winter"), (num!(rim), "glow border outline ring"), (num!(follow), "cursor interactive animation glow trail pet cat frog rusty kumek"),
        (num!(motion), "animation smooth spring speed"), (num!(arrive), "animation open"), (num!(starting), "animation launch loading jump"),
        (num!(attention), "animation flash blink"), (num!(press), "animation click"), (num!(clickShow), "click effect interactive empty space fireworks explosion splash party animation"), (num!(clickHue), "click effect"), (num!(showPower), "animation background brightness"),
        (num!(showSpeed), "animation background"), (num!(show1), "animation background"), (num!(show2), "animation background"), (num!(rest), "battery laptop"), (num!(daily), "random shuffle every day start pc boot"), (num!(dailyStart), "random shuffle start pc boot")];
    let mut all = w(f.label) + " " + if byPage { f.page } else { "" };
    if f.type_ == FieldType::Choice { all += " "; all += f.choices; }
    for m in more.iter() { if is(f, m.0) { all += " "; all += m.1; } }
    all += " ";
    all += tr(f.label);
    if byPage { all += " "; all += tr(f.page); }
    if f.type_ == FieldType::Choice { all += " "; all += tr(f.choices); } // English words work as well
    if byHelp { if let Some(e) = crate::explain::explained(f.key) { for t in [e.short, e.long] { all += " "; all += t; all += " "; all += tr(t); } } }
    finds(all)
}
pub(super) fn openPage(n: i32) { g_section.set(Section::Designer); g_page.set(n); g_scroll.set(0); g_scrollAt.set(0.0); g_focus.get().clear(); g_find.get().clear(); g_again.set(true); }
pub fn openDesignerPage(name: &str) { openPage(pageOf(name)); }
pub fn openSection(s: Section) { g_section.set(s); g_scroll.set(0); g_scrollAt.set(0.0); g_focus.get().clear(); g_find.get().clear(); g_again.set(true); panelClose(); }
pub fn pickMonitor(id: &WString) { let id = id.clone(); putDesign(); g_target.set(id); take(); g_again.set(true); }

pub fn split(s: impl Ws) -> Vec<WString> {
    let s = tr(s);
    let mut v = Vec::new();
    let mut a = 0;
    loop {
        let b = s.findc('|', a);
        if b == NPOS { break; }
        v.push(s.substrn(a, b - a));
        a = b + 1;
    }
    v.push(s.substr(a));
    v
}
unsafe extern "system" fn oneFont(l: *const LOGFONTW, _: *const TEXTMETRICW, kind: u32, p: LPARAM) -> i32 {
    let face = &(*l).lfFaceName;
    if face[0] != b'@' as u16 && kind & TRUETYPE_FONTTYPE != 0 { (*(p.0 as *mut Vec<WString>)).push(WString::upTo0(face)); }
    1
}
fn fontNames() -> &'static [WString] {
    static v: std::sync::OnceLock<Vec<WString>> = std::sync::OnceLock::new();
    v.get_or_init(fontsNow)
}
fn fontsNow() -> Vec<WString> {
    let mut all: Vec<WString> = Vec::new();
    unsafe {
        let dc = GetDC(None);
        let mut f = LOGFONTW::default();
        f.lfCharSet = DEFAULT_CHARSET;
        EnumFontFamiliesExW(dc, &f, Some(oneFont), LPARAM(&mut all as *mut Vec<WString> as isize), 0);
        ReleaseDC(None, dc);
    }
    all.sort();
    all.dedup();
    if all.is_empty() { all.push(w("Segoe UI")); }
    all
}
pub fn pickFile(owner: HWND, save: bool, filter: &str, ext: &str, path: &mut WString) -> bool {
    let mut f = [0u16; 1024];
    for (i, c) in path.iter().take(1023).enumerate() { if *c == 0 { break; } f[i] = *c; }
    let mut kinds = WString::new(); // pairs of a name and its endings, each with a 0 behind it
    let mut name = true;
    for part in filter.split('\0') {
        if part.is_empty() { break; }
        kinds += if name { tr(part) } else { w(part) };
        kinds.push(0);
        name = !name;
    }
    let kinds = kinds.z();
    let ext = w(ext).z();
    let mut o = OPENFILENAMEW::default();
    o.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    o.hwndOwner = owner;
    o.lpstrFilter = PCWSTR(kinds.as_ptr());
    o.lpstrFile = PWSTR(f.as_mut_ptr());
    o.nMaxFile = 1024;
    o.lpstrDefExt = PCWSTR(ext.as_ptr());
    o.Flags = OFN_NOCHANGEDIR | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST };
    if !unsafe { if save { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) } }.as_bool() { return false; }
    *path = WString::upTo0(&f);
    true
}

fn arrow(cx: i32, cy: i32) { // of a list that opens downwards
    let u = g_dpi.v() as f32 / 96.0;
    let (x, y) = (cx as f32, cy as f32);
    let pen = Pen::new(g_look.get().dim, 1.5f32 * u);
    pen.SetLineCap(LineCapRound, LineCapRound, DashCapRound);
    pen.SetLineJoin(LineJoinRound);
    let p = [PointF { X: x - 4.0 * u, Y: y - 2.0 * u }, PointF { X: x, Y: y + 2.0 * u }, PointF { X: x + 4.0 * u, Y: y - 2.0 * u }];
    gfx().DrawLines(&pen, &p);
}

pub fn chooser(r: &RECT, names: &[WString], on: i32, pick: Box<dyn Fn(i32)>) { // shows the choice and opens the list
    let on = max(0, min(names.len() as i32 - 1, on));
    stop(r, Role::List, "", tr(&names[on as usize]), false);
    box_(r, 5.0, g_look.get().field);
    outline(r, 5.0, if inside(r) { g_look.get().dim } else { g_look.get().line }, 1.0);
    say(&names[on as usize], &rc(r.left + px(10), r.top, r.right - px(24), r.bottom), g_look.get().text, 0, 12.0, false, false);
    if drawn(r) { arrow(r.right - px(13), (r.top + r.bottom) / 2); }
    if clicked(r) { openList(r, names.to_vec(), on, pick); }
}
pub fn heading(r: &RECT, y: i32, t: impl Ws, about: impl Ws) -> i32 {
    let (t, about) = (t.ws(), about.ws());
    words(&rect(r.left, y, r.right - r.left, px(if about.empty() { 36 } else { 54 })), &t, &about);
    label("", "");
    say(&t, &rect(r.left + px(2), y + px(6), r.right - r.left, px(24)), g_look.get().text, 0, 14.0, true, false);
    if about.empty() { return px(36); }
    say(about, &rect(r.left + px(2), y + px(28), r.right - r.left - px(4), px(20)), g_look.get().dim, 0, 12.0, false, false);
    px(54)
}
pub fn card(r: &RECT, t: impl Ws, about: impl Ws, icon: BitmapPtr) -> RECT { // a row with a title; returns the space at its right end
    let (t, about, key) = (t.ws(), about.ws(), cardKey());
    if key.is_empty() { label(&t, &about); } else { label(&t, if about.empty() { aboutOf(key) } else { tr(&about) + " " + aboutOf(key) }); }
    explains(key);
    box_(r, 8.0, if inside(r) { g_look.get().cardHot } else { g_look.get().card });
    if g_plain.v() { outline(r, 8.0, g_look.get().line, 1.0); }
    let mut x = r.left + px(14);
    let mid = (r.top + r.bottom) / 2;
    if let Some(icon) = &icon {
        if drawn(r) { gfx().DrawImage(icon, x, mid - px(14), px(28), px(28)); }
        x += px(40);
    }
    let right = rc(max(x, r.right - px(14) - max(px(220), (r.right - r.left) * 2 / 5)), mid - px(15), r.right - px(14), mid + px(15));
    let words = rc(x, r.top, right.left - px(10) - if key.is_empty() { 0 } else { px(kMark) }, r.bottom);
    if !key.is_empty() { helpMark(key, &t, min(words.right, words.left + widthOf(&t, 13.0, false) + px(4)), if about.empty() { mid } else { mid - px(9) }, r); }
    if about.empty() { say(&t, &words, g_look.get().text, 0, 13.0, false, false); }
    else {
        say(&t, &rc(words.left, mid - px(20), words.right, mid + px(1)), g_look.get().text, 0, 13.0, false, false);
        say(about, &rc(words.left, mid - px(1), words.right, mid + px(19)), g_look.get().dim, 0, 11.0, false, false);
    }
    right
}

fn worksNow(f: &Field) -> bool { f.when.map_or(true, |when| when(&g_d.get())) } // !f.when || f.when(g_d)
// With one monitor some settings have nothing to do. They stay visible in grey and keep what was chosen, for when another one is connected.
pub fn alone() -> bool { g_monitors.get().len() < 2 }
fn needsTwo(f: &Field) -> bool { [num!(allMonitors), num!(desktopOne), num!(startOn), num!(bring), num!(comeback), num!(none)].iter().any(|n| is(f, *n)) }
static g_resting: G<Option<(POINT, bool)>> = G::new(None); // the mouse, while it is kept away from what rests
/// Only the "?" is not at rest: it gets the mouse for a moment. False when nothing rests, and then there is nothing to give back.
pub(super) fn realMouse(on: bool) -> bool {
    let Some(kept) = g_resting.v() else { return false };
    let mut i = g_in.get();
    if on { (i.p, i.pressed) = kept; }
    else { g_resting.set(Some((i.p, i.pressed))); i.p = pt(-1000, -1000); i.pressed = false; }
    true
}
pub fn resting(r: &RECT, draw: impl FnOnce()) { // drawn as always, but out of reach
    let right = { let mut i = g_in.get(); g_resting.set(Some((i.p, i.pressed))); i.p = pt(-1000, -1000); i.pressed = false; std::mem::take(&mut i.right) };
    let was = restingStops(true);
    draw();
    restingStops(was);
    if let Some((p, pressed)) = g_resting.take() { let mut i = g_in.get(); i.p = p; i.pressed = pressed; i.right = right; }
    let bg = g_look.v().bg;
    box_(r, 8.0, Color::argb(125, bg.GetR(), bg.GetG(), bg.GetB()));
    if hit(r) { note("This needs a second monitor. What you chose stays as it is."); }
}
fn fieldRow(f: &'static Field, r: &RECT) { if alone() && needsTwo(f) { resting(r, || fieldRowNow(f, r)); } else { fieldRowNow(f, r); } }
fn fieldRowNow(f: &'static Field, r: &RECT) {
    static standard: L<Design> = L::new(Design::default);
    let id = w(f.key);
    box_(r, 8.0, if inside(r) { g_look.get().cardHot } else { g_look.get().card });
    if g_plain.v() { outline(r, 8.0, g_look.get().line, 1.0); }
    label(f.label, if worksNow(f) { aboutOf(f.key) } else { tr("Needs another setting first") + ". " + aboutOf(f.key) });
    explains(f.key);
    let pad = px(14);
    let mid = (r.top + r.bottom) / 2;
    let wide = r.right - r.left;
    let changed = if let Some(n) = f.num { g_d.get().num(n) != standard.get().num(n) } else { f.str.map_or(false, |s| g_d.get().txt(s) != standard.get().txt(s)) };
    let mut control = min(px(220), wide / 2);
    let named = widthOf(f.label, 13.0, false) + px(4);
    if f.type_ != FieldType::Toggle { control = min(control, max(px(176), wide - 2 * pad - px(8) - px(kMark) - named)); } // a long name gets a little of its room
    let mut label = rc(r.left + pad, r.top, r.right - pad - control - px(8), r.bottom);
    let c = rc(r.right - pad - control, mid - px(14), r.right - pad, mid + px(14));
    if f.type_ == FieldType::Toggle { label.right = r.right - pad - px(46); }
    let under = !g_find.get().empty() || (is(f, num!(blur)) && g_d.get().blur != 0 && !blurs(&g_d.get())) || (alone() && needsTwo(f)); // there is a second line
    label.right -= px(kMark);
    let two = !under && widthOf(f.label, 12.0, false) > label.right - label.left; // it does not fit into one line
    helpMark(f.key, f.label, if two { label.right } else { min(label.right, label.left + named) }, if under { (label.top + mid) / 2 + px(4) } else { mid }, r);
    if changed {
        let reset = rc(r.left + px(3), mid - px(8), r.left + px(13), mid + px(8));
        let mut dot = rc(r.left + px(5), mid - px(3), r.left + px(11), mid + px(3));
        let more = if inside(&reset) { px(2) } else { 0 };
        inflate(&mut dot, more, more);
        box_(&dot, 5.0, g_look.get().accent); // a changed setting; click the dot to undo just this one
        if inside(&reset) { note("Click the dot to go back to the standard value."); }
        called(tr1("%1: back to the standard value", tr(f.label)));
        if clicked(&reset) {
            if let Some(n) = f.num { *g_d.get().numMut(n) = standard.get().num(n); }
            else if let Some(s) = f.str { *g_d.get().txtMut(s) = standard.get().txt(s).clone(); }
            return;
        }
    }
    if g_find.get().empty() && is(f, num!(blur)) && g_d.get().blur != 0 && !blurs(&g_d.get()) {
        say(f.label, &rc(label.left, label.top + px(4), label.right, mid + px(4)), g_look.get().text, 0, 13.0, false, false);
        say("\u{201C}Transparency effects\u{201D} are off in Windows, so nothing blurs", &rc(label.left, mid, label.right, r.bottom - px(3)), g_look.get().dim, 0, 11.0, false, false);
    } else if g_find.get().empty() && alone() && needsTwo(f) {
        say(f.label, &rc(label.left, label.top + px(4), label.right, mid + px(4)), g_look.get().text, 0, 13.0, false, false);
        say("With two or more monitors", &rc(label.left, mid, label.right, r.bottom - px(3)), g_look.get().dim, 0, 11.0, false, false);
    } else if two { say(f.label, &rc(label.left, mid - px(16), label.right, mid + px(17)), g_look.get().text, 0, 11.5, false, true); }
    else if !under { say(f.label, &label, g_look.get().text, 0, if named > label.right - label.left { 12.0 } else { 13.0 }, false, false); }
    else { // among the results it says where it belongs, and a setting that has no effect now leads to its page
        let now = worksNow(f);
        if !now { label.right = r.right - pad; }
        say(f.label, &rc(label.left, label.top + px(4), label.right, mid + px(4)), if now { g_look.get().text } else { g_look.get().dim }, 0, 13.0, false, false);
        say(if now { tr(f.page) } else { tr1("%1, needs another setting there first", tr(f.page)) }, &rc(label.left, mid, label.right, r.bottom - px(3)), g_look.get().dim, 0, 11.0, false, false);
        if !now {
            if clicked(r) { for i in 0..kPageCount { if kPages[i as usize] == f.page { openPage(i); } } }
            return;
        }
    }
    match f.type_ {
        FieldType::Toggle => {
            let Some(num) = f.num else { return };
            if toggle(&rc(r.left + px(16), r.top, r.right - pad, r.bottom), g_d.get().num(num) != 0) { let mut d = g_d.get(); let v = d.numMut(num); *v = (*v == 0) as i32; }
        }
        FieldType::Number => {
            let Some(num) = f.num else { return };
            let (lo, hi) = (f.lo, f.hi);
            let s = rc(c.left, c.top, c.right - px(62), c.bottom);
            let n = rc(c.right - px(56), c.top, c.right, c.bottom);
            stop(&s, Role::Slider, "", ws!("{}", g_d.get().num(num)) + if f.choices.starts_with('%') { "" } else { " " } + f.choices, false);
            slider(&id, &s, g_d.get().numMut(num), lo, hi);
            called(tr1("%1 as a number", tr(f.label)));
            let mut t = ws!("{}", g_d.get().num(num));
            if *g_focus.get() != &id + "#" { if !f.choices.starts_with('%') { t += " "; } t += f.choices; }
            if textBox(&id + "#", &n, &mut t, false, "", 1) && t.toi() != 0 { *g_d.get().numMut(num) = max(lo, min(hi, t.toi())); }
            else if !t.empty() && t[0] == b'0' as u16 && g_focus.get().empty() && g_in.get().key == VK_RETURN.0 as i32 { *g_d.get().numMut(num) = max(lo, 0); }
        }
        FieldType::Choice => {
            let Some(num) = f.num else { return };
            let names = split(f.choices);
            let mut longest = 0;
            for n in &names { longest = max(longest, widthOf(n, 12.0, true) + px(10)); }
            if names.len() <= 3 && longest * names.len() as i32 <= c.right - c.left {
                let hit = segments(&names, &c, g_d.get().num(num));
                if hit >= 0 { *g_d.get().numMut(num) = hit; }
                return;
            }
            chooser(&c, &names, g_d.get().num(num), Box::new(move |i| *g_d.get().numMut(num) = i));
        }
        FieldType::Colour => {
            let Some(num) = f.num else { return };
            let own = g_d.get().num(num) != 0;
            let now = if own { colourOf(g_d.get().num(num)) } else { autoColour(f) };
            let s = rc(c.right - px(120), c.top, c.right, c.bottom);
            let q = rc(s.left + px(5), s.top + px(5), s.left + px(35), s.bottom - px(5));
            box_(&s, 5.0, g_look.get().field);
            outline(&s, 5.0, if inside(&s) { g_look.get().dim } else { g_look.get().line }, 1.0);
            if now.GetA() < 255 { chequer(&q); }
            let b = SolidBrush::new(now);
            gfx().FillRectangle(&b, q.left, q.top, q.right - q.left, q.bottom - q.top);
            let hex = ws!("#{:02X}{:02X}{:02X}", now.GetR(), now.GetG(), now.GetB());
            say(if own { hex.clone() } else { w("Automatic") }, &rc(q.right + px(8), s.top, s.right, s.bottom), if own { g_look.get().text } else { g_look.get().dim }, 0, 12.0, false, false);
            stop(&s, Role::List, "", if own { &colourName(now) + ", " + &hex } else { tr("Automatic") }, false);
            if clicked(&s) {
                g_popField.set(Some(f));
                toHsv(now);
                if !hasAlpha(f) { g_alpha.set(255); }
                openPop(Pop::Colour, &s, px(268), px(258) + if hasAlpha(f) { px(28) } else { 0 });
            }
        }
        FieldType::Text => { if let Some(str) = f.str { textBox(&id, &c, g_d.get().txtMut(str), true, "", 0); } }
        FieldType::Open => {
            let Some(str) = f.str else { return };
            let more = rc(c.right - px(28), c.top, c.right, c.bottom);
            let s = rc(c.left, c.top, more.left - px(6), c.bottom);
            textBox(&id, &s, g_d.get().txtMut(str), true, "Program, file, folder or address", 0);
            called(tr1("%1: choose a file", tr(f.label)));
            if button("\u{2026}", &more, false, true) {
                g_later.set(Some(Box::new(move || {
                    let mut p = WString::new();
                    if pickFile(g_wnd.v(), false, "Programs\0*.exe;*.lnk;*.bat;*.cmd\0All files\0*.*\0", "", &mut p) { *g_d.get().txtMut(str) = p; commit(); }
                })));
            }
        }
        FieldType::Picture => {
            let Some(str) = f.str else { return };
            let mut s = c;
            if !g_d.get().txt(str).empty() {
                let x = rc(c.right - px(28), c.top, c.right, c.bottom);
                s.right = x.left - px(6);
                called(tr1("%1: take it away", tr(f.label)));
                if button("\u{D7}", &x, false, true) { g_d.get().txtMut(str).clear(); return; }
            }
            let v = g_d.get().txt(str).clone();
            if button(if v.empty() { w("Choose\u{2026}") } else { pictureTitle(&v) }, &s, false, true) { choosePicture(str); }
        }
        FieldType::FontName => {
            let Some(str) = f.str else { return };
            box_(&c, 5.0, g_look.get().field);
            outline(&c, 5.0, if inside(&c) { g_look.get().dim } else { g_look.get().line }, 1.0);
            say(g_d.get().txt(str), &rc(c.left + px(10), c.top, c.right - px(24), c.bottom), g_look.get().text, 0, 12.0, false, false);
            arrow(c.right - px(13), mid);
            stop(&c, Role::List, "", g_d.get().txt(str), false);
            if clicked(&c) {
                let all = fontNames();
                let at = all.iter().position(|n| n == g_d.get().txt(str)).unwrap_or(all.len()) as i32;
                openList(&c, all.to_vec(), at, Box::new(|i| g_d.get().font = fontNames()[i as usize].clone()));
            }
        }
        FieldType::Parts => {}
    }
}
fn shownNow(f: &Field) -> bool {
    !is(f, num!(show)) && !is(f, num!(follow)) && !is(f, num!(clickShow)) && (!is(f, num!(none)) || !g_target.get().empty()) && (!forAll(f) || g_target.get().empty()) && worksNow(f)
}
pub fn fieldsOf(page: &str) -> Vec<&'static Field> { // those that have an effect now
    let mut v = Vec::new();
    for f in designFields() { if f.page == page && shownNow(f) { v.push(f); } }
    v
}
pub fn fieldsOfNums(want: &[Num]) -> Vec<&'static Field> { // fieldsOf(vector<int Design::*>)
    let mut v = Vec::new();
    for m in want { for f in designFields() { if is(f, *m) && shownNow(f) { v.push(f); } } }
    v
}
pub fn fieldList(r: &RECT, y: i32, v: &[&'static Field], left: i32) -> i32 {
    let mut left = left;
    let gap = px(8);
    let cols = if r.right - r.left > px(760) { 2 } else { 1 };
    let w = (r.right - r.left - gap * (cols - 1)) / cols;
    let h = px(46);
    let mut n = 0;
    let size = v.len() as i32;
    let mut rows = (size + cols - 1) / cols;
    if cols == 2 && left != 0 && left < size { rows = max(left, size - left); }
    else { left = rows; }
    for f in v.iter().copied() {
        let col = (n >= left) as i32;
        let q = rect(r.left + col * (w + gap), y + (n - col * left) * (h + gap), w, h);
        if !away(&q) { fieldRow(f, &q); }
        n += 1;
    }
    rows * (h + gap)
}
pub fn fieldsPage(r: &RECT, y: i32, left: i32) -> i32 { // the page of the designer that is open; left: how many go in the left column
    if g_find.get().empty() { return fieldList(r, y, &fieldsOf(kPages[g_page.v() as usize]), left); }
    let mut v: Vec<&'static Field> = Vec::new();
    for (byPage, byHelp) in [(false, false), (true, false), (true, true)] { // the names of pages and then the explanations count only when nothing else fits
        if !v.is_empty() { break; }
        for f in designFields() {
            if f.type_ != FieldType::Parts && (!is(f, num!(none)) || !g_target.get().empty()) && (!forAll(f) || g_target.get().empty()) && found(f, byPage, byHelp) { v.push(f); }
        }
    }
    // best first: named so, then the others, then those without effect now
    let rank = |f: &&'static Field| (if !worksNow(f) { 2 } else { 0 }) + (plain(w(f.label) + "|" + tr(f.label)).find(plain(g_find.get()), 0) == NPOS) as i32;
    v.sort_by_cached_key(rank); // stable, like the C++ one
    if v.is_empty() {
        say("No setting is called that. Parts such as the clock are added and moved on the Layout page.", &rect(r.left + px(4), y, r.right - r.left, px(30)), g_look.get().dim, 0, 13.0, false, false);
        return px(40);
    }
    fieldList(r, y, &v, 0)
}

// Always the same few apps, so that the pictures differ only in their design.
fn ownEmpty(n: i32) -> bool { let o = ownPart(n); let d = g_d.get(); d.txt(o.text).empty() && d.txt(o.picture).empty() && d.txt(o.open).empty() }
fn showOwn(n: i32) { // on the bar, unless it is there
    let k = if n == 0 { Kind::Own1 } else if n == 1 { Kind::Own2 } else { Kind::Own3 };
    if hasPart(&g_d.get(), k) { return; }
    let mut v = partsOf(&g_d.get().right);
    let mut at = 0; // behind the own parts that are there already
    for i in 0..v.len() { if ownIndex(v[i]) >= 0 { at = i + 1; } }
    v.insert(at, k);
    g_d.get().right = zoneText(&v);
}
pub(super) fn ownPage(r: &RECT, y: i32) -> i32 {
    let mut y = y;
    let top = y;
    let now = unsafe { GetLocalTime() };
    let year = ws!("{}", now.wYear as i32 + 1);
    let examples: [(&str, WString, WString); 7] = [
        ("Week number", tr("Week {week}"), w("")), ("World clock", tr("New York|{time New York}"), w("")), ("Countdown", tr1("{days %1-01-01} days|to %1", year), w("")),
        ("Free space", w("C: {free C}"), w("")), ("Weekday", w("{date dddd}|{date d MMMM}"), w("")), ("Folder button", tr("Downloads"), w("%USERPROFILE%\\Downloads")),
        ("Website button", tr("Weather"), w("https://www.msn.com/weather"))];
    say("Examples", &rect(r.left + px(2), y, px(70), px(30)), g_look.get().dim, 0, 12.0, false, false);
    let mut x = r.left + px(66);
    for (name, text, open) in &examples {
        let w = widthOf(name, 13.0, false) + px(24);
        if button(name, &rect(x, y, w, px(30)), false, true) {
            let mut n = 0;
            while n < 3 && !ownEmpty(n) { n += 1; }
            if n == 3 { note("All three own parts are in use. Empty one first."); }
            else { *g_d.get().txtMut(ownPart(n).text) = text.clone(); *g_d.get().txtMut(ownPart(n).open) = open.clone(); showOwn(n); }
        }
        x += w + px(6);
    }
    y += px(38);
    let was = [ownEmpty(0), ownEmpty(1), ownEmpty(2)];
    y += fieldsPage(r, y, 6); // no part is split over the columns
    for n in 0..3 { if was[n as usize] && !ownEmpty(n) { showOwn(n); } }
    say(concat!("Live values in a text: {time}  {time HH:mm:ss}  {time Tokyo}  {time utc+9}  {date}  {date dddd}  {week}  {days 2027-06-30}  {cpu}  {memory}  {battery}  {volume}  {free C}  {uptime}.  ",
        "A | starts a second line."), &rect(r.left + px(2), y + px(2), r.right - r.left - px(4), px(40)), g_look.get().dim, 0, 12.0, false, true);
    y + px(44) - top
}

static g_iconRound: G<i32> = G::new(0);
pub fn iconsChanged() {
    *g_iconRound.get() += 1;
    let count = g_apps.get().len();
    for n in 0..count {
        let app = g_apps.get()[n].app.clone();
        if !app.target.isAt(0, 8, "pretend\\") { let i = appIcon(&app, 96); if i.is_some() { g_apps.get()[n].icon = i; } }
    }
    tellBars();
}

fn cardScene(d: &Design) -> Scene {
    let wins = g_wins.put(Vec::new());
    let front = g_front.v();
    let extras = g_extras.v();
    g_extras.set(false);
    let n = g_apps.get().len() as i32;
    let name = |i: i32| g_apps.get()[i as usize].app.name.clone();
    openWindow(1 % n, name(1 % n), 0.0, 0.0, 1.0, 1.0);
    let id = openWindow(2 % n, name(2 % n), 0.0, 0.0, 1.0, 1.0);
    g_front.set(id);
    let mut s = fakeScene(d);
    let most = if d.labels != 0 { 3 } else { 5 };
    if s.apps.len() > most { s.apps.truncate(most); }
    s.icons.clear();
    let mut looks: Vec<ItemLook> = Vec::new();
    for i in &s.apps { looks.push(fakeLook(i, 0)); }
    let mut byWindow: BTreeMap<usize, ItemLook> = BTreeMap::new();
    for (i, k) in s.apps.iter().zip(looks) { if !i.hwnd.0.is_null() { byWindow.insert(i.hwnd.0 as usize, k); } }
    s.look = Some(Rc::new(move |i: &Item, size: i32| match byWindow.get(&(i.hwnd.0 as usize)) { Some(k) if !i.hwnd.0.is_null() => k.clone(), _ => fakeLook(i, size) }));
    g_wins.put(wins);
    g_front.set(front);
    g_extras.set(extras);
    s
}
pub fn lives(r: &RECT, draw: Rc<dyn Fn(bool) -> bool>, keen: Option<Rc<dyn Fn() -> bool>>) {
    let one = Alive { r: *r, clip: g_clip.v(), draw, keen, pop: g_inPop.v() };
    for a in g_alive.get().iter_mut() { if sameRect(&a.r, r) { *a = one; return; } }
    g_alive.get().push(one);
}
pub(super) fn playAlive() -> bool { // true while one of them follows the mouse
    if g_alive.get().is_empty() || g_held.get().kind != Kind::None { return false; }
    let pop = g_pop.v() != Pop::None; // what is under a pop-up stands still
    g_now.set(seconds());
    let due = g_now.v() - g_aliveAt.v() >= kAlivePause - 0.002;
    let mut keen = false;
    if due { g_aliveAt.set(g_now.v()); }
    let (clip, paint) = (g_clip.v(), g_paint.v());
    let mut i = 0;
    while i < g_alive.get().len() {
        let a = g_alive.get()[i].clone(); // a copy, so that nothing holds on to the list meanwhile
        i += 1;
        if a.pop != pop || tipOver(&a.r) { continue; }
        let follows = a.keen.as_ref().map_or(false, |k| k());
        if !follows && !due { continue; }
        g_clip.set(a.clip);
        g_paint.set(a.r);
        if (a.draw)(due) { show(&a.r); }
        keen |= follows;
    }
    g_clip.set(clip);
    g_paint.set(paint);
    keen
}
#[derive(Default)]
struct Card { v: BarView, s: Scene, canvas: BarCanvas, x: i32, y: i32, moves: bool, busy: bool, at: f64 }
fn overCard(r: &RECT) -> bool { ptIn(r, g_in.get().p) && ptIn(&g_clip.v(), g_in.get().p) }
// Under the mouse it does what the real bar would do.
fn stepCard(c: &mut Card, r: &RECT, due: bool) -> bool {
    let here = overCard(r);
    let moves = c.moves && due;
    if !here && !c.busy && !moves { return false; }
    let m = g_in.get().p;
    let p = pt(m.x - r.left - c.x - c.canvas.bar().left, m.y - r.top - c.y - c.canvas.bar().top);
    let in_ = here && p.x >= 0 && p.y >= 0 && p.x < c.v.size.cx && p.y < c.v.size.cy;
    c.v.hot = mouseOn(&mut c.v, p, in_);
    c.busy = stepBar(&mut c.v, if c.busy { min(0.05, g_now.v() - c.at) } else { 1.0 / 120.0 });
    c.v.now = g_now.v();
    c.at = c.v.now;
    if c.v.fxLive || answers(&c.v.d) { c.busy |= stepEffects(&mut c.v, true) < 1e8; }
    !isEmpty(&c.canvas.paint(&mut c.v, &c.s, moves))
}
fn newCard(d: &Design, w: i32, h: i32, dpi: u32, most: usize) -> Card { // most: how many apps
    let mut card = Card::default();
    let c = &mut card;
    let v = &mut c.v;
    v.d = d.clone();
    v.theme = themeOf(d);
    v.dpi = dpi;
    c.s = cardScene(d);
    c.s.apps.truncate(most);
    let side = d.edge >= 2;
    let (thick, gap) = (v.px(d.height), v.px(d.away));
    v.space = if side { h } else { w };
    v.size = sz(if side { thick } else { w }, if side { h } else { thick });
    let space = v.space;
    layoutBar(v, &c.s, space);
    if d.labels != 0 && !side { // a name that would be cut looks worse than the icon alone
        let mut again = false;
        for i in &v.items {
            if i.kind != Kind::Window || !i.wide { continue; }
            let title = c.s.look.as_ref().map(|look| look(i, 0).title).unwrap_or_default();
            if measure(title, &d.font, (d.fontSize as u32).wrapping_mul(v.dpi) as f32 / 96.0, d.bold != 0).Width <= (i.rc.right - i.rc.left - v.px(d.icon) - v.px(24)) as f32 { continue; }
            for a in c.s.apps.iter_mut() { if a.hwnd == i.hwnd { a.wide = false; } }
            again = true;
        }
        if again { layoutBar(v, &c.s, space); }
    }
    v.from = (v.space - if side { v.size.cy } else { v.size.cx }) / 2;
    settleBar(v, &c.s);
    restBar(v);
    c.moves = movesBehind(d);
    v.now = g_now.v();
    c.canvas.paint(v, &c.s, true);
    let bar = c.canvas.bar();
    c.x = if side { (if d.edge == 2 { gap } else { w - gap - thick }) - bar.left } else { 0 };
    c.y = if side { 0 } else { (if d.edge == 1 { gap } else { h - gap - thick }) - bar.top };
    card
}
static g_walls: G<BTreeMap<WString, Rc<Vec<u32>>>> = G::new(BTreeMap::new()); // the desktop behind the cards, one for each size
fn wallOf(size: &WString, w: i32, h: i32) -> Rc<Vec<u32>> {
    let kept = g_walls.get().get(size).cloned();
    kept.unwrap_or_else(|| {
        let mut px = vec![0u32; w as usize * h as usize];
        {
            let canvas = Bitmap::over(w, h, w * 4, PixelFormat32bppPARGB, px.as_mut_ptr());
            let g = Graphics::fromImage(&canvas);
            g.SetSmoothingMode(SmoothingModeAntiAlias);
            g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
            drawWallNow(&g, &rc(0, 0, w, h));
        }
        let k = Rc::new(px);
        g_walls.get().insert(size.clone(), k.clone());
        k
    })
}
pub fn drawCard(d: &Design, r: &RECT) {
    if !drawn(r) { return; }
    let r = *r;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    static cache: G<BTreeMap<WString, Rc<G<Card>>>> = G::new(BTreeMap::new());
    let size = ws!("{}x{} {} {}", w, h, g_wall.v(), g_iconRound.v());
    let key = designText(d) + &size;
    if g_walls.get().len() > 8 && !g_walls.get().contains_key(&size) { g_walls.get().clear(); cache.get().clear(); g_alive.get().clear(); }
    let wall = wallOf(&size, w, h);
    if cache.get().len() > 120 { cache.get().clear(); }
    let kept = cache.get().get(&key).cloned();
    let c = kept.unwrap_or_else(|| {
        let card = Rc::new(G::new(newCard(d, w, h, max(20, g_dpi.v() * 60 / 100 * min(100, max(40, w * 100 / px(230))) as u32 / 100), 5))); // smaller bars on smaller cards
        cache.get().insert(key, card.clone());
        card
    });
    let card = c.clone();
    let lay = move || {
        let c = card.get();
        putPixels(&r, wall.as_ptr(), w, false);
        let clip = g_clip.v();
        if let Some(in_) = intersect(&clip, &r) {
            g_clip.set(in_);
            let z = c.canvas.size();
            putPixels(&rect(r.left + c.x, r.top + c.y, z.cx, z.cy), c.canvas.pixels(), z.cx, true);
        }
        g_clip.set(clip);
    };
    lay();
    let (card, clip) = (c.clone(), g_clip.v());
    lives(&r, Rc::new(move |due| { if !stepCard(&mut card.get(), &r, due) { return false; } lay(); true }),
          Some(Rc::new(move || c.get().busy || (ptIn(&r, g_in.get().p) && ptIn(&clip, g_in.get().p)))));
}
// ---- the examples behind the "?": the same bars, but they show by themselves what a setting does
/// The arrow of a mouse, with its corner at the top left
fn arrowPicture() -> &'static (Vec<u32>, i32, i32) {
    static made: L<BTreeMap<u32, &'static (Vec<u32>, i32, i32)>> = L::new(BTreeMap::new);
    let dpi = g_dpi.v();
    made.get().entry(dpi).or_insert_with(|| {
        let (w, h) = (px(12), px(18));
        let mut p = vec![0u32; w as usize * h as usize];
        {
            let canvas = Bitmap::over(w, h, w * 4, PixelFormat32bppPARGB, p.as_mut_ptr());
            let g = Graphics::fromImage(&canvas);
            g.SetSmoothingMode(SmoothingModeAntiAlias);
            demo::drawArrow(&g, 1.0, 1.0, dpi as f32 / 96.0);
        }
        Box::leak(Box::new((p, w, h))) // once for every scaling
    })
}
struct Example { c: Card, state: Rc<std::cell::Cell<bool>>, all: Vec<Item>, act: crate::explain::Acting, wall: Rc<Vec<u32>>, point: Option<POINT>, from: f64 }
fn stepExample(e: &mut Example, r: &RECT, due: bool) -> bool {
    use crate::explain::Acting;
    let t = (g_now.v() - e.from).max(0.0);
    let c = &mut e.c;
    let was = e.state.get();
    let now = match e.act { // on for the first part of every round
        Acting::Flash => t % 5.0 > 0.6 && t % 5.0 < 4.4,
        Acting::Start => t % 4.0 > 0.6 && t % 4.0 < 3.4,
        Acting::Arrive => t % 3.0 < 1.6,
        _ => was,
    };
    if now != was {
        e.state.set(now);
        if e.act == Acting::Arrive {
            c.s.apps = e.all.clone();
            if !now { let n = c.s.apps.len(); c.s.apps.remove(n / 2); }
            let space = c.v.space;
            layoutBar(&mut c.v, &c.s, space);
            c.v.from = (space - c.v.size.cx) / 2;
        }
        settleBar(&mut c.v, &c.s);
        c.busy = true;
    }
    let bar = c.canvas.bar();
    let here = overCard(r);
    let m = g_in.get().p;
    let mut p = pt(m.x - r.left - c.x - bar.left, m.y - r.top - c.y - bar.top);
    let mut over = here && p.x >= 0 && p.y >= 0 && p.x < c.v.size.cx && p.y < c.v.size.cy;
    let point = e.point;
    e.point = None;
    if e.act == Acting::Point && !here { // a pretend mouse goes over the buttons, until the real one comes
        let (lo, hi) = c.v.items.iter().fold((i32::MAX, 0), |a, i| (min(a.0, i.rc.left), max(a.1, i.rc.right)));
        let k = 0.5 - 0.5 * (t * 1.1).cos();
        if lo < hi {
            let away = c.v.px(8);
            p = pt(lo + away + ((hi - lo - 2 * away) as f64 * k) as i32, c.v.size.cy * 6 / 10);
            over = true;
            e.point = Some(pt(p.x + c.x + bar.left, p.y + c.y + bar.top));
        }
    }
    c.v.hot = mouseOn(&mut c.v, p, over);
    if over || c.busy || (c.moves && due) || point.is_some() || now != was || matches!(e.act, Acting::Flash | Acting::Start) {
        c.busy = stepBar(&mut c.v, if c.busy { min(0.05, g_now.v() - c.at) } else { 1.0 / 120.0 });
        c.v.now = g_now.v();
        c.at = c.v.now;
        return !isEmpty(&c.canvas.paint(&mut c.v, &c.s, c.moves && due)) || point != e.point;
    }
    false
}
pub(super) fn drawExample(d: &Design, r: &RECT, act: crate::explain::Acting, large: bool) { // large: fewer apps, to see small things
    use crate::explain::Acting;
    static kept: G<BTreeMap<WString, Rc<G<Example>>>> = G::new(BTreeMap::new());
    if !drawn(r) { return; }
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let size = ws!("{}x{} {} {}", w, h, g_wall.v(), g_iconRound.v());
    let key = designText(d) + &size + ws!("{:?}{}{}", act, g_dpi.v(), large);
    if kept.get().len() > 40 { kept.get().clear(); }
    let had = kept.get().get(&key).cloned();
    let one = had.unwrap_or_else(|| {
        let high = d.height + 2 * d.away;
        let dpi = max(20, min(g_dpi.v() as i32 * if large { 100 } else { min(72, w * 100 / px(290)) } / 100, (h - px(4)) * 96 / max(1, high))) as u32;
        let mut c = newCard(d, w, h, dpi, if large { 3 } else { 5 });
        let (state, all) = (Rc::new(std::cell::Cell::new(act == Acting::Arrive)), c.s.apps.clone());
        if act == Acting::Flash || act == Acting::Start { // one of its apps does it
            let who = all.iter().position(|i| i.kind == if act == Acting::Start { Kind::Pin } else { Kind::Window } && (act == Acting::Start || i.hwnd != g_front.v())).unwrap_or(all.len() / 2);
            if let (Some(look), Some(it)) = (c.s.look.take(), all.get(who).map(keyOf)) {
                let on = state.clone();
                c.s.look = Some(Rc::new(move |i: &Item, px: i32| {
                    let mut k = look(i, px);
                    if keyOf(i) == it { if act == Acting::Flash { k.flash = on.get(); } else { k.starting = on.get(); } }
                    k
                }));
            }
        }
        let e = Rc::new(G::new(Example { c, state, all, act, wall: wallOf(&size, w, h), point: None, from: g_now.v() }));
        kept.get().insert(key, e.clone());
        e
    });
    let (r, card) = (*r, one.clone());
    let lay = move || {
        let e = card.get();
        let clip = g_clip.v();
        let Some(inner) = intersect(&clip, &r) else { return };
        putPixels(&r, e.wall.as_ptr(), w, false);
        g_clip.set(inner);
        let z = e.c.canvas.size();
        putPixels(&rect(r.left + e.c.x, r.top + e.c.y, z.cx, z.cy), e.c.canvas.pixels(), z.cx, true);
        if let Some(p) = e.point { let (a, w, h) = arrowPicture(); putPixels(&rect(r.left + p.x, r.top + p.y, *w, *h), a.as_ptr(), *w, true); }
        g_clip.set(clip);
    };
    if act == Acting::Point { stepExample(&mut one.get(), &r, false); } // so that the first picture has the mouse already
    lay();
    if act != Acting::Rest && !windowsAnimates() { return; }
    lives(&r, Rc::new(move |due| { if !due || !stepExample(&mut one.get(), &r, due) { return false; } lay(); true }), None);
}
/// std::mt19937
struct Mt { s: [u32; 624], at: usize }
impl Mt {
    fn new(seed: u32) -> Self {
        let mut s = [0u32; 624];
        s[0] = seed;
        for i in 1..624 { s[i] = 1812433253u32.wrapping_mul(s[i - 1] ^ (s[i - 1] >> 30)).wrapping_add(i as u32); }
        Mt { s, at: 624 }
    }
    fn next(&mut self) -> u32 {
        if self.at >= 624 {
            for i in 0..624 {
                let y = (self.s[i] & 0x80000000) | (self.s[(i + 1) % 624] & 0x7FFFFFFF);
                self.s[i] = self.s[(i + 397) % 624] ^ (y >> 1) ^ if y & 1 != 0 { 0x9908B0DF } else { 0 };
            }
            self.at = 0;
        }
        let mut y = self.s[self.at];
        self.at += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9D2C5680;
        y ^= (y << 15) & 0xEFC60000;
        y ^ (y >> 18)
    }
}
pub(super) fn surprise() -> Design {
    static rng: L<Mt> = L::new(|| Mt::new(unsafe { GetTickCount64() } as u32));
    let roll = |n: i32| (rng.get().next() % n as u32) as i32;
    let pick = |v: &[i32]| v[roll(v.len() as i32) as usize];
    let hsv = |h: f64, s: f64, v: f64| argb(fromHsv(h, s, v, 255));
    let h = roll(360) as f64 / 360.0;
    let h2 = (h + pick(&[30, 45, 150, 180, 210]) as f64 / 360.0) % 1.0;
    let light = roll(4) == 0;
    let mut d = Design::default();
    d.mode = if light { 2 } else { 1 };
    d.back = if light { hsv(h, 0.08, 0.97) } else { hsv(h, 0.45, 0.16 + roll(12) as f64 / 100.0) };
    if roll(2) != 0 { d.gradient = 1 + roll(2); d.back2 = if light { hsv(h2, 0.16, 0.95) } else { hsv(h2, 0.5, 0.3) }; }
    d.accent = hsv(h2, if light { 0.75 } else { 0.55 }, if light { 0.75 } else { 1.0 });
    d.text = if light { hsv(h, 0.4, 0.2) } else { hsv(h, 0.06, 0.98) };
    d.height = pick(&[40, 48, 48, 56, 64]);
    d.icon = d.height / 2 + pick(&[-2, 0, 4]);
    d.button = d.icon + pick(&[12, 16, 20]);
    d.margin = pick(&[3, 4, 6]);
    d.buttonCorner = pick(&[0, 5, 10, 18]);
    d.labels = (roll(3) == 0) as i32;
    d.group = (d.labels == 0) as i32;
    if roll(2) != 0 { d.away = pick(&[6, 8, 12]); d.corner = pick(&[8, 14, 22]); d.inset = 6; }
    let l = roll(4);
    if l == 1 { d.centre = w("start apps"); d.left = w(""); }
    if l == 2 { d.left = w("clock"); d.centre = w("start apps"); d.right = w("tray status bell desktop"); d.clockAlign = 2; }
    if l == 3 && d.away != 0 { d.left = w(""); d.centre = w("start line apps line tray status clock"); d.right = w(""); d.fit = 1; }
    d.opacity = pick(&[100, 100, 90, 75]);
    d.blur = (d.opacity < 100) as i32;
    d.mark = pick(&[0, 0, 1, 2, 3]);
    d.markSize = if d.mark == 1 { 4 } else { pick(&[2, 3]) };
    d.hoverStyle = pick(&[0, 1, 2, 4, 5]);
    if d.hoverStyle == 4 { d.grow = pick(&[40, 60]); }
    if roll(5) < 2 { // something moves behind it, in the same two colours
        d.show = 1 + roll(13);
        d.showPower = if light { pick(&[35, 50]) } else { pick(&[60, 80]) };
        d.showSpeed = pick(&[60, 100]);
        d.show1 = hsv(h2, if light { 0.45 } else { 0.7 }, 1.0);
        d.show2 = hsv((h2 + pick(&[40, 90, 320]) as f64 / 360.0) % 1.0, if light { 0.45 } else { 0.75 }, 0.95);
    }
    if d.away != 0 && roll(4) == 0 { d.rim = 1 + roll(3); }
    d.motion = pick(&[1, 1, 2, 3]);
    d.arrive = roll(4);
    d.starting = roll(3);
    d.press = roll(2);
    d.startStyle = pick(&[0, 0, 1, 2, 3]);
    d.plates = (roll(4) == 0) as i32;
    d.border = (d.away != 0 && roll(2) != 0) as i32;
    d
}
// The strongest colour of the picture behind the windows, for background and accent.
pub fn coloursFrom(picture: &Bitmap, mode: bool) { // mode: also a light or dark bar, whichever fits
    let mut weight = [0.0f64; 36];
    let mut sat = [0.0f64; 36];
    let (mut light, mut n) = (0.0f64, 0.0f64);
    let (h, s, v, a) = (g_hue.v(), g_sat.v(), g_val.v(), g_alpha.v());
    for y in 0..48 {
        for x in 0..64 {
            let mut c = Color::default();
            picture.GetPixel(x * picture.GetWidth() / 64, y * picture.GetHeight() / 48, &mut c);
            toHsv(c);
            let k = min(35, (g_hue.v() * 36.0) as i32) as usize;
            let mut much = g_sat.v() * g_sat.v() * g_val.v();
            much *= c.GetA() as f64 / 255.0;
            weight[k] += much;
            sat[k] += much * g_sat.v();
            light += (c.GetR() as f64 * 0.30 + c.GetG() as f64 * 0.59 + c.GetB() as f64 * 0.11) / 255.0 * c.GetA() as f64 / 255.0;
            n += c.GetA() as f64 / 255.0;
        }
    }
    g_hue.set(h); g_sat.set(s); g_val.set(v); g_alpha.set(a);
    let mut best = 0;
    for k in 1..36 { if weight[k] > weight[best] { best = k; } }
    let hue = (best as f64 + 0.5) / 36.0;
    let strong = if weight[best] > n * 0.004 { sat[best] / weight[best] } else { 0.0 }; // a grey picture stays grey
    let mut d = g_d.get();
    if mode { d.mode = if light > 0.6 * n { 2 } else { 1 }; }
    let pale = themeOf(&d).light;
    d.back = argb(if pale { fromHsv(hue, 0.10 * strong, 0.96, 255) } else { fromHsv(hue, 0.55 * strong, 0.17, 255) });
    d.back2 = argb(if pale { fromHsv(hue, 0.22 * strong, 0.93, 255) } else { fromHsv(hue, 0.6 * strong, 0.30, 255) });
    d.accent = argb(if pale { fromHsv(hue, max(0.0, 0.85 * strong), 0.7, 255) } else { fromHsv(hue, 0.6 * strong, 1.0, 255) });
    d.text = 0;
}
pub(super) fn fromWallpaper() -> bool {
    let was = g_wall.v();
    g_wall.set(0);
    let w = wallpaper();
    g_wall.set(was);
    if let Some(w) = &w { coloursFrom(w, false); }
    w.is_some()
}
pub fn useDesign(n: &Design) {
    let was = g_d.get().clone();
    g_d.set(n.clone());
    keepWhole(&mut g_d.get(), &was);
    g_startOpen.set(false);
    if g_target.get().empty() {
        putDesign();
        if toEvery(&mut g_edit.get(), &was) { note("This design is for every monitor. Ctrl + Z brings their own ones back."); }
    }
}
// For the bars at once, also when something else is still being tried out in the designer.
pub fn useNow(n: &Design) {
    catchUp();
    useDesign(n);
    putDesign();
    let mut next = g_saved.get().clone();
    if g_target.get().empty() {
        let was = next.all.clone();
        next.all = g_d.get().clone();
        toEvery(&mut next, &was);
    } else { // chosen for this monitor, so it stays when the others change
        g_edit.get().own.insert(g_target.get().clone(), g_d.get().clone());
        next.own.insert(g_target.get().clone(), g_d.get().clone());
    }
    if sameAll(&next, &g_saved.get()) { return; }
    if !next.save() { notSaved("The settings could not be saved."); return; }
    g_saved.set(next);
    tellBars();
}

// A design from somebody else must not bring a button that starts something, or fetch pictures
// from another computer.
pub(super) fn safe(n: Design) -> Design {
    let mut n = n;
    let mut cut = false;
    for i in 0..3 {
        let which = ownPart(i).open;
        let open = n.txtMut(which);
        if !open.empty() && *open != *g_d.get().txt(which) { open.clear(); cut = true; }
    }
    // Only pictures that are kept here, never the path of a file: Windows would read whatever it is.
    for p in pictureFields() {
        if n.txt(p) != g_d.get().txt(p) && !n.txt(p).empty() && openPicture(n.txt(p)).is_none() { n.txtMut(p).clear(); if !cut { note("One of its pictures is missing. Save it as a file to pass on the pictures too."); } }
    }
    if cut { note("Its buttons open nothing until you say what, on the Own parts page."); }
    n
}
