//! Port of src/follow.cpp
// Effects that follow the mouse along the bar. Most of them grow from one thing: the warmth that the mouse leaves
// behind where it passes, which fades by itself. When nothing changes any more, no more pictures are drawn.
use crate::brush::*;
use crate::common::*;

const kLight: i32 = 1;
const kComet: i32 = 2;
const kWater: i32 = 3;
const kSparks: i32 = 4;
const kGrass: i32 = 5;
const kDots: i32 = 6;
const kColumns: i32 = 7;
const kLightning: i32 = 8;
const kFire: i32 = 9;
const kBubbles: i32 = 10;
const kColours: i32 = 11;
const kCat: i32 = 12; // Rusty
const kFrog: i32 = 13; // Kumek
const kBoth: i32 = 14;
const kCell: f32 = 4.0; // units between two points of warmth
const kMostBits: usize = 220;

fn restless(kind: i32) -> bool { kind == kLightning || kind == kFire } // moves also under a resting mouse, but not for ever
fn warms(kind: i32) -> bool { kind != kComet && kind != kSparks && kind != kLightning && kind != kBubbles && kind != kColours && !lives(kind) }
fn lives(kind: i32) -> bool { kind == kCat || kind == kFrog || kind == kBoth } // an animal, which stays on the bar
fn thickOf(b: &BarView) -> f32 { (if b.side() { b.size.cx } else { b.size.cy }) as f32 * 96.0 / b.dpi as f32 }
fn rgb(r: f32, g: f32, b: f32) -> Tone { Tone { r, g, b } }

// ---- one step -----------------------------------------------------------------------
fn stepWarmth(f: &mut Follow, from: f32, to: f32, reach: f32, fades: f32, dt: f64, length: f32, in_: bool) -> bool {
    f.heat.resize((length / kCell) as usize + 2, 0.0);
    let (lo, hi) = (min(from, to), max(from, to));
    let quick = 1.0 - ((-dt) as f32 / 0.05).exp();
    let slow = 1.0 - ((-dt) as f32 / fades).exp();
    let mut moving = false;
    for (i, v) in f.heat.iter_mut().enumerate() {
        let x = i as f32 * kCell;
        let d = if x < lo { lo - x } else if x > hi { x - hi } else { 0.0 };
        let goal = if in_ { smooth(1.0 - d / reach) } else { 0.0 };
        if *v == goal { continue; }
        *v += (goal - *v) * (if goal > *v { quick } else { slow });
        if (goal - *v).abs() < 0.006 { *v = goal; } else { moving = true; }
    }
    moving
}
fn stepWater(f: &mut Follow, to: f32, moved: f32, dt: f64, thick: f32, in_: bool) -> bool { // a row of points that pull at their neighbours
    let n = f.heat.len();
    f.high.resize(n, 0.0);
    f.pace.resize(n, 0.0);
    let times = max(1, (dt / 0.006).ceil() as i32);
    let h = dt as f32 / times as f32;
    let mut most = 0.0f32;
    let push = if in_ { min(26.0, moved.abs() / dt as f32 * 0.035) } else { 0.0 };
    for _ in 0..times {
        for i in 0..n {
            let l = f.high[if i != 0 { i - 1 } else { i }];
            let r = f.high[if i + 1 < n { i + 1 } else { i }];
            let d = (i as f32 * kCell - to) / 26.0;
            let mut a = (l + r - 2.0 * f.high[i]) * 4200.0 - f.high[i] * 14.0 - f.pace[i] * 2.4;
            if push != 0.0 && d > -1.0 && d < 1.0 { a += push * 480.0 * d * (1.0 - d * d) * (if moved < 0.0 { -1.0 } else { 1.0 }); } // up before it, down behind it
            f.pace[i] += a * h;
        }
        for i in 0..n { f.high[i] = max(-thick * 0.35, min(thick * 0.45, f.high[i] + f.pace[i] * h)); }
    }
    for i in 0..n { most = max(most, max(f.high[i].abs(), f.pace[i].abs() * 0.06)); }
    if most > 0.12 { return true; }
    f.high.fill(0.0);
    f.pace.fill(0.0);
    false
}
/// ends: how near to them it may come without being cut off
fn stepCat(f: &mut Follow, to: f32, dt: f64, in_: bool, size: f32, ends: (f32, f32)) {
    let within = |x: f32| max(ends.0, min(ends.1, x));
    let to = within(to);
    let far_ = to - f.x;
    let side = if far_ < 0.0 { -1.0f32 } else { 1.0 };
    let gap = 13.0 * size;
    let mut goal = 0.0f32;
    if in_ && far_.abs() > gap { goal = side * min(620.0, 40.0 + (far_.abs() - gap) * 5.0); }
    f.speed += (goal - f.speed) * (1.0 - ((-dt) as f32 / 0.09).exp());
    if goal == 0.0 && f.speed.abs() < 6.0 { f.speed = 0.0; }
    f.x = within(f.x + f.speed * dt as f32);
    f.way += f.speed.abs() * dt as f32;
    if f.speed.abs() > 12.0 { f.debt = if f.speed < 0.0 { -1.0 } else { 1.0 }; f.still = 0.0; } // debt: the way it looks
}

