//! Port of src/clicks.cpp
// Effects that a click on an empty spot of the bar starts. Every click is only a place, a number and an
// age: where each spark or ball is follows from those, so nothing is remembered between two pictures,
// and a click is forgotten when its time is over.
use crate::brush::*;
use crate::common::*;
use windows::Win32::System::SystemInformation::GetTickCount;

#[allow(dead_code)] // the whole list, also those that are only told apart by their number
mod kinds {
    pub const kRipple: i32 = 1;
    pub const kSparks: i32 = 2;
    pub const kConfetti: i32 = 3;
    pub const kWave: i32 = 4;
    pub const kLightning: i32 = 5;
    pub const kSplash: i32 = 6;
    pub const kBalls: i32 = 7;
    pub const kPixels: i32 = 8;
    pub const kHearts: i32 = 9;
    pub const kInk: i32 = 10;
    pub const kWhirl: i32 = 11;
    pub const kAnother: i32 = 12;
}
use kinds::*;
// How long each takes, and how far it reaches along a bar and, on a bar at the side, up and down; in 1/96 inch
struct Reach { time: f64, along: f32, up: f32, down: f32 }
const fn reach(time: f64, along: f32, up: f32, down: f32) -> Reach { Reach { time, along, up, down } }
static kPlays: [Reach; 12] = [
    reach(0.0, 0.0, 0.0, 0.0), reach(1.15, 340.0, 340.0, 340.0), reach(1.15, 210.0, 210.0, 420.0), reach(2.3, 230.0, 170.0, 640.0), reach(0.0, 0.0, 0.0, 0.0), reach(0.6, 290.0, 290.0, 290.0), reach(1.7, 300.0, 300.0, 760.0),
    reach(2.5, 340.0, 130.0, 1500.0), reach(1.1, 260.0, 260.0, 260.0), reach(1.7, 110.0, 150.0, 110.0), reach(1.7, 150.0, 150.0, 150.0), reach(1.45, 190.0, 190.0, 190.0)];
const kRush: f32 = 1250.0; // of the wave along the bar: its speed, and what it draws behind it
const kTail: f32 = 230.0;

type Click = OneClick;
fn sizeOf(b: &BarView, c: &Click) -> f32 { b.dpi as f32 / 96.0 * b.d.clickSize as f32 / 100.0 * c.strong }
fn timeOf(b: &BarView, c: &Click) -> f64 {
    if c.kind != kWave { return kPlays[c.kind as usize].time; }
    let far_ = max(c.at - b.at, b.at + b.len - c.at) * 96.0 / b.dpi as f32; // to the farther end of the bar
    (far_ / kRush) as f64 + 0.42
}
fn rgb(r: f32, g: f32, b: f32) -> Tone { Tone { r, g, b } }
const kWhite: Tone = Tone { r: 1.0, g: 1.0, b: 1.0 };

pub fn clickOn(b: &mut BarView, p: POINT) {
    static count: L<i32> = L::new(|| unsafe { (GetTickCount() & 0xFFFF) as i32 });
    static last: G<i32> = G::new(0);
    count.get(); // made at the first call, as in C++
    if b.d.clickShow == 0 || !moves(&b.d) { return; }
    let now = seconds();
    let side = b.side();
    let all = &mut b.clicks;
    // Quick clicks add up: each is a little larger than the one before
    all.row = if now - all.when < 0.6 { min(all.row + 1, 5) } else { 0 };
    all.when = now;
    if all.n as usize == kMostClicks {
        all.one.copy_within(1..all.n as usize, 0);
        all.n -= 1;
    }
    let mut c = Click::default();
    c.at = (b.from + (if side { p.y } else { p.x })) as f32;
    c.across = (if side { p.x } else { p.y }) as f32;
    c.strong = 1.0 + all.row as f32 * 0.12;
    let n = count.get().wrapping_add(1);
    count.set(n);
    c.seed = n.wrapping_mul(64);
    c.kind = b.d.clickShow;
    if c.kind == kAnother {
        c.kind = 1 + (chance(c.seed, 99) * (kAnother - 1) as f32) as i32;
        if c.kind == last.v() { c.kind = c.kind % (kAnother - 1) + 1; }
        last.set(c.kind);
    }
    all.one[all.n as usize] = c;
    all.n += 1;
    if !b.fxLive { b.fxAt = now; }
    b.fxLive = true;
    b.fxWait = 0.0;
}

