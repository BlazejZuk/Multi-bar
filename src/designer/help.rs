//! The "?" beside every setting. The mouse on it brings the short text, a click or F1 the whole one with its moving picture. The texts are in src/explain.rs.
use super::*;
use crate::explain::*;
use crate::ui_h::*;
use demo::*;

/// One "?" of this picture of the window: where it is, the row it belongs to, and what it is about
#[derive(Clone)]
struct Mark { rc: RECT, row: RECT, key: &'static str, name: WString, on: bool } // on: the mouse is there
static g_marks: G<Vec<Mark>> = G::new(Vec::new());
static g_cardIs: G<&'static str> = G::new("");

// ---- the mark -------------------------------------------------------------------------
/// The next card is about this one of src/explain.rs
pub fn helps(key: &'static str) { g_cardIs.set(key); }
pub(super) fn cardKey() -> &'static str { g_cardIs.take() }
/// What a screen reader says about a row: the short text, and that there is more
pub(super) fn aboutOf(key: &str) -> WString {
    let Some(e) = explained(key) else { return WString::new() };
    if e.long.is_empty() { tr(e.short) } else { tr(e.short) + " " + tr("F1 explains more.") }
}
pub(super) const kMark: i32 = 24; // the room it takes behind the name of a row
/// The "?" behind the name of a row, whose words end at x. A click on it is taken away, so that the row does not get it as well.
pub(super) fn helpMark(key: &'static str, name: impl Ws, x: i32, mid: i32, row: &RECT) {
    if explained(key).is_none() || g_quiet.v() { return; }
    let r = rect(x + px(4), mid - px(9), px(18), px(18));
    let name = tr(name);
    let q = rc(r.left - px(2), r.top - px(2), r.right + px(2), r.bottom + px(2));
    let rests = restingStops(false); // what rests can still be asked about
    let away = realMouse(true);
    let on = inside(&q);
    called(tr1("About \u{201C}%1\u{201D}", &name));
    stop(&q, Role::Help, "", "", false);
    let l = g_look.v();
    let shown = on || *g_help.get().key == *key && g_pop.v() == Pop::Help;
    box_(&r, 9.0, if shown { l.accent } else { l.field });
    if !shown { outline(&r, 9.0, l.line, 1.0); }
    say("?", &r, if shown { l.onAccent } else { l.dim }, 1, 11.0, true, false);
    let asked = clicked(&q);
    if asked { g_in.get().pressed = false; }
    if away { realMouse(false); }
    restingStops(rests);
    let m = Mark { rc: r, row: *row, key, name, on };
    if asked { openHelp(&m); }
    g_marks.get().push(m);
}
/// F1: about the setting that has the keyboard, or else the one under the mouse
pub(super) fn helpKey(key: &str) {
    if g_pop.v() == Pop::Help { g_pop.set(Pop::None); draw(None, false); return; }
    if g_pop.v() != Pop::None { return; }
    let p = g_in.get().p;
    let m = g_marks.get().iter().find(|m| if key.is_empty() { ptIn(&m.row, p) } else { m.key == key }).cloned();
    match m { Some(m) => { openHelp(&m); g_popNew.set(false); } None => note("Point at a setting, or go to it with Tab, and press F1.") }
    draw(None, false);
}

// ---- the short text under the mouse ------------------------------------------------------
#[derive(Clone)]
struct Tip { rc: RECT, key: &'static str }
static g_tip: G<Option<Tip>> = G::new(None); // what the picture shows
static g_tipOn: G<(&'static str, f64)> = G::new(("", 0.0)); // the "?" under the mouse, and since when
const kTipAfter: f64 = 0.18;
pub(super) fn tipOver(r: &RECT) -> bool { g_tip.get().as_ref().is_some_and(|t| intersect(&t.rc, r).is_some()) }
pub(super) fn marksStart() { g_marks.get().clear(); g_cardIs.set(""); }
pub(super) fn tipFrame() {
    let m = if g_pop.v() == Pop::None && !g_in.get().down { g_marks.get().iter().find(|m| m.on).cloned() } else { None };
    let key = m.as_ref().map_or("", |m| m.key);
    if key != g_tipOn.v().0 { g_tipOn.set((key, g_now.v())); }
    let mut new = None;
    if let Some(m) = &m {
        if g_now.v() - g_tipOn.v().1 < kTipAfter { stir(&m.rc); } else { new = tipOf(m); }
    }
    let same = match (&new, &*g_tip.get()) { (None, None) => true, (Some(a), Some(b)) => a.key == b.key && sameRect(&a.rc, &b.rc), _ => false };
    if !same { g_tip.set(new); g_again.set(true); return; } // it covers other parts than the last one, so everything is drawn again
    let Some(t) = new else { return };
    let Some(e) = explained(t.key) else { return };
    let (r, l) = (t.rc, g_look.v());
    box_(&rc(r.left - px(3), r.top - px(2), r.right + px(3), r.bottom + px(4)), 9.0, Color::argb(50, 0, 0, 0));
    box_(&r, 7.0, l.card);
    outline(&r, 7.0, if g_plain.v() { l.line } else { l.dim }, 1.0);
    let q = rc(r.left + px(12), r.top + px(9), r.right - px(12), r.bottom);
    let high = textHigh(e.short, q.right - q.left, 12.5, false);
    say(e.short, &rect(q.left, q.top, q.right - q.left, high), l.text, 0, 12.5, false, true);
    if !e.long.is_empty() { say(kMore(e), &rect(q.left, q.top + high + px(5), q.right - q.left, px(16)), l.accent, 0, 11.0, false, false); }
}
fn kMore(e: &Explained) -> &'static str { if e.demo == Demo::None { "Click for more" } else { "Click for more and a demonstration" } }
fn tipOf(m: &Mark) -> Option<Tip> {
    let e = explained(m.key)?;
    let least = if e.long.is_empty() { 0 } else { widthOf(kMore(e), 11.0, false) + px(4) };
    let wide = max(least, min(px(290), widthOf(e.short, 12.5, false) + px(6)));
    let high = textHigh(e.short, wide, 12.5, false) + px(20) + if e.long.is_empty() { 0 } else { px(20) };
    let (w, r) = (wide + px(24), m.rc);
    let x = max(px(8), min((r.left + r.right) / 2 - px(28), g_clientW.v() - w - px(8)));
    let y = if r.bottom + px(8) + high < g_clientH.v() - px(6) { r.bottom + px(8) } else { max(px(6), r.top - px(8) - high) };
    Some(Tip { rc: rect(x, y, w, high), key: m.key })
}

// ---- the whole text ----------------------------------------------------------------------
#[derive(Clone)]
pub(super) struct Help { key: &'static str, name: WString, variant: i32, since: f64, picked: bool } // picked: somebody chose the variant, so it stays
impl Help { const fn none() -> Self { Help { key: "", name: WString::new(), variant: 0, since: 0.0, picked: false } } }
static g_help: G<Help> = G::new(Help::none());
const kWide: i32 = 460;
const kPad: i32 = 18;

fn chosenNow(key: &str) -> i32 { // the picture begins with what is set
    if let Some(r) = key.strip_prefix("rule:") { return ruleFields().iter().find(|f| f.key == r).map_or(0, |f| g_rules.get().num(f.num)); }
    designFields().iter().find(|f| f.key == key && matches!(f.type_, FieldType::Toggle | FieldType::Choice)).and_then(|f| f.num).map_or(0, |n| g_d.get().num(n))
}
fn openHelp(m: &Mark) {
    let Some(e) = explained(m.key) else { return };
    g_help.set(Help { key: m.key, name: m.name.clone(), variant: chosenNow(m.key), since: seconds(), picked: false });
    let wide = min(px(kWide), g_clientW.v() - px(16));
    openPop(Pop::Help, &rc(m.rc.left, m.row.top, m.rc.right, m.row.bottom), wide, helpContent(e, &rect(0, 0, wide, 0), false));
}
fn textHigh(t: &str, wide: i32, size: f64, bold: bool) -> i32 { measureHigh(&tr(t), "Segoe UI", (size * g_dpi.v() as f64 / 96.0) as f32, bold, wide).ceil() as i32 + px(1) }

pub(super) fn helpPop(r: &RECT) {
    let Some(e) = explained(g_help.get().key) else { g_pop.set(Pop::None); return };
    let (all, room) = (helpContent(e, r, false), r.bottom - r.top);
    if inside(r) { *g_popScroll.get() -= g_in.get().wheel * px(60) / WHEEL_DELTA as i32; }
    g_popScroll.set(max(0, min(g_popScroll.v(), all - room)));
    let y = r.top - g_popScroll.v();
    helpContent(e, &rc(r.left, y, r.right, y + all), true);
    if all > room { // more than fits a small screen
        let high = max(px(24), room * room / all);
        box_(&rect(r.right - px(7), r.top + mulDiv(room - high, g_popScroll.v(), all - room), px(4), high), 2.0, g_look.v().dim);
    }
}
fn helpContent(e: &'static Explained, r: &RECT, paint: bool) -> i32 { // returns how high it is
    let l = g_look.v();
    let (left, wide) = (r.left + px(kPad), r.right - r.left - 2 * px(kPad));
    let mut y = r.top + px(16);
    let part = |y: &mut i32, t: &str, size: f64, bold: bool, c: Color, w: i32, after: i32| {
        let high = textHigh(t, w, size, bold);
        if paint { let q = rect(left, *y, w, high); words(&q, t, ""); say(t, &q, c, 0, size, bold, true); }
        *y += high + px(after);
    };
    let name = g_help.get().name.clone();
    let title = wide - px(34);
    let high = measureHigh(&name, "Segoe UI", (15.0 * g_dpi.v() as f64 / 96.0) as f32, true, title).ceil() as i32 + px(1);
    if paint {
        sayAsIs(&name, &rect(left, y, title, high), l.text, 0, 15.0, true, true);
        let x = rect(r.right - px(kPad) - px(24), y - px(3), px(28), px(28));
        if inside(&x) { box_(&x, 5.0, l.cardHot); }
        say("\u{D7}", &x, l.dim, 1, 15.0, false, false);
        label(tr1("About \u{201C}%1\u{201D}", &name), wholeText(e)); // the keyboard begins here, so this is what a screen reader reads out
        called("Close");
        stop(&x, Role::Button, "", "", false);
        if clicked(&x) { g_pop.set(Pop::None); g_again.set(true); }
    }
    y += high + px(6);
    part(&mut y, e.short, 13.0, false, l.text, wide, 12);
    match e.demo {
        Demo::None => {}
        Demo::Play(s) => {
            let high = wide * kStage.1 / kStage.0;
            if paint { playStory(s, &rect(left, y, wide, high), !variantsOf(e).is_empty()); }
            y += high + px(10);
            let names = if variantsOf(e).is_empty() { Vec::new() } else { split(variantsOf(e)) };
            if !names.is_empty() {
                if paint { variants(&names, &rect(left, y, wide, px(30))); }
                y += px(38);
            }
            let most = max(1, names.len() as i32);
            let high = (0..most).map(|v| textHigh(says(s, v), wide, 12.5, false)).max().unwrap_or(0); // so that nothing jumps when it changes
            if paint { let (t, q) = (says(s, g_help.get().variant), rect(left, y, wide, high)); words(&q, t, ""); say(t, &q, l.dim, 0, 12.5, false, true); }
            y += high + px(12);
        }
        Demo::Bars(values, act) => { y += barsOf(e, values, act, &rect(left, y, wide, 0), paint) + px(6); }
    }
    if !e.long.is_empty() { part(&mut y, e.long, 13.0, false, l.text, wide, 0); }
    y + px(18) - r.top
}
fn wholeText(e: &Explained) -> WString {
    let mut t = tr(e.short);
    if let Demo::Play(s) = e.demo { t += " "; t += tr(says(s, g_help.get().variant)); }
    if !e.long.is_empty() { t += " "; t += tr(e.long); }
    t
}
/// Which one the picture shows: beside each other when they fit, else one after the other
fn variants(names: &[WString], r: &RECT) {
    let what = "The picture shows"; // so that nobody takes this for the setting itself
    say(what, r, g_look.v().dim, 0, 12.5, false, false);
    let r = &rc(min(r.left + widthOf(what, 12.5, false) + px(12), (r.left + r.right) / 2), r.top, r.right, r.bottom);
    let (n, now) = (names.len() as i32, g_help.get().variant);
    label(what, "");
    let pick = |v: i32| { let mut h = g_help.get(); h.variant = v; h.since = seconds(); h.picked = true; g_again.set(true); };
    let need = names.iter().map(|t| widthOf(t, 12.0, true) + px(16)).max().unwrap_or(0);
    if need * n <= r.right - r.left {
        let wide = min(r.right - r.left, max(need, px(80)) * n);
        let hit = segments(names, &rc(r.right - wide, r.top, r.right, r.bottom), now);
        if hit >= 0 { pick(hit); }
        return;
    }
    let (a, b) = (rc(r.left, r.top, r.left + px(32), r.bottom), rc(r.right - px(32), r.top, r.right, r.bottom));
    say(&names[now as usize], &rc(a.right + px(6), r.top, b.left - px(6), r.bottom), g_look.v().text, 1, 12.0, true, false);
    words(&rc(a.right, r.top, b.left, r.bottom), &names[now as usize], "");
    called("The one before");
    if button("\u{2039}", &a, false, true) { pick((now + n - 1) % n); }
    called("The next one");
    if button("\u{203A}", &b, false, true) { pick((now + 1) % n); }
}

fn playStory(s: Story, r: &RECT, more: bool) { // more: it has variants, which come one after the other
    struct Film { px: Vec<u32>, w: i32, h: i32 }
    static film: G<Film> = G::new(Film { px: Vec::new(), w: 0, h: 0 });
    let r = *r;
    let still = !windowsAnimates();
    let paint = move || {
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let (v, since) = { let h = g_help.get(); (h.variant, h.since) };
        let t = if still { bestMoment(s) } else { ((g_now.v() - since).max(0.0) as f32) % lasts(s) };
        let mut f = film.get();
        let f = &mut *f;
        if f.w != w || f.h != h { *f = Film { px: vec![0; w as usize * h as usize], w, h }; }
        {
            let canvas = Bitmap::over(w, h, w * 4, PixelFormat32bppPARGB, f.px.as_mut_ptr());
            let g = Graphics::fromImage(&canvas);
            g.SetSmoothingMode(SmoothingModeAntiAlias);
            g.Clear(g_look.v().field);
            let k = w as f32 / kStage.0 as f32;
            g.ScaleTransform(k, k);
            paintStory(&Theatre { g: &g, look: g_look.v() }, s, v, t);
        }
        putPixels(&r, f.px.as_ptr(), w, false);
    };
    if drawn(&r) { paint(); }
    if still { return; }
    lives(&r, Rc::new(move |due| {
        if !due { return false; }
        let next = { let h = g_help.get(); more && !h.picked && g_now.v() - h.since >= lasts(s) as f64 };
        if next { // the other choices come by themselves
            let n = explained(g_help.get().key).map_or(1, |e| variantsOf(e).split('|').count() as i32);
            { let mut h = g_help.get(); h.variant = (h.variant + 1) % n; h.since = g_now.v(); }
            redraw();
        }
        paint();
        true
    }), None);
}
fn barsOf(e: &'static Explained, values: &'static [i32], act: Acting, r: &RECT, paint: bool) -> i32 {
    let Some(f) = designFields().iter().find(|f| f.key == e.key) else { return 0 };
    let names = if variantsOf(e).is_empty() { Vec::new() } else { split(variantsOf(e)) };
    let (gap, wide, l) = (px(8), r.right - r.left, g_look.v());
    let cols = if values.len() == 1 { 1 } else if values.len() == 3 { 3 } else { 2 };
    let large = matches!(f.key, "mark" | "markSide" | "boxShape" | "appBox" | "starting" | "attention");
    let (w, h) = ((wide - gap * (cols - 1)) / cols, px(if large { 62 } else { 50 }));
    for (i, &v) in values.iter().enumerate() {
        if !paint { break; }
        let i = i as i32;
        let q = rect(r.left + i % cols * (w + gap), r.top + i / cols * (h + px(24)), w, h);
        let name = names.get(v as usize).cloned().unwrap_or_else(|| ws!("{}", v) + f.choices);
        words(&q, &name, "");
        box_(&q, 0.0, l.line);
        drawExample(&exampleOf(f, v), &rc(q.left + px(1), q.top + px(1), q.right - px(1), q.bottom - px(1)), act, large);
        sayAsIs(&name, &rect(q.left, q.bottom + px(3), w, px(18)), l.dim, 1, 12.0, false, false);
    }
    (values.len() as i32 + cols - 1) / cols * (h + px(24))
}
/// The bar as it is, only with apps, and with that value
fn exampleOf(f: &Field, v: i32) -> Design {
    let mut d = g_d.copy();
    (d.left, d.centre, d.right) = (WString::new(), w("apps"), WString::new());
    d.edge = if d.edge == 1 { 1 } else { 0 };
    d.autoHide = 0;
    d.none = 0;
    // What it needs to have an effect
    if f.key.starts_with("box") && d.appBox == 0 { d.appBox = 1; }
    if f.key == "markSide" && d.mark > 2 { d.mark = 0; }
    if f.key == "labelsFor" { d.labels = 1; }
    if f.key == "opacity" { d.gradient = 0; }
    if matches!(f.key, "arrive" | "starting" | "attention") && !moves(&d) { d.motion = 1; }
    if f.key == "hoverStyle" { d.smooth = 1; }
    if f.key == "fit" { d.length = 100; d.away = max(d.away, 6); }
    if let Some(n) = f.num { *d.numMut(n) = v; }
    d
}