const kSleep: f32 = 7.0; // seconds without a step until they sleep
const kFly: f32 = 2.0; // the frog sits for so long, then a fly comes
const kCaught: f32 = kFly + 1.3;
const kGulp: f32 = kCaught + 0.24;
/// One square of the animals, in pixels; thick: of the bar, in pixels too
fn squareOf(b: &BarView, thick: i32) -> i32 {
    let q = lround((thick as f32 * 0.062 * b.d.followSize as f32 / 100.0) as f64);
    min(max(1, q), max(1, thick / (kTall + 1)))
}
/// q: one of its squares, in units. False when it will not move again by itself; wait: seconds until something changes
fn stepFrog(f: &mut Follow, mouse: f32, dt: f64, in_: bool, size: f32, q: f32, length: f32, wait: &mut f32) -> bool {
    let both = f.kind == kBoth;
    let look = if f.debt < 0.0 { -1.0f32 } else { 1.0 }; // of the cat
    let bed = both && f.speed == 0.0 && f.still >= kSleep + 0.6; // the cat sleeps, and its back is warm
    let fits = |x: f32| x >= 6.0 * q && x <= length - 6.0 * q;
    let (goal, near_) = if bed { (f.x - 2.5 * q * look, 0.5 * q) } else if both {
        let cat = if f.speed == 0.0 || !in_ { f.x } else { mouse - 13.0 * size * look };
        (if fits(cat + 15.0 * q * look) { cat + 15.0 * q * look } else { cat - 15.0 * q * look }, 4.0 * q)
    } else { (max(6.0 * q, min(length - 6.0 * q, mouse)), 13.0 * size) };
    let catX = f.x;
    let g = &mut f.frog;
    if !g.there { *g = Frog { there: true, x: goal, ..Default::default() }; }
    if g.lasts > 0.0 {
        g.done += min(dt, 0.05) as f32 / g.lasts;
        let k = min(1.0, g.done);
        g.x = g.from + (g.to - g.from) * k;
        g.up = g.low + ((if g.onCat { 5.0 } else { 0.0 }) - g.low) * k + 4.0 * k * (1.0 - k) * g.arc;
        if k >= 1.0 { g.lasts = 0.0; g.still = 0.0; if both { g.left = if g.onCat { look < 0.0 } else { g.x < catX }; } }
    } else {
        g.still += dt as f32;
        let far_ = goal - g.x;
        if g.still > 0.07 && (g.onCat != bed || ((both || in_) && far_.abs() > near_)) {
            let mut way = far_;
            if !both { way -= far_.signum() * near_ * 0.8; }
            let most = max(24.0 * q, min(240.0, way.abs() * 0.55)); // the farther, the longer its leaps
            if way.abs() > most * 1.25 { way = most * way.signum(); }
            g.from = g.x;
            g.to = g.x + way;
            g.low = g.up;
            g.arc = min(8.0, 3.0 + way.abs() / q / 7.0);
            g.lasts = 0.22 + 0.0007 * way.abs();
            g.done = 0.0;
            g.left = way < 0.0;
            g.onCat = bed;
        }
    }
    let t = g.still;
    let ends = if g.onCat { 0.8 } else { kSleep };
    let beat = (t + 1.1) % 3.1;
    *wait = if g.lasts > 0.0 || t < 0.2 { 0.0 } else if g.onCat { ends - t } else if t >= kFly && t < kGulp + 0.3 { 0.02 } else if t >= 4.4 && t < 6.0 { 0.05 } else {
        let next = if t < kFly { kFly } else if t < 4.4 { 4.4 } else { ends };
        min(next + 0.001 - t, if beat < 2.9 { 2.901 - beat } else { 3.101 - beat })
    };
    if both { *wait = min(*wait, 0.1); }
    g.lasts > 0.0 || t < ends || (both && !g.onCat)
}

pub fn followStirs(b: &BarView) -> bool {
    let f = &b.follow;
    let here = b.mouseAcross >= 0.0;
    here != f.in_ || (here && (b.mouse * 96.0 / b.dpi as f32 - f.seenX).abs() > 0.05)
}

// The two lambdas of stepFollow, with their statics
static g_seed: G<i32> = G::new(0);
static g_n: G<i32> = G::new(0);
fn addBit(f: &mut Follow, bx: f32, by: f32, vx: f32, vy: f32, life: f32, s: f32) {
    if f.bits.len() >= kMostBits { f.bits.remove(0); }
    g_seed.set(g_seed.v().wrapping_add(1));
    f.bits.push(Bit { x: bx, y: by, vx, vy, age: 0.0, life, size: s, seed: g_seed.v() & 0xFFFF });
}
fn any() -> f32 {
    g_n.set(g_n.v().wrapping_add(1));
    chance(g_n.v() & 0xFFFFF, 77)
}

