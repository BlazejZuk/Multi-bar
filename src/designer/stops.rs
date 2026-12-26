//! The window without a mouse. Its pages have no control objects, so every control says while it runs that it is there: a stop, with a role
//! and a name. Tab goes from stop to stop, the arrow keys go around in a group of them, Enter and Space press one, and a screen reader gets
//! the same list. A control needs nothing for that: whatever calls `clicked` is a stop. `stop`, `called` and `label` only say better what it is.
use super::*;
use crate::ui_h::*;
use windows::Win32::UI::Accessibility::{ROLE_SYSTEM_ALERT, ROLE_SYSTEM_CHECKBUTTON, ROLE_SYSTEM_COMBOBOX, ROLE_SYSTEM_LISTITEM, ROLE_SYSTEM_PAGETAB, ROLE_SYSTEM_PUSHBUTTON, ROLE_SYSTEM_RADIOBUTTON, ROLE_SYSTEM_SLIDER, ROLE_SYSTEM_STATICTEXT, ROLE_SYSTEM_TEXT};
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_DOWN, VK_END, VK_F1, VK_HOME, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP};

/// Switch: on or off. Choice: one of several, taken as soon as the arrow keys reach it. Tile: the same, but taken with Enter.
/// Help: a button that Tab leaves out, because F1 does the same. Area: a field with a place in it, such as the colours. Words and Alert are only there to be read out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role { Button, Help, Switch, Choice, Tile, Tab, Slider, Area, Edit, List, Item, Words, Alert }
#[derive(Clone)]
pub struct Stop {
    pub rc: RECT, pub clip: RECT,
    pub page: bool, // it is on the part that scrolls
    pub role: Role,
    pub name: WString, pub value: WString, pub about: WString,
    pub on: bool, pub rests: bool,
    pub group: i32, // 0: none
    pub help: &'static str, // what F1 explains there, see src/explain.rs
}
/// A stop is known by its place, on the page or in the pop-up however far that is scrolled
#[derive(Clone, Copy)]
struct Place { rc: RECT, page: bool, pop: bool }
impl PartialEq for Place { fn eq(&self, o: &Self) -> bool { sameRect(&self.rc, &o.rc) && self.page == o.page && self.pop == o.pop } }

static g_stops: G<Vec<Stop>> = G::new(Vec::new());
static g_at: G<Option<Place>> = G::new(None); // where the keyboard is
static g_under: G<Option<Place>> = G::new(None); // where it was before the pop-up
static g_byKey: G<bool> = G::new(false); // the keyboard is in use: the mark shows
static g_asked: G<bool> = G::new(false); // a screen reader wants to know what is there
static g_push: G<bool> = G::new(false); // Enter, during this picture
static g_group: G<i32> = G::new(0);
static g_groups: G<i32> = G::new(0);
static g_rests: G<bool> = G::new(false);
static g_mute: G<bool> = G::new(false); // under an open pop-up nothing can be reached
static g_label: G<(WString, WString)> = G::new((WString::new(), WString::new()));
static g_called: G<Option<WString>> = G::new(None);
static g_explains: G<&'static str> = G::new("");
pub(super) static g_onPage: G<bool> = G::new(false);
pub(super) static g_leave: G<bool> = G::new(false); // the keyboard goes away from the text box
pub(super) static g_enter: G<bool> = G::new(false); // and has come to one
pub(super) static g_sliding: G<bool> = G::new(false); // a slider is moved with a key that is still down

static g_over: G<bool> = G::new(false); // the stops are those of a pop-up: it was open when the picture began
fn popOpen() -> bool { g_over.v() }
fn placeOf(r: &RECT) -> Place {
    let down = if popOpen() && !g_mute.v() { g_popScroll.v() } else if g_onPage.v() { lround(g_scrollAt.v() as f64) } else { 0 };
    Place { rc: rc(r.left, r.top + down, r.right, r.bottom + down), page: g_onPage.v(), pop: popOpen() && !g_mute.v() }
}
fn placeAt(s: &Stop) -> Place {
    let down = if popOpen() { g_popScroll.v() } else if s.page { lround(g_scrollAt.v() as f64) } else { 0 };
    Place { rc: rc(s.rc.left, s.rc.top + down, s.rc.right, s.rc.bottom + down), page: s.page, pop: popOpen() }
}
fn now() -> Option<usize> { let at = g_at.v()?; g_stops.get().iter().position(|s| reach(s) && placeAt(s) == at) }
fn reach(s: &Stop) -> bool { !s.rests && s.role != Role::Words && s.role != Role::Alert }

