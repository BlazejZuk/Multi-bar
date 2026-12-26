//! Port of src/sound.cpp
//! The panel for sound and network. mixer.rs does what it asks for.
use crate::common::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Accessibility::{ROLE_SYSTEM_CHECKBUTTON, ROLE_SYSTEM_PUSHBUTTON, ROLE_SYSTEM_RADIOBUTTON, ROLE_SYSTEM_SLIDER};
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_END, VK_HOME, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RIGHT};
use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};

#[derive(Clone, Copy, PartialEq, Eq)] enum What { Head, Speaker, App_, Out, Link, Windows }
#[derive(Clone)]
struct Row {
    what: What,
    rc: RECT,
    text: WString, target: WString, // target: the program, the speakers' id, or the settings page
    volume: i32,
    muted: bool, on: bool,
    glyph: u16,
}
impl Row { fn new(what: What, text: impl Ws, target: impl Ws) -> Self { Row { what, rc: rc(0, 0, 0, 0), text: text.ws(), target: target.ws(), volume: 0, muted: false, on: false, glyph: 0 } } }
static g_rows: G<Vec<Row>> = G::new(Vec::new());
static g_drag: G<i32> = G::new(-1); // the row whose slider the mouse holds

fn px(v: i32) -> i32 { panelPx(v) }
const kWide: i32 = 340;

fn appName(exe: &WString) -> WString { // "Mozilla Firefox" rather than "firefox"
    static known: G<BTreeMap<WString, WString>> = G::new(BTreeMap::new()); // empty: it has no description
    let mut name = known.get().get(exe).cloned();
    if name.is_none() { let d = description(exe); known.get().insert(exe.clone(), d.clone()); name = Some(d); }
    if let Some(name) = name { if !name.empty() { return name; } }
    // Games often have none, so their window says it. A title changes, so it is looked up each time.
    for w in g_windows.get().iter() { if w.app.target == *exe && !w.title.empty() { return w.title.clone(); } }
    let name = baseName(exe);
    name.substrn(0, name.rfindc('.'))
}
fn description(exe: &WString) -> WString {
    let mut name = WString::new();
    unsafe {
        if let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem2>(&exe.h(), None) {
            const description: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_values(0x0cef7d53, 0xfa64, 0x11d1, [0xa2, 0x03, 0x00, 0x00, 0xf8, 0x1f, 0xed, 0xee]), pid: 3 };
            if let Ok(s) = i.GetString(&description) { if !s.is_null() { if *s.0 != 0 { name = WString::fromPtr(s.0); } CoTaskMemFree(Some(s.0 as *const _)); } }
        }
    }
    name
}
fn build() -> SIZE { // what is in the panel, and where
    let s = soundNow();
    let q = quickStatus();
    g_rows.get().clear();
    let (mut y, wide) = (px(10), px(kWide));
    let add = |y: &mut i32, mut r: Row, high: i32, col: i32, cols: i32| {
        let w = (wide - px(16)) / cols;
        r.rc = rc(px(8) + col * w, *y, px(8) + (col + 1) * w, *y + px(high));
        g_rows.get().push(r);
        if col == cols - 1 { *y += px(high); }
    };
    if s.volume >= 0 {
        let mut r = Row::new(What::Speaker, "", "");
        r.volume = s.volume;
        r.muted = s.muted;
        r.glyph = if s.muted { 0xE74F } else if s.volume < 34 { 0xE993 } else if s.volume < 67 { 0xE994 } else { 0xE995 };
        add(&mut y, r, 44, 0, 1);
    } else { add(&mut y, Row::new(What::Head, tr("No speakers"), ""), 30, 0, 1); }
    for a in s.apps.iter().take(6) {
        let mut r = Row::new(What::App_, appName(&a.exe), &a.exe);
        r.volume = a.volume;
        r.muted = a.muted;
        add(&mut y, r, 46, 0, 1);
    }
    if s.outs.len() > 1 {
        add(&mut y, Row::new(What::Head, tr("Play sound through"), ""), 30, 0, 1);
        for o in s.outs.iter().take(6) {
            let mut r = Row::new(What::Out, &o.name, &o.id);
            r.on = o.on;
            add(&mut y, r, 32, 0, 1);
        }
    }
    y += px(9); // with a line in the middle
    let t = quickText(&q);
    let net = t.substrn(0, t.findc('\n', 0));
    let mut n = Row::new(What::Link, if q.net == Net::Unknown { tr("Network") } else { net }, "ms-settings:network-status");
    n.glyph = if q.net == Net::Wireless { 0xE701 } else if q.net == Net::Offline { 0xE774 } else { 0xE839 };
    add(&mut y, n, 36, 0, 1);
    if q.battery >= 0 {
        let mut b = Row::new(What::Link, t.substr(if t.rfindc('\n') == NPOS { 0 } else { t.rfindc('\n') + 1 }), "ms-settings:powersleep");
        b.glyph = 0xE83F;
        add(&mut y, b, 36, 0, 1);
    }
    let link = |y: &mut i32, text: &str, page: &str, glyph: u16, col: i32| { let mut r = Row::new(What::Link, tr(text), page); r.glyph = glyph; add(y, r, 36, col, 2); };
    link(&mut y, "Sound", "ms-settings:sound", 0xE767, 0);
    link(&mut y, "Bluetooth", "ms-settings:bluetooth", 0xE702, 1);
    link(&mut y, "Display", "ms-settings:display", 0xE7F4, 0);
    let mut w = Row::new(What::Windows, tr("Windows' panel"), "");
    w.glyph = 0xE713;
    add(&mut y, w, 36, 1, 2);
    sz(wide, y + px(8))
}