pub fn stepClicks(b: &mut BarView, dt: f64) -> bool {
    if b.clicks.n == 0 { return false; }
    let dt = dt * (b.d.clickSpeed as f64 / 100.0);
    let mut k = 0;
    for i in 0..b.clicks.n as usize {
        b.clicks.one[i].age += dt;
        let c = b.clicks.one[i];
        if c.age < timeOf(b, &c) { b.clicks.one[k] = c; k += 1; }
    }
    b.clicks.n = k as i32;
    k > 0
}

pub fn clicksSpan(b: &BarView, lo: &mut i32, hi: &mut i32) -> bool {
    let (mut l, mut h) = (1e9f32, -1e9f32);
    for c in &b.clicks.one[..b.clicks.n as usize] {
        let u = sizeOf(b, c);
        let play = &kPlays[c.kind as usize];
        let mut before = play.along * u;
        let mut after = before;
        if b.side() { before = play.up * u; after = play.down * u; }
        if c.kind == kWave { after = max(c.age as f32 * kRush * b.dpi as f32 / 96.0, 62.0 * u); before = after; }
        l = min(l, c.at - before);
        h = max(h, c.at + after);
    }
    if l >= h { return false; }
    *lo = max(l, -1e6).floor() as i32 - 1;
    *hi = min(h, 1e6).ceil() as i32 + 1;
    true
}

pub fn clickHop(b: &BarView, a: &Act) -> f32 {
    if b.d.clickHop == 0 { return 0.0; }
    let mut up = 0.0f32;
    for c in &b.clicks.one[..b.clicks.n as usize] {
        if c.kind == kConfetti || (c.kind >= kBalls && c.kind <= kInk) { continue; } // these have no force
        let all = c.kind == kWave; // it goes to both ends of the bar and lifts every button
        let d = (a.at + a.len / 2.0 - c.at).abs() * 96.0 / b.dpi as f32;
        let t = c.age as f32 - (if c.kind == kWhirl { 0.75f32 } else { 0.0 }) - d / (if all { kRush } else { 900.0 });
        if t <= 0.0 || t >= 0.42 || (!all && d > 330.0) { continue; }
        let h = if t < 0.28 { 1.0 - (t / 0.14 - 1.0).abs() * (t / 0.14 - 1.0).abs() } else { 0.25 * (1.0 - ((t - 0.28) / 0.07 - 1.0).abs() * ((t - 0.28) / 0.07 - 1.0).abs()) }; // two hops, the second a small one
        up += h * 8.0 * sizeOf(b, c) * (if all { 0.8 } else { 1.0 - d / 330.0 });
    }
    up.round()
}