// ---- for the controls ------------------------------------------------------------------
/// What the controls after it are about: the words in front of them
pub fn label(name: impl Ws, about: impl Ws) { g_label.set((tr(name), tr(about))); g_explains.set(""); }
/// What F1 explains at the controls after it, until the next `label`
pub(super) fn explains(key: &'static str) { g_explains.set(key); }
/// The name of the next control, where what it shows is no name, such as a cross
pub fn called(name: impl Ws) { g_called.set(Some(tr(name))); }
/// There is a control. Without a name of its own it has the one of its row.
pub fn stop(r: &RECT, role: Role, name: impl Ws, value: impl Ws, on: bool) {
    let own = g_called.take();
    if g_quiet.v() || g_mute.v() { return; }
    if g_stops.get().iter().rev().take(4).any(|s| sameRect(&s.rc, r) && s.role != Role::Words) { return; }
    let (row, about) = g_label.copy();
    let name = own.unwrap_or_else(|| tr(name));
    let (name, about) = if name.empty() { (row, about) } else if name == row || row.empty() { (name, about) } else { let about = if about.empty() { row } else { row + ". " + about }; (name, about) };
    g_stops.get().push(Stop { rc: *r, clip: g_clip.v(), page: g_onPage.v(), role, name, value: value.ws(), about, on, rests: g_rests.v(), group: g_group.v(), help: g_explains.v() });
}
/// Its value has changed since it said that it is there
pub fn stopSays(r: &RECT, value: &WString) { if let Some(s) = g_stops.get().iter_mut().rev().find(|s| sameRect(&s.rc, r)) { s.value = value.clone(); } }
/// Text that belongs to no control, for screen readers
pub fn words(r: &RECT, t: impl Ws, more: impl Ws) {
    if g_quiet.v() || g_mute.v() { return; }
    g_stops.get().push(Stop { rc: *r, clip: g_clip.v(), page: g_onPage.v(), role: Role::Words, name: tr(t), value: WString::new(), about: tr(more), on: false, rests: false, group: 0, help: "" });
}
/// Controls that belong together: Tab stops at one of them, the arrow keys reach the others. It ends with the value.
pub struct Together(i32);
pub fn together() -> Together { let was = g_group.v(); *g_groups.get() += 1; g_group.set(g_groups.v()); Together(was) }
impl Drop for Together { fn drop(&mut self) { g_group.set(self.0); } }
/// Everything in there is out of reach
pub(super) fn restingNow() -> bool { g_rests.v() }
pub(super) fn restingStops(on: bool) -> bool { let was = g_rests.v(); g_rests.set(on); was }
/// The keyboard is on it
pub fn holds(r: &RECT) -> bool { !g_quiet.v() && !g_mute.v() && !g_rests.v() && g_byKey.v() && g_at.v() == Some(placeOf(r)) }
/// Enter or Space was pressed on it
pub fn pushed(r: &RECT) -> bool { g_push.v() && holds(r) }
/// The key that was pressed on it, or 0. Whoever uses it takes it away with keyDone.
pub fn keyOn(r: &RECT) -> VIRTUAL_KEY { if g_focus.get().empty() && holds(r) { VIRTUAL_KEY(g_in.get().key as u16) } else { VIRTUAL_KEY(0) } }
pub fn keyDone() { g_in.get().key = 0; }
/// The keyboard is there from now on. shown: also the mark
pub fn hold(r: &RECT, shown: bool) { if g_quiet.v() || g_mute.v() { return; } g_at.set(Some(placeOf(r))); g_byKey.set(g_byKey.v() || shown); }
/// Rows that are out of sight have to run as well: the keyboard can go there, and a screen reader reads them
pub fn away(r: &RECT) -> bool { (r.bottom < g_clip.v().top || r.top > g_clip.v().bottom) && !g_byKey.v() && !g_asked.v() }
pub(super) fn byMouse() { g_byKey.set(false); }

// ---- for the frame ---------------------------------------------------------------------
pub(super) fn stopsStart() {
    g_stops.get().clear();
    g_groups.set(0);
    g_group.set(0);
    g_rests.set(false);
    g_onPage.set(false);
    g_called.set(None);
    label("", "");
    g_over.set(g_pop.v() != Pop::None);
    g_mute.set(popOpen());
}
pub(super) fn stopsOver() { g_mute.set(false); g_onPage.set(false); label("", ""); } // the pop-up comes now
pub(super) fn stopsEnd() { // looks where the keyboard is now, and marks it
    g_mute.set(false);
    if popOpen() != (g_pop.v() != Pop::None) { g_again.set(true); return; } // it came or went during this picture, so the next one has the right stops
    if let Some(at) = g_at.v() {
        if at.pop && !popOpen() { g_at.set(g_under.v()); }
        if !at.pop && popOpen() { g_under.set(g_at.v()); g_at.set(None); }
    }
    if !g_byKey.v() { return; }
    if g_at.v().is_none() && popOpen() { if let Some(i) = first(1) { g_at.set(Some(placeAt(&g_stops.get()[i]))); reveal(i); } }
    if now().is_none() { // it has moved or gone: the nearest one
        let Some(at) = g_at.v() else { return };
        let far_ = |s: &Stop| { let p = placeAt(s).rc; (p.left - at.rc.left).abs() + 3 * (p.top - at.rc.top).abs() };
        let near_ = g_stops.get().iter().filter(|s| reach(s) && s.role != Role::Help && s.page == at.page).min_by_key(|s| far_(s)).map(placeAt);
        if near_.is_none() { return; }
        g_at.set(near_);
    }
    let Some(s) = now().map(|i| g_stops.get()[i].clone()) else { return };
    // Two lines, so that it can be seen on every colour
    let look = g_look.v();
    let clip = g_clip.v();
    let grown = |r: &RECT, by: i32| rc(r.left - by, r.top - by, r.right + by, r.bottom + by);
    g_clip.set(grown(&s.clip, px(3)));
    if !s.page && !popOpen() { g_clip.set(rc(0, 0, g_clientW.v(), g_clientH.v())); }
    outline(&grown(&s.rc, px(3)), 8.0, look.text, 2.0);
    outline(&grown(&s.rc, px(1)), 7.0, look.bg, 1.0);
    g_clip.set(clip);
}
pub(super) fn stopsSpent() { g_push.set(false); g_leave.set(false); g_enter.set(false); }
/// After the last picture of a turn: what is new for screen readers
pub(super) fn stopsTell() {
    if !g_asked.v() { return; }
    static was: G<(WString, WString, bool, RECT)> = G::new((WString::new(), WString::new(), false, rc(0, 0, 0, 0)));
    static said: G<WString> = G::new(WString::new());
    let alert = g_stops.get().iter().position(|s| s.role == Role::Alert);
    let note = alert.map_or(WString::new(), |i| g_stops.get()[i].name.clone());
    if note != *said.get() { said.set(note); if let Some(i) = alert { accessAlert(g_wnd.v(), i as i32); } }
    let Some(i) = now() else { return };
    let s = g_stops.get()[i].clone(); // a screen reader can ask as soon as it is told
    let old = was.copy();
    let place = placeAt(&s).rc;
    if s.name != old.0 || !sameRect(&place, &old.3) { accessMoved(g_wnd.v(), i as i32); }
    else if s.on != old.2 { accessChanged(g_wnd.v(), i as i32, true); }
    else if s.value != old.1 { accessChanged(g_wnd.v(), i as i32, false); }
    was.set((s.name, s.value, s.on, place));
}

// ---- the keys --------------------------------------------------------------------------
fn order() -> Vec<usize> { // where Tab stops: of a group only at what is chosen, or at its first
    let all = g_stops.get();
    let mut v: Vec<usize> = Vec::new();
    for (i, s) in all.iter().enumerate() {
        if !reach(s) || s.role == Role::Help { continue; }
        match if s.group == 0 { None } else { v.iter().position(|&j| all[j].group == s.group) } {
            None => v.push(i),
            Some(k) => if s.on && !all[v[k]].on { v[k] = i; }
        }
    }
    v
}
fn first(by: i32) -> Option<usize> { let v = order(); if by > 0 { v.first().copied() } else { v.last().copied() } }
fn reveal(i: usize) { // scrolls until it can be seen
    let s = g_stops.get()[i].clone();
    let (room, at) = (px(12), placeAt(&s).rc);
    let fit = |from: i32, top: i32, bottom: i32, high: i32| if top - room < from { top - room } else if bottom + room > from + high { min(bottom + room - high, top - room) } else { from };
    if popOpen() {
        if g_pop.v() != Pop::Colour { let r = g_popRc.v(); g_popScroll.set(max(0, fit(g_popScroll.v(), at.top - r.top, at.bottom - r.top, r.bottom - r.top - px(8)))); }
    } else if s.page { g_scroll.set(max(0, fit(g_scroll.v(), at.top - s.clip.top, at.bottom - s.clip.top, s.clip.bottom - s.clip.top))); }
}
fn go(to: Option<usize>) {
    let Some(i) = to else { return };
    let s = g_stops.get()[i].clone();
    g_at.set(Some(placeAt(&s)));
    if s.role == Role::Edit { g_enter.set(true); }
    reveal(i);
}
fn tab(by: i32) {
    let v = order();
    if v.is_empty() { return; }
    let group = |i: usize| g_stops.get()[i].group;
    let help = |i: usize| g_stops.get()[i].role == Role::Help; // from there it goes on to the control of the same row, or back to it
    let here = now().and_then(|i| if help(i) { v.iter().rposition(|&j| if by > 0 { j < i } else { j <= i + 1 }) } else { v.iter().position(|&j| j == i || (group(i) != 0 && group(j) == group(i))) });
    let n = v.len() as i32;
    go(Some(match here { None => first(by).unwrap_or(0), Some(k) => v[((k as i32 + by + n) % n) as usize] }));
}
/// The next one of a group in that direction
fn beside(i: usize, key: VIRTUAL_KEY) -> Option<usize> {
    let all = g_stops.get();
    let mine: Vec<usize> = (0..all.len()).filter(|&j| reach(&all[j]) && all[j].group == all[i].group).collect();
    let at = mine.iter().position(|&j| j == i)?;
    let mid = |s: &Stop| (s.rc.left + s.rc.right) / 2;
    match key {
        VK_HOME => mine.first().copied(),
        VK_END => mine.last().copied(),
        VK_LEFT => if at > 0 { Some(mine[at - 1]) } else { None },
        VK_RIGHT => mine.get(at + 1).copied(),
        VK_UP => mine.iter().copied().filter(|&j| all[j].rc.bottom <= all[i].rc.top + px(2)).max_by_key(|&j| (all[j].rc.top, -(mid(&all[j]) - mid(&all[i])).abs())),
        VK_DOWN => mine.iter().copied().filter(|&j| all[j].rc.top >= all[i].rc.bottom - px(2)).min_by_key(|&j| (all[j].rc.top, (mid(&all[j]) - mid(&all[i])).abs())),
        VK_PRIOR => Some(mine[at.saturating_sub(10)]),
        VK_NEXT => Some(mine[min(at + 10, mine.len() - 1)]),
        _ => None,
    }
}
/// True when the key is done with; the others are for the control they were pressed on
pub(super) fn stopKey(key: VIRTUAL_KEY, shift: bool) -> bool {
    let typing = !g_focus.get().empty();
    let ready = |leave: bool| { // the list of stops is complete only while the keyboard is in use
        if g_byKey.v() && !leave { return; }
        g_leave.set(leave);
        g_byKey.set(true);
        draw(None, false);
    };
    if key == VK_F1 { let on = if g_byKey.v() { now().map_or("", |i| g_stops.get()[i].help) } else { "" }; helpKey(on); return true; }
    if key == VK_TAB {
        ready(typing);
        tab(if shift { -1 } else { 1 });
        draw(None, false);
        return true;
    }
    if typing { return false; }
    let arrows = [VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END, VK_PRIOR, VK_NEXT];
    if popOpen() && arrows.contains(&key) { ready(false); }
    let on = if g_byKey.v() { now() } else { None };
    if key == VK_RETURN || key == VK_SPACE {
        let Some(i) = on else { return false };
        let role = g_stops.get()[i].role;
        if role == Role::Edit { g_enter.set(true); } else { g_push.set(true); }
        draw(None, false);
        return true;
    }
    if !arrows.contains(&key) { return false; }
    if let Some(i) = on {
        let s = g_stops.get()[i].clone(); // drawing makes a new list
        if s.role == Role::Slider || s.role == Role::Area { return false; }
        if s.role == Role::List && (key == VK_UP || key == VK_DOWN) { g_push.set(true); draw(None, false); return true; }
        if s.group != 0 && !(s.role != Role::Item && (key == VK_PRIOR || key == VK_NEXT)) {
            if let Some(to) = beside(i, key) {
                go(Some(to));
                let takes = g_stops.get()[to].role == Role::Choice;
                if takes { g_push.set(true); }
                draw(None, false);
            }
            return true;
        }
    }
    if popOpen() { return true; }
    let (view, all) = (g_clientH.v() / 2, g_pageHigh.v());
    match key { VK_PRIOR => *g_scroll.get() -= view, VK_NEXT => *g_scroll.get() += view, VK_HOME => g_scroll.set(0), VK_END => g_scroll.set(all), _ => return false }
    draw(None, false);
    true
}
/// A letter in an open list: the next entry that begins with it
pub(super) fn stopLetter(c: u16) -> bool {
    if g_pop.v() != Pop::List || !g_focus.get().empty() || c <= 32 { return false; }
    if !g_byKey.v() { g_byKey.set(true); draw(None, false); }
    let want = lower(WString(vec![c]));
    let from = now().map_or(0, |i| i + 1);
    let all = g_stops.get();
    let n = all.len();
    let to = (0..n).map(|k| (from + k) % n).find(|&i| all[i].role == Role::Item && lower(all[i].name.substrn(0, 1)) == want);
    drop(all);
    go(to);
    draw(None, false);
    true
}
/// Pages turn with Ctrl + Tab
pub(super) fn nextSection(back: bool) {
    let (n, at) = (kSections.len(), kSections.iter().position(|s| s.0 == g_section.v()).unwrap_or(0));
    openSection(kSections[(at + if back { n - 1 } else { 1 }) % n].0);
}

// ---- for screen readers -----------------------------------------------------------------
fn told(h: HWND, i: i32) -> Option<Told> {
    let s = &g_stops.get().get(i as usize)?.clone();
    let mut at = POINT::default();
    unsafe { let _ = ClientToScreen(h, &mut at); }
    let (role, does) = match s.role {
        Role::Button | Role::Help => (ROLE_SYSTEM_PUSHBUTTON, "Press"),
        Role::Switch => (ROLE_SYSTEM_CHECKBUTTON, if s.on { "Switch off" } else { "Switch on" }),
        Role::Choice | Role::Tile => (ROLE_SYSTEM_RADIOBUTTON, "Choose"),
        Role::Tab => (ROLE_SYSTEM_PAGETAB, "Open"),
        Role::Slider | Role::Area => (ROLE_SYSTEM_SLIDER, ""),
        Role::Edit => (ROLE_SYSTEM_TEXT, ""),
        Role::List => (ROLE_SYSTEM_COMBOBOX, "Open"),
        Role::Item => (ROLE_SYSTEM_LISTITEM, "Choose"),
        Role::Words => (ROLE_SYSTEM_STATICTEXT, ""),
        Role::Alert => (ROLE_SYSTEM_ALERT, ""),
    };
    let mut state = if reach(s) { ABLE } else { 0 } | if s.rests { RESTS } else { 0 };
    if s.on { state |= match s.role { Role::Tab | Role::Item => STATE_SYSTEM_SELECTED, _ => STATE_SYSTEM_CHECKED }; }
    if intersect(&s.rc, &s.clip).is_none() { state |= HIDDEN; }
    let r = rc(s.rc.left + at.x, s.rc.top + at.y, s.rc.right + at.x, s.rc.bottom + at.y);
    Some(Told { rc: r, role, state, name: s.name.clone(), value: s.value.clone(), about: s.about.clone(), does: if reach(s) { does } else { "" } })
}
/// A screen reader goes there. A text field that is being typed in has to let go of the keyboard first.
fn reachPart(i: i32) -> bool {
    let Some(at) = g_stops.get().get(i as usize).map(placeAt) else { return false };
    g_byKey.set(true);
    if !g_focus.get().empty() { g_leave.set(true); draw(None, false); }
    let to = g_stops.get().iter().position(|s| placeAt(s) == at);
    go(to);
    to.is_some()
}
fn take(_: HWND, i: i32) { reachPart(i); draw(None, false); }
fn press(_: HWND, i: i32) {
    if !reachPart(i) { return; }
    g_push.set(true);
    draw(None, false);
}
static kTeller: Teller = Teller { name: |_| tr("RustyBar settings"), count: |_| g_stops.get().len() as i32, part: told, on: |_| now().map_or(-1, |i| i as i32), press, take };
pub(super) fn answer(h: HWND, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let a = accessAnswer(h, wp, lp, &kTeller)?;
    if !g_asked.v() { g_asked.set(true); redraw(); } // from now on the whole page is in the list
    Some(a)
}
