//! Port of src/motion.cpp
// How the buttons of a bar move. The layout says where everything belongs; the pictures follow it.
// Everything depends on the time that passed, so it looks the same on every monitor.
use crate::common::*;
use windows::core::BOOL;
use windows::Win32::System::SystemInformation::GetTickCount64;

pub fn windowsAnimates() -> bool {
    static looked: G<u64> = G::new(0);
    static on: G<BOOL> = G::new(BOOL(1));
    unsafe {
        if looked.v() == 0 || GetTickCount64() - looked.v() > 2000 {
            looked.set(GetTickCount64());
            let mut now = on.v();
            let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut now as *mut BOOL as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
            on.set(now);
        }
    }
    on.v().as_bool()
}
pub fn moves(d: &Design) -> bool { if d.motion == 0 { windowsAnimates() } else { d.motion != 4 } }
fn pace(d: &Design) -> f32 { if d.motion == 2 { 2.1 } else if d.motion == 3 { 1.3 } else { 1.0 } }

// ---- small movements ---------------------------------------------------------
fn follow(v: &mut f32, to: f32, dt: f64, tau: f32, close: f32) -> bool { // fast at first, then slower
    if *v == to { return false; }
    *v += (to - *v) * (1.0 - ((-dt) as f32 / tau).exp());
    if (to - *v).abs() < close { *v = to; }
    true
}
fn swing(v: &mut f32, speed: &mut f32, to: f32, dt: f64) -> bool { // overshoots a little, as on a spring
    if *v == to && *speed == 0.0 { return false; }
    let (pull, damp) = (21.0f32, 0.52f32);
    let n = max(1, (dt / 0.004).ceil() as i32);
    let h = dt as f32 / n as f32;
    for _ in 0..n { *speed += (pull * pull * (to - *v) - 2.0 * damp * pull * *speed) * h; *v += *speed * h; }
    if (to - *v).abs() < 0.4 && speed.abs() < 12.0 { *v = to; *speed = 0.0; }
    true
}
fn line(v: &mut f32, to: f32, dt: f64, up: f32, down: f32) -> bool { // evenly; up and down: seconds for all of it
    if *v == to { return false; }
    *v = if to > *v { min(to, *v + dt as f32 / up) } else { max(to, *v - dt as f32 / down) };
    true
}

// ---- finding out what changed ---------------------------------------------------
pub fn keyOf(i: &Item) -> WString {
    let n = ws!("{} {:016X} {} ", i.kind as i32, (if i.all.is_empty() { i.hwnd } else { i.all[0] }).0 as usize, i.id);
    let own = i.kind != Kind::Pin && i.kind != Kind::Window && i.kind != Kind::Icon;
    if i.kind == Kind::Pin { n + &i.app.target + &i.app.aumid + &i.app.args }
    else if own { n + ws!("{}.{}", i.zone, if i.kind == Kind::Space || i.kind == Kind::Line { i.part } else { 0 }) }
    else { n }
}
fn comesAndGoes(k: Kind) -> bool { k == Kind::Pin || k == Kind::Window || k == Kind::Icon }

fn leave(left: &mut Vec<(i32, i32)>, a: &Act) { if a.drawn != 0 { left.push((a.lo, a.hi)); } }