fn iconRect(r: &Row) -> RECT { rc(r.rc.left + px(4), r.rc.bottom - px(38), r.rc.left + px(38), r.rc.bottom - px(4)) }
fn track(r: &Row) -> RECT {
    let mid = if r.what == What::App_ { r.rc.bottom - px(14) } else { (r.rc.top + r.rc.bottom) / 2 };
    rc(r.rc.left + px(50), mid - px(2), r.rc.right - px(50), mid + px(2))
}
fn slides(r: &Row) -> bool { r.what == What::Speaker || r.what == What::App_ }
fn rowAt(p: POINT) -> i32 { g_rows.get().iter().position(|r| ptIn(&r.rc, p)).map_or(-1, |i| i as i32) }

fn paint(g: &Graphics, c: &RECT) {
    let t = g_theme.v();
    let font = popupFont();
    let accent = SolidBrush::new(t.accent);
    let edge = Pen::new(g_theme.v().line, 1);
    let mouse = panelMouse();
    let over = if g_drag.v() >= 0 { g_drag.v() } else { rowAt(mouse) };
    let mut line = false;
    let mut i = 0;
    while i < g_rows.get().len() as i32 {
        let r = g_rows.get()[i as usize].clone(); // a copy: the icon of an app comes from elsewhere
        if (r.what == What::Link || r.what == What::Windows) && !line {
            line = true;
            g.DrawLine(&edge, px(12), r.rc.top - px(5), c.right - px(12), r.rc.top - px(5));
        }
        let hot = i == over;
        if hot && !slides(&r) && r.what != What::Head { fillRound(g, &r.rc, px(5) as f32, t.hover); }
        let text = rc(r.rc.left + px(44), r.rc.top, r.rc.right - px(8), r.rc.bottom);
        if slides(&r) {
            let (ic, k) = (iconRect(&r), track(&r));
            if hot && g_drag.v() < 0 && ptIn(&ic, mouse) { fillRound(g, &ic, px(5) as f32, t.hover); }
            if r.what == What::Speaker { panelGlyph(g, r.glyph, &ic, px(18) as f32, if r.muted { t.dim } else { t.text }); }
            else {
                let mut a = App::default();
                a.target = r.target.clone();
                if let Some(b) = appIcon(&a, 32) { g.DrawImageF(&b, RectF::new(ic.left as f32 + px(6) as f32, ic.top as f32 + px(6) as f32, px(22) as f32, px(22) as f32)); }
                if r.muted { let p = Pen::new(Color::rgb(232, 72, 85), px(2) as f32); g.DrawLine(&p, ic.left + px(6), ic.bottom - px(6), ic.right - px(6), ic.top + px(6)); }
                drawText(g, &r.text, &rc(k.left, r.rc.top + px(4), r.rc.right - px(8), r.rc.top + px(24)), &font, px(12) as f32, false, if r.muted { t.dim } else { t.text }, 0, false);
            }
            let (x, d) = (k.left + (k.right - k.left) * r.volume / 100, px(if hot { 8 } else { 7 }));
            fillRound(g, &k, px(2) as f32, t.line);
            if x > k.left { fillRound(g, &rc(k.left, k.top, x, k.bottom), px(2) as f32, if r.muted { t.dim } else { t.accent }); }
            let knob = SolidBrush::new(if r.muted { t.dim } else { t.accent });
            g.FillEllipse(&knob, x - d, (k.top + k.bottom) / 2 - d, 2 * d, 2 * d);
            drawText(g, ws!("{}", r.volume), &rc(k.right + px(12), k.top - px(12), r.rc.right - px(6), k.bottom + px(12)), &font, px(12) as f32, false, if r.muted { t.dim } else { t.text }, 2, false);
        } else if r.what == What::Head { drawText(g, &r.text, &rc(r.rc.left + px(10), r.rc.top + px(4), r.rc.right, r.rc.bottom), &font, px(12) as f32, true, t.text, 0, false); }
        else {
            let ic = rc(r.rc.left + px(4), r.rc.top, r.rc.left + px(38), r.rc.bottom);
            if r.what == What::Out {
                let (m, x, d) = ((r.rc.top + r.rc.bottom) / 2, (ic.left + ic.right) / 2, px(7));
                let p = Pen::new(if r.on { t.accent } else { t.dim }, px(3) as f32 / 2.0f32);
                g.DrawEllipse(&p, x - d, m - d, 2 * d, 2 * d);
                if r.on { g.FillEllipse(&accent, x - px(4), m - px(4), 2 * px(4), 2 * px(4)); }
            } else { panelGlyph(g, r.glyph, &ic, px(16) as f32, t.text); }
            drawText(g, &r.text, &text, &font, px(12) as f32, false, t.text, 0, false);
        }
        i += 1;
    }
}

