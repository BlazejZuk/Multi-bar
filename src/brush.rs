//! Port of src/brush.h: what everything that moves on a bar is drawn with: colours, dots, streaks, soft fields and hills.
//! It writes premultiplied pixels straight into a picture. Used by show.rs, follow.rs and clicks.rs.
use crate::common::*;
use std::arch::x86_64::*;

/// (int)x as the C++ compiler does it: one instruction, without the tests that `as i32` adds
#[inline(always)] pub fn int(x: f32) -> i32 { unsafe { _mm_cvttss_si32(_mm_set_ss(x)) } }
/// Tone{r, g, b}
#[inline(always)] pub const fn rgb(r: f32, g: f32, b: f32) -> Tone { Tone { r, g, b } }

#[inline] pub fn tone(c: Color) -> Tone { rgb(c.GetR() as f32 / 255.0, c.GetG() as f32 / 255.0, c.GetB() as f32 / 255.0) }
#[inline] pub fn mix(a: Tone, b: Tone, k: f32) -> Tone { rgb(a.r + (b.r - a.r) * k, a.g + (b.g - a.g) * k, a.b + (b.b - a.b) * k) }
#[inline] pub fn wave(x: f32) -> f32 { // a sine, near enough and fast
    let mut x = x * 0.15915494;
    x -= int(x) as f32;
    if x < 0.0 { x += 1.0; }
    let s: f32 = if x < 0.5 { 1.0 } else { -1.0 };
    if x >= 0.5 { x -= 0.5; }
    x = x * 4.0 - 1.0; // -1 to 1 over half a turn
    let y = 1.0 - x * x;
    s * (0.775 * y + 0.225 * y * y)
}
#[inline] pub fn half(x: f32) -> f32 { 0.5 + 0.5 * wave(x) }
#[inline] pub fn clamp01(x: f32) -> f32 { if x < 0.0 { 0.0 } else if x > 1.0 { 1.0 } else { x } }
#[inline] pub fn smooth(x: f32) -> f32 { let x = clamp01(x); x * x * (3.0 - 2.0 * x) }
#[inline] pub fn chance(i: i32, k: i32) -> f32 { // always the same number from 0 to 1 for the same i and k
    let mut h = (i as u32).wrapping_mul(374761393).wrapping_add((k as u32).wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xFFFFFF) as i32 as f32 / 16777216.0
}
pub fn rainbow(h: f32) -> Tone {
    let h = h - h.floor();
    let part = |o: f32| { let mut x = h * 6.0 + o; x -= (x / 6.0).floor() * 6.0; clamp01((x - 3.0).abs() - 1.0) };
    rgb(part(0.0), part(4.0), part(2.0))
}
pub fn turned(c: Tone, by: f32) -> Tone { // the same brightness, another hue
    let (hi, lo) = (max(c.r, max(c.g, c.b)), min(c.r, min(c.g, c.b)));
    let d = hi - lo;
    if d < 0.05 { return rgb(c.r * 0.55, c.g * 0.75, c.b); }
    let h = if hi == c.r { (c.g - c.b) / d / 6.0 } else if hi == c.g { (c.b - c.r) / d / 6.0 + 1.0f32 / 3.0 } else { (c.r - c.g) / d / 6.0 + 2.0f32 / 3.0 };
    let n = rainbow(h + by);
    rgb(lo + n.r * d, lo + n.g * d, lo + n.b * d)
}