pub fn settleBar(b: &mut BarView, s: &Scene) {
    let first = b.acts.is_empty();
    let on = !first && moves(&b.d);
    let mut next: Vec<Act> = vec![Act::default(); b.items.len()];
    let mut old = std::mem::take(&mut b.acts);
    let mut used = vec![false; old.len()];
    let mut open: Vec<usize> = Vec::new();
    for i in 0..next.len() {
        next[i].key = keyOf(&b.items[i]);
        let mut found = false;
        for k in 0..old.len() {
            if found { break; }
            if !used[k] && old[k].key == next[i].key { next[i] = std::mem::take(&mut old[k]); used[k] = true; found = true; }
        }
        if !found { open.push(i); }
    }
    for i in open { // a window takes the place of its pin, and gives it back
        let key = next[i].key.clone();
        let slot = &b.items[i].slot;
        let mut found = false;
        for k in 0..old.len() {
            if found || slot.empty() { break; }
            if !used[k] && old[k].item.slot == *slot { next[i] = std::mem::take(&mut old[k]); next[i].key = key.clone(); used[k] = true; found = true; }
        }
        if !found { next[i].in_ = if on && comesAndGoes(b.items[i].kind) && b.d.arrive != 4 { 0.0 } else { 1.0 }; }
        next[i].drawn = if found { next[i].drawn } else { 0 };
    }
    for i in 0..next.len() {
        let a = &mut next[i];
        let it = &b.items[i];
        let fresh = a.toLen == 0.0;
        a.gone = false;
        a.item = it.clone();
        let app = it.kind == Kind::Pin || it.kind == Kind::Window;
        if app || it.kind == Kind::Icon {
            let size = if app { (b.px(b.d.icon) as f32 * if b.d.hoverStyle == 1 || b.d.hoverStyle == 4 { 1.0 + b.d.grow as f32 / 100.0 } else { 1.0 }) as i32 } else { b.px(b.d.trayIcon) };
            if let Some(look) = &s.look { a.look = look(it, size); }
        }
        a.toAt = (b.from + if b.side() { it.rc.top } else { it.rc.left }) as f32;
        a.toLen = (if b.side() { it.rc.bottom - it.rc.top } else { it.rc.right - it.rc.left }) as f32;
        if fresh || !on { a.at = a.toAt; a.len = a.toLen; a.vAt = 0.0; a.vLen = 0.0; }
        if it.kind == Kind::Clock {
            let t = clockText(&b.d, &s.now);
            if t != a.text {
                a.was = std::mem::replace(&mut a.text, t);
                a.roll = if on && b.d.roll != 0 && a.was.size() == a.text.size() { 0.0 } else { 1.0 };
            }
        }
        if a.look.starting && a.busy < 0.0 && on { a.busy = 0.0; }
        if !a.look.flash { a.wants = -1.0; }
        else if a.wants < 0.0 { a.wants = 0.0; }
        if first { a.on = if a.look.active { 1.0 } else { 0.0 }; }
        a.content = contentOf(b, s, it, &a.look);
    }
    for k in 0..old.len() {
        if used[k] { continue; }
        if on && b.d.arrive != 4 && comesAndGoes(old[k].item.kind) && old[k].in_ > 0.0 {
            old[k].gone = true;
            old[k].glow = 0.0;
            next.push(std::mem::take(&mut old[k]));
        } else { leave(&mut b.left, &old[k]); }
    }
    b.acts = next;
    let length = if b.side() { b.size.cy } else { b.size.cx };
    if !on || b.bodyLen == 0.0 {
        b.bodyAt = b.from as f32;
        b.at = b.bodyAt;
        b.bodyLen = length as f32;
        b.len = b.bodyLen;
        b.vAt = 0.0;
        b.vLen = 0.0;
    }
}

pub fn markOf(b: &BarView, a: &Act, active: bool) -> MarkPlace {
    let d = &b.d;
    let u = b.dpi as f32 / 96.0;
    let thick = d.markSize as f32 * u;
    let whole = a.len + if d.fit != 0 { (a.size - 1.0) * a.toLen } else { 0.0 };
    let c = a.at + a.push + whole / 2.0;
    if d.mark == 2 || d.mark == 3 { return MarkPlace { at: a.at + a.push, len: whole }; }
    let len = if d.mark == 1 { thick } else { min(a.len, (if active { d.markLong as f32 } else { max(4.0, d.markLong as f32 * 0.38) }) * u) };
    let shift = if a.item.all.len() > 1 { ((if d.mark == 1 { thick } else { 4.0 * u }) + 2.0 * u) / 2.0 } else { 0.0 };
    MarkPlace { at: c - len / 2.0 - shift, len }
}

// ---- one step -----------------------------------------------------------------------
fn isButton(k: Kind) -> bool {
    k == Kind::Start || k == Kind::Search || k == Kind::TaskView || k == Kind::Widgets || k == Kind::Pin || k == Kind::Window
}
fn magnify(b: &mut BarView, dt: f64) -> bool { // icons grow the more the nearer the mouse, and make room for each other
    if b.d.hoverStyle != 4 {
        for a in b.acts.iter_mut() { a.size = 1.0; a.push = 0.0; }
        return false;
    }
    let mut moving = false;
    let reach = 2.6f32 * b.px(max(b.d.button, b.d.icon)) as f32;
    let (mut all, mut held) = (0.0f32, 0.0f32);
    let (mouse, near_, grow) = (b.mouse, b.near_, b.d.grow);
    for a in b.acts.iter_mut() {
        let mut to = 1.0f32;
        if isButton(a.item.kind) && near_ > 0.0 {
            let far_ = (mouse - (a.toAt + a.toLen / 2.0)).abs() / reach;
            if far_ < 1.0 { to = 1.0 + grow as f32 / 100.0 * near_ * (0.5 + 0.5 * (3.14159f32 * far_).cos()); }
        }
        moving |= follow(&mut a.size, to, dt, 0.022, 0.004);
    }
    if b.d.fit == 0 { return moving; } // no room to give on a bar with a fixed length
    let items = b.items.len();
    for i in 0..items { // what is under the mouse stays under the mouse
        let a = &mut b.acts[i];
        let more = (a.size - 1.0) * a.toLen;
        a.push = all;
        if mouse > a.toAt { held = all + more * min(1.0, (mouse - a.toAt) / max(1.0, a.toLen)); }
        all += more;
    }
    for i in 0..b.acts.len() { let p = if i < items { b.acts[i].push - held } else { 0.0 }; b.acts[i].push = p; }
    b.at -= held;
    b.len += all;
    moving
}