// ---- drawing ------------------------------------------------------------------------
struct Play<'a> { // one click on its way
    s: &'a Stage,
    x: f32, y: f32, u: f32, t: f32, k: f32, // where, in pixels; the size of 1/96 inch; its age in seconds, and from 0 to 1
    seed: i32, hue: i32,
    one: Tone, two: Tone, core: Tone, // core: the brightest part
}
impl Play<'_> {
    fn rnd(&self, i: i32, n: i32) -> f32 { chance(self.seed.wrapping_add(i * 7), n) }
    fn rnd2(&self, i: i32, n: i32, lo: f32, hi: f32) -> f32 { lo + (hi - lo) * self.rnd(i, n) } // rnd with limits
    fn tint(&self, i: i32, party: bool) -> Tone {
        if self.hue == 2 || (party && self.hue == 0) { return mix(rainbow(self.rnd(i, 40)), kWhite, 0.12); }
        mix(self.one, self.two, self.rnd(i, 40))
    }
    fn floor(&self) -> f32 { if self.s.side { 1e9 } else { self.s.h as f32 } } // a bar at the side has none
}
#[derive(Clone, Copy, Default)] struct Flight { x: f32, y: f32 }
// Thrown, slowed down by the air and pulled down
fn fly(vx: f32, vy: f32, drag: f32, g: f32, t: f32) -> Flight {
    let e = (1.0 - (-drag * t).exp()) / drag;
    Flight { x: vx * e, y: (vy - g / drag) * e + g / drag * t }
}
// s.px[(size_t)y * s.stride + x]
#[inline(always)] unsafe fn pixel(s: &Stage, x: i32, y: i32) -> &'static mut u32 { &mut *s.px.offset(y as isize * s.stride as isize + x as isize) }
fn square(s: &Stage, x: f32, y: f32, w: f32, h: f32, c: Tone, a: f32) {
    let (l, r) = (max(s.clip.left, x as i32), min(s.clip.right, (x + w) as i32));
    let (t, b) = (max(s.clip.top, y as i32), min(s.clip.bottom, (y + h) as i32));
    for j in t..b { for i in l..r { unsafe { put(pixel(s, i, j), c, a); } } }
}

