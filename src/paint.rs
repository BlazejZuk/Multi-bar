//! Port of src/paint.cpp
use crate::common::*;

const kMostDrawn: i32 = 24; // frames
#[inline] fn unit(v: f32) -> f32 { if v < 0.0 { 0.0 } else if v > 1.0 { 1.0 } else { v } }

impl Paper {
pub fn clear(&mut self, width: i32, height: i32) {
    self.w = max(1, width);
    self.h = max(1, height);
    self.at = 0;
    self.every = true;
    self.busy_ = false;
    self.frames = vec![Frame { px: vec![0; self.w as usize * self.h as usize], delay: 200 }];
}
/// scaled if it was made for another bar
pub fn load(&mut self, name: &WString, width: i32, height: i32) -> bool {
    self.clear(width, height);
    let Some(p) = openPicture(name) else { return false };
    let mut l = PictureLayer::new();
    let mut t = 0.0f64;
    self.frames.clear();
    let (w, h) = (self.w, self.h);
    for i in 0..min(p.frames(), kMostDrawn) {
        let lay = Lay { fit: if p.w == w && p.h == h { 4 } else { 3 }, at: 50, ..Lay::default() };
        let Some(px) = l.paint(name, &lay, w, h, 96, h > w, t + 0.001).map(|px| px[..w as usize * h as usize].to_vec()) else { self.clear(width, height); return false };
        self.frames.push(Frame { px, delay: p.delays[i as usize] });
        t += p.delays[i as usize] as f64 / 1000.0;
    }
    true
}
pub fn empty(&self) -> bool { self.frames.iter().all(|f| f.px.iter().all(|&v| v == 0)) }
/// returns its name; nothing when the paper is empty
pub fn keep(&self) -> WString { if self.empty() { WString::new() } else { keepPicture(&w("Drawing"), self.w, self.h, &self.frames) } }
/// after this one
pub fn addFrame(&mut self, copy: bool) {
    if self.frames.len() as i32 >= kMostDrawn || self.busy_ { return; }
    self.every = false; // from now on each picture is drawn by itself
    let mut f = self.frames[self.at as usize].clone();
    if !copy { f.px.fill(0); }
    self.at += 1;
    self.frames.insert(self.at as usize, f);
}
pub fn dropFrame(&mut self) {
    if self.frames.len() < 2 || self.busy_ { return; }
    self.frames.remove(self.at as usize);
    self.at = min(self.at, self.frames.len() as i32 - 1);
}
pub fn px(&mut self) -> &mut Vec<u32> { &mut self.frames[self.at as usize].px }
pub fn busy(&self) -> bool { self.busy_ }

// ---- a stroke --------------------------------------------------------------------------
// While the mouse is down the whole stroke is collected in a mask, so that it does not get darker
// where it crosses itself.
pub fn down(&mut self, ink: &Ink, p: Point2) {
    if self.busy_ || self.frames.is_empty() { return; }
    self.ink_ = *ink;
    self.ink_.size = max(1.0f32, min(400.0f32, ink.size));
    self.from_ = p;
    self.last_ = p;
    self.was_.clone_from(&self.frames[self.at as usize].px);
    self.printed_.clear();
    if self.ink_.tool == Tool::Fill { self.fill(p); self.touched_ = rc(0, 0, self.w, self.h); self.spread(); return; }
    self.clearMask();
    self.touched_ = RECT::default();
    self.busy_ = true;
    if self.prints() { self.print(p); }
    else if self.ink_.tool as i32 <= Tool::Eraser as i32 { self.cover(p, p); }
}
/// straight: level, upright, square or round
pub fn move_(&mut self, mut p: Point2, straight: bool) {
    if !self.busy_ { return; }
    let from_ = self.from_;
    if self.prints() {
        if self.stampW > 0 && self.stampH > 0 && (p.x - self.last_.x).hypot(p.y - self.last_.y) >= max(self.stampW, self.stampH) as f32 * self.printScale() * 1.1f32 { self.last_ = p; self.print(p); } // a row of them
        return;
    }
    if self.ink_.tool as i32 <= Tool::Eraser as i32 {
        if straight { if (p.x - from_.x).abs() > (p.y - from_.y).abs() { p.y = from_.y; } else { p.x = from_.x; } }
        self.cover(self.last_, p);
        self.last_ = p;
        return;
    }
    if straight {
        let (dx, dy) = (p.x - from_.x, p.y - from_.y);
        let m = max(dx.abs(), dy.abs());
        if self.ink_.tool == Tool::Line {
            if dx.abs() > 2.0 * dy.abs() { p.y = from_.y; }
            else if dy.abs() > 2.0 * dx.abs() { p.x = from_.x; }
            else { p = Point2 { x: from_.x + m.copysign(dx), y: from_.y + m.copysign(dy) }; }
        }
        else { p = Point2 { x: from_.x + m.copysign(dx), y: from_.y + m.copysign(dy) }; }
    }
    // A shape follows the mouse, so it is drawn anew each time
    let old = self.touched_;
    for y in old.top..old.bottom { let row = y as usize * self.w as usize; self.mask_[row + old.left as usize..row + old.right as usize].fill(0); }
    self.touched_ = RECT::default();
    if self.ink_.tool == Tool::Line { self.cover(from_, p); } else { self.outline(from_, p); }
    self.lay(old);
}
pub fn up(&mut self) { if self.busy_ { self.busy_ = false; self.spread(); } }
pub fn cancel(&mut self) { if self.busy_ { self.frames[self.at as usize].px.clone_from(&self.was_); self.busy_ = false; } }
}

