//! Port of src/render.cpp
// Lays out and draws a bar from a Design and a Scene. Knows nothing about real windows, so
// the designer's preview and the real bars cannot differ.
use crate::common::*;
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::sync::Weak;
use windows::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx, DATE_SHORTDATE, ENUM_DATE_FORMATS_FLAGS, TIME_FORMAT_FLAGS, TIME_NOSECONDS};

const kText: i32 = TextRenderingHintAntiAliasGridFit;

// ---- what gdip.rs does not have ---------------------------------------------------
type P = *mut c_void;
#[link(name = "gdiplus")]
extern "system" {
    fn GdipGetFontHeight(font: P, g: P, height: *mut f32) -> i32;
    fn GdipGetGenericFontFamilySansSerif(out: *mut P) -> i32;
    fn GdipFlattenPath(path: P, m: P, flatness: f32) -> i32;
    fn GdipSetTextureWrapMode(brush: P, wrap: i32) -> i32;
    fn GdipMeasureString(g: P, s: *const u16, n: i32, f: P, r: *const RectF, fmt: P, out: *mut RectF, cp: *mut i32, lines: *mut i32) -> i32;
}
// ---- text ----------------------------------------------------------------------
// Fonts and widths are kept, because looking a font up takes longer than drawing with it.
// Never freed: they would outlive GDI+ at exit.
fn fontOf(name: &WString, px: f32, bold: bool) -> &'static Font {
    static KEPT: G<BTreeMap<(WString, i32), Box<Font>>> = G::new(BTreeMap::new());
    let kept = KEPT.get();
    let size = (max(px, 1.0f32) * 16.0 + 0.5) as i32;
    if kept.len() > 300 { kept.clear(); } // a slider can ask for very many sizes
    kept.entry((name.clone(), size * 2 + bold as i32)).or_insert_with(|| {
        let (wanted, segoe) = (FontFamily::new(name), FontFamily::new(&w("Segoe UI")));
        let make = |family: &FontFamily| Box::new(Font::new(family, size as f32 / 16.0, if bold { FontStyleBold } else { FontStyleRegular }, UnitPixel));
        if wanted.IsAvailable() { make(&wanted) } else if segoe.IsAvailable() { make(&segoe) } else {
            // FontFamily::GenericSansSerif(), which belongs to GDI+ and is never deleted
            let mut p: P = std::ptr::null_mut();
            unsafe { GdipGetGenericFontFamilySansSerif(&mut p); }
            let sans = ManuallyDrop::new(FontFamily { p });
            make(&sans)
        }
    })
}
pub fn measure(t: impl Ws, font: impl Ws, px: f32, bold: bool) -> SizeF { measureOf(&t.ws(), &font.ws(), px, bold) }
fn measureOf(t: &WString, font: &WString, px: f32, bold: bool) -> SizeF {
    static KEPT: G<BTreeMap<(WString, i32), SizeF>> = G::new(BTreeMap::new());
    static GR: L<Graphics> = L::new(|| Graphics::fromImage(&ManuallyDrop::new(Bitmap::new(1, 1, PixelFormat32bppPARGB))));
    let kept = KEPT.get();
    let mut name = WString(Vec::with_capacity(font.len() + 1 + t.len()));
    name.0.extend_from_slice(font);
    name.push(b'|' as u16);
    name.0.extend_from_slice(t);
    let key = (name, (px * 16.0 + 0.5) as i32 * 2 + bold as i32);
    if let Some(z) = kept.get(&key) { return *z; }
    if kept.len() > 2000 { kept.clear(); }
    let g = GR.get();
    g.SetTextRenderingHint(kText);
    let mut out = RectF::default();
    let f = StringFormat::GenericTypographic();
    f.SetFormatFlags(f.GetFormatFlags() | StringFormatFlagsMeasureTrailingSpaces);
    // with -1 for the length as in C++, which matters when the text is empty
    let at = RectF::new(0, 0, 0, 0);
    let zt = t.z();
    unsafe { GdipMeasureString(g.p, zt.as_ptr(), -1, fontOf(font, px, bold).p, &at, f.p, &mut out, std::ptr::null_mut(), std::ptr::null_mut()); }
    let z = SizeF::new(out.Width, out.Height);
    kept.insert(key, z);
    z
}
pub fn drawText(g: &Graphics, t: impl Ws, r: &RECT, font: impl Ws, px: f32, bold: bool, c: Color, align: i32, wrap: bool) { textAt(g, &t.ws(), r, &font.ws(), px, bold, c, align, wrap) } // align: 0 left, 1 centre, 2 right
/// As many whole lines as fit. With drawText the upper part of one more can show.
pub fn drawLines(g: &Graphics, t: &WString, r: &RECT, font: &WString, px: f32, bold: bool, c: Color) { textWith(g, t, r, font, px, bold, c, 0, true, StringFormatFlagsLineLimit) }
fn textAt(g: &Graphics, t: &WString, r: &RECT, font: &WString, px: f32, bold: bool, c: Color, align: i32, wrap: bool) { textWith(g, t, r, font, px, bold, c, align, wrap, 0) }
fn textWith(g: &Graphics, t: &WString, r: &RECT, font: &WString, px: f32, bold: bool, c: Color, align: i32, wrap: bool, more: i32) {
    if r.right <= r.left || t.empty() { return; }
    let f = StringFormat::GenericTypographic();
    f.SetFormatFlags(more | if wrap { 0 } else { StringFormatFlagsNoWrap | StringFormatFlagsNoFitBlackBox });
    f.SetTrimming(StringTrimmingEllipsisCharacter);
    f.SetAlignment(if align == 1 { StringAlignmentCenter } else if align == 2 { StringAlignmentFar } else { StringAlignmentNear });
    let b = SolidBrush::new(c);
    g.SetTextRenderingHint(kText);
    let z = fontOf(font, px, bold);
    let (mut top, mut high) = (r.top as f32, (r.bottom - r.top) as f32);
    if !wrap { // centred by the height of the font, not of these letters, so that neighbours line up
        let mut line = 0f32;
        unsafe { GdipGetFontHeight(z.p, g.p, &mut line); }
        let line = line.ceil();
        top = (top + (high - line) / 2.0).floor();
        high = line + 1.0;
    }
    let n = t.iter().position(|&c| c == 0).unwrap_or(t.len()); // C++ gives -1: up to the first 0
    g.DrawString(&t[..n], z, RectF::new(r.left as f32, top, (r.right - r.left) as f32, high), &f, &b);
}