pub fn stepBar(b: &mut BarView, dt: f64) -> bool {
    if b.acts.len() < b.items.len() { return false; }
    b.now = seconds();
    if !moves(&b.d) {
        restBar(b);
        b.gentle = true;
        for a in &b.acts { if a.look.progressState & 1 != 0 { return true; } }
        return false;
    }
    let (arrive, smooth, hoverStyle, attention, starting) = (b.d.arrive, b.d.smooth, b.d.hoverStyle, b.d.attention, b.d.starting);
    let slow = pace(&b.d);
    let tau = 0.045f32 * slow;
    let springy = b.d.motion == 3;
    let (mut moving, mut gentle) = (false, false);
    let go = |v: &mut f32, speed: &mut f32, to: f32| -> bool {
        if springy { return swing(v, speed, to, dt); }
        *speed = 0.0;
        follow(v, to, dt, tau, 0.4)
    };
    moving |= line(&mut b.near_, if b.mouseAcross >= 0.0 { 1.0 } else { 0.0 }, dt, 0.09 * slow, 0.16 * slow);

    let step = b.px(b.d.gap) as f32;
    let items = b.items.len();
    let (down, carriedOver, carried) = (b.down, b.carriedOver, b.carried);
    for i in 0..b.acts.len() {
        let n = i as i32;
        let there = i < items && !b.acts[i].gone;
        let app = b.acts[i].item.kind == Kind::Pin || b.acts[i].item.kind == Kind::Window;
        let mut to = b.acts[i].toAt;
        if there && carriedOver >= 0 && down >= 0 && down < items as i32 {
            // Others make room for the button that is being dragged.
            let c = b.acts[down as usize].toLen;
            if n == down { to = carried - b.acts[i].toLen / 2.0; }
            else if app && n > down && n <= carriedOver { to -= c + step; }
            else if app && n < down && n >= carriedOver { to += c + step; }
        }
        let a = &mut b.acts[i];
        if there && n == down && carriedOver >= 0 { a.at = to; a.vAt = 0.0; moving = true; }
        else { moving |= go(&mut a.at, &mut a.vAt, to); }
        moving |= go(&mut a.len, &mut a.vLen, a.toLen);
        moving |= line(&mut a.in_, if there { 1.0 } else { 0.0 }, dt, (if arrive == 3 { 0.32 } else { 0.2 }) * slow, 0.15 * slow);
        let hot = there && (n == b.hot || n == b.over);
        if smooth == 0 { a.glow = if hot { 1.0 } else { 0.0 }; }
        else { moving |= line(&mut a.glow, if hot { 1.0 } else { 0.0 }, dt, (if hoverStyle == 1 || hoverStyle == 2 { 0.11 } else { 0.07 }) * slow, 0.17 * slow); }
        let tauPress = if a.press > 0.0 && n != down { 0.06 * slow } else { 0.03 };
        moving |= follow(&mut a.press, if there && n == down && carriedOver < 0 { 1.0 } else { 0.0 }, dt, tauPress, 0.01);
        moving |= line(&mut a.on, if a.look.active { 1.0 } else { 0.0 }, dt, 0.12 * slow, 0.16 * slow);
        if a.roll < 1.0 { gentle |= line(&mut a.roll, 1.0, dt, 0.28 * slow, 1.0); }
        if a.tap >= 0.0 { a.tap += dt; moving = true; if a.tap > 0.5 { a.tap = -1.0; } }
        if a.busy >= 0.0 { // to the end of the bounce it is in, so that nothing stops in the air
            let hop = 0.62f64;
            let ends = !a.look.starting && (a.busy / hop).floor() != ((a.busy + dt) / hop).floor();
            a.busy = if ends || starting == 3 { -1.0 } else { a.busy + dt };
            moving = true;
        }
        if a.wants >= 0.0 && attention != 0 && a.wants < 12.0 { a.wants += dt; gentle = true; }
        gentle |= a.look.progressState & 1 != 0;
    }
    let mut k = items;
    while k < b.acts.len() {
        if b.acts[k].in_ > 0.0 { k += 1; continue; }
        leave(&mut b.left, &b.acts[k]);
        b.acts.remove(k);
    }

    // The bar itself, if it is only as long as its contents
    let length = if b.side() { b.size.cy } else { b.size.cx };
    moving |= go(&mut b.bodyAt, &mut b.vAt, b.from as f32);
    moving |= go(&mut b.bodyLen, &mut b.vLen, length as f32);
    b.at = b.bodyAt;
    b.len = b.bodyLen;
    moving |= magnify(b, dt);

    let mut front: Option<usize> = None;
    if b.d.glide != 0 && b.d.mark != 4 {
        for i in 0..items { if b.acts[i].look.active && b.acts[i].look.progressState == 0 && b.acts[i].item.kind == Kind::Window { front = Some(i); } }
    }
    if let Some(f) = front {
        let m = markOf(b, &b.acts[f], true);
        if b.markIn <= 0.0 { b.markAt = m.at + m.len / 2.0; b.markLen = 0.0; }
        let glide = 0.05f32 * slow;
        moving |= follow(&mut b.markAt, m.at, dt, glide, 0.4);
        moving |= follow(&mut b.markLen, m.len, dt, glide, 0.4);
    }
    moving |= line(&mut b.markIn, if front.is_some() { 1.0 } else { 0.0 }, dt, 0.08 * slow, 0.12 * slow);
    b.gentle = gentle && !moving;
    moving || gentle
}

