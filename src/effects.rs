//! Port of src/effects.cpp
// What answers to the mouse on the bar: effects that follow it (follow.cpp) and that a click starts (clicks.cpp).
// They have a layer of their own between the background and the buttons, only as large as they are. Nothing
// here runs, and no memory is held, while no effect is chosen or the last one has faded.
use crate::brush::tone;
use crate::common::*;

const kPause: f64 = 1.0 / 125.0; // smooth to the eye, and half the work on a monitor with 240 pictures a second
const kEarly: f64 = 0.002; // early enough for the picture of the monitor that is meant

pub fn answers(d: &Design) -> bool { d.follow != 0 || d.clickShow != 0 }

pub fn stepEffects(b: &mut BarView, may: bool) -> f64 {
    let (never, now) = (1e9, b.now);
    if !may || !moves(&b.d) { // it ends at once
        let (mut lo, mut hi) = (0, 0);
        b.fxDue = b.fxLive || effectsSpan(b, &mut lo, &mut hi);
        b.fxLive = false;
        b.follow = Follow::default();
        b.clicks = Clicks::default();
        return never;
    }
    let since = now - b.fxAt;
    if b.fxLive && since >= 0.0 && since < kPause - kEarly { return kPause - kEarly - since; }
    if b.fxLive && since >= 0.0 && since < b.fxWait - kEarly && !followStirs(b) { return b.fxWait - kEarly - since; }
    let dt = if b.fxLive { max(0.001, min(max(0.05, b.fxWait), since)) } else { 1.0 / 120.0 };
    b.fxAt = now;
    let follows = stepFollow(b, dt);
    let plays = stepClicks(b, dt);
    b.fxDue |= b.fxLive || follows || plays; // also once more at the end
    b.fxLive = follows || plays;
    b.fxWait = if plays { kPause } else { max(kPause, b.follow.wait as f64) };
    if b.fxLive { b.fxWait - kEarly } else { never }
}
pub fn effectsSpan(b: &BarView, lo: &mut i32, hi: &mut i32) -> bool {
    let (mut l, mut h) = (0, 0);
    let any = followSpan(b, lo, hi);
    if !clicksSpan(b, &mut l, &mut h) { return any; }
    *lo = if any { min(*lo, l) } else { l };
    *hi = if any { max(*hi, h) } else { h };
    true
}
/// px: where the first pixel of the bar would be
pub fn paintEffects(b: &BarView, px: *mut u32, stride: i32, w: i32, h: i32, part: &RECT) {
    let u = b.dpi as f32 / 96.0;
    let one = tone(b.theme.accent);
    let s = Stage {
        px, stride, w, h, side: b.side(), edge: b.d.edge, u, t: 0.0, power: 1.0,
        one, two: one,
        light: b.theme.light,
        mouse: (b.mouse - b.at) / u, near_: b.near_,
        clip: *part,
    };
    paintFollow(b, &s);
    paintClicks(b, &s);
}