struct Print { h: u64 } // a fingerprint of everything put into it
impl Print {
    fn new() -> Self { Print { h: 1469598103934665603 } }
    #[inline] fn bytes(&mut self, p: &[u8]) { for &b in p { self.h = (self.h ^ b as u64).wrapping_mul(1099511628211); } }
}
trait Put { fn put(&self, p: &mut Print); }
macro_rules! putNumber { ($($t:ty)*) => { $(impl Put for $t { #[inline] fn put(&self, p: &mut Print) { p.bytes(&self.to_ne_bytes()); } })* } }
putNumber!(i32 u32 u16 u64 usize f32 f64);
impl Put for bool { #[inline] fn put(&self, p: &mut Print) { p.bytes(&[*self as u8]); } }
impl Put for WString { fn put(&self, p: &mut Print) { p.bytes(&self.len().to_ne_bytes()); for c in self.iter() { p.bytes(&c.to_ne_bytes()); } } }
/// p << a << b << c
macro_rules! put { ($p:expr; $($v:expr),* $(,)?) => { { $(Put::put(&$v, &mut $p);)* } } }
fn numberOf(b: &BitmapPtr) -> u32 { b.as_ref().map_or(0, iconNumber) }

// ---- pictures that are kept ------------------------------------------------------
// Text and icons take most of the time of drawing a button, and they are the same in nearly every
// picture. What is asked for a second time is kept ready to be copied. Something that differs in
// every picture, as while it fades in, is never asked for twice and takes no memory.
#[derive(Default)]
struct Kept { px: Vec<u32>, w: i32, h: i32, used: u32 }
static g_kept: L<HashMap<u64, Box<Kept>>> = L::new(HashMap::new); // boxed: they stay where they are when others come
static g_keptSize: G<usize> = G::new(0); // pixels
static g_keptTurn: G<u32> = G::new(0);
const kKeptMost: usize = 1024 * 1024;
static g_target: G<DrawTarget> = G::new(DrawTarget { px: std::ptr::null_mut(), stride: 0, clip: rc(0, 0, 0, 0) });
pub fn drawInto(t: &DrawTarget) { g_target.set(*t); }

fn keepLess() { // half of it goes, the longest unused first
    let mut age: Vec<u32> = g_kept.get().values().map(|k| k.used).collect();
    let half = age.len() / 2;
    let middle = *age.select_nth_unstable(half).1;
    g_kept.get().retain(|_, k| {
        if k.used > middle { return true; }
        *g_keptSize.get() -= k.px.len();
        false
    });
}
pub fn keptTidy() { // now and then: what was not used since the last time goes
    static LAST: G<u32> = G::new(0);
    let last = LAST.v();
    g_kept.get().retain(|_, k| {
        if k.used > last { return true; }
        *g_keptSize.get() -= k.px.len();
        false
    });
    LAST.set(g_keptTurn.v());
}
// The picture with that fingerprint, which belongs at x, y; at: where that is among the pixels. None: the caller has to draw it itself this time.
fn kept(g: &Graphics, key: u64, x: i32, y: i32, w: i32, h: i32, at: &mut POINT, draw: impl FnOnce(&Graphics)) -> Option<&'static Kept> {
    if g_target.v().px.is_null() || w <= 0 || h <= 0 || w as usize * h as usize > kKeptMost / 8 { return None; }
    let m = Matrix::new();
    let mut e = [0f32; 6];
    g.GetTransform(&m);
    m.GetElements(&mut e);
    if e[0] != 1.0 || e[1] != 0.0 || e[2] != 0.0 || e[3] != 1.0 || e[4] != e[4].floor() || e[5] != e[5].floor() { return None; }
    if g_kept.get().len() > 4000 || g_keptSize.v() > kKeptMost { keepLess(); }
    let mut fresh = false;
    let k: *mut Kept = &mut **g_kept.get().entry(key).or_insert_with(|| { fresh = true; Box::default() });
    let k = unsafe { &mut *k };
    g_keptTurn.set(g_keptTurn.v().wrapping_add(1));
    k.used = g_keptTurn.v();
    if fresh { return None; }
    if k.px.is_empty() {
        k.w = w;
        k.h = h;
        k.px = vec![0; w as usize * h as usize];
        *g_keptSize.get() += k.px.len();
        let b = Bitmap::over(w, h, w * 4, PixelFormat32bppPARGB, k.px.as_mut_ptr());
        let o = Graphics::fromImage(&b);
        o.SetSmoothingMode(SmoothingModeAntiAlias);
        o.SetInterpolationMode(InterpolationModeHighQualityBicubic);
        o.SetPixelOffsetMode(PixelOffsetModeHalf);
        o.TranslateTransform(-x as f32, -y as f32);
        draw(&o);
    }
    g.Flush(FlushIntentionSync);
    *at = pt(x + e[4] as i32, y + e[5] as i32);
    Some(k)
}
// For every line of it that can be seen: f(the target's pixels, its own, how many, x and y of the first one in it)
#[inline]
fn overKept(k: &Kept, at: POINT, mut f: impl FnMut(*mut u32, *const u32, i32, i32, i32)) {
    let t = g_target.v();
    let (l, r, top, end) = (max(at.x, t.clip.left), min(at.x + k.w, t.clip.right), max(at.y, t.clip.top), min(at.y + k.h, t.clip.bottom));
    if l < r { for j in top..end { unsafe {
        f(t.px.offset(j as isize * t.stride as isize + l as isize), k.px.as_ptr().offset((j - at.y) as isize * k.w as isize + (l - at.x) as isize), r - l, l - at.x, j - at.y);
    } } }
}
fn keptAt(g: &Graphics, key: u64, x: i32, y: i32, w: i32, h: i32, draw: impl FnOnce(&Graphics)) -> bool {
    let mut at = POINT::default();
    let k = kept(g, key, x, y, w, h, &mut at, draw);
    if let Some(k) = k { overKept(k, at, |to, from, n, _, _| unsafe { blendOver(to, to, from, n) }); }
    k.is_some()
}
// Lays a colour over one pixel; a: 0 to 255
#[inline(always)]
fn tint(d: &mut u32, c: Color, a: u32) {
    if a == 0 { return; }
    let (v, k) = (*d, 255u32.wrapping_sub(a));
    let part = |s: u32, c: u32| (v >> s & 255).wrapping_mul(k).wrapping_add(c.wrapping_mul(a)).wrapping_add(127) / 255 << s;
    *d = part(0, c.GetB() as u32) | part(8, c.GetG() as u32) | part(16, c.GetR() as u32) | part(24, 255);
}

// Windows 11 calls its icon font Segoe Fluent Icons, Windows 10 Segoe MDL2 Assets.
pub fn glyphFont() -> &'static WString {
    static NAME: G<WString> = G::new(WString::new());
    static LOOKED: G<bool> = G::new(false);
    if !LOOKED.v() {
        LOOKED.set(true);
        for n in ["Segoe MDL2 Assets", "Segoe Fluent Icons"] { if FontFamily::new(&w(n)).IsAvailable() { NAME.set(w(n)); } }
    }
    NAME.get()
}
pub fn haveGlyphs() -> bool { !glyphFont().empty() }

pub fn clockText(d: &Design, t: &SYSTEMTIME) -> WString {
    let (mut a, mut b) = ([0u16; 96], [0u16; 128]);
    if d.time != 0 {
        let f = if d.hours == 1 { Some(if d.seconds != 0 { "HH:mm:ss" } else { "HH:mm" }) } else if d.hours == 2 { Some(if d.seconds != 0 { "h:mm:ss tt" } else { "h:mm tt" }) } else { None };
        let fz = f.map(|f| w(f).z());
        unsafe { GetTimeFormatEx(PCWSTR::null(), if f.is_some() || d.seconds != 0 { TIME_FORMAT_FLAGS(0) } else { TIME_NOSECONDS }, Some(t), fz.as_ref().map_or(PCWSTR::null(), |f| PCWSTR(f.as_ptr())), Some(&mut a)); }
    }
    if d.date != 0 {
        let f = if d.dateStyle == 1 { Some(w("ddd d MMM")) } else if d.dateStyle == 2 { Some(w("yyyy-MM-dd")) } else if d.dateStyle == 3 { Some(d.dateFormat.clone()) } else if d.edge >= 2 { Some(w("d MMM")) } else { None }; // a narrow bar has no room for a year
        let fz = f.as_ref().map(|f| f.z());
        let locale = if f.is_some() { dateLocale().map(|l| w(l).z()) } else { None };
        let n = unsafe { GetDateFormatEx(locale.as_ref().map_or(PCWSTR::null(), |l| PCWSTR(l.as_ptr())), if f.is_some() { ENUM_DATE_FORMATS_FLAGS(0) } else { DATE_SHORTDATE }, Some(t),
            fz.as_ref().filter(|f| f[0] != 0).map_or(PCWSTR::null(), |f| PCWSTR(f.as_ptr())), Some(&mut b), PCWSTR::null()) };
        if n == 0 { b[0] = 0; }
    }
    let (a, b) = (WString::upTo0(&a), WString::upTo0(&b));
    let both = !a.empty() && !b.empty();
    let (mut first, second) = if d.dateFirst != 0 { (b, a) } else { (a, b) };
    if both { first += if d.oneLine != 0 { "   " } else { "\n" }; }
    first + second
}
fn lines(s: &WString) -> Vec<WString> {
    let n = s.findc('\n', 0);
    if n == NPOS { return vec![s.clone()]; }
    vec![s.substrn(0, n), s.substr(n + 1)]
}

// ---- layout --------------------------------------------------------------------
struct StatusBit { glyph: QuickGlyph, number: WString }
fn statusBits(d: &Design, all: &QuickStatus) -> Vec<StatusBit> {
    let mut v = vec![];
    for part in 0..3 {
        let mut q = *all;
        if part != 0 || d.network == 0 { q.net = Net::Unknown; }
        if part != 1 || d.sound == 0 { q.volume = -1; }
        if part != 2 || d.battery == 0 { q.battery = -1; }
        for g in quickGlyphs(&q) {
            let n = if part == 1 { q.volume } else if part == 2 { q.battery } else { -1 };
            v.push(StatusBit { glyph: g, number: if d.percent != 0 && n >= 0 { ws!("{}%", n) } else { WString::new() } });
        }
    }
    v
}
fn sideways(d: &Design) -> bool { d.edge >= 2 }
fn isButton(k: Kind) -> bool {
    k == Kind::Start || k == Kind::Search || k == Kind::TaskView || k == Kind::Widgets || k == Kind::Pin || k == Kind::Window
}
fn textSize(b: &BarView, size: i32) -> f32 { (size as u32).wrapping_mul(b.dpi) as f32 / 96.0 }
// A status icon with room around it, as wide for every icon so the bar does not twitch.
fn glyphRoom(b: &BarView) -> i32 { b.px(b.d.glyph) + b.px(10) }

fn steady(mut t: WString) -> WString { // digits differ in width; measure with one that is wide
    for c in t.iter_mut() { if *c >= b'0' as u16 && *c <= b'9' as u16 { *c = b'0' as u16; } }
    t
}
fn ownPictureSize(b: &BarView) -> i32 { min(b.px(b.d.icon), max(8, (if sideways(&b.d) { b.size.cx } else { b.size.cy }) - 2 * b.px(b.d.margin) - b.px(4))) }
fn lengthOf(b: &BarView, k: Kind, s: &Scene) -> i32 {
    let d = &b.d;
    let side = sideways(d);
    match k {
        Kind::Start => {
            if d.startStyle == 4 && !side { return max(b.px(d.button), measureOf(&d.startText, &d.font, textSize(b, d.startSize), true).Width as i32 + b.px(20)); }
            b.px(d.button)
        }
        Kind::Search | Kind::TaskView | Kind::Widgets => b.px(d.button),
        Kind::Icon => b.px(d.trayButton),
        Kind::Tray => b.px(max(28, d.trayButton)),
        Kind::Bell => b.px(max(28, d.glyph + 12)),
        Kind::Desktop => b.px(8),
        Kind::Space => b.px(20),
        Kind::Line => b.px(9),
        Kind::Quick => {
            if !haveGlyphs() || !s.quick.known { return b.px(40); }
            let mut w = b.px(10);
            for x in &statusBits(d, &s.quick) {
                w += glyphRoom(b);
                if !x.number.empty() && !side { w += measure("100%", &d.font, textSize(b, d.fontSize), d.bold != 0).Width as i32 + b.px(4); }
            }
            w
        }
        Kind::Music => b.px(max(26, d.glyph + 10)),
        Kind::Load => {
            if side { return b.px(44); }
            if d.loadStyle != 0 { return b.px(if d.loadStyle == 1 { 34 } else { 60 }); }
            measure("RAM 100%", &d.font, textSize(b, d.fontSize), d.bold != 0).Width.ceil() as i32 + b.px(14)
        }
        Kind::Clock => {
            let t = steady(clockText(d, &s.now));
            if t.empty() { return b.px(24); }
            let (mut w, mut h) = (0f32, 0f32);
            for l in &lines(&t) {
                let z = measureOf(l, &d.font, textSize(b, d.clockSize), d.clockBold != 0);
                w = max(w, z.Width);
                h += z.Height;
            }
            if side { h as i32 + b.px(10) } else { w.ceil() as i32 + b.px(18) }
        }
        Kind::Own1 | Kind::Own2 | Kind::Own3 => {
            let o = ownPart(ownIndex(k));
            let t = steady(ownText(d.txt(o.text), s, true));
            let icon = if d.txt(o.picture).empty() { 0 } else { ownPictureSize(b) };
            if t.empty() { return if icon != 0 { icon + b.px(12) } else { b.px(24) }; }
            let (mut w, mut h) = (0f32, 0f32);
            for l in &lines(&t) { let z = measureOf(l, &d.font, textSize(b, d.ownSize), d.ownBold != 0); w = max(w, z.Width); h += z.Height; }
            if side { h as i32 + icon + b.px(10) } else { w.ceil() as i32 + b.px(18) + if icon != 0 { icon + b.px(2) } else { 0 } }
        }
        _ => 0,
    }
}

pub fn layoutBar(b: &mut BarView, s: &Scene, maxLength: i32) {
    let d = &b.d;
    let side = sideways(d);
    let across = if side { b.size.cx } else { b.size.cy };
    let (pad, gap, small_) = (min(b.px(d.margin), max(0, across / 2 - 2)), b.px(d.gap), b.px(2));
    struct Cell { it: Item, len: i32 }
    let mut zone: [Vec<Cell>; 3] = [vec![], vec![], vec![]];
    let text = [&d.left, &d.centre, &d.right];
    let mut iconsLeft = maxLength / 3 / max(1, b.px(d.trayButton));
    for z in 0..3 {
        let mut part = -1;
        for k in partsOf(text[z]) {
            let before = zone[z].len();
            part += 1;
            if k == Kind::Apps {
                for i in &s.apps { if i.kind != Kind::Pin || d.pins != 0 { zone[z].push(Cell { it: i.clone(), len: -1 }); } }
            } else {
                let mut i = Item::new();
                i.kind = k;
                zone[z].push(Cell { it: i.clone(), len: lengthOf(b, k, s) });
                if k == Kind::Music { // back, play, forward
                    for id in 1..3 { i.id = id; zone[z].push(Cell { it: i.clone(), len: lengthOf(b, k, s) }); }
                }
                if k == Kind::Tray {
                    for t in &s.icons { let room = iconsLeft > 0; iconsLeft -= 1; if room { zone[z].push(Cell { it: t.clone(), len: lengthOf(b, Kind::Icon, s) }); } }
                }
            }
            for c in &mut zone[z][before..] { c.it.zone = z as i32; c.it.part = part; }
        }
    }
    let after = |k: Kind| if isButton(k) { gap } else if k == Kind::Icon || k == Kind::Desktop || k == Kind::Music { 0 } else { small_ };
    let inset = b.px(d.inset);
    let (first, mut last) = (inset + pad, inset + pad);
    for z in (0..3).rev() {
        if let Some(c) = zone[z].last() { if c.it.kind == Kind::Desktop { last = inset; } break; }
    }
    let narrow = |i: &Item| i.kind == Kind::Pin || !i.wide;
    let (mut fixed, mut pins, mut wins, mut zones) = (first + last, 0, 0, 0);
    for z in &zone {
        zones += !z.is_empty() as i32;
        for i in 0..z.len() {
            if z[i].len >= 0 { fixed += z[i].len; }
            else if narrow(&z[i].it) { pins += 1; } else { wins += 1; }
            if i + 1 < z.len() { fixed += after(z[i].it.kind); }
        }
    }
    let between = b.px(8);
    fixed += max(0, zones - 1) * between;
    let target = if d.fit != 0 { maxLength } else { mulDiv(maxLength, d.length, 100) };
    let mut pin = b.px(d.button);
    let mut win = if d.labels != 0 && (!side || across >= b.px(100)) && !side { b.px(max(d.labelWidth, d.button)) } else { pin };
    let room = target - fixed;
    if wins != 0 { win = min(win, max(min(pin, win), (room - pins * pin) / wins)); }
    if pins * pin + wins * win > room && pins + wins != 0 { win = max(4, room / (pins + wins)); pin = win; } // very full: shrink everything evenly
    let length = if d.fit != 0 { min(maxLength, fixed + pins * pin + wins * win) } else { target };
    if side { b.size.cy = length; } else { b.size.cx = length; }

    let mut total = [0i32; 3];
    for z in 0..3 {
        let n = zone[z].len();
        for (i, c) in zone[z].iter_mut().enumerate() {
            if c.len < 0 { c.len = if narrow(&c.it) { pin } else { win }; }
            total[z] += c.len + if i + 1 < n { after(c.it.kind) } else { 0 };
        }
    }
    let (end0, start2) = (first + total[0] + if total[0] != 0 { between } else { 0 }, length - last - total[2]);
    let start1 = max(end0, min((length - total[1]) / 2, start2 - (if total[2] != 0 { between } else { 0 }) - total[1]));
    let start = [first, start1, start2];
    let mut v: Vec<Item> = vec![];
    for (z, cells) in zone.into_iter().enumerate() {
        let mut x = start[z];
        for mut c in cells {
            c.it.rc = if side { rc(pad, x, across - pad, x + c.len) } else { rc(x, pad, x + c.len, across - pad) };
            x += c.len + after(c.it.kind);
            v.push(c.it);
        }
    }
    b.items = v;
    let most = b.items.len() as i32;
    for n in [&mut b.hot, &mut b.down, &mut b.over] { if *n >= most { *n = -1; } }
}

pub fn hitItem(b: &BarView, p: POINT) -> i32 {
    // The strip beside the buttons counts too, so the screen edge works.
    for (i, it) in b.items.iter().enumerate() {
        let r = &it.rc;
        if it.kind == Kind::Space || it.kind == Kind::Line { continue; }
        if if sideways(&b.d) { p.y >= r.top && p.y < r.bottom } else { p.x >= r.left && p.x < r.right } { return i as i32; }
    }
    // So does the space at both ends of a bar that fills its side of the screen: the corner belongs to the outermost button.
    if b.d.fit == 0 && b.d.length == 100 {
        let side = sideways(&b.d);
        let (at, length) = if side { (p.y, b.size.cy) } else { (p.x, b.size.cx) };
        let most = b.px(b.d.inset) + b.px(b.d.margin) + 1;
        for (i, it) in [(0, b.items.first()), (b.items.len() as i32 - 1, b.items.last())] {
            let Some(it) = it else { break };
            if it.kind == Kind::Space || it.kind == Kind::Line { continue; }
            let (from, to) = if side { (it.rc.top, it.rc.bottom) } else { (it.rc.left, it.rc.right) };
            if (i == 0 && from <= most && at >= 0 && at < from) || (i as usize + 1 == b.items.len() && to >= length - most && at >= to && at < length) { return i; }
        }
    }
    -1
}

// ---- drawing ---------------------------------------------------------------------
fn roundPath(p: &GraphicsPath, x: f32, y: f32, w: f32, h: f32, rad: f32) {
    let d = min(rad * 2.0, min(w, h));
    if d <= 0.5 { p.AddRectangle(RectF::new(x, y, w, h)); return; }
    p.AddArc(x, y, d, d, 180, 90);
    p.AddArc(x + w - d, y, d, d, 270, 90);
    p.AddArc(x + w - d, y + h - d, d, d, 0, 90);
    p.AddArc(x, y + h - d, d, d, 90, 90);
    p.CloseFigure();
}
// Round shapes are kept in white, so that one serves for every colour and strength. edge: only a line of that width along its inside
fn roundShape(g: &Graphics, r: &RectF, rad: f32, edge: f32, at: &mut POINT) -> Option<&'static Kept> {
    let (x, y) = (r.X.floor() as i32, r.Y.floor() as i32);
    let mut p = Print::new();
    put!(p; b'r' as u16, r.X - x as f32, r.Y - y as f32, r.Width, r.Height, rad, edge);
    kept(g, p.h, x, y, (r.X + r.Width).ceil() as i32 - x, (r.Y + r.Height).ceil() as i32 - y, at, |o| {
        let q = GraphicsPath::new();
        roundPath(&q, r.X + edge / 2.0, r.Y + edge / 2.0, r.Width - edge, r.Height - edge, rad);
        if edge > 0.0 { let pen = Pen::new(Color::rgb(255, 255, 255), edge); o.DrawPath(&pen, &q); }
        else { let b = SolidBrush::new(Color::rgb(255, 255, 255)); o.FillPath(&b, &q); }
    })
}
fn fillShape(g: &Graphics, r: &RectF, rad: f32, c: Color) {
    if r.Width <= 0.0 || r.Height <= 0.0 || c.GetA() == 0 { return; }
    let mut at = POINT::default();
    if let Some(k) = roundShape(g, r, rad, 0.0, &mut at) {
        let a = c.GetA() as u32;
        overKept(k, at, |to, from, n, _, _| for i in 0..n as usize { unsafe { tint(&mut *to.add(i), c, ((*from.add(i) >> 24) * a + 127) / 255); } });
        return;
    }
    let p = GraphicsPath::new();
    roundPath(&p, r.X, r.Y, r.Width, r.Height, rad);
    let br = SolidBrush::new(c);
    g.FillPath(&br, &p);
}
pub fn fillRound(g: &Graphics, r: &RECT, rad: f32, c: Color) {
    fillShape(g, &RectF::new(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32), rad, c);
}
fn fade(c: Color, f: f32) -> Color { Color::argb((c.GetA() as f32 * f + 0.5) as i32, c.GetR(), c.GetG(), c.GetB()) }

pub fn drawTrayIcon(g: &Graphics, t: &TrayIcon, x: i32, y: i32, size: i32) {
    if let Some(i) = &t.icon { g.DrawImageF(i, RectF::new(x as f32, y as f32, size as f32, size as f32)); }
    else { fillRound(g, &rc(x, y, x + size, y + size), size as f32 / 6.0, g_theme.v().dim); }
}

// The animations on buttons. They stay open while they are in use.
fn frameNow(name: &WString, t: f64) -> i32 {
    static OPEN: G<BTreeMap<WString, Option<Arc<Picture>>>> = G::new(BTreeMap::new());
    if !pictureMoves(name) { return 0; }
    let open = OPEN.get();
    if open.len() > 8 { open.clear(); }
    let p = open.entry(name.clone()).or_insert(None);
    if p.is_none() { *p = openPicture(name); }
    p.as_ref().map_or(0, |p| p.frameAt(t))
}
fn movingPicture(name: &WString, size: i32, t: f64) -> BitmapPtr {
    static FRAMES: G<BTreeMap<WString, BitmapPtr>> = G::new(BTreeMap::new());
    static BYTES: G<usize> = G::new(0);
    let (frame, most) = (frameNow(name, t), min(512, max(16, (size + 15) / 16 * 16)));
    let key = ws!("{}|{}", frame, most) + name;
    let (frames, bytes) = (FRAMES.get(), BYTES.get());
    if let Some(p) = frames.get(&key) { return p.clone(); }
    let p = firstFrame(name, most, frame);
    let need = p.as_ref().map_or(0, |p| p.GetWidth() as usize * p.GetHeight() as usize * 4);
    if *bytes + need > 12usize << 20 { frames.clear(); *bytes = 0; }
    *bytes += need;
    frames.insert(key, p.clone());
    p
}
fn picture(name: &WString, size: i32, t: f64) -> BitmapPtr { // size: how large it is needed; what is much larger would only cost memory and time
    static CACHE: G<BTreeMap<WString, BitmapPtr>> = G::new(BTreeMap::new());
    if name.empty() { return None; }
    if pictureMoves(name) { return movingPicture(name, size, t); }
    let mut most = 128;
    while most < size.wrapping_mul(2) && most < 2560 { most *= 2; }
    most = min(most, 2560);
    let file = ws!("{}|", most) + name;
    let cache = CACHE.get();
    if let Some(p) = cache.get(&file) { return p.clone(); }
    let mut out: BitmapPtr = None;
    if name[0] == b':' as u16 {
        out = firstFrame(name, min(most, 512), 0);
        if cache.len() > 20 { cache.clear(); }
        cache.insert(file, out.clone());
        return out;
    }
    let raw = Bitmap::fromFile(name); // copied, because this one keeps the file open
    let (w, h) = (raw.GetWidth(), raw.GetHeight());
    if raw.GetLastStatus() == Ok_ && w > 0 && h > 0 {
        let f = min(1.0f64, most as f64 / max(w, h) as f64);
        let made = Arc::new(Bitmap::new(max(1, (w as f64 * f) as i32), max(1, (h as f64 * f) as i32), PixelFormat32bppPARGB));
        let g = Graphics::fromImage(&made);
        g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
        g.DrawImage(&raw, 0, 0, made.GetWidth(), made.GetHeight());
        drop(g);
        out = Some(made);
    }
    if cache.len() > 20 { cache.clear(); }
    cache.insert(file, out.clone());
    out
}

// A picture as the background of a button
fn pictureOn(g: &Graphics, r: &RECT, round: f32, name: &WString, stretched: i32, strength: f32, t: f64) {
    static LAYERS: G<BTreeMap<(i32, i32), PictureLayer>> = G::new(BTreeMap::new()); // by size: buttons with and without a title
    static OF: G<WString> = G::new(WString::new());
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w < 1 || h < 1 { return; }
    let layers = LAYERS.get();
    if *OF.get() != *name || layers.len() > 6 { layers.clear(); OF.set(name.clone()); }
    let l = layers.entry((w, h)).or_default();
    l.most = 4usize << 20;
    let Some(px) = l.paint(name, &Lay { fit: if stretched != 0 { 4 } else { 0 }, at: 50, ..Lay::default() }, w, h, 96, false, t) else { return };
    let mut own = px[..w as usize * h as usize].to_vec();
    fadePixels(&mut own, (strength * 100.0 + 0.5) as i32);
    let b = Bitmap::over(w, h, w * 4, PixelFormat32bppPARGB, own.as_mut_ptr());
    let br = TextureBrush::new(&b, WrapModeClamp);
    br.TranslateTransform(r.left as f32, r.top as f32);
    let p = GraphicsPath::new();
    roundPath(&p, r.left as f32, r.top as f32, w as f32, h as f32, round);
    g.FillPath(&br, &p);
}

// Every picture gets a number of its own, because the address of one that is gone can come back.
fn iconNumber(icon: &Arc<Bitmap>) -> u32 {
    struct Named { is: Weak<Bitmap>, number: u32 }
    static KNOWN: L<HashMap<usize, Named>> = L::new(HashMap::new);
    static LAST: G<u32> = G::new(0);
    let (known, last) = (KNOWN.get(), LAST.get());
    let at = Arc::as_ptr(icon) as usize;
    if let Some(n) = known.get(&at) { if n.is.upgrade().is_some_and(|i| Arc::ptr_eq(&i, icon)) { return n.number; } }
    *last = last.wrapping_add(1);
    known.insert(at, Named { is: Arc::downgrade(icon), number: *last });
    if known.len() > 500 { known.retain(|_, n| n.is.strong_count() > 0); }
    *last
}
// How bright it is, 0 to 255; more than that: it has colours of its own and shows on anything
fn iconLight(icon: &Arc<Bitmap>) -> i32 {
    static KNOWN: L<HashMap<u32, i32>> = L::new(HashMap::new);
    let known = KNOWN.get();
    let id = iconNumber(icon);
    if let Some(v) = known.get(&id) { return *v; }
    if known.len() > 500 { known.clear(); }
    let (mut light, mut solid, mut colour) = (0f64, 0f64, 0f64);
    let (w, h) = (icon.GetWidth(), icon.GetHeight());
    for y in 0..16 { for x in 0..16 {
        let mut c = Color::default();
        icon.GetPixel((2 * x + 1) * w / 32, (2 * y + 1) * h / 32, &mut c);
        solid += c.GetA() as f64;
        light += c.GetA() as f64 * (c.GetR() as f64 * 0.30 + c.GetG() as f64 * 0.59 + c.GetB() as f64 * 0.11);
        colour += (c.GetA() * (max(max(c.GetR(), c.GetG()), c.GetB()) - min(min(c.GetR(), c.GetG()), c.GetB()))) as f64;
    } }
    let v = if solid < 1.0 || colour / solid > 60.0 { 256 } else { (light / solid) as i32 };
    known.insert(id, v);
    v
}
fn drawIconNow(g: &Graphics, icon: &Bitmap, at: &RectF, style: i32, tint: Color, alpha: f32) {
    if style == 0 && alpha >= 1.0 { g.DrawImageF(icon, *at); return; }
    let mut m = ColorMatrix { m: [[0.0; 5]; 5] };
    for i in 0..5 { m.m[i][i] = 1.0; }
    if style != 0 {
        let w = [0.3f32, 0.59, 0.11];
        for from in 0..3 {
            for to in 0..3 { m.m[from][to] = if style == 4 { 0.0 } else if style == 1 { w[from] } else { w[from] * 0.35 }; }
        }
        if style == 4 { m.m[4][0] = tint.GetR() as f32 / 255.0; m.m[4][1] = tint.GetG() as f32 / 255.0; m.m[4][2] = tint.GetB() as f32 / 255.0; } // only its shape
        if style == 2 { // one colour: mostly the tint, with a little of the icon's light and dark
            m.m[4][0] = tint.GetR() as f32 / 255.0 * 0.75;
            m.m[4][1] = tint.GetG() as f32 / 255.0 * 0.75;
            m.m[4][2] = tint.GetB() as f32 / 255.0 * 0.75;
        }
    }
    m.m[3][3] = alpha;
    let a = ImageAttributes::new();
    a.SetColorMatrix(&m);
    g.DrawImagePart(icon, *at, 0, 0, icon.GetWidth() as f32, icon.GetHeight() as f32, Some(&a));
}

fn drawIcon(g: &Graphics, icon: &Arc<Bitmap>, at: &RectF, style: i32, tint: Color, alpha: f32) {
    if at.X == at.X.floor() && at.Y == at.Y.floor() {
        let mut p = Print::new();
        put!(p; b'i' as u16, iconNumber(icon), at.Width, style, tint.GetValue(), alpha);
        let z = at.Width.ceil() as i32;
        if keptAt(g, p.h, at.X as i32, at.Y as i32, z, z, |o| drawIconNow(o, icon, at, style, tint, alpha)) { return; }
    }
    drawIconNow(g, icon, at, style, tint, alpha);
}

fn drawBadge(g: &Graphics, x: f32, y: f32, z: f32, text: &WString, b: &BarView) { // a round one with a number
    let dot = *text == "\u{2022}";
    let w = if dot { z * 0.6 } else { max(z, z * (0.45 + 0.35 * text.len() as f32)) };
    let r = rc((x + z - w) as i32, y as i32, (x + z) as i32, (y + if dot { z * 0.6 } else { z }) as i32);
    let c = b.theme.badge;
    fillRound(g, &r, z, c);
    if dot { return; }
    let pale = c.GetR() * 3 + c.GetG() * 6 + c.GetB() > 1700;
    let wide = rc(r.left - z as i32, r.top, r.right + z as i32, r.bottom);
    textAt(g, text, &wide, &b.d.font, z * 0.68, true, if pale { Color::rgb(0, 0, 0) } else { Color::rgb(255, 255, 255) }, 1, false);
}

// Our own drawings, so they do not depend on which icon fonts are installed.
pub fn drawPart(g: &Graphics, k: Kind, cx: f32, cy: f32, u: f32, c: Color) {
    let pen = Pen::new(c, 1.5 * u);
    pen.SetLineCap(LineCapRound, LineCapRound, DashCapRound);
    pen.SetLineJoin(LineJoinRound);
    let fill = SolidBrush::new(c);
    if k == Kind::Search {
        g.DrawEllipse(&pen, cx - 8.0 * u, cy - 8.0 * u, 12.0 * u, 12.0 * u);
        g.DrawLine(&pen, cx + 2.5 * u, cy + 2.5 * u, cx + 8.0 * u, cy + 8.0 * u);
    } else if k == Kind::TaskView {
        g.DrawRectangle(&pen, cx - 9.0 * u, cy - 8.0 * u, 12.0 * u, 12.0 * u);
        let p = [PointF::new(cx + 6.0 * u, cy - 4.0 * u), PointF::new(cx + 9.0 * u, cy - 4.0 * u), PointF::new(cx + 9.0 * u, cy + 8.0 * u), PointF::new(cx - 5.0 * u, cy + 8.0 * u)];
        g.DrawLines(&pen, &p);
    } else if k == Kind::Widgets {
        g.DrawRectangle(&pen, cx - 9.0 * u, cy - 8.0 * u, 7.0 * u, 16.0 * u);
        g.DrawRectangle(&pen, cx + 2.0 * u, cy - 8.0 * u, 7.0 * u, 6.0 * u);
        g.DrawRectangle(&pen, cx + 2.0 * u, cy + 2.0 * u, 7.0 * u, 6.0 * u);
    } else if k == Kind::Bell {
        let p = GraphicsPath::new();
        p.AddArc(cx - 5.0 * u, cy - 7.0 * u, 10.0 * u, 10.0 * u, 180, 180);
        p.AddLine(cx + 5.0 * u, cy + 1.0 * u, cx + 7.0 * u, cy + 4.0 * u);
        p.AddLine(cx - 7.0 * u, cy + 4.0 * u, cx - 5.0 * u, cy + 1.0 * u);
        p.CloseFigure();
        g.DrawPath(&pen, &p);
        g.DrawArc(&pen, cx - 2.0 * u, cy + 4.0 * u, 4.0 * u, 3.5 * u, 0, 180);
    } else if k == Kind::Tray {
        let p = [PointF::new(cx - 5.0 * u, cy + 2.5 * u), PointF::new(cx, cy - 2.5 * u), PointF::new(cx + 5.0 * u, cy + 2.5 * u)];
        g.DrawLines(&pen, &p);
    } else if k == Kind::Quick { // two sliders
        for n in 0..2 {
            let (y, kx) = (cy + (if n != 0 { 4.0 } else { -4.0 }) * u, cx + (if n != 0 { 3.5 } else { -3.5 }) * u);
            g.DrawLine(&pen, cx - 8.0 * u, y, cx + 8.0 * u, y);
            g.FillEllipse(&fill, kx - 3.0 * u, y - 3.0 * u, 6.0 * u, 6.0 * u);
        }
    }
}
pub fn drawMediaButton(g: &Graphics, button: i32, playing: bool, cx: f32, cy: f32, u: f32, c: Color) {
    let b = SolidBrush::new(c);
    let triangle = |x: f32, dir: f32| {
        let p = [PointF::new(x - 5.0 * u * dir, cy - 6.0 * u), PointF::new(x - 5.0 * u * dir, cy + 6.0 * u), PointF::new(x + 5.0 * u * dir, cy)];
        g.FillPolygon(&b, &p);
    };
    if button != 0 {
        triangle(cx - button as f32 * u, button as f32);
        g.FillRectangle(&b, cx + (button * 5) as f32 * u - u, cy - 6.0 * u, 2.0 * u, 12.0 * u);
    } else if playing {
        g.FillRectangle(&b, cx - 5.0 * u, cy - 6.0 * u, 3.0 * u, 12.0 * u);
        g.FillRectangle(&b, cx + 2.0 * u, cy - 6.0 * u, 3.0 * u, 12.0 * u);
    } else { triangle(cx + u, 1.0); }
}
fn drawLoad(g: &Graphics, b: &BarView, l: &LoadState, r: &RECT) {
    let d = &b.d;
    let (u, cx, cy) = (b.dpi as f32 / 96.0, (r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0);
    let (c, back) = (if d.loadColour != 0 { colourOf(d.loadColour) } else { b.theme.accent }, fade(b.theme.text, 0.16));
    let high = min(26.0 * u, (r.bottom - r.top) as f32 - 8.0 * u);
    if d.loadStyle == 1 {
        let v = [l.cpu, l.memory];
        for i in 0..2 {
            let (x, full) = (cx + (if i != 0 { 2.0 } else { -10.0 }) * u, high * v[i] as f32 / 100.0);
            let p = GraphicsPath::new();
            roundPath(&p, x, cy - high / 2.0, 8.0 * u, high, 2.0 * u);
            let (under, over) = (SolidBrush::new(back), SolidBrush::new(if i != 0 { fade(c, 0.6) } else { c }));
            g.FillPath(&under, &p);
            g.FillRectangle(&over, x, cy + high / 2.0 - full, 8.0 * u, full);
        }
    } else if d.loadStyle == 2 {
        let w = min(50.0 * u, (r.right - r.left) as f32 - 8.0 * u);
        let (x, base) = (cx - w / 2.0, cy + high / 2.0);
        let (under, over) = (SolidBrush::new(back), SolidBrush::new(fade(c, 0.35)));
        g.FillRectangle(&under, x, cy - high / 2.0, w, high);
        let mut p: Vec<PointF> = vec![];
        for i in 0..l.past.len() { p.push(PointF::new(x + w - (l.past.len() - 1 - i) as f32 * w / 29.0, base - max(1.0f32, high * l.past[i] as f32 / 100.0))); }
        if p.len() > 1 {
            let pen = Pen::new(c, max(1.0f32, 1.3 * u));
            g.DrawLines(&pen, &p);
            p.push(PointF::new(p[p.len() - 1].X, base));
            p.push(PointF::new(p[0].X, base));
            g.FillPolygon(&over, &p);
        }
        let m = high * l.memory as f32 / 100.0;
        let line = SolidBrush::new(fade(b.theme.text, 0.7)); // memory: a level line
        g.FillRectangle(&line, x, base - m, w, max(1.0f32, u));
    } else {
        let mut z = textSize(b, d.fontSize);
        let more = if sideways(d) { b.px(8) } else { 0 };
        if more != 0 { z = min(z, z * (r.right - r.left - 2) as f32 / max(1.0f32, measure("RAM 88%", &d.font, z, d.bold != 0).Width)); }
        let h = z * 1.33;
        let two = (r.bottom - r.top) as f32 >= 2.0 * h;
        let mut q = rc(r.left - more, (if two { cy - h } else { cy - h / 2.0 }) as i32, r.right + more, (if two { cy } else { cy + h / 2.0 }) as i32);
        textAt(g, &ws!("CPU {}%", l.cpu), &q, &d.font, z, d.bold != 0, b.theme.text, 1, false);
        q.top += h as i32;
        q.bottom += h as i32;
        if two { textAt(g, &ws!("RAM {}%", l.memory), &q, &d.font, z, d.bold != 0, b.theme.text, 1, false); }
    }
}
fn ease(x: f32) -> f32 { x * x * (3.0 - 2.0 * x) } // slow at both ends
fn arriving(mut x: f32) -> f32 { x = 1.0 - x; 1.0 - x * x * x } // fast, then slower
// alive: from 0 to 1, as far as the mouse has brought it to life
pub fn drawStart(g: &Graphics, d: &Design, cx: f32, cy: f32, u: f32, c: Color, mut alive: f32, now: f64) {
    let z = d.startSize as f32 * u;
    let h = z / 2.0;
    alive = if d.startMove != 0 { ease(alive) } else { 0.0 };
    let b = SolidBrush::new(c);
    let st = g.Save();
    if alive > 0.0 && (d.startStyle == 0 || d.startStyle == 2 || d.startStyle == 5) {
        g.TranslateTransform(cx, cy);
        g.RotateTransform(if d.startStyle == 5 { -10.0 * alive } else { 90.0 * alive });
        g.TranslateTransform(-cx, -cy);
    }
    let own = if d.startStyle == 5 { picture(&d.startImage, z as i32, now) } else { None };
    if let Some(own) = own {
        let f = z / max(own.GetWidth(), own.GetHeight()) as f32;
        let (w, t) = (own.GetWidth() as f32 * f, own.GetHeight() as f32 * f);
        g.DrawImageF(&own, RectF::new(cx - w / 2.0, cy - t / 2.0, w, t));
    } else if d.startStyle == 1 {
        let p = Pen::new(c, max(1.5f32, z / 8.0));
        let in_ = z / 5.0 * (1.0 + 0.5 * alive);
        g.DrawEllipse(&p, cx - h + z / 16.0, cy - h + z / 16.0, z - z / 8.0, z - z / 8.0);
        g.FillEllipse(&b, cx - in_, cy - in_, in_ * 2.0, in_ * 2.0);
    } else if d.startStyle == 2 {
        let r = z / 4.2;
        for k in 0..9 { g.FillEllipse(&b, cx - h + (k % 3) as f32 * (z - r) / 2.0, cy - h + (k / 3) as f32 * (z - r) / 2.0, r, r); }
    } else if d.startStyle == 3 {
        let t = max(1.5f32, z / 9.0);
        for k in -1..=1 {
            let p = GraphicsPath::new();
            let w = z * if k != 0 { 1.0 - 0.3 * alive } else { 1.0 };
            roundPath(&p, if k < 0 { cx + h - w } else { cx - h }, cy + k as f32 * z * 0.33 - t / 2.0, w, t, t / 2.0);
            g.FillPath(&b, &p);
        }
    } else {
        let gap = z * (0.075 + 0.16 * alive * (1.0 - alive) * 4.0 * 0.5);
        let s = h - gap / 2.0;
        for k in 0..4 { g.FillRectangle(&b, cx + if k & 1 != 0 { gap / 2.0 } else { -h }, cy + if k & 2 != 0 { gap / 2.0 } else { -h }, s, s); }
    }
    g.Restore(st);
}

pub fn layOf(b: &BarView) -> Lay {
    let d = &b.d;
    let mut l = Lay { fit: d.imageFit, at: d.imageAt, real: b.realLength, middle: !d.centre.empty(), ..Lay::default() };
    l.drift = d.imageDrift as f32 * (b.dpi as f32 / 96.0) * 100.0 / max(1, d.imageSpeed) as f32;
    l.blur = d.imageBlur;
    l.dark = d.imageDark;
    l.tint = if d.imageTint == 1 { 0xFFFFFFFF } else if d.imageTint != 0 { b.theme.accent.GetValue() | 0xFF000000 } else { 0 };
    l
}
pub fn layOfDrawing(b: &BarView) -> Lay { Lay { fit: if b.d.drawingFit != 0 { 4 } else { 3 }, at: b.d.drawingAt, real: b.realLength, middle: !b.d.centre.empty(), ..Lay::default() } }
fn fillPicture(g: &Graphics, p: &GraphicsPath, name: &WString, lay: &Lay, opacity: i32, b: &BarView, z: SIZE) {
    static KEPT: G<[PictureLayer; 4]> = G::new([const { PictureLayer::new() }; 4]); // for a bar that is changing its length, and for the designer's small pictures
    static TURN: G<usize> = G::new(0);
    TURN.set((TURN.v() + 1) % 4);
    let Some(px) = KEPT.get()[TURN.v()].paint(name, lay, z.cx, z.cy, b.dpi as i32, b.side(), 0.0) else { return };
    let mut own = px[..z.cx as usize * z.cy as usize].to_vec();
    fadePixels(&mut own, opacity);
    let picture_ = Bitmap::over(z.cx, z.cy, z.cx * 4, PixelFormat32bppPARGB, own.as_mut_ptr());
    let br = TextureBrush::new(&picture_, WrapModeClamp);
    g.FillPath(&br, p);
}
/// What the outline leaves for the inside of a bar of this size. A bar that touches the edge of the screen has none
/// there: a line along the edge looks as if the bar did not reach it.
pub fn insideOutline(b: &BarView, w: i32, h: i32) -> RECT {
    let line = b.px(b.d.border);
    let mut r = rc(line, line, w - line, h - line);
    if b.d.away == 0 { match b.d.edge { 0 => r.bottom = h, 1 => r.top = 0, 2 => r.left = 0, _ => r.right = w } }
    r
}
pub fn drawBack(g: &Graphics, b: &BarView, z: SIZE, pictures: bool) {
    let d = &b.d;
    let t = &b.theme;
    let (W, H, line, inner) = (z.cx as f32, z.cy as f32, b.px(d.border) as f32, insideOutline(b, z.cx, z.cy));
    let half = line / 2.0;
    let alpha = max(d.opacity as f32 / 100.0, 0.004f32); // never quite nothing, or clicks would fall through
    // The corners at the edge of the screen are the easiest to hit, so clicks don't fall through there either.
    if d.corner != 0 && d.away == 0 && !blurs(d) { g.FillRectangle(&SolidBrush::new(Color::argb(1, 0, 0, 0)), 0, 0, z.cx, z.cy); }
    let p = GraphicsPath::new();
    roundPath(&p, inner.left as f32 - half, inner.top as f32 - half, (inner.right - inner.left) as f32 + line, (inner.bottom - inner.top) as f32 + line, max(0.0f32, b.px(d.corner) as f32 - half));
    if d.gradient != 0 {
        let br = LinearGradientBrush::new(PointF::new(-1, -1), if d.gradient == 1 { PointF::new(W + 1.0, -1) } else { PointF::new(-1, H + 1.0) }, fade(t.bg, alpha), fade(t.bg2, alpha));
        g.FillPath(&br, &p);
    } else {
        let br = SolidBrush::new(fade(t.bg, alpha));
        g.FillPath(&br, &p);
    }
    if isKept(&d.image) {
        if pictures { fillPicture(g, &p, &d.image, &layOf(b), d.imageOpacity, b, z); }
    } else if let Some(img) = picture(&d.image, 2560, 0.0) { // a setting from before 0.13
        let mut m = ColorMatrix { m: [[0.0; 5]; 5] };
        for i in 0..5 { m.m[i][i] = 1.0; }
        m.m[3][3] = d.imageOpacity as f32 / 100.0;
        let a = ImageAttributes::new();
        a.SetColorMatrix(&m);
        a.SetWrapMode(WrapModeTile);
        let (w, h) = (img.GetWidth() as f32, img.GetHeight() as f32);
        let br = TextureBrush::withAttributes(&img, RectF::new(0, 0, w, h), Some(&a));
        unsafe { GdipSetTextureWrapMode(br.raw(), WrapModeTile); }
        if d.imageFit != 1 {
            let f = max(W / w, H / h);
            br.TranslateTransform((W - w * f) / 2.0, (H - h * f) / 2.0);
            br.ScaleTransform(f, f);
        }
        g.FillPath(&br, &p);
    }
    if pictures && isKept(&d.drawing) { fillPicture(g, &p, &d.drawing, &layOfDrawing(b), d.drawingOpacity, b, z); }
    if d.border != 0 {
        let pen = Pen::new(t.border, line);
        g.DrawPath(&pen, &p);
    } else if d.hairline != 0 && d.corner == 0 && d.opacity != 0 {
        let br = SolidBrush::new(Color::argb(40, 128, 128, 128));
        if d.edge == 0 { g.FillRectangle(&br, 0.0f32, 0.0f32, W, 1.0f32); }
        if d.edge == 1 { g.FillRectangle(&br, 0.0f32, H - 1.0, W, 1.0f32); }
        if d.edge == 2 { g.FillRectangle(&br, W - 1.0, 0.0f32, 1.0f32, H); }
        if d.edge == 3 { g.FillRectangle(&br, 0.0f32, 0.0f32, 1.0f32, H); }
    }
}

// A strip along the screen side or the desktop side of a button.
fn strip(d: &Design, r: &RECT, thick: f32, len: f32, from: f32) -> RectF { // from: its start, along the bar
    let far_ = (d.edge == 0 || d.edge == 3) == (d.markSide == 0); // at the bottom or right of the button
    if d.edge < 2 { return RectF::new(from, if far_ { r.bottom as f32 - thick } else { r.top as f32 }, len, thick); }
    RectF::new(if far_ { r.right as f32 - thick } else { r.left as f32 }, from, thick, len)
}
fn fillStrip(g: &Graphics, r: &RectF, c: Color) {
    fillShape(g, r, min(r.Width, r.Height) / 2.0, c);
}


// ---- one button ------------------------------------------------------------------
fn between(a: Color, b: Color, k: f32) -> Color {
    let m = |x: i32, y: i32| (x as f32 + (y - x) as f32 * k + 0.5) as i32; // argb takes the low byte, as BYTE does
    Color::argb(m(a.GetA(), b.GetA()), m(a.GetR(), b.GetR()), m(a.GetG(), b.GetG()), m(a.GetB(), b.GetB()))
}
fn hops(t: f64, each: f64) -> f32 { (3.14159265 * t / each).sin().abs() as f32 }

// A round light in a button: soft for the mouse, with an edge for a click.
fn fillLight(g: &Graphics, r: &RECT, round: f32, x: f32, y: f32, radius: f32, c: Color, flat: f32, edge: f32) {
    if radius < 1.0 || c.GetA() == 0 { return; }
    let all = RectF::new(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let mut at = POINT::default();
    if let Some(k) = roundShape(g, &all, round, edge, &mut at) {
        let (px, py, most, by, a) = (x - r.left as f32, y - r.top as f32, radius * radius, 1.0 / (radius * (1.0 - min(flat, 0.99f32))), c.GetA() as f32 / 255.0);
        overKept(k, at, |to, from, n, fx, fy| {
            let dy = fy as f32 + 0.5 - py;
            for i in 0..n { unsafe {
                let from = *from.add(i as usize);
                if from == 0 { continue; }
                let dx = (fx + i) as f32 + 0.5 - px;
                let d2 = dx * dx + dy * dy;
                if d2 < most { tint(&mut *to.add(i as usize), c, ((from >> 24) as f32 * a * min(1.0f32, (radius - d2.sqrt()) * by) + 0.5) as u32); }
            } }
        });
        return;
    }
    let (round_, p) = (GraphicsPath::new(), GraphicsPath::new());
    round_.AddEllipse(x - radius, y - radius, radius * 2.0, radius * 2.0);
    let b = PathGradientBrush::new(&round_);
    b.SetCenterColor(c);
    let out = [fade(c, 0.0)];
    let mut n = 1;
    b.SetSurroundColors(&out, &mut n);
    if flat > 0.0 { b.SetFocusScales(flat, flat); }
    if edge > 0.0 {
        roundPath(&p, r.left as f32 + edge / 2.0, r.top as f32 + edge / 2.0, (r.right - r.left) as f32 - edge, (r.bottom - r.top) as f32 - edge, round);
        let pen = Pen::fromBrush(&b, edge);
        g.DrawPath(&pen, &p);
    } else {
        roundPath(&p, r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32, round);
        g.FillPath(&b, &p);
    }
}
// A light that runs round a button; where: from 0 to 1.
fn lightRound(g: &Graphics, r: &RECT, round: f32, where_: f32, c: Color, thick: f32) {
    let p = GraphicsPath::new();
    roundPath(&p, r.left as f32 + thick / 2.0, r.top as f32 + thick / 2.0, (r.right - r.left) as f32 - thick, (r.bottom - r.top) as f32 - thick, round);
    unsafe { GdipFlattenPath(p.p, std::ptr::null_mut(), 0.2); }
    let n = p.GetPointCount();
    if n < 3 { return; }
    let n = n as usize;
    let mut v = vec![PointF::default(); n];
    p.GetPathPoints(&mut v);
    v.push(v[0]);
    let (mut all, mut at) = (0f32, 0f32);
    for i in 0..n { all += (v[i + 1].X - v[i].X).hypot(v[i + 1].Y - v[i].Y); }
    for i in 0..n {
        let len = (v[i + 1].X - v[i].X).hypot(v[i + 1].Y - v[i].Y);
        let parts = max(1, (len / (3.0 * thick)) as i32);
        for k in 0..parts {
            let (a, e) = (k as f32 / parts as f32, (k + 1) as f32 / parts as f32);
            let mut behind = where_ - (at + len * (a + e) / 2.0) / all;
            behind -= behind.floor();
            let light = max(0.0f32, 1.0 - behind / 0.45);
            if light <= 0.0 { continue; }
            let pen = Pen::new(fade(c, light * light), thick);
            pen.SetLineCap(LineCapRound, LineCapRound, DashCapRound);
            g.DrawLine(&pen, v[i].X + (v[i + 1].X - v[i].X) * a, v[i].Y + (v[i + 1].Y - v[i].Y) * a, v[i].X + (v[i + 1].X - v[i].X) * e, v[i].Y + (v[i + 1].Y - v[i].Y) * e);
        }
        at += len;
    }
}

pub fn contentOf(b: &BarView, s: &Scene, it: &Item, k: &ItemLook) -> u64 {
    let mut p = Print::new();
    put!(p; it.kind as i32, it.id, it.all.len(), numberOf(&k.icon), numberOf(&k.badge), k.count, k.active, k.flash, k.minimized, k.progress, k.progressState);
    if b.d.labels != 0 { put!(p; k.title); }
    let q = &s.quick;
    if it.kind == Kind::Quick { put!(p; q.net as i32, q.known, q.internet, q.muted, q.charging, q.bars, q.volume, q.battery); }
    if it.kind == Kind::Bell { put!(p; s.fresh); }
    if it.kind == Kind::Clock { put!(p; clockText(&b.d, &s.now)); }
    if it.kind == Kind::Music { put!(p; s.media.id, s.media.playing, s.media.previous, s.media.next, s.media.toggle); }
    if it.kind == Kind::Load { put!(p; s.load.cpu, s.load.memory, s.load.past.len()); for v in &s.load.past { put!(p; *v); } }
    if ownIndex(it.kind) >= 0 { put!(p; ownText(b.d.txt(ownPart(ownIndex(it.kind)).text), s, false)); }
    p.h
}
// The same for how it is drawn at this moment, and which part of the bar that takes.
pub fn pictureOf(b: &BarView, a: &Act, n: i32, lo: &mut i32, hi: &mut i32) -> u64 {
    let mut p = Print::new();
    fn part(p: &mut Print, v: f32, steps: f32) { put!(*p; lround((v * steps) as f64)); }
    put!(p; a.content, a.gone, lround((a.at + a.push) as f64), lround(a.len as f64), a.item.rc.top, a.item.rc.left * b.side() as i32);
    for v in [a.in_, a.press, a.on, a.roll] { part(&mut p, v, 255.0); }
    part(&mut p, a.glow, 100.0); // the last bit of a fade is too faint to see
    part(&mut p, a.size, 400.0);
    part(&mut p, a.busy as f32, 1000.0);
    part(&mut p, a.tap as f32, 1000.0);
    if a.look.flash && b.d.attention != 0 && a.wants < 12.0 { part(&mut p, a.wants as f32, 1000.0); }
    if a.look.progressState & 1 != 0 { put!(p; b.now); }
    if b.clicks.n != 0 { part(&mut p, clickHop(b, a), 1.0); }
    if a.item.kind == Kind::Desktop { put!(p; n == b.hot); }
    if a.item.kind == Kind::Start && b.d.startStyle == 5 { put!(p; frameNow(&b.d.startImage, b.now)); }
    if (a.item.kind == Kind::Pin || a.item.kind == Kind::Window) && !b.d.buttonPicture.empty() && (b.d.buttonPictureOn != 0 || a.on > 0.0) { put!(p; frameNow(&b.d.buttonPicture, b.now)); }
    if ownIndex(a.item.kind) >= 0 { put!(p; frameNow(b.d.txt(ownPart(ownIndex(a.item.kind)).picture), b.now)); }
    put!(p; n == b.down && b.carriedOver >= 0);
    if n > 0 && n < b.items.len() as i32 && b.d.plates != 0 { put!(p; b.items[n as usize - 1].kind == Kind::Icon); }
    let far_ = (a.at + a.len / 2.0 - b.mouse).abs() - a.len / 2.0;
    if b.d.hoverStyle == 5 && b.near_ > 0.0 && far_ < b.px(90) as f32 { part(&mut p, b.near_, 255.0); part(&mut p, b.mouse, 1.0); part(&mut p, b.mouseAcross, 1.0); }
    let more = b.px(24) + (b.px(b.d.icon) as f32 * (max(a.size, 1.0f32) - 1.0 + if b.d.hoverStyle == 1 { b.d.grow as f32 / 100.0 } else { 0.0 })) as i32 + if a.item.kind == Kind::Icon { b.px(b.d.trayButton) / 2 } else { 0 };
    *lo = (a.at + a.push).floor() as i32 - more;
    *hi = (a.at + a.push + a.len * max(1.0f32, a.size)).ceil() as i32 + more;
    p.h
}

// Text on the bar. Over something that moves it gets a soft edge in the colour of the bar, so that it stays readable.
fn edgeOf(b: &BarView) -> i32 { // 0 none, 1 soft, 2 strong: a picture can have any colour right behind a letter
    let d = &b.d;
    if d.textEdge == 2 { 0 } else if !d.image.empty() || !d.buttonPicture.empty() || !d.drawing.empty() || d.textEdge == 1 { 2 } else if d.show != 0 { 1 } else { 0 }
}
fn edgeColour(c: Color) -> Color { if c.GetR() * 3 + c.GetG() * 6 + c.GetB() > 1280 { Color::rgb(0, 0, 0) } else { Color::rgb(255, 255, 255) } } // the opposite of the letters
fn fillMark(g: &Graphics, b: &BarView, r: &RectF, c: Color) { // a line at a button, also with that edge
    let o = max(1.0f32, b.dpi as f32 / 96.0);
    if edgeOf(b) == 2 { fillStrip(g, &RectF::new(r.X - o, r.Y - o, r.Width + 2.0 * o, r.Height + 2.0 * o), fade(edgeColour(b.theme.text), 0.4 * c.GetA() as f32 / 255.0)); }
    fillStrip(g, r, c);
}
fn writeNow(g: &Graphics, b: &BarView, t: &WString, r: &RECT, font: &WString, px: f32, bold: bool, c: Color, align: i32) {
    let kind = if c.GetA() != 0 { edgeOf(b) } else { 0 };
    if kind != 0 {
        let o = max(1, lround((b.dpi as f32 / 96.0) as f64));
        let behind = if kind == 1 { b.theme.bg } else { edgeColour(c) };
        let ring = |far_: i32, much: f32, sides: bool| {
            let edge = fade(Color::rgb(behind.GetR(), behind.GetG(), behind.GetB()), much * c.GetA() as f32 / 255.0);
            for i in 0..if sides { 8 } else { 4 } {
                let x = if i < 4 { if i & 1 != 0 { far_ } else { -far_ } } else if i == 4 { far_ } else if i == 5 { -far_ } else { 0 };
                let y = if i < 4 { if i & 2 != 0 { far_ } else { -far_ } } else if i == 6 { far_ } else if i == 7 { -far_ } else { 0 };
                textAt(g, t, &rc(r.left + x, r.top + y, r.right + x, r.bottom + y), font, px, bold, edge, align, false);
            }
        };
        if kind == 2 { ring(2 * o, 0.08, true); }
        ring(o, if kind == 2 { 0.32 } else { 0.4 }, kind == 2);
    }
    textAt(g, t, r, font, px, bold, c, align, false);
}
fn write(g: &Graphics, b: &BarView, t: &WString, r: &RECT, font: &WString, px: f32, bold: bool, c: Color, align: i32) {
    if r.right <= r.left || t.empty() { return; }
    let mut p = Print::new();
    put!(p; b't' as u16, *t, *font, px, bold, c.GetValue(), align, r.right - r.left, r.bottom - r.top, edgeOf(b));
    if edgeOf(b) != 0 { put!(p; b.dpi, b.theme.bg.GetValue()); }
    let more = max(4, b.px(4)); // for the soft edge, and letters that lean over
    if keptAt(g, p.h, r.left - more, r.top - more, r.right - r.left + 2 * more, r.bottom - r.top + 2 * more, |o| writeNow(o, b, t, r, font, px, bold, c, align)) { return; }
    writeNow(g, b, t, r, font, px, bold, c, align);
}
// Text on its way in or out: the same letters at every strength, so that they are drawn only once
fn writeFading(g: &Graphics, b: &BarView, t: &WString, r: &RECT, font: &WString, px: f32, bold: bool, c: Color, light: f32) {
    if r.right <= r.left || t.empty() || light <= 0.0 { return; }
    let mut p = Print::new();
    put!(p; b'f' as u16, *t, *font, px, bold, c.GetValue(), r.right - r.left, r.bottom - r.top, edgeOf(b));
    if edgeOf(b) != 0 { put!(p; b.dpi, b.theme.bg.GetValue()); }
    let more = max(4, b.px(4));
    let mut at = POINT::default();
    let k = kept(g, p.h, r.left - more, r.top - more, r.right - r.left + 2 * more, r.bottom - r.top + 2 * more, &mut at, |o| writeNow(o, b, t, r, font, px, bold, c, 0));
    let Some(k) = k else { writeNow(g, b, t, r, font, px, bold, fade(c, light), 0); return };
    static LINE: G<Vec<u32>> = G::new(Vec::new());
    let line = LINE.get();
    let much = (min(light, 1.0f32) * 256.0 + 0.5) as u32;
    overKept(k, at, |to, from, n, _, _| unsafe {
        line.resize(max(line.len(), n as usize), 0);
        let l = line.as_mut_ptr();
        for i in 0..n as usize { let from = *from.add(i); *l.add(i) = ((from & 0xFF00FF).wrapping_mul(much) >> 8 & 0xFF00FF) | ((from >> 8 & 0xFF00FF).wrapping_mul(much) & 0xFF00FF00); }
        blendOver(to, to, l, n);
    });
}
fn symbol(g: &Graphics, b: &BarView, k: Kind, cx: f32, cy: f32, u: f32) { // one of our own drawings, with the same edge
    let c = b.theme.text;
    if edgeOf(b) == 2 {
        let dark = c.GetR() * 3 + c.GetG() * 6 + c.GetB() > 1280;
        let o = b.dpi as f32 / 96.0;
        let edge = if dark { Color::argb(110, 0, 0, 0) } else { Color::argb(110, 255, 255, 255) };
        for i in 0..4 { drawPart(g, k, cx + if i & 1 != 0 { o } else { -o }, cy + if i & 2 != 0 { o } else { -o }, u, edge); }
    }
    drawPart(g, k, cx, cy, u, c);
}
fn drawClock(g: &Graphics, b: &BarView, a: &Act, r: &RECT, cy: f32) {
    let d = &b.d;
    let side = b.side();
    let c = if d.clockColour != 0 { colourOf(d.clockColour) } else { b.theme.text };
    let (v, old) = (lines(&a.text), lines(&a.was));
    let bold = d.clockBold != 0;
    let mut z = textSize(b, d.clockSize);
    let (mut h, k) = (z * 1.33, arriving(a.roll));
    let avail = (if side { r.right - r.left - 2 } else { r.bottom - r.top }) as f32;
    if !side && h * v.len() as f32 > avail { z *= avail / (h * v.len() as f32); } // too low for two lines: smaller text
    h = z * 1.33;
    let (mut y, mut lz) = (cy - h * v.len() as f32 / 2.0, z);
    if side { for l in &v { lz = min(lz, z * avail / max(1.0f32, measureOf(&steady(l.clone()), &d.font, z, bold).Width)); } }
    let (align, room) = (if side { 1 } else if d.clockAlign == 0 { 2 } else if d.clockAlign == 1 { 1 } else { 0 }, b.px(8));
    for i in 0..v.len() {
        let l = &v[i];
        let q = if side { rc(r.left - room, y as i32, r.right + room, (y + h) as i32) } else { rc(r.left + room, y as i32, r.right - room, (y + h) as i32) };
        if a.roll >= 1.0 || old.len() != v.len() || old[i].len() != l.len() || old[i] == *l { write(g, b, l, &q, &d.font, lz, bold, c, align); y += h; continue; }
        // Only the digits that change move: the old ones up and out, the new ones in from below.
        let (mut p, mut e) = (0, l.len());
        while p < l.len() && l[p] == old[i][p] { p += 1; }
        while e > p && l[e - 1] == old[i][e - 1] { e -= 1; }
        let wide = |n: usize| measureOf(&l.substrn(0, n), &d.font, lz, bold).Width;
        let whole = wide(l.len());
        let x = if align == 2 { q.right as f32 - whole } else if align == 1 { ((q.left + q.right) as f32 - whole) / 2.0 } else { q.left as f32 };
        let piece = |t: &WString, at: f32, down: f32, light: f32| {
            let (left, top) = (lround((x + at) as f64), lround((y + down) as f64));
            writeFading(g, b, t, &rc(left, top, left + whole as i32 + room, top + h as i32), &d.font, lz, bold, c, light);
        };
        piece(&l.substrn(0, p), 0.0, 0.0, 1.0);
        piece(&old[i].substrn(p, e - p), wide(p), -h * 0.55 * k, 1.0 - k);
        piece(&l.substrn(p, e - p), wide(p), h * 0.55 * (1.0 - k), k);
        piece(&l.substr(e), wide(e), 0.0, 1.0);
        y += h;
    }
}

fn drawOne(g: &Graphics, b: &BarView, s: &Scene, a: &Act, n: i32) {
    let d = &b.d;
    let t = &b.theme;
    let it = &a.item;
    let k = &a.look;
    let u = b.dpi as f32 / 96.0;
    let (round, glow) = (d.buttonCorner as f32 * u, if d.hoverStyle == 3 { 0.0 } else { ease(a.glow) });
    let (side, app, win) = (b.side(), it.kind == Kind::Pin || it.kind == Kind::Window, it.kind == Kind::Window);
    let (mut plain, carried) = (it.kind == Kind::Space || it.kind == Kind::Line || it.kind == Kind::Desktop, n == b.down && b.carriedOver >= 0);
    if a.in_ <= 0.0 { return; }

    let mut r = it.rc;
    let lo = lround((a.at + a.push) as f64);
    let hi = lo + lround((a.len + if d.fit != 0 { (a.size - 1.0) * a.toLen } else { 0.0 }) as f64);
    if side { r.top = lo; r.bottom = hi; } else { r.left = lo; r.right = hi; }
    let r = r;
    let (mut cx, mut cy) = ((r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0);
    let edge = (d.edge & 3) as usize;
    let (dx, dy) = ([0.0f32, 0.0, 1.0, -1.0][edge], [-1.0f32, 1.0, 0.0, 0.0][edge]); // from the screen edge towards the desktop
    let (across, whole) = ((if side { r.right - r.left } else { r.bottom - r.top }) as f32, (if side { r.bottom - r.top } else { r.right - r.left }) as f32);

    // Coming and going: all of the button
    let (mut A, mut S, mut rise) = (1f32, 1f32, 0f32);
    if a.in_ < 1.0 {
        let e = arriving(a.in_);
        A = if d.arrive == 3 { min(1.0f32, a.in_ * 2.5) } else { e };
        if d.arrive == 0 { S = 0.35 + 0.65 * e; }
        if d.arrive == 1 { rise = -(1.0 - e) * across * 0.8; }
        if d.arrive == 3 { let x = a.in_ - 1.0; S = if a.gone { e } else { 1.0 + 2.7 * x * x * x + 1.7 * x * x }; } // past its size and back
    }
    let A = A;
    let light = |c: Color, f: f32| fade(c, f * A);
    let st = g.Save();
    if S != 1.0 || rise != 0.0 {
        g.TranslateTransform(cx + dx * rise, cy + dy * rise);
        g.ScaleTransform(max(S, 0.01f32), max(S, 0.01f32));
        g.TranslateTransform(-cx, -cy);
    }

    let own = ownIndex(it.kind);
    if own >= 0 { plain = d.txt(ownPart(own).open).empty(); } // only text: nothing to press
    let boxy = app && boxed(d, it);
    if boxy {
        let used = if win { ease(a.on) } else { 0.0 };
        let mut p = Print::new();
        put!(p; b'b' as u16, A, used, numberOf(&k.icon), r.right - r.left, r.bottom - r.top, b.dpi, d.edge, d.buttonCorner, t.text.GetValue(), t.accent.GetValue());
        for v in [d.appBox, d.boxFor, d.boxShape, d.boxFill, d.boxLine, d.boxSpace, d.boxFrom, d.boxColour, d.boxLineColour, d.boxUsed, d.boxShadow] { put!(p; v); }
        if !keptAt(g, p.h, r.left, r.top, r.right - r.left, r.bottom - r.top, |o| drawBox(o, b, k, &r, used, A)) { drawBox(g, b, k, &r, used, A); }
    }
    let fillButton = |c: Color| if boxy { fillBox(g, b, &r, c) } else { fillRound(g, &r, round, c) };
    if (d.plates != 0 && !plain && !boxy) || (own >= 0 && d.ownPlates != 0) {
        // Tray icons share one plate, so they read as a group.
        let mut q = r;
        if it.kind == Kind::Icon {
            let by = b.px(d.trayButton) / 2 * (n > 0 && n < b.items.len() as i32 && b.items[n as usize - 1].kind == Kind::Icon) as i32;
            if side { q.top -= by; } else { q.left -= by; }
        }
        let base = if d.opacity < 40 { 0.86 } else { 0.5 };
        fillRound(g, &q, round, if d.opacity < 40 { light(t.bg, base) } else { light(t.active, base) });
    }
    let shown = if app && !d.buttonPicture.empty() { if d.buttonPictureOn == 2 || (d.buttonPictureOn == 1 && win) { 1.0 } else { ease(a.on) } } else { 0.0 };
    if shown > 0.0 { pictureOn(g, &r, round, &d.buttonPicture, d.buttonPictureFit, shown * A, b.now); }
    let mut up = 0f32; // how far the icon is from its place, towards the desktop
    let hop = min(b.px(d.icon) as f32 * 0.55, max(0.0f32, ((if side { b.size.cx } else { b.size.cy }) - b.px(d.icon)) as f32 / 2.0) + headroom(b) as f32);
    if k.flash {
        let mut beat = 1f32;
        if a.wants >= 0.0 && a.wants < 12.0 && d.attention == 1 { beat = 0.62 + 0.38 * (a.wants * 5.4).cos() as f32; }
        let turn = max(a.wants, 0.0f64) % 2.0;
        if a.wants < 12.0 && d.attention == 2 && turn < 0.84 { up += hop * hops(turn, 0.42) * if turn < 0.42 { 1.0 } else { 0.5 }; }
        if a.wants < 12.0 && d.attention == 3 && turn < 0.9 { *(if side { &mut cy } else { &mut cx }) += 4.0 * u * ((turn * 42.0).sin() * (-turn * 4.0).exp()) as f32; }
        fillButton(light(t.flash, beat));
    }
    let on = if d.activeFill != 0 && !k.flash && (d.buttonPicture.empty() || d.buttonPictureOn != 0) { a.on } else { 0.0 };
    if on > 0.0 && !boxy { fillRound(g, &r, round, light(t.active, on)); } // a box shows that itself
    if d.hoverStyle == 5 && !plain && b.near_ > 0.0 { // the light also shines on the edges of the buttons beside
        let (x, y, R) = (if side { b.mouseAcross } else { b.mouse }, if side { b.mouse } else { b.mouseAcross }, 86.0 * u);
        if glow > 0.0 { fillLight(g, &r, round, x, y, R, light(between(t.hover, Color::argb(255, t.hover.GetR(), t.hover.GetG(), t.hover.GetB()), 0.2), glow * b.near_), 0.0, 0.0); }
        fillLight(g, &r, round, x, y, R, light(Color::argb(200, t.text.GetR(), t.text.GetG(), t.text.GetB()), b.near_ * 0.75), 0.0, max(1.0f32, u));
    } else if glow > 0.0 && !plain && d.hoverStyle != 1 && d.hoverStyle != 4 { fillButton(light(t.hover, glow)); }
    if a.tap >= 0.0 && d.press == 1 && !plain {
        let x = a.tap as f32 / 0.5;
        let R = arriving(x) * ((r.right - r.left) as f32).hypot(across);
        fillLight(g, &r, round, a.tapAt.x as f32, a.tapAt.y as f32, R, light(Color::argb(70, t.text.GetR(), t.text.GetG(), t.text.GetB()), 1.0 - x), 0.86, 0.0);
    }
    if a.busy >= 0.0 {
        if d.starting == 0 { up += hop * hops(a.busy, 0.62); }
        if d.starting == 2 { lightRound(g, &r, round, (a.busy / 1.24) as f32, light(t.accent, 1.0), max(1.5f32, 2.0 * u)); }
    }

    if b.clicks.n != 0 { up += min(hop, clickHop(b, a)); }

    let mut bigger = (if d.hoverStyle == 1 && isButton(it.kind) { 1.0 + glow * d.grow as f32 / 100.0 } else { 1.0 }) * a.size;
    if d.hoverStyle == 2 && isButton(it.kind) { up += glow * 4.0 * u; }
    if carried { bigger *= 1.12; }
    if d.press == 0 && !plain { bigger *= 1.0 - 0.16 * a.press; }
    if a.busy >= 0.0 && d.starting == 1 { bigger *= 1.0 - 0.14 * hops(a.busy, 0.62); }
    cx += dx * up;
    cy += dy * up;

    if app {
        let label = win && d.labels != 0 && it.wide && !side && a.toLen >= b.px(70) as f32;
        let z0 = min(b.px(d.icon) as f32, min(whole, across));
        let z = z0 * bigger;
        if a.size > 1.0 { cx += dx * z0 * (a.size - 1.0) / 2.0; cy += dy * z0 * (a.size - 1.0) / 2.0; } // it stands on the bar and grows upwards
        let (ix, iy) = (if label { r.left as f32 + 10.0 * u - (z - z0) / 2.0 } else { cx - z / 2.0 }, cy - z / 2.0);
        let still = bigger == 1.0 && up == 0.0;
        let at = RectF::new(if still { ix.floor() } else { ix }, if still { iy.floor() } else { iy }, z, z);
        let mut alpha = (if d.dimMinimized != 0 && k.minimized { 0.45 } else { 1.0 }) * A;
        if a.busy >= 0.0 && d.starting == 1 { alpha *= 1.0 - 0.45 * hops(a.busy, 0.62); }
        if let Some(icon) = &k.icon {
            drawIcon(g, icon, &at, if d.iconStyle == 3 { 1 } else { d.iconStyle }, if d.iconColour != 0 { colourOf(d.iconColour) } else { t.text }, alpha);
            if d.iconStyle == 3 && a.glow > 0.0 { drawIcon(g, icon, &at, 0, t.text, alpha * a.glow); }
        } else { fillRound(g, &rc(at.X as i32, at.Y as i32, (at.X + z) as i32, (at.Y + z) as i32), 4.0 * u, light(t.dim, 1.0)); }
        let bz = max(12.0 * u, min(z * 0.66, 24.0 * u));
        let (bx, by) = ((at.X + z - bz * 0.7).floor(), (at.Y - bz * 0.3).floor());
        if A > 0.6 {
            if d.badges == 1 && (k.badge.is_some() || !k.count.empty()) { drawBadge(g, bx, by, bz, &w("\u{2022}"), b); }
            else if d.badges != 0 {}
            else if let Some(badge) = &k.badge { g.DrawImageF(badge, RectF::new(bx, by, bz, bz)); }
            else if !k.count.empty() { drawBadge(g, bx, by, bz, &k.count, b); }
            if win && it.all.len() > 1 && d.several == 2 { // at the lower corner, in the colours of the text
                let s = bz * 0.86;
                let (x, y) = ((at.X + z - s * 0.7).floor(), (at.Y + z - s * 0.75).floor());
                fillRound(g, &rc(x as i32, y as i32, (x + s) as i32, (y + s) as i32), s, light(Color::argb(255, t.text.GetR(), t.text.GetG(), t.text.GetB()), 1.0));
                textAt(g, &ws!("{}", it.all.len()), &rc((x - s) as i32, y as i32, (x + 2.0 * s) as i32, (y + s) as i32), &d.font, s * 0.68, true, light(Color::argb(255, t.bg.GetR(), t.bg.GetG(), t.bg.GetB()), 1.0), 1, false);
            }
        }
        if label {
            let q = rc((r.left as f32 + 10.0 * u + b.px(d.icon) as f32 + 8.0 * u) as i32, r.top, r.right - b.px(6), r.bottom);
            write(g, b, &k.title, &q, &d.font, textSize(b, d.fontSize), d.bold != 0, light(t.text, if d.dimMinimized != 0 && k.minimized { 0.6 } else { 1.0 }), 0);
        }
    }
    if win && k.progressState != 0 && d.progress != 0 {
        let (len, thick, mut from) = (whole - 12.0 * u, max(4.0 * u, d.markSize as f32 * u), lo as f32 + 6.0 * u);
        let mut part = len * min(k.progress, 65534) as f32 / 65534.0;
        fillMark(g, b, &strip(d, &r, thick, len, from), light(t.dim, 1.0));
        if k.progressState & 1 != 0 { // busy, length unknown: a piece that travels along, slower at both ends
            let x = (b.now % 1.6) as f32 / 1.6;
            let e = ease(x);
            part = len * (0.12 + 0.3 * (3.14159 * x as f64).sin() as f32);
            from += e * (len - part);
        }
        fillMark(g, b, &strip(d, &r, thick, part, from), light(if k.progressState & 4 != 0 { Color::rgb(218, 59, 46) } else if k.progressState & 8 != 0 { Color::rgb(226, 179, 26) } else { Color::rgb(38, 166, 65) }, 1.0));
    } else if win && d.mark != 4 {
        let on_ = if d.markColour != 0 { colourOf(d.markColour) } else { t.accent };
        let off = if d.markColour != 0 { fade(on_, 0.55) } else { t.dim };
        let (thick, way) = (d.markSize as f32 * u, if d.glide != 0 { 0.0 } else { ease(a.on) });
        let (small_, long_) = (markOf(b, a, false), markOf(b, a, true));
        let m = MarkPlace { at: small_.at + (long_.at - small_.at) * way, len: small_.len + (long_.len - small_.len) * way };
        let c = light(if d.glide != 0 { off } else { between(off, on_, way) }, 1.0);
        if d.mark == 3 {
            let p = Pen::new(c, thick);
            let q = GraphicsPath::new();
            roundPath(&q, r.left as f32 + thick / 2.0, r.top as f32 + thick / 2.0, (r.right - r.left) as f32 - thick, (r.bottom - r.top) as f32 - thick, round);
            g.DrawPath(&p, &q);
        } else {
            fillMark(g, b, &strip(d, &r, thick, m.len, m.at), c);
            let dot = if d.mark == 1 { thick } else { 4.0 * u };
            if it.all.len() > 1 && d.mark != 2 && d.several < 2 { // more windows behind this button
                let mut end = if d.glide != 0 { small_.at + small_.len + (long_.at + long_.len - small_.at - small_.len) * ease(a.on) } else { m.at + m.len };
                for _ in 1..if d.several != 0 { min(it.all.len(), 5) } else { 2 } {
                    fillMark(g, b, &strip(d, &r, thick, dot, end + 2.0 * u), light(t.dim, 1.0));
                    end += dot + 2.0 * u;
                }
            }
        }
    }

    let gu = u * d.glyph as f32 / 16.0; // symbols follow the size of the status icons
    match it.kind {
        Kind::Start => {
            let c = if d.startColour != 0 { colourOf(d.startColour) } else if d.startStyle == 4 { t.text } else { t.accent };
            if a.size > 1.0 { let z = d.startSize as f32 * u * (a.size - 1.0) / 2.0; cx += dx * z; cy += dy * z; }
            if d.startStyle == 4 {
                let mut z = textSize(b, d.startSize) * bigger;
                if side { z = min(z, z * (r.right - r.left - 4) as f32 / max(1.0f32, measureOf(&d.startText, &d.font, z, true).Width)); }
                let q = rc(cx as i32 - (whole / 2.0) as i32 - b.px(20), (cy - z) as i32, cx as i32 + (whole / 2.0) as i32 + b.px(20), (cy + z) as i32);
                write(g, b, &d.startText, &q, &d.font, z, true, c, 1);
            } else { drawStart(g, d, cx, cy, u * bigger, c, a.glow, b.now); }
        }
        Kind::Search | Kind::TaskView | Kind::Widgets => {
            if a.size > 1.0 { let z = 10.0 * gu * (a.size - 1.0); cx += dx * z; cy += dy * z; }
            symbol(g, b, it.kind, cx, cy, gu * bigger);
        }
        Kind::Tray => symbol(g, b, it.kind, cx, cy, gu * bigger),
        Kind::Bell => {
            symbol(g, b, it.kind, cx, cy, gu * bigger);
            if s.fresh != 0 && d.bellCount != 0 { drawBadge(g, cx, cy - 12.0 * gu, 13.0 * gu, &if s.fresh > 99 { w("99+") } else { ws!("{}", s.fresh) }, b); }
        }
        Kind::Music => {
            let which = it.id as i32 - 1;
            let can = !s.media.id.empty() && if which < 0 { s.media.previous } else if which > 0 { s.media.next } else { s.media.toggle };
            drawMediaButton(g, which, s.media.playing, cx, cy, gu * bigger, if can { t.text } else { fade(t.text, 0.35) });
        }
        Kind::Load => drawLoad(g, b, &s.load, &r),
        Kind::Own1 | Kind::Own2 | Kind::Own3 => {
            let o = ownPart(own);
            let mut q = r;
            let text = ownText(d.txt(o.text), s, false);
            if let Some(p) = picture(d.txt(o.picture), ownPictureSize(b), b.now) {
                let z = ownPictureSize(b) as f32;
                let f = z / max(p.GetWidth(), p.GetHeight()) as f32;
                let (w, h) = (p.GetWidth() as f32 * f, p.GetHeight() as f32 * f);
                let (x, y) = (if text.empty() || side { cx - w / 2.0 } else { r.left as f32 + 7.0 * u }, if side && !text.empty() { r.top as f32 + 4.0 * u } else { cy - h / 2.0 });
                g.DrawImageF(&p, RectF::new(x.floor(), y.floor(), w, h));
                if side { q.top += z as i32; } else { q.left += (z + 2.0 * u) as i32; }
            } else if text.empty() { // not filled yet, but it can be seen and clicked
                write(g, b, &w("\u{2026}"), &r, &d.font, textSize(b, 14), true, t.dim, 1);
            }
            let v = lines(&text);
            let mut z = textSize(b, d.ownSize);
            let (mut h, avail) = (z * 1.33, (if side { q.right - q.left } else { q.bottom - q.top }) as f32);
            if !side && h * v.len() as f32 > avail { z *= avail / (h * v.len() as f32); h = z * 1.33; }
            let (mut y, mut lz) = ((q.top + q.bottom) as f32 / 2.0 - h * v.len() as f32 / 2.0, z);
            if side { for l in &v { lz = min(lz, z * avail / max(1.0f32, measureOf(l, &d.font, z, d.ownBold != 0).Width)); } }
            for l in &v {
                let more = if side { b.px(8) } else { 0 };
                write(g, b, l, &rc(q.left - more, y as i32, q.right + more, (y + h) as i32), &d.font, lz, d.ownBold != 0, if d.ownColour != 0 { colourOf(d.ownColour) } else { t.text }, 1);
                y += h;
            }
        }
        Kind::Icon => {
            let z = b.px(d.trayIcon) as f32 * bigger;
            let at = RectF::new((cx - z / 2.0).floor(), (cy - z / 2.0).floor(), z, z);
            if let Some(icon) = &k.icon {
                if edgeOf(b) == 2 { // like the texts, or a white icon is gone on a white picture
                    let (o, mut much) = (max(1.0f32, u).floor(), 0.27f32);
                    let mut edge = edgeColour(t.text);
                    let own = if d.iconStyle == 2 { 256 } else { iconLight(icon) };
                    let bright = edge.GetR() > 128; // the picture: the letters on it are dark
                    if own < 256 && (if bright { own > 170 } else { own < 85 }) { edge = if bright { Color::rgb(0, 0, 0) } else { Color::rgb(255, 255, 255) }; much = 0.6; } // the icon is as bright as the picture
                    for i in 0..8 {
                        if i > 3 && much < 0.5 { break; }
                        let x = if i < 4 { if i == 0 { o } else if i == 1 { -o } else { 0.0 } } else if i & 1 != 0 { o } else { -o };
                        let y = if i < 4 { if i == 2 { o } else if i == 3 { -o } else { 0.0 } } else if i & 2 != 0 { o } else { -o };
                        drawIcon(g, icon, &RectF::new(at.X + x, at.Y + y, at.Width, at.Height), 4, edge, if i < 4 { much * A } else { much * 0.5 * A });
                    }
                }
                drawIcon(g, icon, &at, if d.iconStyle == 3 { 1 } else { d.iconStyle }, if d.iconColour != 0 { colourOf(d.iconColour) } else { t.text }, A);
                if d.iconStyle == 3 && a.glow > 0.0 { drawIcon(g, icon, &at, 0, t.text, A * a.glow); }
            } else { fillRound(g, &rc(at.X as i32, at.Y as i32, (at.X + z) as i32, (at.Y + z) as i32), z / 6.0, light(t.dim, 1.0)); }
        }
        Kind::Desktop | Kind::Line => {
            if it.kind == Kind::Line || n == b.hot {
                let br = SolidBrush::new(t.dim);
                if side { g.FillRectangle(&br, r.left as f32 + 6.0 * u, cy, (r.right - r.left) as f32 - 12.0 * u, max(1.0f32, u)); }
                else { g.FillRectangle(&br, cx, r.top as f32 + 6.0 * u, max(1.0f32, u), (r.bottom - r.top) as f32 - 12.0 * u); }
            }
        }
        Kind::Clock => drawClock(g, b, a, &r, cy),
        Kind::Quick => {
            if !haveGlyphs() || !s.quick.known { symbol(g, b, it.kind, cx, cy, gu * bigger); }
            else {
                let (step, mut at) = (glyphRoom(b), (if side { r.top } else { r.left }) + b.px(5));
                for x in &statusBits(d, &s.quick) {
                    let q = if side { rc(r.left, at, r.right, at + step) } else { rc(at, r.top, at + step, r.bottom) };
                    at += step;
                    for pass in 0..2 {
                        let ch = if pass != 0 { x.glyph.main } else { x.glyph.faint };
                        if ch != 0 { write(g, b, &WString(vec![ch]), &q, glyphFont(), textSize(b, d.glyph) * if bigger < 0.995 { bigger } else { 1.0 }, false, fade(t.text, if pass != 0 { 1.0 } else { 0.3 }), 1); }
                    }
                    if !x.number.empty() && !side {
                        let w = measure("100%", &d.font, textSize(b, d.fontSize), d.bold != 0).Width as i32 + b.px(4);
                        let o = rc(at - b.px(3), r.top, at + w, r.bottom);
                        write(g, b, &x.number, &o, &d.font, textSize(b, d.fontSize), d.bold != 0, t.text, 0);
                        at += w;
                    }
                }
            }
        }
        _ => {}
    }
    g.Restore(st);
}

pub fn drawItems(g: &Graphics, b: &mut BarView, s: &Scene, lo: i32, hi: i32) {
    let b: &BarView = b;
    let d = &b.d;
    let u = b.dpi as f32 / 96.0;
    g.SetSmoothingMode(SmoothingModeAntiAlias);
    g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
    g.SetPixelOffsetMode(PixelOffsetModeHalf);
    let (n, last) = (b.acts.len() as i32, if b.carriedOver >= 0 { b.down } else { -1 });
    let one = |i: i32| if i >= 0 && i < n { let a = &b.acts[i as usize]; if a.hi > lo && a.lo < hi { drawOne(g, b, s, a, i); } };
    for i in b.items.len() as i32..n { one(i); } // those on their way out lie below the others
    for i in 0..b.items.len() as i32 { if i != last { one(i); } }
    if b.markIn > 0.0 {
        let on = if d.markColour != 0 { colourOf(d.markColour) } else { b.theme.accent };
        let mut r = RECT::default();
        for i in &b.items { if i.kind == Kind::Window { r = i.rc; break; } }
        let thick = d.markSize as f32 * u;
        if d.mark == 3 {
            if b.side() { r.top = 0; } else { r.left = 0; }
            let p = Pen::new(fade(on, b.markIn), thick);
            let q = GraphicsPath::new();
            if b.side() { roundPath(&q, r.left as f32 + thick / 2.0, b.markAt + thick / 2.0, (r.right - r.left) as f32 - thick, b.markLen - thick, d.buttonCorner as f32 * u); }
            else { roundPath(&q, b.markAt + thick / 2.0, r.top as f32 + thick / 2.0, b.markLen - thick, (r.bottom - r.top) as f32 - thick, d.buttonCorner as f32 * u); }
            g.DrawPath(&p, &q);
        } else { fillMark(g, b, &strip(d, &r, thick, b.markLen, b.markAt), fade(on, b.markIn)); }
    }
    one(last);
    if b.dropTarget {
        let edge = Pen::new(b.theme.accent, b.px(3) as f32);
        let p = GraphicsPath::new();
        let (W, H) = (if b.side() { b.size.cx as f32 } else { b.len }, if b.side() { b.len } else { b.size.cy as f32 });
        roundPath(&p, (if b.side() { 0.0 } else { b.at }) + 1.5 * u, (if b.side() { b.at } else { 0.0 }) + 1.5 * u, W - 3.0 * u, H - 3.0 * u, b.px(d.corner) as f32);
        g.DrawPath(&edge, &p);
    }
}

pub fn paintBar(g: &Graphics, b: &mut BarView, s: &Scene) {
    settleBar(b, s);
    restBar(b);
    for a in &mut b.acts { a.lo = i32::MIN; a.hi = i32::MAX; }
    g.SetSmoothingMode(SmoothingModeAntiAlias);
    g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
    g.SetPixelOffsetMode(PixelOffsetModeHalf);
    drawBack(g, b, b.size, true);
    drawItems(g, b, s, i32::MIN + 1, i32::MAX);
}