impl Stage {
    /// 1 at the mouse, 0 at that distance from it. reach is 90 where C++ leaves it out
    #[inline] pub fn touch(&self, x: f32, reach: f32) -> f32 {
        let mut d = (x - self.mouse) / reach;
        d = 1.0 - d * d;
        if self.near_ > 0.0 && d > 0.0 { self.near_ * d * d } else { 0.0 }
    }
    #[inline] pub fn length(&self) -> i32 { if self.side { self.h } else { self.w } }
    #[inline] pub fn thick(&self) -> i32 { if self.side { self.w } else { self.h } }
    /// along the bar, and away from the screen edge
    #[inline] pub unsafe fn at(&self, along: i32, up: i32) -> *mut u32 {
        let x = if self.side { if self.edge == 2 { up } else { self.w - 1 - up } } else { along };
        let y = if self.side { along } else if self.edge == 0 { self.h - 1 - up } else { up };
        self.px.offset(y as isize * self.stride as isize + x as isize)
    }
}
#[inline] pub fn put(d: &mut u32, c: Tone, a: f32) {
    if a <= 0.002 { return; }
    let A = int(a * 255.0 + 0.5);
    let k = 255 - A;
    let v = *d;
    // C++ counts in unsigned here; more than all of a colour wraps
    let part = |s: u32, c: f32| ((v >> s & 255).wrapping_mul(k as u32).wrapping_add(int(c * 255.0).wrapping_mul(A) as u32).wrapping_add(127) / 255) << s;
    *d = part(0, c.b) | part(8, c.g) | part(16, c.r) | ((v >> 24).wrapping_mul(k as u32).wrapping_add(255i32.wrapping_mul(A) as u32).wrapping_add(127) / 255) << 24;
}
// Eight points of a line at a time. a: how much of the colour, as for put; in: which of them there are.
#[inline] #[target_feature(enable = "avx2")]
unsafe fn eightOf(left: i32) -> __m256i { if left >= 8 { _mm256_set1_epi32(-1) } else { _mm256_cmpgt_epi32(_mm256_set1_epi32(left), _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7)) } }
#[inline] #[target_feature(enable = "avx2")]
unsafe fn eightTimes(c: Tone) -> __m256i { _mm256_unpacklo_epi8(_mm256_set1_epi32((255u32 << 24 | (int(c.r * 255.0) as u32) << 16 | (int(c.g * 255.0) as u32) << 8 | int(c.b * 255.0) as u32) as i32), _mm256_setzero_si256()) }
#[inline] #[target_feature(enable = "avx2")]
unsafe fn putEight(p: *mut u32, in_: __m256i, colour: __m256i, a: __m256) {
    let (none, full, half_, one) = (_mm256_setzero_si256(), _mm256_set1_epi16(255), _mm256_set1_epi16(127), _mm256_set1_epi16(1));
    let a = _mm256_and_ps(a, _mm256_cmp_ps::<_CMP_GT_OQ>(a, _mm256_set1_ps(0.002)));
    let k = _mm256_and_si256(in_, _mm256_mullo_epi32(_mm256_cvttps_epi32(_mm256_add_ps(_mm256_mul_ps(a, _mm256_set1_ps(255.0)), _mm256_set1_ps(0.5))), _mm256_set1_epi32(0x01010101)));
    if _mm256_testz_si256(k, k) != 0 { return; }
    let u = _mm256_maskload_epi32(p as *const i32, in_);
    let (kl, kh) = (_mm256_unpacklo_epi8(k, none), _mm256_unpackhi_epi8(k, none));
    let mut l = _mm256_add_epi16(_mm256_add_epi16(_mm256_mullo_epi16(colour, kl), _mm256_mullo_epi16(_mm256_unpacklo_epi8(u, none), _mm256_sub_epi16(full, kl))), half_);
    let mut h = _mm256_add_epi16(_mm256_add_epi16(_mm256_mullo_epi16(colour, kh), _mm256_mullo_epi16(_mm256_unpackhi_epi8(u, none), _mm256_sub_epi16(full, kh))), half_);
    l = _mm256_srli_epi16::<8>(_mm256_add_epi16(_mm256_add_epi16(l, one), _mm256_srli_epi16::<8>(l))); // divided by 255, exactly
    h = _mm256_srli_epi16::<8>(_mm256_add_epi16(_mm256_add_epi16(h, one), _mm256_srli_epi16::<8>(h)));
    _mm256_maskstore_epi32(p as *mut i32, in_, _mm256_packus_epi16(l, h));
}
#[target_feature(enable = "avx2")]
unsafe fn dotWide(s: &Stage, x: f32, y: f32, r: f32, c: Tone, a: f32, soft: bool, x0: i32, x1: i32, y0: i32, y1: i32) { // the same as below
    let (zero, one, all, R, by) = (_mm256_setzero_ps(), _mm256_set1_ps(1.0), _mm256_set1_ps(a), _mm256_set1_ps(r), _mm256_set1_ps(1.0 / (r * r)));
    let colour = eightTimes(c);
    let mut j = y0;
    while j <= y1 {
        let dy = j as f32 + 0.5 - y;
        let p = s.px.offset(j as isize * s.stride as isize);
        let mut i = x0;
        while i <= x1 {
            let dx = _mm256_add_ps(_mm256_set1_ps(i as f32 + 0.5 - x), _mm256_setr_ps(0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0));
            let d2 = _mm256_add_ps(_mm256_mul_ps(dx, dx), _mm256_set1_ps(dy * dy));
            let k = if soft { let k = _mm256_max_ps(zero, _mm256_sub_ps(one, _mm256_mul_ps(d2, by))); _mm256_mul_ps(k, k) }
                else { _mm256_min_ps(one, _mm256_max_ps(zero, _mm256_sub_ps(R, _mm256_sqrt_ps(d2)))) };
            putEight(p.offset(i as isize), eightOf(x1 + 1 - i), colour, _mm256_mul_ps(all, k));
            i += 8;
        }
        j += 1;
    }
}
#[target_feature(enable = "avx2")]
unsafe fn streakWide(s: &Stage, x0: f32, y0: f32, dx: f32, dy: f32, len2: f32, r: f32, c: Tone, a0: f32, a1: f32, ends: bool, l: i32, e: i32, t: i32, b: i32) {
    let (zero, one, R, X, Y) = (_mm256_setzero_ps(), _mm256_set1_ps(1.0), _mm256_set1_ps(r), _mm256_set1_ps(dx), _mm256_set1_ps(dy));
    let (from, more, by) = (_mm256_set1_ps(a0), _mm256_set1_ps(a1 - a0), _mm256_set1_ps(1.0 / len2));
    let colour = eightTimes(c);
    let mut j = t;
    while j <= b {
        let py = _mm256_set1_ps(j as f32 + 0.5 - y0);
        let p = s.px.offset(j as isize * s.stride as isize);
        let mut i = l;
        while i <= e {
            let px = _mm256_add_ps(_mm256_set1_ps(i as f32 + 0.5 - x0), _mm256_setr_ps(0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0));
            let along = _mm256_mul_ps(_mm256_add_ps(_mm256_mul_ps(px, X), _mm256_mul_ps(py, Y)), by);
            let k = _mm256_min_ps(one, _mm256_max_ps(zero, along));
            let (qx, qy) = (_mm256_sub_ps(px, _mm256_mul_ps(k, X)), _mm256_sub_ps(py, _mm256_mul_ps(k, Y)));
            let d = _mm256_sqrt_ps(_mm256_add_ps(_mm256_mul_ps(qx, qx), _mm256_mul_ps(qy, qy)));
            let mut a = _mm256_mul_ps(_mm256_add_ps(from, _mm256_mul_ps(more, k)), _mm256_min_ps(one, _mm256_max_ps(zero, _mm256_sub_ps(R, d))));
            if !ends { a = _mm256_and_ps(a, _mm256_and_ps(_mm256_cmp_ps::<_CMP_GE_OQ>(along, _mm256_set1_ps(-0.02)), _mm256_cmp_ps::<_CMP_LT_OQ>(along, one))); }
            putEight(p.offset(i as isize), eightOf(e + 1 - i), colour, a);
            i += 8;
        }
        j += 1;
    }
}
pub fn dot(s: &Stage, x: f32, y: f32, r: f32, c: Tone, a: f32, soft: bool) { // x, y in pixels
    let (x0, x1) = (max(s.clip.left, int((x - r).floor())), min(s.clip.right - 1, int((x + r).ceil())));
    let (y0, y1) = (max(s.clip.top, int((y - r).floor())), min(s.clip.bottom - 1, int((y + r).ceil())));
    if x0 > x1 || y0 > y1 { return; }
    unsafe {
        if wideSteps() && r > 0.0 { dotWide(s, x, y, r, c, a, soft, x0, x1, y0, y1); return; }
        for j in y0..=y1 {
            for i in x0..=x1 {
                let (dx, dy) = (i as f32 + 0.5 - x, j as f32 + 0.5 - y);
                let d2 = dx * dx + dy * dy;
                let p = s.px.offset(j as isize * s.stride as isize + i as isize);
                if soft { let k = 1.0 - d2 / (r * r); if k > 0.0 { put(&mut *p, c, a * k * k); } }
                else { let k = clamp01(r - d2.sqrt()); put(&mut *p, c, a * k); }
            }
        }
    }
}
/// ends (true where C++ leaves it out): round; without them the next piece can go on where this one stops
pub fn streak(s: &Stage, x0: f32, y0: f32, x1: f32, y1: f32, thick: f32, c: Tone, a0: f32, a1: f32, ends: bool) {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let len2 = max(0.01, dx * dx + dy * dy);
    let r = thick / 2.0 + 0.5;
    let (l, e) = (max(s.clip.left, int(min(x0, x1) - r)), min(s.clip.right - 1, int(max(x0, x1) + r)));
    let (t, b) = (max(s.clip.top, int(min(y0, y1) - r)), min(s.clip.bottom - 1, int(max(y0, y1) + r)));
    if l > e || t > b { return; }
    unsafe {
        if wideSteps() { streakWide(s, x0, y0, dx, dy, len2, r, c, a0, a1, ends, l, e, t, b); return; }
        for j in t..=b {
            for i in l..=e {
                let (px, py) = (i as f32 + 0.5 - x0, j as f32 + 0.5 - y0);
                let along = (px * dx + py * dy) / len2;
                let k = clamp01(along);
                let (qx, qy) = (px - k * dx, py - k * dy);
                if ends || (along >= -0.02 && along < 1.0) { put(&mut *s.px.offset(j as isize * s.stride as isize + i as isize), c, (a0 + (a1 - a0) * k) * clamp01(r - (qx * qx + qy * qy).sqrt())); }
            }
        }
    }
}