fn clipped(x0: f32, y0: f32, x1: f32, y1: f32, w: i32, h: i32) -> RECT {
    let in_ = |v: f32, most: i32| max(0.0f32, min(most as f32, v)) as i32;
    let r = rc(in_(x0.floor(), w), in_(y0.floor(), h), in_(x1.ceil(), w), in_(y1.ceil(), h));
    if r.right <= r.left || r.bottom <= r.top { return RECT::default(); }
    r
}
fn join(a: &mut RECT, b: &RECT) { if !isEmpty(a) || !isEmpty(b) { *a = union(a, b); } }

impl Paper {
fn clearMask(&mut self) { let n = self.w as usize * self.h as usize; self.mask_.clear(); self.mask_.resize(n, 0); }
fn other(&self, p: Point2) -> Point2 { if self.w >= self.h { Point2 { x: self.w as f32 - p.x, y: p.y } } else { Point2 { x: p.x, y: self.h as f32 - p.y } } }
fn prints(&self) -> bool { self.ink_.tool == Tool::Stamp || self.ink_.tool == Tool::Text }
fn printScale(&self) -> f32 { self.ink_.size / (if self.ink_.tool == Tool::Text { self.stampH } else { max(self.stampW, self.stampH) }) as f32 }
/// a stroke from here to there
fn cover(&mut self, mut a: Point2, mut b: Point2) {
    for i in 0..=self.ink_.mirror as i32 {
        if i != 0 { a = self.other(a); b = self.other(b); }
        if self.ink_.tool == Tool::Spray { self.spray(a, b); } else { self.stroke(a, b); }
    }
}
fn outline(&mut self, a: Point2, b: Point2) {
    self.shape(a, b);
    if self.ink_.mirror { self.shape(self.other(a), self.other(b)); }
}
fn spray(&mut self, a: Point2, b: Point2) { // small dots, closer together in the middle
    let (r, way) = (self.ink_.size, (b.x - a.x).hypot(b.y - a.y));
    let (w, h) = (self.w, self.h);
    let n = max(1, min(4000, ((way + 2.0) * max(1.0f32, r / 6.0)) as i32));
    let mut dice_ = self.dice_;
    let mut dice = || { dice_ = dice_.wrapping_mul(1664525).wrapping_add(1013904223); (dice_ >> 8) as f32 / 16777216.0f32 };
    let mask = self.mask_.as_mut_ptr();
    for _ in 0..n {
        // C++ leaves the order of the two in far_ open; the compiler of the original takes them from left to right, as here
        let k = dice();
        let turn = dice() * 6.2831853f32;
        let far_ = r * dice() * (0.4f32 + 0.6f32 * dice());
        let dot = 0.5f32 + dice() * max(0.4f32, r / 24.0);
        let (cx, cy) = (a.x + (b.x - a.x) * k + far_ * turn.cos(), a.y + (b.y - a.y) * k + far_ * turn.sin());
        let q = clipped(cx - dot - 1.0, cy - dot - 1.0, cx + dot + 1.0, cy + dot + 1.0, w, h);
        for y in q.top..q.bottom {
            for x in q.left..q.right {
                let m = unsafe { &mut *mask.add(y as usize * w as usize + x as usize) };
                *m = max(*m, (unit(dot + 0.5f32 - (x as f32 + 0.5f32 - cx).hypot(y as f32 + 0.5f32 - cy)) * 255.0 + 0.5f32) as u8);
            }
        }
    }
    self.dice_ = dice_;
    let all = clipped(min(a.x, b.x) - r * 1.1f32 - 3.0, min(a.y, b.y) - r * 1.1f32 - 3.0, max(a.x, b.x) + r * 1.1f32 + 3.0, max(a.y, b.y) + r * 1.1f32 + 3.0, w, h);
    join(&mut self.touched_, &all);
    self.lay(all);
}
fn stroke(&mut self, a: Point2, b: Point2) {
    let soft = self.ink_.tool == Tool::Soft || self.ink_.tool == Tool::Neon;
    let (w, h) = (self.w, self.h);
    let r = self.ink_.size / 2.0;
    let reach = if self.ink_.tool == Tool::Neon { r * 2.2f32 + 2.0 } else { r + 1.0 };
    let q = clipped(min(a.x, b.x) - reach, min(a.y, b.y) - reach, max(a.x, b.x) + reach, max(a.y, b.y) + reach, w, h);
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = max(1e-6f32, dx * dx + dy * dy);
    let mask = self.mask_.as_mut_ptr();
    for y in q.top..q.bottom {
        for x in q.left..q.right {
            let (X, Y) = (x as f32 + 0.5f32 - a.x, y as f32 + 0.5f32 - a.y);
            let k = unit((X * dx + Y * dy) / len2);
            let d = (X - k * dx).hypot(Y - k * dy);
            let mut v = if soft { unit(1.0 - d / reach) } else { unit(r + 0.5f32 - d) };
            if soft { v = v * v * (3.0 - 2.0 * v); }
            let m = unsafe { &mut *mask.add(y as usize * w as usize + x as usize) };
            *m = max(*m, (v * 255.0 + 0.5f32) as u8);
        }
    }
    join(&mut self.touched_, &q);
    self.lay(q);
}
fn shape(&mut self, a: Point2, b: Point2) {
    let (w, h, tool, filled) = (self.w, self.h, self.ink_.tool, self.ink_.filled);
    let (cx, cy, rx, ry, t) = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0, (b.x - a.x).abs() / 2.0, (b.y - a.y).abs() / 2.0, self.ink_.size / 2.0);
    let q = clipped(cx - rx - t - 1.0, cy - ry - t - 1.0, cx + rx + t + 1.0, cy + ry + t + 1.0, w, h);
    let mask = self.mask_.as_mut_ptr();
    for y in q.top..q.bottom {
        for x in q.left..q.right {
            let (X, Y) = ((x as f32 + 0.5f32 - cx).abs(), (y as f32 + 0.5f32 - cy).abs());
            let d; // outside is above 0
            if tool == Tool::Box {
                let (ox, oy) = (X - rx, Y - ry);
                d = if ox > 0.0 && oy > 0.0 { ox.hypot(oy) } else { max(ox, oy) };
            } else { // close to the distance from an ellipse
                let (ex, ey) = (max(rx, 0.5f32), max(ry, 0.5f32));
                let k = (X / ex).hypot(Y / ey);
                let g = (X / (ex * ex)).hypot(Y / (ey * ey));
                d = if g > 1e-6f32 { k * (k - 1.0) / g } else { -min(ex, ey) };
            }
            let v = unit(t + 0.5f32 - (if filled { d } else { d.abs() }));
            let m = unsafe { &mut *mask.add(y as usize * w as usize + x as usize) };
            *m = max(*m, (v * 255.0 + 0.5f32) as u8);
        }
    }
    join(&mut self.touched_, &q);
    self.lay(q);
}
}
fn rainbow(h: f32) -> u32 {
    let part = |o: f32| { let mut x = h * 6.0 + o; x -= (x / 6.0).floor() * 6.0; (unit((x - 3.0).abs() - 1.0) * 255.0 + 0.5f32) as u32 };
    part(0.0) << 16 | part(4.0) << 8 | part(2.0)
}
impl Paper {
#[inline] fn inkAt(&self, x: i32, y: i32, in_: f32) -> u32 {
    let (w, h) = (self.w, self.h);
    let c = if self.ink_.rainbow { rainbow((if w >= h { x } else { y }) as f32 / (max(8, min(w, h)) as f32 * 5.0f32) + (if w >= h { y } else { x }) as f32 / (max(8, min(w, h)) as f32 * 12.0f32)) } else { self.ink_.colour & 0xFFFFFF };
    if self.ink_.tool != Tool::Neon { return c; }
    let k = unit((in_ - 0.62f32) / 0.3f32); // white in the middle
    let mut out = 0u32;
    for s in [0, 8, 16] { let v = (c >> s & 255) as f32; out |= ((v + (255.0 - v) * k * 0.9f32) as u32) << s; }
    out
}
/// the stroke over the picture as it was
fn lay(&mut self, q: RECT) {
    let to = self.frames[self.at as usize].px.as_mut_ptr();
    let (was, mask, w) = (self.was_.as_ptr(), self.mask_.as_ptr(), self.w as usize);
    let all = max(0, min(100, self.ink_.opacity)) as f32 / 100.0f32;
    let eraser = self.ink_.tool == Tool::Eraser;
    for y in q.top..q.bottom {
        for x in q.left..q.right {
            let i = y as usize * w + x as usize;
            unsafe {
                let mut v = *was.add(i);
                let m = *mask.add(i);
                if m != 0 {
                    let in_ = m as f32 / 255.0f32;
                    let a = (in_ * all * 255.0 + 0.5f32) as u32;
                    let c = if eraser { 0 } else { self.inkAt(x, y, in_) | 0xFF000000 };
                    let mut o = 0u32;
                    for s in [0, 8, 16, 24] { o |= ((c >> s & 255) * a + (v >> s & 255) * (255 - a) + 127) / 255 << s; }
                    v = o;
                }
                *to.add(i) = v;
            }
        }
    }
}
/// A finished stroke onto all the other pictures as well: on one of many it would only flash up once a round.
fn spread(&mut self) {
    if !self.every || self.frames.len() < 2 { return; }
    let (at, printed, q) = (self.at, std::mem::take(&mut self.printed_), self.touched_);
    for i in 0..self.frames.len() as i32 {
        if i == at { continue; }
        self.at = i;
        if self.prints() { for &p in &printed { self.print(p); } }
        else { self.was_.clone_from(&self.frames[i as usize].px); self.lay(q); }
    }
    self.at = at;
    self.printed_.clear();
}
fn print(&mut self, p: Point2) {
    if self.stamp.is_empty() || self.stampW <= 0 || self.stampH <= 0 { return; }
    self.printed_.push(p);
    self.printOne(p);
    if self.ink_.mirror { self.printOne(self.other(p)); }
}
fn printOne(&mut self, p: Point2) {
    let f = self.printScale();
    let (stampW, stampH, w, h) = (self.stampW, self.stampH, self.w, self.h);
    let (W, H) = (stampW as f32 * f, stampH as f32 * f);
    let (x0, y0) = (p.x - W / 2.0, p.y - H / 2.0);
    let q = clipped(x0, y0, x0 + W, y0 + H, w, h);
    let to = self.frames[self.at as usize].px.as_mut_ptr();
    let stamp = self.stamp.as_ptr();
    for y in q.top..q.bottom {
        for x in q.left..q.right {
            // The average of what lies under this pixel, or the four nearest when it is made larger
            let (u, v) = ((x as f32 + 0.5f32 - x0) / f - 0.5f32, (y as f32 + 0.5f32 - y0) / f - 0.5f32);
            let (mut sum, mut n) = ([0.0f32; 4], 0.0f32);
            let steps = max(2, min(8, (1.0 / f).ceil() as i32));
            for j in 0..steps {
                for i in 0..steps {
                    let gap = 1.0 / f / steps as f32;
                    let X = (u + (i as f32 - (steps - 1) as f32 / 2.0f32) * gap).round() as i32;
                    let Y = (v + (j as f32 - (steps - 1) as f32 / 2.0f32) * gap).round() as i32;
                    n += 1.0;
                    if X < 0 || Y < 0 || X >= stampW || Y >= stampH { continue; }
                    let c = unsafe { *stamp.add(Y as usize * stampW as usize + X as usize) };
                    for s in 0..4 { sum[s] += (c >> s * 8 & 255) as f32; }
                }
            }
            let t = unsafe { &mut *to.add(y as usize * w as usize + x as usize) };
            let mut o = 0u32;
            let all = max(0, min(100, self.ink_.opacity)) as f32 / 100.0f32;
            let a = sum[3] / n * all;
            for s in 0..4 { o |= (min(255.0f32, sum[s] / n * all + (*t >> s * 8 & 255) as f32 * (255.0 - a) / 255.0 + 0.5f32) as u32) << s * 8; }
            *t = o;
        }
    }
}
fn fill(&mut self, p: Point2) { // everything that is connected and nearly the same
    let (X, Y) = (p.x.floor() as i32, p.y.floor() as i32);
    let (w, h) = (self.w, self.h);
    if X < 0 || Y < 0 || X >= w || Y >= h { return; }
    self.clearMask();
    let was_ = &self.was_;
    let mask_ = &mut self.mask_;
    let is = was_[Y as usize * w as usize + X as usize];
    let like = |v: u32| { for s in [0, 8, 16, 24] { if ((v >> s & 255) as i32 - (is >> s & 255) as i32).abs() > 40 { return false; } } true };
    let mut todo = vec![pt(X, Y)];
    while let Some(q) = todo.pop() { // row by row, so that the list stays short
        let row = q.y as usize * w as usize;
        if mask_[row + q.x as usize] != 0 || !like(was_[row + q.x as usize]) { continue; }
        let (mut a, mut b) = (q.x, q.x);
        while a > 0 && mask_[row + a as usize - 1] == 0 && like(was_[row + a as usize - 1]) { a -= 1; }
        while b + 1 < w && mask_[row + b as usize + 1] == 0 && like(was_[row + b as usize + 1]) { b += 1; }
        mask_[row + a as usize..=row + b as usize].fill(255);
        for y in [q.y - 1, q.y + 1] {
            if y < 0 || y >= h { continue; }
            let mut in_ = false;
            for x in a..=b {
                let i = y as usize * w as usize + x as usize;
                let now = mask_[i] == 0 && like(was_[i]);
                if now && !in_ { todo.push(pt(x, y)); }
                in_ = now;
            }
        }
    }
    // One pixel further at half strength closes the seam along soft edges
    let hard = mask_.clone();
    for y in 0..h {
        for x in 0..w {
            let i = y as usize * w as usize + x as usize;
            if hard[i] != 0 { continue; }
            if (x != 0 && hard[i - 1] != 0) || (x + 1 < w && hard[i + 1] != 0) || (y != 0 && hard[i - w as usize] != 0) || (y + 1 < h && hard[i + w as usize] != 0) { mask_[i] = 128; }
        }
    }
    self.lay(rc(0, 0, w, h));
}