fn slide(row: i32, volume: i32) {
    let r = &mut g_rows.get()[row as usize]; // nothing before panelPaint can change the rows
    let volume = max(0, min(100, volume));
    if volume == r.volume && !r.muted { return; }
    let app = r.what == What::App_;
    if r.muted { soundSet(&SoundOrder { what: if app { SoundWhat::AppMute } else { SoundWhat::Mute }, target: r.target.clone(), value: 0 }); }
    soundSet(&SoundOrder { what: if app { SoundWhat::AppVolume } else { SoundWhat::Volume }, target: r.target.clone(), value: volume });
    r.volume = volume;
    r.muted = false;
    panelPaint();
}
fn slideTo(row: i32, x: i32) {
    if row as usize >= g_rows.get().len() { return; } // the rows can get fewer while the mouse holds one; C++ reads past the end then
    let k = track(&g_rows.get()[row as usize]); slide(row, mulDiv(x - k.left, 100, max(1, k.right - k.left)));
}

fn down(p: POINT) {
    let i = rowAt(p);
    if i < 0 || !slides(&g_rows.get()[i as usize]) { return; }
    let ic = iconRect(&g_rows.get()[i as usize]);
    if ptIn(&ic, p) { return; }
    g_drag.set(i);
    slideTo(i, p.x);
}
fn move_(p: POINT) { if g_drag.v() >= 0 { slideTo(g_drag.v(), p.x); } }
fn up(p: POINT) {
    if g_drag.v() >= 0 { g_drag.set(-1); return; }
    let i = rowAt(p);
    if i < 0 { return; }
    let r = g_rows.get()[i as usize].clone();
    if slides(&r) { soundSet(&SoundOrder { what: if r.what == What::App_ { SoundWhat::AppMute } else { SoundWhat::Mute }, target: r.target.clone(), value: !r.muted as i32 }); panelPlace(); }
    else if r.what == What::Out { if !r.on { soundSet(&SoundOrder { what: SoundWhat::Output, target: r.target.clone(), value: 0 }); } panelPlace(); }
    else if r.what == What::Link || r.what == What::Windows {
        let mon = panelMonitor();
        panelClose();
        if r.what == What::Link { launchSettings(&r.target.text(), mon); }
        else { openQuick(mon); }
    }
}
fn wheel(p: POINT, steps: i32) {
    let mut i = rowAt(p);
    if i < 0 || !slides(&g_rows.get()[i as usize]) { i = 0; }
    if g_drag.v() < 0 && !g_rows.get().is_empty() && slides(&g_rows.get()[i as usize]) { slide(i, g_rows.get()[i as usize].volume + 2 * steps); }
}
fn open(h: HWND) { soundWatch(h); } // the first answer shows the panel
fn close() { soundWatch(HWND::default()); g_drag.set(-1); }
/// The rows as the keyboard goes through them. With a slider there are two: its button for silence, and itself (true)
fn spots() -> Vec<(usize, bool)> { g_rows.get().iter().enumerate().flat_map(|(i, r)| if slides(r) { vec![(i, false), (i, true)] } else { vec![(i, false)] }).collect() }
fn parts() -> Vec<Told> {
    spots().into_iter().map(|(i, slider)| {
        let r = &g_rows.get()[i];
        let name = if r.what == What::Speaker { tr("Volume") } else { r.text.clone() };
        if slider {
            let k = track(r);
            return Told { rc: rc(k.left - px(10), k.top - px(8), r.rc.right - px(4), k.bottom + px(8)), role: ROLE_SYSTEM_SLIDER, state: ABLE, name, value: ws!("{}%", r.volume), ..Told::default() };
        }
        if r.what == What::Head { return toldWords(&r.rc, name); }
        let mut t = Told { rc: r.rc, role: ROLE_SYSTEM_PUSHBUTTON, state: ABLE, name, does: "Press", ..Told::default() };
        if slides(r) { t.rc = iconRect(r); t.role = ROLE_SYSTEM_CHECKBUTTON; t.name = tr1("Mute: %1", &t.name); if r.muted { t.state |= STATE_SYSTEM_CHECKED; } }
        if r.what == What::Out { t.role = ROLE_SYSTEM_RADIOBUTTON; t.does = "Choose"; if r.on { t.state |= STATE_SYSTEM_CHECKED; } }
        t
    }).collect()
}
fn key(i: i32, key: VIRTUAL_KEY) -> bool {
    let Some(&(row, true)) = spots().get(i as usize) else { return false };
    let now = g_rows.get()[row].volume;
    slide(row as i32, match key { VK_LEFT => now - 2, VK_RIGHT => now + 2, VK_NEXT => now - 10, VK_PRIOR => now + 10, VK_HOME => 0, VK_END => 100, _ => return false });
    true
}
pub static kSoundPanel: PanelKind = PanelKind { name: "Sound", parts, key, open: Some(open), close: Some(close), build: Some(build), paint: Some(paint), down: Some(down), move_: Some(move_), up: Some(up), wheel: Some(wheel) };