/// One line along the bar in one colour; a: how much of it at each point
pub fn row(s: &Stage, up: i32, a: &[u8], c: Tone) {
    let n = s.length();
    if up < 0 || up >= s.thick() { return; }
    let a = a.as_ptr();
    unsafe {
        if s.side { for i in 0..n { let v = *a.offset(i as isize); if v != 0 { put(&mut *s.at(i, up), c, v as f32 / 255.0); } } return; }
        let p = s.at(0, up);
        let (zero, full, half_, by) = (_mm_setzero_si128(), _mm_set1_epi16(255), _mm_set1_epi16(128), _mm_set1_epi16(257));
        let (b, g, r) = (int(c.b * 255.0 + 0.5) as i16, int(c.g * 255.0 + 0.5) as i16, int(c.r * 255.0 + 0.5) as i16);
        let colour = _mm_setr_epi16(b, g, r, 255, b, g, r, 255);
        let two = |a2: __m128i, d2: __m128i| {
            let x = _mm_add_epi16(_mm_mullo_epi16(colour, a2), _mm_mullo_epi16(d2, _mm_sub_epi16(full, a2)));
            _mm_mulhi_epu16(_mm_add_epi16(x, half_), by)
        };
        let mut i = 0;
        while i + 4 <= n {
            let four = (a.offset(i as isize) as *const i32).read_unaligned();
            if four != 0 {
                let q = p.offset(i as isize) as *mut __m128i;
                let mut k = _mm_unpacklo_epi8(_mm_cvtsi32_si128(four), zero);
                let d = _mm_loadu_si128(q);
                k = _mm_unpacklo_epi16(k, k);
                _mm_storeu_si128(q, _mm_packus_epi16(two(_mm_unpacklo_epi32(k, k), _mm_unpacklo_epi8(d, zero)), two(_mm_unpackhi_epi32(k, k), _mm_unpackhi_epi8(d, zero))));
            }
            i += 4;
        }
        while i < n { let v = *a.offset(i as isize); if v != 0 { put(&mut *p.offset(i as isize), c, v as f32 / 255.0); } i += 1; }
    }
}