fn ripple(p: &Play) {
    let s = p.s;
    let out = 1.0 - (1.0 - p.k) * (1.0 - p.k);
    let fade = (1.0 - p.k) * (1.0 - p.k);
    let reach = 318.0 * p.u;
    let wide = (9.0 + 14.0 * p.k) * p.u;
    let mut ring = [0.0f32; 3];
    let much = [0.85f32, 0.5, 0.28];
    for n in 0..3 { ring[n] = reach * out * (1.0 - n as f32 * 0.27); }
    let most = ring[0] + wide;
    let (l, r) = (max(s.clip.left, (p.x - most) as i32), min(s.clip.right, (p.x + most) as i32 + 1));
    let (top, end) = (max(s.clip.top, (p.y - most) as i32), min(s.clip.bottom, (p.y + most) as i32 + 1));
    for j in top..end {
        let px = s.px.wrapping_offset(j as isize * s.stride as isize);
        let dy = j as f32 + 0.5 - p.y;
        for i in l..r {
            let dx = i as f32 + 0.5 - p.x;
            let d = (dx * dx + dy * dy).sqrt();
            let mut a = 0.0f32;
            if d > most { continue; }
            for n in 0..3 {
                let q = 1.0 - (d - ring[n]).abs() / wide;
                if q > 0.0 { a += q * q * much[n]; }
            }
            if a > 0.0 { unsafe { put(&mut *px.offset(i as isize), if p.hue == 2 { rainbow(d / reach + p.seed as f32 * 0.013) } else { mix(p.one, p.two, min(1.0, d / reach)) }, min(1.0, a * fade)); } }
        }
    }
    dot(s, p.x, p.y, (10.0 + 40.0 * out) * p.u, p.core, 0.8 * fade * fade, true);
}
fn sparks(p: &Play, from: f32, many: i32) { // from 0 and 46 of them where C++ leaves these out
    let t = p.t - from;
    let k = clamp01(t / (1.1 - from));
    if t < 0.0 { return; }
    if t < 0.18 { dot(p.s, p.x, p.y, 46.0 * p.u, p.core, 0.9 * (1.0 - t / 0.18), true); }
    for i in 0..many {
        let turn = 6.2832 * (i as f32 + p.rnd(i, 1)) / many as f32;
        let v = p.rnd2(i, 2, 120.0, 640.0);
        let end = p.rnd2(i, 3, 0.7, 1.0);
        let left = 1.0 - k / end;
        if left <= 0.0 { continue; }
        let flat = 0.3f32;
        let vx = turn.cos() * v * (if p.s.side { flat } else { 1.0 });
        let vy = turn.sin() * v * (if p.s.side { 1.0 } else { flat }) - 45.0;
        let a = fly(vx, vy, 3.4, 150.0, t);
        let z = fly(vx, vy, 3.4, 150.0, max(0.0, t - 0.05));
        let blink = if left < 0.5 { 0.55 + 0.45 * wave(t * 60.0 + i as f32) } else { 1.0 };
        let c = p.tint(i, false);
        streak(p.s, p.x + z.x * p.u, p.y + z.y * p.u, p.x + a.x * p.u, p.y + a.y * p.u, 2.2 * p.u, c, 0.0, left.sqrt() * blink, true);
        dot(p.s, p.x + a.x * p.u, p.y + a.y * p.u, 2.1 * p.u, mix(c, p.core, 0.6), left.sqrt() * blink, false);
    }
}
fn confetti(p: &Play) {
    let fade = clamp01((1.0 - p.k) * 3.5);
    for i in 0..64 {
        let vx = p.rnd2(i, 1, -1.0, 1.0);
        let big = p.rnd2(i, 3, 3.2, 6.2) * p.u;
        let f = fly(vx * vx.abs() * 380.0 + p.rnd2(i, 4, -60.0, 60.0), p.rnd2(i, 2, -520.0, -90.0), 2.2, 620.0, p.t);
        let spin = p.t * p.rnd2(i, 5, 5.0, 13.0) + i as f32;
        let x = p.x + (f.x + 3.0 * wave(spin * 0.7)) * p.u;
        let mut y = p.y + f.y * p.u;
        let rest = p.floor() - big * 0.35;
        let lies = y > rest; // it stays where it fell
        if lies { y = rest; }
        let turn = if lies { 0.12 * (i % 3 - 1) as f32 } else { spin * 0.6 };
        let flat = if lies { 0.55 } else { 0.25 + 0.75 * wave(spin).abs() };
        let cx = turn.cos() * big / 2.0;
        let cy = turn.sin() * big / 2.0;
        let mut c = p.tint(i, true);
        if !lies { c = mix(c, kWhite, 0.35 * (1.0 - flat)); } // it catches the light when it turns
        streak(p.s, x - cx, y - cy, x + cx, y + cy, max(1.0, big * 0.62 * flat), c, fade, fade, true);
    }
}
fn rush(p: &Play) {
    let s = p.s;
    let at = if p.s.side { p.y } else { p.x };
    let front = p.t * kRush * p.s.u;
    let tail = kTail * p.s.u;
    let lo = if s.side { s.clip.top } else { s.clip.left };
    let hi = if s.side { s.clip.bottom } else { s.clip.right };
    let T = s.thick();
    for way in [-1, 1] {
        let a = (if way < 0 { at - front } else { max(at, at + front - tail) }) as i32;
        let z = (if way < 0 { min(at, at - front + tail) } else { at + front }) as i32;
        for i in max(lo, a)..min(hi, z) {
            let d = (i as f32 + 0.5 - at).abs();
            let q = 1.0 - (front - d) / tail; // 1 at the front, 0 where the tail ends
            if q <= 0.0 || q > 1.0 { continue; }
            let edge = min(1.0, (front - d) / (3.0 * s.u));
            let swing = 0.5 + 0.32 * wave(d / (26.0 * s.u)) * q;
            let body = 0.42 * q * q;
            let c = if p.hue == 2 { rainbow(d / (900.0 * s.u)) } else { mix(p.two, p.one, q) };
            for up in 0..T {
                let line = 1.0 - ((up as f32 + 0.5) / T as f32 - swing).abs() * T as f32 / (5.0 * s.u);
                let a2 = body * edge + (if line > 0.0 { line * line * q * edge * 0.9 } else { 0.0 });
                unsafe { put(&mut *s.at(i, up), if line > 0.0 { mix(c, p.core, line * q) } else { c }, min(1.0, a2)); }
            }
        }
    }
    let flash = 1.0 - p.t / 0.35;
    if flash > 0.0 { dot(s, p.x, p.y, 60.0 * p.u, p.core, flash * 0.7, true); }
}
fn lightning(p: &Play) {
    let s = p.s;
    let again = (p.t / 0.055) as i32; // it jumps to another path that often
    let grown = min(1.0, p.t / 0.07);
    let fade = (1.0 - p.k) * (0.65 + 0.35 * chance(p.seed.wrapping_add(again), 5));
    let T = s.thick() as f32;
    let at = if s.side { p.y } else { p.x };
    let mid = if s.side { p.x } else { p.y };
    let bolt = |a0: f32, c0: f32, a1: f32, c1: f32, thick: f32, a: f32| {
        let (x0, y0) = if s.side { (c0, a0) } else { (a0, c0) };
        let (x1, y1) = if s.side { (c1, a1) } else { (a1, c1) };
        let (dx, dy) = (x1 - x0, y1 - y0);
        let per = 1.0 / max(0.01, dx * dx + dy * dy);
        let R = thick * 2.75 + 0.5;
        let (l, e) = (max(s.clip.left, (min(x0, x1) - R) as i32), min(s.clip.right - 1, (max(x0, x1) + R) as i32));
        let (t, b) = (max(s.clip.top, (min(y0, y1) - R) as i32), min(s.clip.bottom - 1, (max(y0, y1) + R) as i32));
        for j in t..b + 1 {
            for i in l..e + 1 { // a bright line and the glow around it, in one go
                let (px, py) = (i as f32 + 0.5 - x0, j as f32 + 0.5 - y0);
                let k = clamp01((px * dx + py * dy) * per);
                let (qx, qy) = (px - k * dx, py - k * dy);
                let d2 = qx * qx + qy * qy;
                if d2 >= R * R { continue; }
                let d = d2.sqrt();
                let line = clamp01(thick / 2.0 + 0.5 - d);
                let glow = 1.0 - d / R;
                unsafe { put(pixel(s, i, j), if line > 0.0 { mix(p.one, p.core, line) } else { p.one }, a * max(line, 0.6 * glow * glow)); }
            }
        }
    };
    for way in [-1i32, 1] {
        for arm in 0..2i32 {
            let (mut a0, mut c0) = (at, mid);
            let step = 13.0 * p.u;
            let n = ((if arm != 0 { 12.0f32 } else { 21.0 }) * grown) as i32;
            for i in 0..n {
                let r = chance(p.seed.wrapping_add(again * 31 + i * 5 + arm * 400), way + 8);
                let a1 = a0 + way as f32 * step * (0.6 + 0.8 * chance(p.seed.wrapping_add(again * 17 + i), 3 + arm));
                let mut c1 = T * (0.1 + 0.8 * r);
                let a = fade * (1.0 - 0.75 * i as f32 / 21.0);
                if i < 2 { c1 = mid + (c1 - mid) * 0.5; }
                if (a1 - at).abs() > 275.0 * p.u { break; }
                bolt(a0, c0, a1, c1, (if arm != 0 { 1.1 } else { 1.9 }) * p.u, a * (if arm != 0 { 0.6 } else { 1.0 }));
                if arm == 0 && chance(p.seed.wrapping_add(again * 13 + i), 9) < 0.28 { bolt(a1, c1, a1 + (way * 9) as f32 * p.u, c1 + (if c1 < T / 2.0 { 13.0 } else { -13.0 }) * p.u, 0.9 * p.u, a * 0.6); }
                a0 = a1;
                c0 = c1;
            }
        }
    }
    dot(s, p.x, p.y, 62.0 * p.u, p.one, 0.55 * fade, true);
    dot(s, p.x, p.y, 20.0 * p.u, p.core, fade, true);
}
fn splash(p: &Play) {
    let s = p.s;
    let at = if s.side { p.y } else { p.x };
    let drain = 1.0 - smooth((p.k - 0.45) / 0.55);
    let spread = (40.0 + 250.0 * smooth(p.t / 0.8)) * p.u;
    let lo = max(if s.side { s.clip.top } else { s.clip.left }, (at - spread) as i32);
    let hi = min(if s.side { s.clip.bottom } else { s.clip.right }, (at + spread) as i32 + 1);
    let T = s.thick();
    for i in lo..hi { // the water that is left, with waves running outwards
        let d = (i as f32 + 0.5 - at).abs();
        let in_ = smooth((1.0 - d / spread) * 2.2);
        let x = d / p.u;
        let high = (9.0 + 13.0 * (-p.t * 1.7).exp() * wave(x * 0.085 - p.t * 13.0 + 1.2) + 26.0 * (-p.t * 6.0 - x * x / 900.0).exp()) * in_ * drain * p.u;
        let mut up = 0;
        while up < T && (up as f32) < high {
            let left = high - up as f32;
            let crest = clamp01(1.0 - left / (3.5 * p.u));
            let deep = up as f32 / T as f32 * 1.6;
            unsafe {
                let to = if s.side { &mut *s.at(i, up) } else { pixel(s, i, s.h - 1 - up) };
                put(to, mix(mix(mix(p.two, p.one, 0.45), p.one, if deep > 1.0 { 1.0 } else { deep }), p.core, crest * 0.75), clamp01(left) * (0.55 + 0.35 * crest));
            }
            up += 1;
        }
    }
    for i in 0..26 {
        let vx = p.rnd2(i, 1, -1.0, 1.0) * 260.0;
        let f = fly(vx, p.rnd2(i, 2, -400.0, -140.0), 1.1, 900.0, p.t);
        let y = p.y + f.y * p.u;
        let r = p.rnd2(i, 3, 1.6, 3.6) * p.u;
        if y > p.floor() - r || p.k > 0.9 { continue; }
        let c = p.tint(i, false);
        dot(s, p.x + f.x * p.u, y, r, c, 0.9 * drain, false);
        dot(s, p.x + f.x * p.u - r * 0.3, y - r * 0.3, r * 0.5, p.core, 0.8 * drain, true);
    }
}
fn bounced(mut h: f32, mut v: f32, g: f32, mut t: f32) -> f32 { // the height of a ball that starts at h with the speed v upwards
    for _ in 0..14 {
        let land = (v * v + 2.0 * g * h).sqrt();
        let lasts = (v + land) / g;
        if t < lasts { return h + v * t - g * t * t / 2.0; }
        t -= lasts;
        h = 0.0;
        v = land * 0.76;
    }
    0.0
}
fn balls(p: &Play) {
    let fade = clamp01((1.0 - p.k) * 5.0);
    let g = 950.0f32;
    for i in 0..12 {
        let r = p.rnd2(i, 1, 3.6, 7.0) * p.u;
        let vx = p.rnd2(i, 2, -1.0, 1.0);
        let e = (1.0 - (-0.9 * p.t).exp()) / 0.9;
        let mut x = p.x + vx * 330.0 * e * p.u;
        let y;
        let v = p.rnd2(i, 3, 60.0, 270.0);
        if p.s.side { // it falls along the bar and bounces off its sides
            y = p.y + fly(0.0, -v, 0.7, 560.0, p.t).y * p.u;
            let room = max(1.0, p.s.w as f32 - 2.0 * r);
            let q = (x - r).abs() % (2.0 * room);
            x = r + (if q > room { 2.0 * room - q } else { q });
        } else { y = p.floor() - r - bounced(max(0.0, (p.floor() - r - p.y) / p.u), v, g, p.t) * p.u; }
        let c = p.tint(i, true);
        dot(p.s, x, y, r + 0.5, mix(c, rgb(0.0, 0.0, 0.0), 0.18), fade, false);
        dot(p.s, x - r * 0.1, y - r * 0.12, r * 0.85, c, fade, false);
        dot(p.s, x - r * 0.32, y - r * 0.36, r * 0.55, kWhite, 0.75 * fade, true);
    }
}
fn pixels(p: &Play) {
    let s = p.s;
    let cell = max(3.0, (7.0 * p.u).round());
    let front = 330.0 * p.u * (1.0 - (1.0 - p.k) * (1.0 - p.k));
    let reach = 250.0 * p.u;
    let i0 = (max(s.clip.left as f32, p.x - reach) / cell).floor() as i32;
    let i1 = (min(s.clip.right as f32, p.x + reach) / cell) as i32;
    let j0 = (max(s.clip.top as f32, p.y - reach) / cell).floor() as i32;
    let j1 = (min(s.clip.bottom as f32, p.y + reach) / cell) as i32;
    for j in j0..=j1 {
        for i in i0..=i1 {
            let dx = (i as f32 + 0.5) * cell - p.x;
            let dy = (j as f32 + 0.5) * cell - p.y;
            let d = (dx * dx + dy * dy).sqrt();
            let r = chance(p.seed.wrapping_add(i * 131), j + 77);
            let q = (front - d) / p.u - r * 46.0; // how long ago the ring came by, in its own measure
            if q < 0.0 || d > reach { continue; }
            let a = (1.0 - q / (34.0 + 60.0 * r)) * clamp01((1.0 - d / reach) * 3.0);
            if a <= 0.0 { continue; }
            let in_ = cell * 0.5 * (1.0 - min(1.0, a * 1.25)) + 0.5;
            let c = if p.hue == 2 { rainbow(d / reach + r * 0.2) } else { mix(p.one, p.two, r) };
            square(s, i as f32 * cell + in_, j as f32 * cell + in_, cell - 2.0 * in_ + 0.5, cell - 2.0 * in_ + 0.5, if q < 9.0 { mix(c, p.core, 1.0 - q / 9.0) } else { c }, min(1.0, a * 1.2));
        }
    }
}
fn heart(s: &Stage, x: f32, y: f32, r: f32, c: Tone, a: f32) {
    let reach = r * 1.25;
    for j in max(s.clip.top, (y - reach) as i32)..min(s.clip.bottom - 1, (y + reach) as i32) + 1 {
        for i in max(s.clip.left, (x - reach) as i32)..min(s.clip.right - 1, (x + reach) as i32) + 1 {
            let mut in_ = 0;
            for n in 0..9 { // nine points in every pixel make a soft outline
                let hx = (i as f32 + ((n % 3) as f32 + 0.5) / 3.0 - x) / r;
                let hy = -(j as f32 + ((n / 3) as f32 + 0.5) / 3.0 - y) / r + 0.1;
                let q = hx * hx + hy * hy - 1.0;
                in_ += (q * q * q - hx * hx * hy * hy * hy <= 0.0) as i32;
            }
            if in_ != 0 { unsafe { put(pixel(s, i, j), c, a * in_ as f32 / 9.0); } }
        }
    }
}
fn hearts(p: &Play) {
    for i in 0..13 {
        let late = p.rnd(i, 1) * 0.55 * (if i > 0 { 1.0 } else { 0.0 });
        let t = p.t - late;
        let lasts = 1.1f32;
        if t < 0.0 || t > lasts { continue; }
        let q = t / lasts;
        let pop = if q < 0.15 { q / 0.15 * 1.15 } else { 1.15 - 0.15 * smooth((q - 0.15) / 0.1) };
        let side = if i != 0 { p.rnd2(i, 2, -1.0, 1.0) * 78.0 } else { 0.0 };
        let x = p.x + ((if p.s.side { side * 0.2 } else { side }) + 5.0 * wave(t * 5.0 + i as f32)) * p.u;
        let y = p.y + ((if p.s.side { side } else { 0.0 }) + p.rnd2(i, 3, -3.0, 13.0) - p.rnd2(i, 4, 20.0, 38.0) * t) * p.u;
        let r = (if i != 0 { p.rnd2(i, 5, 4.0, 8.5) } else { 11.0 }) * p.u * pop;
        let c = if p.hue != 0 { p.tint(i, false) } else { mix(rgb(1.0, 0.18, 0.36), rgb(1.0, 0.5, 0.68), p.rnd(i, 40)) };
        heart(p.s, x, y, r, c, clamp01((1.0 - q) * 2.6));
    }
}
fn ink(p: &Play) {
    let out = 1.0 - (-p.t * 4.0).exp();
    let fade = clamp01((1.0 - p.k) * 1.6);
    for i in 0..20 {
        let turn = 6.2832 * p.rnd(i, 1) + p.t * p.rnd2(i, 2, -0.8, 0.8);
        let far_ = (if i % 2 != 0 { 100.0 } else { 45.0 }) * p.rnd2(i, 3, 0.1, 1.0) * out;
        let r = p.rnd2(i, 4, 14.0, 34.0) * (0.25 + 0.75 * out) * (1.0 - 0.35 * p.k);
        dot(p.s, p.x + turn.cos() * far_ * (if p.s.side { 0.4 } else { 1.0 }) * p.u, p.y + turn.sin() * far_ * (if p.s.side { 1.0 } else { 0.4 }) * p.u, r * p.u, p.tint(i, false), 0.62 * fade, true);
    }
}
fn whirl(p: &Play) {
    let turnIn = 0.75f32; // seconds until everything is in the middle; then it bursts
    let T = p.s.thick() as f32 * 0.44;
    let k = p.t / turnIn;
    if k < 1.0 {
        let at = |i: i32, k: f32| -> Flight {
            let r = p.rnd2(i, 1, 60.0, 175.0) * p.u * (1.0 - k * k);
            let a = 6.2832 * p.rnd(i, 2) + 9.0 * k * k + 3.0 * k;
            let flat = min(r, T);
            Flight { x: p.x + a.cos() * (if p.s.side { flat } else { r }), y: p.y + a.sin() * (if p.s.side { r } else { flat }) }
        };
        for i in 0..44 {
            let a = min(1.0, k * 4.0);
            let mut was = Flight::default();
            for n in 0..4 { // its trail is bent, so it is four short pieces
                let now = at(i, max(0.0, k - (3 - n) as f32 * 0.035));
                if n != 0 { streak(p.s, was.x, was.y, now.x, now.y, 2.2 * p.u, p.tint(i, false), a * (n - 1) as f32 / 3.0, a * n as f32 / 3.0, true); }
                was = now;
            }
        }
        dot(p.s, p.x, p.y, (6.0 + 26.0 * k * k) * p.u, p.core, 0.8 * k, true);
        return;
    }
    sparks(p, turnIn, 40);
}