pub fn stepFollow(b: &mut BarView, dt: f64) -> bool {
    let thick = thickOf(b);
    let square = squareOf(b, if b.side() { b.size.cx } else { b.size.cy }) as f32 * 96.0 / b.dpi as f32;
    let d = &b.d;
    let f = &mut b.follow;
    if f.kind != d.follow { *f = Follow::default(); f.kind = d.follow; }
    if d.follow == 0 { return false; }
    let u = b.dpi as f32 / 96.0;
    let length = b.space as f32 / u;
    let size = d.followSize as f32 / 100.0;
    let stay = d.followStay as f32 / 100.0;
    let step = dt as f32;
    let here = b.mouseAcross >= 0.0;
    let (mut x, mut up) = (b.mouse / u, b.mouseAcross / u);
    if d.edge == 0 || d.edge == 3 { up = thick - up; }
    if !here { x = f.seenX; up = f.seenUp; }
    let first = here && !f.in_;
    if first { // it comes in where the mouse does
        if !lives(d.follow) || f.fade <= 0.0 { f.x = x; f.up = up; }
        f.seenX = x;
        f.seenUp = up;
    }
    f.in_ = here;
    let (dx, dy) = (x - f.seenX, up - f.seenUp);
    let moved = (dx * dx + dy * dy).sqrt();
    let wasX = f.x;
    f.still = if !lives(d.follow) && (moved > 0.05 || first) { 0.0 } else { f.still + step }; // a cat minds only its own steps
    f.seenX = x;
    f.seenUp = up;
    f.t += step;
    let on = here && !(restless(d.follow) && f.still > 20.0);
    let mut moving = false;
    let fade = if on { 1.0f32 } else { 0.0 };
    if !lives(d.follow) && f.fade != fade { f.fade = if on { min(1.0, f.fade + step / 0.12) } else { max(0.0, f.fade - step / (0.25 * max(1.0, stay))) }; moving = true; }
    if lives(d.follow) {
        if here { f.fade = 1.0; } // once there, it stays
        if f.fade <= 0.0 { return false; }
        let (mut wait, mut more) = (1e9f32, false);
        if d.follow != kFrog {
            stepCat(f, x, min(dt, 0.05), here, size, (8.0 * square, length - 8.0 * square));
            let beat = f.still % 2.6;
            if f.still < kSleep { wait = if f.speed != 0.0 { 0.0 } else { min(kSleep - f.still, if beat < 2.4 { 2.401 - beat } else { 2.601 - beat }) }; more = true; } // to the next time it blinks
        }
        if d.follow != kCat {
            let mut w = 0.0;
            if stepFrog(f, x, dt, here, size, square, length, &mut w) { wait = min(wait, w); more = true; }
        }
        f.wait = if more { max(0.0, wait) } else { 0.0 };
        return more;
    }
    f.way += moved;
    let quick = 1.0 - (-step / 0.035).exp();
    f.x += (x - f.x) * quick;
    f.up += (up - f.up) * quick;
    if (x - f.x).abs() + (up - f.up).abs() < 0.15 { f.x = x; f.up = up; } else { moving = true; }
    let speed = dx / step;
    f.speed += (speed - f.speed) * (1.0 - (-step / 0.09).exp());
    if f.speed.abs() < 4.0 && speed == 0.0 { f.speed = 0.0; } else { moving = true; }

    if warms(d.follow) {
        let reach = (match d.follow { kLight => 130.0f32, kWater => 120.0, kGrass => 105.0, kFire => 62.0, _ => 95.0 }) * size;
        let to = f.x;
        moving |= stepWarmth(f, wasX, to, reach, (if d.follow == kWater { 0.55f32 } else if d.follow == kFire { 0.3 } else { 0.38 }) * stay, dt, length, on);
    }
    if d.follow == kWater { moving |= stepWater(f, x, dx, dt, thick, here); }

    // Bits that live on their own.
    // The C++ calls any() several times among the arguments of one add(). Which call comes first is up to the compiler: cl works them out
    // from the last argument to the first, and within vx the second product before the first. So that every bit is the same, so does this.
    if d.follow == kComet && on && (first || f.still < 0.3) && f.bits.last().map_or(true, |p| (p.x - f.x).abs() + (p.y - f.up).abs() > 1.5) {
        let (fx, fup) = (f.x, f.up);
        addBit(f, fx, fup, 0.0, 0.0, 0.5 * stay, 1.0);
    }
    if d.follow == kSparks {
        f.debt = min(40.0, f.debt + moved / 5.0);
        while f.debt >= 1.0 {
            let k = any();
            let s = 0.7 + 0.9 * any();
            let life = (0.45 + 0.75 * any()) * stay;
            let vy = 25.0 + 95.0 * any();
            let aside = 110.0 * (any() - 0.5);
            let vx = speed * 0.1 * any() + aside;
            addBit(f, x - dx * k, up - dy * k, vx, vy, life, s);
            f.debt -= 1.0;
        }
    }
    if d.follow == kBubbles {
        f.debt = min(20.0, f.debt + moved / 13.0 + (if on && f.still < 6.0 { step * 5.0 } else { 0.0 }));
        while f.debt >= 1.0 {
            let k = any();
            let s = 1.6 + 4.6 * k * any();
            let vy = 14.0 + 30.0 * any();
            let vx = 10.0 * (any() - 0.5);
            let bx = x - dx * k + 26.0 * size * (any() - 0.5);
            addBit(f, bx, up - dy * k - 4.0, vx, vy, 3.0 * stay, s);
            f.debt -= 1.0;
        }
        moving |= on && f.still < 6.0;
    }
    if d.follow == kFire && on {
        f.debt = min(8.0, f.debt + step * 16.0 + moved / 30.0);
        while f.debt >= 1.0 {
            let s = 0.6 + 0.6 * any();
            let life = 0.4 + 0.6 * any();
            let vy = 25.0 + 45.0 * any();
            let vx = f.speed * 0.08 + 20.0 * (any() - 0.5);
            let by = 3.0 + 5.0 * any();
            let bx = f.x + 70.0 * size * (any() - 0.5);
            addBit(f, bx, by, vx, vy, life, s);
            f.debt -= 1.0;
        }
    }
    for p in f.bits.iter_mut() {
        p.age += step;
        if d.follow == kSparks {
            p.vy -= 260.0 * step;
            if p.y < 1.0 && p.vy < 0.0 { p.y = 1.0; p.vy *= -0.45; p.vx *= 0.7; } // they bounce on the ground
        }
        p.x += p.vx * step;
        p.y += p.vy * step;
        if d.follow == kBubbles && p.y > thick + 6.0 { p.age = p.life; }
    }
    f.bits.retain(|p| !(p.age >= p.life));
    moving || !f.bits.is_empty() || (restless(d.follow) && on)
}