pub fn restBar(b: &mut BarView) {
    for i in b.items.len()..b.acts.len() { leave(&mut b.left, &b.acts[i]); }
    if b.acts.len() > b.items.len() { b.acts.truncate(b.items.len()); }
    for i in 0..b.acts.len() {
        let a = &mut b.acts[i];
        a.at = a.toAt;
        a.len = a.toLen;
        a.vAt = 0.0; a.vLen = 0.0; a.press = 0.0; a.push = 0.0;
        a.in_ = 1.0; a.size = 1.0; a.roll = 1.0;
        a.busy = -1.0; a.tap = -1.0;
        a.glow = if i as i32 == b.hot || i as i32 == b.over { 1.0 } else { 0.0 };
        a.on = if a.look.active { 1.0 } else { 0.0 };
    }
    b.near_ = if b.mouseAcross >= 0.0 { 1.0 } else { 0.0 };
    b.vAt = 0.0;
    b.vLen = 0.0;
    b.bodyAt = b.from as f32;
    b.at = b.bodyAt;
    b.bodyLen = (if b.side() { b.size.cy } else { b.size.cx }) as f32;
    b.len = b.bodyLen;
    magnify(b, 1.0);
    b.markIn = 0.0;
    for i in 0..b.acts.len() {
        let a = &b.acts[i];
        if b.d.glide != 0 && b.d.mark != 4 && a.look.active && a.look.progressState == 0 && a.item.kind == Kind::Window {
            let m = markOf(b, a, true);
            b.markAt = m.at;
            b.markLen = m.len;
            b.markIn = 1.0;
        }
    }
}

pub fn mouseOn(b: &mut BarView, p: POINT, in_: bool) -> i32 {
    let across = if in_ { max(0, if b.side() { p.x } else { p.y }) as f32 } else { -1.0 };
    let along = if in_ { (b.from + if b.side() { p.y } else { p.x }) as f32 } else { b.mouse };
    if across != b.mouseAcross || along != b.mouse { b.stirredAt = seconds(); }
    b.mouseAcross = across;
    b.mouse = along;
    if in_ { hitItem(b, p) } else { -1 }
}

pub fn headroom(b: &BarView) -> i32 {
    let d = &b.d;
    if blurs(d) { return 0; } // Windows blurs all of the window, also where nothing is drawn
    let icon = b.px(d.icon) as f32;
    let mut most = 0.0f32;
    let inside = max(0.0, ((if b.side() { b.size.cx } else { b.size.cy }) as f32 - icon) / 2.0);
    if d.hoverStyle == 1 { most = icon * d.grow as f32 / 200.0; }
    if d.hoverStyle == 2 { most = b.px(4) as f32; }
    if d.hoverStyle == 4 { most = icon * d.grow as f32 / 100.0; }
    if d.starting == 0 || d.attention == 2 { most = max(most, icon * 0.55); }
    if most - inside > b.px(3) as f32 { (most - inside).ceil() as i32 + b.px(2) } else { 0 }
}