// Lays a line of colours, in 64ths and premultiplied, over the picture, and moves them on by a step for the next line
static kGrain: [[i16; 16]; 2] = [[8, 8, 8, 8, 40, 40, 40, 40, 8, 8, 8, 8, 40, 40, 40, 40], [56, 56, 56, 56, 24, 24, 24, 24, 56, 56, 56, 56, 24, 24, 24, 24]]; // hides the steps between nearly equal colours
#[target_feature(enable = "avx2")]
unsafe fn layLineWide(p: *mut u32, now: *mut i16, step: *const i16, n: i32, odd: usize) -> i32 {
    let (dots, full, rest) = (_mm256_loadu_si256(kGrain[odd].as_ptr() as *const __m256i), _mm256_set1_epi16(255), _mm256_set1_epi16(128));
    let mut i = 0;
    while i + 4 <= n {
        let (at, to) = (now.offset(i as isize * 4) as *mut __m256i, p.offset(i as isize) as *mut __m128i);
        let v = _mm256_loadu_si256(at);
        let mut c = _mm256_srli_epi16::<6>(_mm256_max_epi16(_mm256_add_epi16(v, dots), _mm256_setzero_si256())); // rounding can take it a little below nothing
        _mm256_storeu_si256(at, _mm256_add_epi16(v, _mm256_loadu_si256(step.offset(i as isize * 4) as *const __m256i)));
        let k = _mm256_sub_epi16(full, _mm256_shufflehi_epi16::<0xFF>(_mm256_shufflelo_epi16::<0xFF>(c)));
        let m = _mm256_add_epi16(_mm256_mullo_epi16(_mm256_cvtepu8_epi16(_mm_loadu_si128(to)), k), rest);
        c = _mm256_add_epi16(c, _mm256_srli_epi16::<8>(_mm256_add_epi16(m, _mm256_srli_epi16::<8>(m))));
        _mm_storeu_si128(to, _mm_packus_epi16(_mm256_castsi256_si128(c), _mm256_extracti128_si256::<1>(c)));
        i += 4;
    }
    i
}
unsafe fn layLine(p: *mut u32, now: *mut i16, step: *const i16, n: i32, odd: usize) {
    let mut i = if wideSteps() { layLineWide(p, now, step, n, odd) } else { 0 };
    let (dots, full, rest, zero) = (_mm_loadu_si128(kGrain[odd].as_ptr() as *const __m128i), _mm_set1_epi16(255), _mm_set1_epi16(128), _mm_setzero_si128());
    while i < n {
        let two = i + 1 < n;
        let (at, to) = (now.offset(i as isize * 4) as *mut __m128i, p.offset(i as isize));
        let v = _mm_loadu_si128(at);
        let mut c = _mm_srli_epi16::<6>(_mm_max_epi16(_mm_add_epi16(v, dots), zero));
        _mm_storeu_si128(at, _mm_add_epi16(v, _mm_loadu_si128(step.offset(i as isize * 4) as *const __m128i)));
        let k = _mm_sub_epi16(full, _mm_shufflehi_epi16::<0xFF>(_mm_shufflelo_epi16::<0xFF>(c)));
        let under = if two { _mm_loadl_epi64(to as *const __m128i) } else { _mm_cvtsi32_si128(*to as i32) };
        let m = _mm_add_epi16(_mm_mullo_epi16(_mm_unpacklo_epi8(under, zero), k), rest);
        c = _mm_packus_epi16(_mm_add_epi16(c, _mm_srli_epi16::<8>(_mm_add_epi16(m, _mm_srli_epi16::<8>(m)))), zero);
        if two { _mm_storel_epi64(to as *mut __m128i, c); } else { *to = _mm_cvtsi128_si32(c) as u32; }
        i += 2;
    }
}