pub fn followSpan(b: &BarView, lo: &mut i32, hi: &mut i32) -> bool {
    let f = &b.follow;
    if f.kind == 0 || (f.fade <= 0.0 && f.bits.is_empty() && f.heat.is_empty()) { return false; }
    let u = b.dpi as f32 / 96.0;
    let size = b.d.followSize as f32 / 100.0;
    let (mut l, mut h) = (1e9f32, -1e9f32);
    let mut add = |x: f32, r: f32| { l = min(l, x - r); h = max(h, x + r); };
    if f.kind == kColours { *lo = 0; *hi = b.space; return f.fade > 0.0; }
    if lives(f.kind) {
        let q = squareOf(b, if b.side() { b.size.cx } else { b.size.cy }) as f32 / u;
        if f.kind != kFrog { add(f.x, 9.0 * q); }
        if f.kind != kCat { add(f.frog.x, if f.frog.still > kFly && f.frog.still < kGulp && !f.frog.onCat { 19.0 * q } else { 7.0 * q }); } // with the fly
    }
    if f.fade > 0.0 && f.kind == kComet { add(f.x, 30.0 * size); }
    if f.fade > 0.0 && f.kind == kLightning { add(f.x, 190.0 * size); }
    let air = if f.kind == kGrass { 16.0f32 } else if f.kind == kDots { 14.0 } else if f.kind == kWater { 24.0 } else { kCell * 2.0 };
    for i in 0..f.heat.len() { if f.heat[i] > 0.01 || (i < f.high.len() && f.high[i].abs() > 0.25) { add(i as f32 * kCell, air); } }
    for p in &f.bits { add(p.x, 12.0 * max(1.0, size)); }
    if h < l { return false; }
    *lo = (l * u).floor() as i32;
    *hi = (h * u).ceil() as i32;
    true
}

