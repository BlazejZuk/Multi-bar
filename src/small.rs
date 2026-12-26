//! The small windows beside a bar without a mouse: the panels, the hidden tray icons and the pictures of windows. They never come to the front,
//! so the bar that opened them keeps the keyboard and hands the keys on (keys.rs). Each kind only lists its parts and says what pressing one does.
use crate::common::*;
use windows::Win32::UI::Accessibility::ROLE_SYSTEM_STATICTEXT;
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_DOWN, VK_END, VK_HOME, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP};

pub struct Small {
    pub wnd: fn() -> HWND, // null: it is not open
    pub name: fn() -> WString,
    pub parts: fn() -> Vec<Told>, // their places in the window. Whatever is selected gets the keyboard first
    pub go: fn(i32),              // draws it as if the mouse were there
    pub key: fn(i32, VIRTUAL_KEY) -> bool, // a key that means something of its own on that part
    pub press: fn(i32, bool),     // true: its menu
}
static kAll: [&Small; 3] = [&kSmallPanel, &kSmallTray, &kSmallPreview];
static g_on: G<i32> = G::new(-1);        // the part with the keyboard; -1: it is elsewhere
static g_fresh: G<bool> = G::new(false); // it has just come and may have no parts yet

fn opened() -> Option<&'static Small> { kAll.iter().copied().find(|s| !(s.wnd)().0.is_null()) }
fn of(h: HWND) -> Option<&'static Small> { kAll.iter().copied().find(|s| (s.wnd)() == h && !h.0.is_null()) }
pub fn smallHas() -> bool { g_on.v() >= 0 && opened().is_some() }
/// Whether the keyboard is in that window
pub fn smallIn(h: HWND) -> bool { g_on.v() >= 0 && opened().is_some_and(|s| (s.wnd)() == h) }
pub fn smallLeave() { if g_on.v() >= 0 { g_on.set(-1); barsWake(); } }
pub fn smallEnter() -> bool {
    if opened().is_none() { return false; }
    g_on.set(0);
    g_fresh.set(true);
    barsWake(); // the mark moves over
    smallLook();
    true
}
fn able(t: &Told) -> bool { t.state & ABLE != 0 }
/// Its parts may have changed
pub fn smallLook() {
    let Some(s) = opened() else { return };
    if g_on.v() < 0 { return; }
    let all = (s.parts)();
    if all.is_empty() { return; }
    if g_fresh.v() {
        g_fresh.set(false);
        g_on.set(all.iter().position(|t| able(t) && t.state & STATE_SYSTEM_SELECTED != 0).or_else(|| all.iter().position(able)).unwrap_or(0) as i32);
        accessMoved((s.wnd)(), g_on.v());
    }
    g_on.set(min(g_on.v(), all.len() as i32 - 1));
    (s.go)(g_on.v());
}
fn to(s: &Small, i: usize) {
    g_on.set(i as i32);
    (s.go)(i as i32);
    accessMoved((s.wnd)(), i as i32);
}
fn toward(all: &[Told], i: usize, key: VIRTUAL_KEY) -> Option<usize> {
    let r = all[i].rc;
    let mid = |r: &RECT| ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    let (x, y) = mid(&r);
    let others = (0..all.len()).filter(|&j| j != i && able(&all[j]));
    let row = |j: &usize| { let q = &all[*j].rc; q.top < r.bottom && q.bottom > r.top };
    match key {
        VK_RIGHT => others.filter(row).filter(|&j| mid(&all[j].rc).0 > x).min_by_key(|&j| mid(&all[j].rc).0).or_else(|| (i + 1..all.len()).find(|&j| able(&all[j]))),
        VK_LEFT => others.filter(row).filter(|&j| mid(&all[j].rc).0 < x).max_by_key(|&j| mid(&all[j].rc).0).or_else(|| (0..i).rev().find(|&j| able(&all[j]))),
        VK_DOWN => others.filter(|&j| all[j].rc.top >= r.bottom - 2).min_by_key(|&j| { let m = mid(&all[j].rc); ((m.1 - y) / 8, (m.0 - x).abs()) }),
        VK_UP => others.filter(|&j| all[j].rc.bottom <= r.top + 2).min_by_key(|&j| { let m = mid(&all[j].rc); ((y - m.1) / 8, (m.0 - x).abs()) }),
        VK_HOME => (0..all.len()).find(|&j| able(&all[j])),
        VK_END => (0..all.len()).rev().find(|&j| able(&all[j])),
        _ => None,
    }
}
/// A key while the keyboard is in a small window
pub fn smallKey(key: VIRTUAL_KEY, shift: bool) {
    let Some(s) = opened() else { return };
    let all = (s.parts)();
    if g_on.v() < 0 || all.is_empty() { return; }
    let i = min(g_on.v() as usize, all.len() - 1);
    if (s.key)(i as i32, key) {
        let now = (s.parts)();
        if let Some(t) = if smallHas() { now.get(g_on.v() as usize) } else { None } {
            if t.name != all[i].name { accessMoved((s.wnd)(), g_on.v()); } else if t.value != all[i].value { accessChanged((s.wnd)(), g_on.v(), false); }
        }
        return;
    }
    let n = all.len();
    match key {
        VK_TAB => { if let Some(j) = (1..=n).map(|k| if shift { (i + n - k) % n } else { (i + k) % n }).find(|&j| able(&all[j])) { to(s, j); } }
        VK_RETURN | VK_SPACE => { if !all[i].does.is_empty() { (s.press)(i as i32, false); smallLook(); } }
        _ => if let Some(j) = toward(&all, i, key) { to(s, j); }
    }
}
pub fn smallMenu() { if let Some(s) = opened() { if g_on.v() >= 0 { (s.press)(g_on.v(), true); } } }
/// The mark at the part with the keyboard; the window draws it last
pub fn smallRing(g: &Graphics, h: HWND, dpi: u32) {
    if !smallIn(h) { return; }
    let Some(t) = of(h).and_then(|s| (s.parts)().into_iter().nth(g_on.v() as usize)) else { return };
    let theme = g_theme.v();
    keyRing(g, &t.rc, 5.0 * dpi as f32 / 96.0, dpi, theme.text, theme.bg);
}
/// Two lines, so that it can be seen on every colour
pub fn keyRing(g: &Graphics, r: &RECT, round: f32, dpi: u32, line: Color, under: Color) {
    let u = dpi as f32 / 96.0;
    for (c, inset, thick) in [(under, 2.5 * u, u), (line, u, 2.0 * u)] {
        let (w, h) = ((r.right - r.left) as f32 - 2.0 * inset, (r.bottom - r.top) as f32 - 2.0 * inset);
        if w < 1.0 || h < 1.0 { continue; }
        let (p, q) = (Pen::new(c, thick), GraphicsPath::new());
        roundPath(&q, r.left as f32 + inset, r.top as f32 + inset, w, h, max(0.0f32, min(round, min(w, h) / 2.0) - inset));
        g.DrawPath(&p, &q);
    }
}

// ---- for screen readers ----------------------------------------------------------------
/// A text that can only be read
pub fn toldWords(r: &RECT, name: impl Ws) -> Told { Told { rc: *r, role: ROLE_SYSTEM_STATICTEXT, name: name.ws(), ..Told::default() } }
fn part(h: HWND, i: i32) -> Option<Told> {
    let mut t = (of(h)?.parts)().into_iter().nth(i as usize)?;
    let mut at = POINT::default();
    unsafe { let _ = ClientToScreen(h, &mut at); }
    t.rc = rc(t.rc.left + at.x, t.rc.top + at.y, t.rc.right + at.x, t.rc.bottom + at.y);
    Some(t)
}
pub static kSmallTeller: Teller = Teller {
    name: |h| of(h).map_or(WString::new(), |s| (s.name)()),
    count: |h| of(h).map_or(0, |s| (s.parts)().len() as i32),
    part,
    on: |h| if smallIn(h) { g_on.v() } else { -1 },
    press: |h, i| if let Some(s) = of(h) { (s.press)(i, false); },
    take: |h, i| if let Some(s) = of(h) { if smallIn(h) { to(s, i as usize); } },
};