/// A picture worked out for one point in every `cell` pixels, then stretched.
pub struct Net {
    pub cell: i32, pub w: i32, pub h: i32, // points
    pub points: *mut i16, // blue, green, red and how much, each up to 255 * 64
}
static kept: G<Vec<i16>> = G::new(Vec::new()); // drawing happens in one thread only
impl Net {
    pub fn new(s: &Stage, cellSize: f32) -> Net {
        let cell = max(2, int(cellSize * s.u + 0.5));
        let (w, h) = (s.w / cell + 2, s.h / cell + 2);
        let mut points = kept.get();
        points.resize(w as usize * h as usize * 4, 0);
        Net { cell, w, h, points: points.as_mut_ptr() }
    }
    pub fn across(&self, s: &Stage) -> i32 { if s.side { self.w } else { self.h } } // points away from the edge
    #[inline] pub fn up(s: &Stage, v: f32) -> f32 { clamp01(if s.edge == 0 { 1.0 - v / s.h as f32 } else if s.edge == 1 { v / s.h as f32 } else if s.edge == 2 { v / s.w as f32 } else { 1.0 - v / s.w as f32 }) }
}
pub fn spread(s: &Stage, net: &Net) {
    let (cell, gw, gh) = (net.cell, net.w, net.h);
    let grid: *const i16 = net.points;
    // First every line of points is stretched along x. Then a line of the picture is the one above it plus a small step.
    let most = (gw * cell) as usize;
    static WIDE: G<[Vec<i16>; 2]> = G::new([Vec::new(), Vec::new()]);
    static STEP: G<Vec<i16>> = G::new(Vec::new());
    static ANY: G<Vec<bool>> = G::new(Vec::new());
    let (mut wide, mut step, mut any) = (WIDE.get(), STEP.get(), ANY.get());
    any.clear();
    any.resize(gh as usize, false);
    unsafe {
        for j in 0..gh as usize { let mut i = 0; while i < gw as usize && !any[j] { any[j] = *grid.add((j * gw as usize + i) * 4 + 3) != 0; i += 1; } }
        for v in wide.iter_mut() { v.resize(most * 4, 0); }
        step.resize(most * 4, 0);
        let part = _mm_set1_epi16((32768 / cell) as i16);
        let stretch = |j: i32, to: *mut i16| {
            let mut g = grid.add(j as usize * gw as usize * 4);
            let mut out = to;
            for _ in 0..gw - 1 {
                let mut now = _mm_loadl_epi64(g as *const __m128i);
                let mut by = _mm_sub_epi16(_mm_loadl_epi64(g.add(4) as *const __m128i), now);
                by = _mm_mulhi_epi16(_mm_slli_epi16::<1>(by), part);
                for _ in 0..cell { _mm_storel_epi64(out as *mut __m128i, now); now = _mm_add_epi16(now, by); out = out.add(4); }
                g = g.add(4);
            }
        };
        let mut have = -1; // the line of points that wide[1] holds
        let mut j = 0;
        while j * cell < s.h {
            if !any[j as usize] && !any[j as usize + 1] { j += 1; continue; }
            if have == j { wide.swap(0, 1); } else { stretch(j, wide[0].as_mut_ptr()); }
            stretch(j + 1, wide[1].as_mut_ptr());
            have = j + 1;
            let (a, b, to) = (wide[0].as_mut_ptr(), wide[1].as_ptr(), step.as_mut_ptr());
            let mut i = 0isize;
            while i < s.w as isize * 4 {
                _mm_storeu_si128(to.offset(i) as *mut __m128i, _mm_mulhi_epi16(_mm_slli_epi16::<1>(_mm_sub_epi16(_mm_loadu_si128(b.offset(i) as *const __m128i), _mm_loadu_si128(a.offset(i) as *const __m128i))), part));
                i += 8;
            }
            for y in j * cell..min(s.h, (j + 1) * cell) { layLine(s.px.offset(y as isize * s.stride as isize), a, to, s.w, (y & 1) as usize); }
            j += 1;
        }
    }
}
/// f(along, up, colour) returns how much; up: 0 at the screen edge, 1 at the desktop. The colour starts as s.one.
pub fn field(s: &Stage, cellSize: f32, mut f: impl FnMut(f32, f32, &mut Tone) -> f32) {
    let net = Net::new(s, cellSize);
    let m = net.across(s);
    for far in 0..net.w * net.h / m { // away from the edge first, so that f can keep what depends on the place along the bar
        for near in 0..m {
            let (i, j) = if s.side { (near, far) } else { (far, near) };
            let mut c = s.one;
            let a = clamp01(f(far as f32 * net.cell as f32 / s.u, Net::up(s, near as f32 * net.cell as f32), &mut c)) * 255.0 * 64.0;
            unsafe {
                let g = net.points.add((j as usize * net.w as usize + i as usize) * 4);
                *g = int(clamp01(c.b) * a) as i16;
                *g.add(1) = int(clamp01(c.g) * a) as i16;
                *g.add(2) = int(clamp01(c.r) * a) as i16;
                *g.add(3) = int(a) as i16;
            }
        }
    }
    spread(s, &net);
}
#[target_feature(enable = "avx2")]
unsafe fn hillLine(p: *mut u32, h: *const f32, n: i32, up: f32, slope: f32, much: f32, crest: f32, c: Tone) { // the wide form of the loop in hills(), and of row()
    let (zero, one, at, sl) = (_mm256_setzero_ps(), _mm256_set1_ps(1.0), _mm256_set1_ps(up), _mm256_set1_ps(slope));
    let (mu, more, top) = (_mm256_set1_ps(much), _mm256_set1_ps(crest), _mm256_set1_ps(255.0));
    let (none, full, half_, by, every) = (_mm256_setzero_si256(), _mm256_set1_epi16(255), _mm256_set1_epi16(128), _mm256_set1_epi16(257), _mm256_set1_epi32(0x01010101));
    let colour = _mm256_unpacklo_epi8(_mm256_set1_epi32((255u32 << 24 | (int(c.r * 255.0 + 0.5) as u32) << 16 | (int(c.g * 255.0 + 0.5) as u32) << 8 | int(c.b * 255.0 + 0.5) as u32) as i32), none);
    let mut i = 0;
    while i < n {
        let in_ = eightOf(n - i);
        let d = _mm256_sub_ps(_mm256_maskload_ps(h.offset(i as isize), in_), at);
        let edge = _mm256_max_ps(zero, _mm256_sub_ps(one, _mm256_mul_ps(d, sl)));
        let v = _mm256_mul_ps(_mm256_mul_ps(_mm256_max_ps(zero, _mm256_min_ps(one, d)), mu), _mm256_add_ps(one, _mm256_mul_ps(more, _mm256_mul_ps(edge, edge))));
        let k = _mm256_and_si256(in_, _mm256_mullo_epi32(_mm256_cvtps_epi32(_mm256_min_ps(v, top)), every)); // how much, in all four bytes of its pixel
        if _mm256_testz_si256(k, k) == 0 {
            let q = p.offset(i as isize) as *mut i32;
            let u = _mm256_maskload_epi32(q, in_);
            let (kl, kh) = (_mm256_unpacklo_epi8(k, none), _mm256_unpackhi_epi8(k, none));
            let mut l = _mm256_add_epi16(_mm256_mullo_epi16(colour, kl), _mm256_mullo_epi16(_mm256_unpacklo_epi8(u, none), _mm256_sub_epi16(full, kl)));
            let mut g = _mm256_add_epi16(_mm256_mullo_epi16(colour, kh), _mm256_mullo_epi16(_mm256_unpackhi_epi8(u, none), _mm256_sub_epi16(full, kh)));
            l = _mm256_mulhi_epu16(_mm256_add_epi16(l, half_), by);
            g = _mm256_mulhi_epu16(_mm256_add_epi16(g, half_), by);
            _mm256_maskstore_epi32(q, in_, _mm256_packus_epi16(l, g));
        }
        i += 8;
    }
}
/// Everything up to a height that changes along the bar, with a brighter crest
pub fn hills(s: &Stage, c: Tone, a: f32, crest: f32, mut height: impl FnMut(f32) -> f32) {
    let (L, mut T) = (s.length(), s.thick());
    static H: G<Vec<f32>> = G::new(Vec::new());
    static LINE: G<Vec<u8>> = G::new(Vec::new());
    let (mut h, mut line) = (H.get(), LINE.get());
    h.resize(L as usize + 4, 0.0);
    line.resize(L as usize + 4, 0);
    let (hp, lp) = (h.as_mut_ptr(), line.as_mut_ptr());
    unsafe {
        let mut i = 0;
        while i < L { // four at a time: straight pieces, too short to see
            let (x, y) = (height(i as f32 / s.u) * s.u, height((i + 4) as f32 / s.u) * s.u);
            for k in 0..4 { *hp.offset((i + k) as isize) = x + (y - x) * k as f32 / 4.0; }
            i += 4;
        }
        let mut high = *hp;
        for i in 1..L as isize { if high < *hp.offset(i) { high = *hp.offset(i); } }
        T = min(T, max(0, int(high.ceil()))); // nothing is above its highest point
        if !s.side && wideSteps() {
            for up in 0..T { hillLine(s.at(0, up), hp, L, up as f32, 1.0 / (5.0 * s.u), a * 255.0, crest, c); }
            return;
        }
        let (zero, one, slope) = (_mm_setzero_ps(), _mm_set1_ps(1.0), _mm_set1_ps(1.0 / (5.0 * s.u)));
        let (much, more, top) = (_mm_set1_ps(a * 255.0), _mm_set1_ps(crest), _mm_set1_ps(255.0));
        for up in 0..T {
            let at = _mm_set1_ps(up as f32);
            let mut i = 0;
            while i < L {
                let d = _mm_sub_ps(_mm_loadu_ps(hp.offset(i as isize)), at);
                let edge = _mm_max_ps(zero, _mm_sub_ps(one, _mm_mul_ps(d, slope)));
                let v = _mm_mul_ps(_mm_mul_ps(_mm_max_ps(zero, _mm_min_ps(one, d)), much), _mm_add_ps(one, _mm_mul_ps(more, _mm_mul_ps(edge, edge))));
                let w = _mm_cvtps_epi32(_mm_min_ps(v, top));
                (lp.offset(i as isize) as *mut i32).write_unaligned(_mm_cvtsi128_si32(_mm_packus_epi16(_mm_packs_epi32(w, w), w)));
                i += 4;
            }
            row(s, up, &line, c);
        }
    }
}
#[target_feature(enable = "avx2")]
unsafe fn lookUp(out: *mut u32, a: *const f32, b: *const f32, k: f32, table: *const u32, n: i32) { // rounds n up to eight
    let (by, zero, top) = (_mm256_set1_ps(k), _mm256_setzero_ps(), _mm256_set1_ps(255.0));
    let mut i = 0isize;
    while i < n as isize {
        let x = _mm256_loadu_ps(a.offset(i));
        let v = _mm256_add_ps(x, _mm256_mul_ps(_mm256_sub_ps(_mm256_loadu_ps(b.offset(i)), x), by));
        let some = _mm256_castps_si256(_mm256_cmp_ps::<_CMP_GT_OQ>(v, zero));
        let at = _mm256_cvttps_epi32(_mm256_max_ps(zero, _mm256_min_ps(top, v)));
        _mm256_storeu_si256(out.offset(i) as *mut __m256i, if _mm256_testz_si256(some, some) != 0 { _mm256_setzero_si256() } else { _mm256_and_si256(some, _mm256_i32gather_epi32::<4>(table as *const i32, at)) });
        i += 8;
    }
}
/// Like field(), but sharp: f(along, up) is stretched first and only then turned into a colour, from `from` to `to`
pub fn contour(s: &Stage, cellSize: f32, from: f32, to: f32, mut f: impl FnMut(f32, f32) -> f32, mut colour: impl FnMut(f32, &mut Tone) -> f32) {
    let cell = max(2, int(cellSize * s.u + 0.5));
    let (gw, gh) = (s.w / cell + 2, s.h / cell + 2);
    static GRID: G<Vec<f32>> = G::new(Vec::new());
    let mut grid = GRID.get();
    grid.resize(gw as usize * gh as usize, 0.0);
    let grid = grid.as_mut_ptr();
    unsafe {
        for j in 0..gh {
            for i in 0..gw {
                let (x, y) = (i as f32 * cell as f32, j as f32 * cell as f32);
                let up = if s.edge == 0 { s.h as f32 - y } else if s.edge == 1 { y } else if s.edge == 2 { x } else { s.w as f32 - x };
                *grid.add(j as usize * gw as usize + i as usize) = (min(to, f((if s.side { y } else { x }) / s.u, up)) - from) * 255.0 / (to - from);
            }
        }
        let mut table = [0u32; 256];
        for i in 0..256 { let mut c = s.one; let a = colour(i as f32 / 255.0, &mut c); put(&mut table[i], c, a); }
        // First every line of points is stretched along x, as in field()
        static OUT: G<Vec<u32>> = G::new(Vec::new());
        static WIDE: G<[Vec<f32>; 2]> = G::new([Vec::new(), Vec::new()]);
        let (mut out, mut wide) = (OUT.get(), WIDE.get());
        let most = ((gw * cell + 7) / 8 * 8) as usize;
        out.resize(most, 0);
        for v in wide.iter_mut() { v.resize(most, 0.0); }
        let out = out.as_mut_ptr();
        let stretch = |j: i32, to: *mut f32| {
            let g = grid.add(j as usize * gw as usize);
            for i in 0..gw as usize - 1 {
                let (from, by, to) = (*g.add(i), *g.add(i + 1) - *g.add(i), to.add(i * cell as usize));
                for x in 0..cell { *to.offset(x as isize) = from + by * x as f32 / cell as f32; }
            }
        };
        stretch(0, wide[1].as_mut_ptr());
        let mut j = 0;
        while j * cell < s.h {
            wide.swap(0, 1);
            stretch(j + 1, wide[1].as_mut_ptr());
            for y in j * cell..min(s.h, (j + 1) * cell) {
                let k = (y - j * cell) as f32 / cell as f32;
                let (a, b) = (wide[0].as_ptr(), wide[1].as_ptr());
                if wideSteps() { lookUp(out, a, b, k, table.as_ptr(), s.w); }
                else {
                    for x in 0..s.w as isize {
                        let v = *a.offset(x) + (*b.offset(x) - *a.offset(x)) * k;
                        *out.offset(x) = if v <= 0.0 { 0 } else { table[if v >= 255.0 { 255 } else { (int(v) & 255) as usize }] };
                    }
                }
                let p = s.px.offset(y as isize * s.stride as isize);
                blendOver(p, p, out, s.w);
            }
            j += 1;
        }
    }
}