// ---- pictures ------------------------------------------------------------------------
static kCats: [&str; 4] = [ // looking right: two steps, sitting, sleeping. # fur, + light fur, o eye, = stripe
    concat!(
    "................",
    ".#..........#.#.",
    "#...........###.",
    "#..........##o##",
    ".#=##=##=######+",
    "..#############.",
    "..###########+..",
    "..###+++++###...",
    ".##.##....#.##..",
    "##...........##."),
    concat!(
    "................",
    "............#.#.",
    "............###.",
    "##.........##o##",
    "..#=##=##=#####+",
    "..#############.",
    "..###########+..",
    "..###+++++###...",
    "...##.#..##.#...",
    "....###...##...."),
    concat!(
    "........#.#.....",
    "........###.....",
    ".......##o##....",
    ".......#####+...",
    "......#####.....",
    ".....#=###+.....",
    "....#=####+.....",
    "#...######+.....",
    "#..#=#####+.....",
    ".#########.##..."),
    concat!(
    "................",
    "................",
    "................",
    "................",
    "................",
    "....#####..#.#..",
    "..##=##=####=##.",
    ".#############+.",
    ".##############.",
    "..###########++."),
];
// The frog, looking right: sitting, in the air, sleeping. # skin, = spot, + belly, w and o its eye, a mouth
const kLong: i32 = 12;
const kTall: i32 = 10; // of the cat
static kFrogs: [&str; 3] = [
    concat!(
    ".......##...",
    "......#ww#..",
    "......#wo##.",
    "...#########",
    "..#=####aaaa",
    ".####=##+++.",
    ".#######+++.",
    "##.####..##."),
    concat!(
    "........##..",
    ".......#ww#.",
    "......##wo##",
    "....########",
    "..##=###aaaa",
    ".####=##+++.",
    "##..###+..##",
    "#.........#."),
    concat!(
    "............",
    "............",
    ".......##...",
    "...########.",
    "..#=##=aa=##",
    ".####=###aaa",
    ".#######+++.",
    "##.####..##."),
];
fn square(s: &Stage, q: i32, x: i32, up: i32, c: Tone, a: f32) { // x, up: its corner, in pixels
    let (from, to) = if s.side { (s.clip.top, s.clip.bottom) } else { (s.clip.left, s.clip.right) };
    for y in max(0, up)..min(s.thick(), up + q) {
        for along in max(from, x)..min(to, x + q) { unsafe { put(&mut *s.at(along, y), c, a); } }
    }
}
fn frog(b: &BarView, s: &Stage, skin: Tone) {
    let g = &b.follow.frog;
    if !g.there { return; }
    let q = squareOf(b, s.thick());
    let (leaps, t) = (g.lasts > 0.0, g.still);
    let sleeps = !leaps && if g.onCat { t >= 0.79 } else { b.follow.kind == kFrog && t >= kSleep - 0.01 }; // with the cat only on its back
    let p = kFrogs[if leaps { 1 } else if sleeps { 2 } else { 0 }].as_bytes();
    let tall = p.len() as i32 / kLong;
    let x0 = (g.x * s.u - b.at) as i32 - kLong * q / 2;
    let up0 = lround((g.up * q as f32) as f64);
    let shut = !leaps && ((t + 1.1) % 3.1 > 2.9 || (t > kGulp && t < kGulp + 0.25)); // it blinks, and when it swallows
    let (white, black) = (rgb(1.0, 1.0, 1.0), rgb(0.0, 0.0, 0.0));
    let (light, dark, mouth) = (mix(skin, rgb(1.0, 1.0, 0.8), 0.62), mix(skin, black, 0.3), mix(skin, black, 0.6));
    let a = b.d.followPower as f32 / 100.0;
    let at = |i: i32| x0 + (if g.left { kLong - 1 - i } else { i }) * q;
    for j in 0..tall {
        for i in 0..kLong {
            let c = match p[(j * kLong + i) as usize] {
                b'#' => skin, b'=' => dark, b'+' => light, b'a' => mouth,
                b'w' | b'o' if shut => dark,
                b'w' => white, b'o' => rgb(0.08, 0.1, 0.08), _ => continue,
            };
            square(s, q, at(i), up0 + (tall - 1 - j) * q, c, a);
        }
    }
    if leaps || g.onCat { return; }
    if t > 4.4 && t < 6.0 && (t - 4.4) % 0.8 < 0.45 { // it croaks
        for (i, j) in [(9, 2), (10, 2), (11, 2), (9, 1), (10, 1), (11, 1), (12, 2), (12, 1)] { square(s, q, at(i), up0 + j * q, light, a); }
    }
    if t > kFly && t < kGulp { // a fly comes too close
        let k = (t - kFly) / (kCaught - kFly);
        let air = |k: f32| (16.0 + 5.0 * (1.0 - k) + 1.4 * (k * 17.0).sin(), 4.0 + 5.0 * (1.0 - k) + 1.6 * (k * 23.0).sin());
        let (mut x, mut y) = air(min(k, 1.0));
        if k > 1.0 {
            let back = clamp01((t - kCaught) / (kGulp - kCaught) * 2.0 - 1.0); // out at once, then back with it
            x += (11.0 - x) * back;
            y += (3.0 - y) * back;
            let n = max(1, (x - 11.0).ceil() as i32);
            for i in 0..=n { square(s, q, at(11 + i), up0 + lround(((3.0 + (y - 3.0) * i as f32 / n as f32) * q as f32) as f64), rgb(1.0, 0.45, 0.55), a); }
        }
        let body = if s.light { rgb(0.15, 0.15, 0.2) } else { rgb(0.85, 0.87, 0.95) };
        let (left, up) = (x0 as f32 + (if g.left { kLong as f32 - 1.0 - x } else { x }) * q as f32, up0 + lround((y * q as f32) as f64));
        square(s, q, left as i32, up, body, a);
        if k < 1.0 { let wing = max(1, q * 2 / 3); let beat = if (t * 25.0) as i32 & 1 != 0 { q } else { q / 3 }; for x in [left as i32 - wing, left as i32 + q] { square(s, wing, x, up + beat, body, a * 0.5); } }
    }
}
fn cat(b: &BarView, s: &Stage, fur: Tone) {
    let f = &b.follow;
    const W: i32 = 16;
    const H: i32 = kTall;
    let q = squareOf(b, s.thick()); // one of its squares, in pixels
    let runs = f.speed.abs() > 12.0;
    let sleeps = !runs && f.still >= 6.99;
    let left = f.debt < 0.0;
    let p = kCats[if runs { ((f.way / 15.0) as i32 & 1) as usize } else if sleeps { 3 } else { 2 }].as_bytes();
    let x0 = (f.x * s.u - b.at) as i32 - W * q / 2;
    let jump = if runs && (f.way / 15.0) as i32 & 1 != 0 { q } else { 0 };
    let blinks = !runs && f.still % 2.6 > 2.4;
    let light = mix(fur, rgb(1.0, 1.0, 1.0), 0.6);
    let dark = mix(fur, rgb(0.0, 0.0, 0.0), 0.4);
    let eye = rgb(0.08, 0.1, 0.08);
    let a = b.d.followPower as f32 / 100.0;
    let square = |i: i32, j: i32, c: Tone, much: f32| square(s, q, x0 + i * q, jump + j * q, c, much);
    for j in 0..H {
        for i in 0..W {
            let c = p[(j * W + (if left { W - 1 - i } else { i })) as usize];
            if c != b'.' { square(i, H - 1 - j, if c == b'+' { light } else if c == b'=' || (c == b'o' && blinks) { dark } else if c == b'o' { eye } else { fur }, a); }
        }
    }
    if sleeps { for k in 0..7 { square((if left { 1 } else { 12 }) + (if k < 3 { k } else if k == 3 { 1 } else { k - 4 }), 9 - (if k < 3 { 0 } else if k == 3 { 1 } else { 2 }) + 1, light, a * 0.8); } }
}