// ---- a drawing that moves by itself -------------------------------------------------------
/// makes the frames from the one on top; false when that is empty
pub fn animate(&mut self, how: Life) -> bool {
    if self.busy_ || self.frames.is_empty() { return false; }
    let from = self.frames[self.at as usize].px.clone();
    if !from.iter().any(|&v| v != 0) { return false; }
    let (w, h) = (self.w, self.h);
    let (n, across, along) = (16, min(w, h), max(w, h));
    let round = 6.2831853f32;
    let lies = w >= h;
    let mut out: Vec<Frame> = Vec::with_capacity(n as usize);
    let mut each = vec![0.0f32; along as usize]; // for each place along the bar: how far it moves, or how strong it is
    for i in 0..n {
        let t = round * i as f32 / n as f32;
        out.push(Frame { px: vec![0; from.len()], delay: if how == Life::Wave || how == Life::Bounce { 60 } else { 100 } });
        let to = &mut out[i as usize].px;
        if how == Life::Colours { // the colours go round, the brightness stays
            let (c, s) = (t.cos(), t.sin());
            let m: [f32; 9] = [0.299 + 0.701 * c + 0.168 * s, 0.587 - 0.587 * c + 0.330 * s, 0.114 - 0.114 * c - 0.497 * s, 0.299 - 0.299 * c - 0.328 * s,
                               0.587 + 0.413 * c + 0.035 * s, 0.114 - 0.114 * c + 0.292 * s, 0.299 - 0.300 * c + 1.250 * s, 0.587 - 0.588 * c - 1.050 * s, 0.114 + 0.886 * c - 0.203 * s];
            for (to, &v) in to.iter_mut().zip(from.iter()) {
                if v == 0 { continue; }
                let (r, g, b, a) = ((v >> 16 & 255) as f32, (v >> 8 & 255) as f32, (v & 255) as f32, (v >> 24) as f32);
                let part = |q: usize| max(0.0f32, min(a, m[q] * r + m[q + 1] * g + m[q + 2] * b + 0.5f32)) as u32;
                *to = (v & 0xFF000000) | part(0) << 16 | part(3) << 8 | part(6);
            }
            continue;
        }
        for a in 0..along {
            each[a as usize] = if how == Life::Wave { 0.13f32 * across as f32 * (round * a as f32 / (across as f32 * 5.0f32) - t).sin() }
            else if how == Life::Bounce { -0.2f32 * across as f32 * t.sin().abs() }
            else if how == Life::Pulse { 0.65f32 + 0.35f32 * t.cos() }
            else { // each stretch of the bar has its own moment
                let cell = a as f32 / (across as f32 * 0.6f32);
                let mut part = cell - cell.floor();
                let light = |c: u32| { let c = c.wrapping_add(7).wrapping_mul(2654435761); 0.6f32 + 0.4f32 * (t + round * (c >> 16 & 255) as f32 / 256.0).cos() };
                part = part * part * (3.0 - 2.0 * part);
                light(cell as u32) * (1.0 - part) + light(cell as u32 + 1) * part
            };
        }
        let moves_ = how == Life::Wave || how == Life::Bounce;
        let (from, to, each) = (from.as_ptr(), to.as_mut_ptr(), each.as_ptr());
        let w = w as usize;
        for y in 0..h as usize {
            for x in 0..w {
                unsafe {
                    let e = *each.add(if lies { x } else { y });
                    let one;
                    let mut two = 0u32;
                    let k; // how much of the second
                    if moves_ {
                        let b = (if lies { y } else { x }) as i32 as f32 - e;
                        let f = b.floor();
                        let p = f as i32;
                        let at_ = |q: i32| if q < 0 || q >= across { 0u32 } else if lies { *from.add(q as usize * w + x) } else { *from.add(y * w + q as usize) };
                        one = at_(p);
                        two = at_(p + 1);
                        k = b - f;
                    } else { one = *from.add(y * w + x); k = 1.0 - e; }
                    if one == 0 && two == 0 { continue; }
                    let q = (256.0 * unit(k)) as u32;
                    let v = (((one & 0xFF00FF) * (256 - q) + (two & 0xFF00FF) * q) >> 8 & 0xFF00FF) | (((one >> 8 & 0xFF00FF) * (256 - q) + (two >> 8 & 0xFF00FF) * q) & 0xFF00FF00);
                    *to.add(y * w + x) = v;
                }
            }
        }
    }
    self.frames = out;
    self.at = 0;
    self.every = true;
    true
}
}