pub fn paintClicks(b: &BarView, s: &Stage) {
    static how: [Option<fn(&Play)>; 12] = [None, Some(ripple), Some(|p| sparks(p, 0.0, 46)), Some(confetti), Some(rush), Some(lightning), Some(splash), Some(balls), Some(pixels), Some(hearts), Some(ink), Some(whirl)];
    if b.clicks.n == 0 { return; }
    let d = &b.d;
    let one = if d.clickHue == 1 && d.click1 != 0 { tone(colourOf(d.click1)) } else { tone(b.theme.accent) };
    let two = if d.clickHue == 1 && d.click2 != 0 { tone(colourOf(d.click2)) } else { turned(one, 0.14) };
    for c in &b.clicks.one[..b.clicks.n as usize] {
        let along = c.at - b.at;
        let mut p = Play {
            s, x: if s.side { c.across } else { along }, y: if s.side { along } else { c.across }, u: sizeOf(b, c), t: c.age as f32, k: clamp01((c.age / timeOf(b, c)) as f32), seed: c.seed, hue: d.clickHue,
            one, two, core: if s.light { mix(one, kWhite, 0.25) } else { mix(one, kWhite, 0.75) },
        };
        if d.clickHue == 2 { p.one = rainbow(c.seed as f32 * 0.0137); p.two = rainbow(c.seed as f32 * 0.0137 + 0.2); p.core = mix(p.one, kWhite, if s.light { 0.25 } else { 0.75 }); }
        if let Some(play) = how[c.kind as usize] { play(&p); }
    }
}