pub fn paintFollow(b: &BarView, whole: &Stage) {
    let f = &b.follow;
    let d = &b.d;
    if f.kind == 0 { return; }
    // Only the piece of the bar that is drawn: x on it is x + from on the whole space, in units
    let mut s = *whole;
    s.px = whole.px.wrapping_offset(whole.clip.top as isize * whole.stride as isize + whole.clip.left as isize);
    s.w = whole.clip.right - whole.clip.left;
    s.h = whole.clip.bottom - whole.clip.top;
    s.clip = rc(0, 0, s.w, s.h);
    let s = &s;
    let u = s.u;
    let from = (b.at + (if s.side { whole.clip.top } else { whole.clip.left }) as f32) / u;
    let T = s.thick() as f32 / u;
    let L = s.length() as f32 / u;
    let size = d.followSize as f32 / 100.0;
    let t = f.t;
    let whole_ = max(1.0, b.len / u);
    let start = b.at / u;
    let power = d.followPower as f32 / 100.0;
    let ownLook = (d.followHue == 0 || lives(f.kind)) && d.followColour == 0;
    let mut one = if d.followColour != 0 { tone(colourOf(d.followColour)) } else { tone(b.theme.accent) };
    if ownLook {
        if f.kind == kGrass { one = rgb(0.36, 0.80, 0.30); }
        if f.kind == kFire { one = rgb(1.0, 0.36, 0.08); }
        if f.kind == kWater { one = rgb(0.20, 0.60, 1.0); }
        if f.kind == kLightning { one = rgb(0.55, 0.65, 1.0); }
        if lives(f.kind) { one = rgb(0.96, 0.60, 0.25); }
    }
    let black = rgb(0.0, 0.0, 0.0);
    let bright1 = rgb(1.0, 1.0, 1.0);
    let shade = |x: f32| -> Tone { // of a place on the bar
        if d.followHue == 0 { return one; }
        let c = rainbow(if d.followHue == 1 { 0.53 + 0.86 * (x - start) / whole_ } else { f.way / 900.0 });
        if s.light { mix(c, black, 0.12) } else { mix(c, bright1, 0.14) }
    };
    let warmth = |x: f32| -> f32 {
        let i = x / kCell;
        let n = i as i32;
        if n < 0 || n + 1 >= f.heat.len() as i32 { 0.0 } else { let n_ = n as usize; f.heat[n_] + (f.heat[n_ + 1] - f.heat[n_]) * (i - n as f32) }
    };
    let white = if s.light { rgb(0.15, 0.15, 0.2) } else { rgb(1.0, 1.0, 1.0) };
    let spot = |x: f32, up: f32, r: f32, c: Tone, a: f32, soft: bool| {
        let (along, y) = ((x - from) * u, up * u);
        if s.side { dot(s, if d.edge == 2 { y } else { s.w as f32 - y }, along, r * u, c, a, soft); } else { dot(s, along, if d.edge == 0 { s.h as f32 - y } else { y }, r * u, c, a, soft); }
    };
    let thread = |x0: f32, y0: f32, x1: f32, y1: f32, thick: f32, c: Tone, a0: f32, a1: f32, ends: bool| {
        let X = |x: f32, y: f32| -> f32 { if s.side { if d.edge == 2 { y * u } else { s.w as f32 - y * u } } else { (x - from) * u } };
        let Y = |x: f32, y: f32| -> f32 { if s.side { (x - from) * u } else if d.edge == 0 { s.h as f32 - y * u } else { y * u } };
        streak(s, X(x0, y0), Y(x0, y0), X(x1, y1), Y(x1, y1), thick * u, c, a0, a1, ends);
    };

    match f.kind {
        kLight => {
            field(s, 7.0, |x, up, c| {
                let x = x + from;
                let v = warmth(x);
                let dy = (up * T - f.up) / (T * 1.15);
                *c = shade(x);
                power * v * (0.35 + 0.65 * v) * max(0.0, 1.0 - dy * dy) * 0.9
            });
            spot(f.x, f.up, T * 0.55, white, 0.38 * power * f.fade, true);
        }
        kComet => {
            let mut last: Option<&Bit> = None;
            for p in &f.bits {
                let k = 1.0 - p.age / p.life;
                if let Some(last) = last {
                    let c = shade(p.x);
                    thread(last.x, last.y, p.x, p.y, (1.0 + 11.0 * k) * size, c, 0.22 * power * k, 0.22 * power * k, false);
                    thread(last.x, last.y, p.x, p.y, (0.6 + 4.0 * k) * size, mix(c, white, 0.35 * k), 0.75 * power * k, 0.75 * power * k, false);
                }
                last = Some(p);
            }
            spot(f.x, f.up, 21.0 * size, shade(f.x), 0.6 * power * f.fade, true);
            spot(f.x, f.up, 3.6 * size, mix(shade(f.x), white, 0.8), power * f.fade, false);
        }
        kWater => {
            let level = |x: f32| -> f32 { // how high it stands
                let i = x / kCell;
                let n = i as i32;
                if i < 0.0 || n + 1 >= f.high.len() as i32 { return 0.0; }
                let n_ = n as usize;
                let h = f.high[n_] + (f.high[n_ + 1] - f.high[n_]) * (i - n as f32);
                let there = max(warmth(x), min(1.0, h.abs() / 5.0));
                max(0.0, T * 0.44 * smooth(there) + h * min(1.0, there * 3.0))
            };
            if d.followHue == 1 { // a colour of its own at every place
                let (mut last, mut h) = (-1.0f32, 0.0f32);
                field(s, 3.0, |x, up, c| {
                    if x != last { last = x; h = level(x + from); }
                    let in_ = h - up * T;
                    if in_ <= -1.5 { return 0.0; }
                    *c = mix(shade(x + from), white, 0.45 * max(0.0, 1.0 - in_ / 5.0));
                    power * clamp01((in_ + 1.5) / 3.0) * (0.45 + 0.4 * max(0.0, 1.0 - in_ / 8.0))
                });
            } else {
                let c = shade(f.x);
                hills(s, mix(c, black, 0.25), power * 0.4, 0.3, |x| level(x + from + 9.0) * 0.85);
                hills(s, c, power * 0.5, 0.9, |x| level(x + from));
            }
        }
        kSparks => {
            for p in &f.bits {
                let k = 1.0 - p.age / p.life;
                let c = shade(p.x);
                spot(p.x, p.y, 5.5 * p.size * size, c, 0.55 * power * k, true);
                thread(p.x - p.vx * 0.022, p.y - p.vy * 0.022, p.x, p.y, 1.5 * p.size * size, mix(c, white, 0.6), 0.0, power * min(1.0, k * 2.0), true);
            }
        }
        kGrass => {
            let each = 4.2f32;
            let mut i = max(0, ((from - 14.0) / each) as i32);
            while (i as f32 * each) < from + L + 14.0 {
                let n = i;
                i += 1;
                let x = n as f32 * each + 3.0 * chance(n, 1);
                let v = warmth(x);
                if v < 0.03 { continue; }
                let away = x - f.x;
                let near_ = f.fade * max(0.0, 1.0 - away.abs() / 44.0);
                let h = T * (0.3 + 0.42 * chance(n, 2)) * v * (1.0 - 0.45 * near_ * near_);
                let lean = (if away < 0.0 { -15.0f32 } else { 15.0 }) * near_ * (1.0 - near_ * 0.4) + max(-13.0, min(13.0, f.speed * 0.022)) * v + 3.0 * (chance(n, 3) - 0.5);
                let c = mix(shade(x), black, 0.45 * chance(n, 4));
                let (mx, my, w) = (x + lean * 0.35, h * 0.55, 1.5 + chance(n, 5));
                thread(x, 0.0, mx, my, w, mix(c, black, 0.3), power, power, true);
                thread(mx, my, x + lean, h, w * 0.7, c, power, power * 0.8, true);
                if chance(n, 6) < 0.16 && v > 0.35 { // some of them flower
                    let petal = rainbow(chance(n, 7));
                    let r = 2.1 * smooth((v - 0.35) * 2.0);
                    for q in 0..5 { let q = q as f32; spot(x + lean + r * 1.05 * (q * 1.2566).sin(), h + r * 1.05 * (q * 1.2566).cos(), r * 0.85, mix(petal, bright1, 0.45), power, false); }
                    spot(x + lean, h, r * 0.8, rgb(1.0, 0.85, 0.3), power, false);
                }
            }
        }
        kDots => {
            let each = 9.0f32;
            let rows = max(1, (T / each) as i32);
            let mut i = max(0, ((from - 14.0) / each) as i32);
            while (i as f32 * each) < from + L + 14.0 {
                let x = (i as f32 + 0.5) * each;
                i += 1;
                let v = warmth(x);
                if v < 0.02 { continue; }
                for j in 0..rows {
                    let y = T / 2.0 + (j as f32 - (rows - 1) as f32 / 2.0) * each;
                    let (ax, ay) = (x - f.x, y - f.up);
                    let far_ = (ax * ax + ay * ay).sqrt() + 0.01;
                    let near_ = f.fade * smooth(1.0 - far_ / (62.0 * size));
                    let push = 9.0 * near_ * (1.0 - near_) * 2.0;
                    spot(x + ax / far_ * push, y + ay / far_ * push, 0.9 + 2.3 * near_ + 0.5 * v, mix(shade(x), white, 0.4 * near_), power * (0.4 * v + 0.6 * near_), false);
                }
            }
        }
        kColumns => {
            let each = 8.0f32;
            let mut i = max(0, (from / each) as i32 - 1);
            while (i as f32 * each) < from + L {
                let n = i;
                i += 1;
                let x = (n as f32 + 0.5) * each;
                let v = warmth(x);
                if v < 0.02 { continue; }
                let h = T * 0.92 * v * v * (0.72 + 0.28 * chance(n, 9)) * u;
                let low = shade(x);
                let high = mix(low, white, 0.4);
                let x0 = ((n as f32 * each + 1.0 - from) * u) as i32;
                let x1 = ((n as f32 * each + each - 1.0 - from) * u) as i32;
                for up in 0..min(s.thick(), h.ceil() as i32) {
                    let k = up as f32 / h;
                    let c = mix(low, high, k * k);
                    let a = power * clamp01(h - up as f32) * (0.3 + 0.6 * k);
                    for q in max(0, x0)..min(s.length(), x1) { unsafe { put(&mut *s.at(q, up), c, a); } }
                }
            }
        }
        kLightning => {
            let (x, y) = (f.x, f.up);
            let c = shade(x);
            let turn = (t * 17.0) as i32;
            let age = t * 17.0 - turn as f32;
            for k in 0..4 {
                let seed = turn * 7 + k * 131;
                let way = (if k & 1 != 0 { 1.0f32 } else { -1.0 }) * (45.0 + 125.0 * chance(seed, 1)) * size;
                let (mut px, mut py) = (x, y);
                let ty = if chance(seed, 2) < 0.5 { 1.0 } else { T - 1.0 };
                let bright = power * f.fade * (1.0 - 0.45 * age) * (0.45 + 0.55 * chance(seed, 3));
                let n = max(3, (way.abs() / 9.0) as i32);
                for i in 1..=n {
                    let q = i as f32 / n as f32;
                    let nx = x + way * q + 5.0 * (chance(seed + i, 4) - 0.5);
                    let ny = if i == n { ty } else { max(1.0, min(T - 1.0, y + (ty - y) * q * q + 17.0 * (chance(seed + i, 5) - 0.5) * min(1.0, 3.0 * (1.0 - q)))) };
                    thread(px, py, nx, ny, 6.0, c, 0.24 * bright, 0.24 * bright, false);
                    thread(px, py, nx, ny, 1.3, mix(c, white, 0.75), bright * (1.0 - 0.6 * (q - 1.0 / n as f32)), bright * (1.0 - 0.6 * q), true);
                    px = nx;
                    py = ny;
                }
            }
            spot(x, y, 26.0 * size, c, (0.4 + 0.2 * chance(turn, 8)) * power * f.fade, true);
            spot(x, y, 2.6, white, power * f.fade, false);
        }
        kFire => {
            let (mut last, mut v, mut high) = (-1.0f32, 0.0f32, 0.0f32);
            let (mut hot, mut cool) = (Tone::default(), Tone::default());
            field(s, 4.0, |x, up, c| {
                if x != last {
                    last = x;
                    let q = x + from - f.speed * 0.02;
                    v = warmth(x + from);
                    high = v * (0.42 + 0.38 * half(q * 0.16 + t * 7.0 + 2.0 * wave(q * 0.05 - t * 3.0)) + 0.22 * half(q * 0.37 - t * 11.0));
                    cool = shade(x + from);
                    hot = if ownLook { rgb(1.0, 0.85, 0.3) } else { mix(cool, white, 0.55) };
                }
                if high < 0.02 { return 0.0; }
                let k = up / high;
                *c = mix(hot, cool, smooth(k * 1.3 - 0.1));
                power * smooth(1.15 - k) * min(1.0, v * 2.2)
            });
            for p in &f.bits {
                let k = 1.0 - p.age / p.life;
                let c = if ownLook { rgb(1.0, 0.62, 0.2) } else { shade(p.x) };
                spot(p.x + 3.0 * wave(t * 6.0 + p.seed as f32), p.y, 3.4 * p.size, c, 0.5 * power * k, true);
                spot(p.x + 3.0 * wave(t * 6.0 + p.seed as f32), p.y, 1.1 * p.size, mix(c, white, 0.5), power * k, false);
            }
        }
        kBubbles => {
            for p in &f.bits {
                let r = p.size * size * min(1.0, p.age * 5.0);
                let x = p.x + 3.0 * wave(f.t * 2.4 + p.seed as f32);
                let k = min(1.0, (p.life - p.age) * 3.0) * power;
                if r < 0.4 { continue; }
                let c = shade(p.x);
                let (X, Y, R) = ((x - from) * u, p.y * u, r * u);
                for a in max(0, (X - R - 1.0) as i32)..=min(s.length() - 1, (X + R + 1.0) as i32) {
                    for y in max(0, (Y - R - 1.0) as i32)..=min(s.thick() - 1, (Y + R + 1.0) as i32) {
                        let (a_, y_) = (a as f32, y as f32);
                        let q = ((a_ + 0.5 - X) * (a_ + 0.5 - X) + (y_ + 0.5 - Y) * (y_ + 0.5 - Y)).sqrt();
                        let ring = clamp01(1.4 - (q - R + 0.8).abs());
                        if q < R + 1.0 { unsafe { put(&mut *s.at(a, y), mix(c, white, 0.35 * ring), k * max(ring * 0.9, if q < R { 0.12 + 0.25 * q / R } else { 0.0 })); } }
                    }
                }
                spot(x - r * 0.35, p.y + r * 0.35, max(0.7, r * 0.24), bright1, k * 0.9, false);
            }
        }
        kColours => {
            let mut here = rainbow(0.53 + 0.86 * (f.x - start) / whole_);
            if d.followHue == 0 { here = one; }
            if d.followHue == 2 { here = rainbow(f.way / 900.0); }
            let there = turned(here, 0.2);
            field(s, 24.0, |x, up, c| {
                let q = clamp01(1.0 - (x + from - f.x).abs() / (whole_ * 0.55));
                *c = mix(there, here, q);
                power * f.fade * (0.22 + 0.6 * q * q) * (1.0 - 0.25 * up)
            });
        }
        kCat | kFrog | kBoth => {
            if f.kind != kFrog { cat(b, whole, one); }
            if f.kind != kCat { frog(b, whole, if ownLook { rgb(0.42, 0.78, 0.30) } else { one }); }
        }
        _ => {}
    }
}
