//! Port of src/show.cpp: what can move behind the buttons, and the light along the edge of a bar. Everything is worked out
//! from the time alone, so nothing has to be remembered between two pictures. Soft things are worked
//! out for every few pixels and stretched; small things are drawn one by one.
use crate::brush::{chance, clamp01, contour, dot, field, half, hills, int, mix, put, rainbow, rgb, row, smooth, spread, streak, tone, turned, wave, Net};
use crate::common::*;
use std::arch::x86_64::*;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::Sleep;

// ---- the sound of the PC -------------------------------------------------------
// Only how loud it is, which Windows measures anyway; no sound is recorded.
const kHeard: u32 = 256;
const kHearEvery: u32 = 16; // ms
static g_heard: [AtomicU32; kHeard as usize] = [const { AtomicU32::new(0) }; kHeard as usize]; // the bits of an f32
static g_heardAt: AtomicU32 = AtomicU32::new(0);
static g_listenUntil: AtomicU64 = AtomicU64::new(0);
pub static g_pretendSound: G<bool> = G::new(false); // the designer moves to a pretend beat while the PC is silent

fn listen() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let all: Option<IMMDeviceEnumerator> = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
        let mut meter: Option<IAudioMeterInformation> = None;
        let mut looked = 0u64;
        while GetTickCount64() < g_listenUntil.load(SeqCst) {
            if let Some(all) = &all {
                if GetTickCount64().wrapping_sub(looked) > 2000 { // the speakers can change
                    looked = GetTickCount64();
                    drop(meter.take());
                    if let Ok(out) = all.GetDefaultAudioEndpoint(eRender, eMultimedia) { meter = out.Activate(CLSCTX_ALL, None).ok(); }
                }
            }
            let v = meter.as_ref().and_then(|m| m.GetPeakValue().ok()).unwrap_or(0.0);
            let n = g_heardAt.load(SeqCst).wrapping_add(1);
            g_heard[(n % kHeard) as usize].store(v.to_bits(), SeqCst);
            g_heardAt.store(n, SeqCst);
            Sleep(kHearEvery - 1);
        }
        drop(meter);
        drop(all);
        CoUninitialize();
    }
}
pub fn soundLevel(ago: f64) -> f64 {
    static ON: AtomicBool = AtomicBool::new(false);
    let now = unsafe { GetTickCount64() };
    g_listenUntil.store(now + 1500, SeqCst);
    if !ON.swap(true, SeqCst) { std::thread::spawn(|| { listen(); ON.store(false, SeqCst); }); }
    static quietSince: G<u64> = G::new(0);
    let heard = |n: u32| f32::from_bits(g_heard[(n % kHeard) as usize].load(SeqCst));
    let n = g_heardAt.load(SeqCst);
    if heard(n) > 0.004 { quietSince.set(now); }
    if g_pretendSound.v() && now.wrapping_sub(quietSince.v()) > 1500 { // the designer shows what it would look like
        let t = seconds() - ago;
        let beat = t % 0.5;
        return (0.25 + 0.6 * (-beat * 7.0).exp()) * (0.7 + 0.3 * (t * 1.3).sin()) + 0.12 * (t * 9.1).sin().abs();
    }
    let back = (ago * 1000.0 / kHearEvery as f64) as i64 as u32;
    if back >= kHeard - 2 { 0.0 } else { (heard(n.wrapping_sub(back)) as f64).sqrt() }
}

// ---- the shows -------------------------------------------------------------------------
fn flow(s: &Stage) {
    let t = s.t;
    let (mut last, mut p, mut q, mut m) = (-1e9f32, 0f32, 0f32, 0f32);
    field(s, 8.0, |x, up, c| {
        if x != last { // the same all the way up
            last = x;
            p = x * 0.0042 + t * 0.42 + 1.3 * wave(x * 0.0019 - t * 0.23);
            q = x * 0.0031 - t * 0.31 + 1.7 * wave(x * 0.0013 + t * 0.17);
            m = 0.5 * s.touch(x, 150.0);
        }
        *c = mix(s.one, s.two, half(p + up * 0.9));
        s.power * min(1.0, 0.25 + 0.75 * half(q - up * 0.7) + m)
    });
}
// Eight at a time
#[inline] #[target_feature(enable = "avx2")]
unsafe fn waveWide(x: __m256) -> __m256 {
    let (one, half_) = (_mm256_set1_ps(1.0), _mm256_set1_ps(0.5));
    let mut x = _mm256_mul_ps(x, _mm256_set1_ps(0.15915494));
    x = _mm256_sub_ps(x, _mm256_floor_ps(x));
    let second = _mm256_cmp_ps::<_CMP_GE_OQ>(x, half_);
    x = _mm256_sub_ps(_mm256_mul_ps(_mm256_sub_ps(x, _mm256_and_ps(second, half_)), _mm256_set1_ps(4.0)), one);
    let mut y = _mm256_sub_ps(one, _mm256_mul_ps(x, x));
    y = _mm256_mul_ps(y, _mm256_add_ps(_mm256_set1_ps(0.775), _mm256_mul_ps(_mm256_set1_ps(0.225), y)));
    _mm256_xor_ps(y, _mm256_and_ps(second, _mm256_set1_ps(-0.0)))
}
mod eight {
    use std::arch::x86_64::*;
    #[inline] #[target_feature(enable = "avx2")] pub unsafe fn num(v: f32) -> __m256 { _mm256_set1_ps(v) }
    #[inline] #[target_feature(enable = "avx2")] pub unsafe fn mul(a: __m256, b: __m256) -> __m256 { _mm256_mul_ps(a, b) }
    #[inline] #[target_feature(enable = "avx2")] pub unsafe fn add(a: __m256, b: __m256) -> __m256 { _mm256_add_ps(a, b) }
    #[inline] #[target_feature(enable = "avx2")] pub unsafe fn sub(a: __m256, b: __m256) -> __m256 { _mm256_sub_ps(a, b) }
    #[inline] #[target_feature(enable = "avx2")] pub unsafe fn unit(v: __m256) -> __m256 { _mm256_max_ps(_mm256_setzero_ps(), _mm256_min_ps(_mm256_set1_ps(1.0), v)) }
    #[inline] #[target_feature(enable = "avx2")] pub unsafe fn part(v: __m256) -> __m256 { let h = _mm256_set1_ps(0.5); add(h, mul(h, super::waveWide(v))) }
}
#[target_feature(enable = "avx2")]
unsafe fn auroraWide(s: &Stage, net: &Net, t: f32) { // the same as below
    use eight::{add, mul, num, part, sub, unit};
    const sheets: usize = 3;
    let (along, across) = (if s.side { net.h } else { net.w }, net.across(s));
    let (zero, one) = (_mm256_setzero_ps(), _mm256_set1_ps(1.0));
    let mut n = 0;
    while n < along {
        let x = mul(add(num(n as f32), _mm256_setr_ps(0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0)), num(net.cell as f32 / s.u));
        let (mut foot, mut bright, mut high) = ([zero; sheets], [zero; sheets], [zero; sheets]);
        let mut m = mul(sub(x, num(s.mouse)), num(1.0f32 / 120.0));
        m = _mm256_max_ps(zero, sub(one, mul(m, m)));
        m = mul(num(max(0.0, s.near_)), mul(m, m));
        for k in 0..sheets {
            let K = k as f32;
            let bend = add(x, mul(num(46.0), waveWide(add(mul(x, num(0.0061)), num(t * (0.21 - 0.13 * K) + K * 2.3)))));
            let fine = part(add(add(mul(bend, num(0.071 + 0.017 * K)), mul(num(2.4), waveWide(sub(mul(bend, num(0.013)), num(t * 0.33))))), num(t * (0.6 - 0.4 * K))));
            let finer = part(sub(add(mul(bend, num(0.31 - 0.05 * K)), mul(num(3.0), waveWide(add(mul(bend, num(0.021)), num(t * 0.4))))), num(t * 0.9)));
            let rays = add(mul(num(0.66), fine), mul(num(0.34), finer));
            let i = part(add(mul(bend, num(0.0068 + 0.0017 * K)), num(t * (0.19 - 0.15 * K) + K * 1.9)));
            foot[k] = add(num(0.02 + 0.11 * K), mul(num(0.17), part(add(mul(bend, num(0.0127)), num(t * 0.24 + (k * 4) as f32)))));
            bright[k] = add(mul(mul(mul(i, i), add(num(0.42), mul(num(0.58), rays))), num(if k != 0 { 0.75 } else { 1.0 })), mul(mul(num(0.55), m), add(num(0.3), mul(num(0.7), rays))));
            high[k] = _mm256_div_ps(num(0.62), add(add(mul(num(0.35), m), num(0.30 + 0.08 * K)), mul(mul(num(0.62), rays), add(num(0.35), mul(num(0.65), i)))));
        }
        let hue = sub(mul(num(0.16), waveWide(sub(mul(x, num(0.0043)), num(t * 0.17)))), num(0.12));
        for j in 0..across {
            let up = num(Net::up(s, j as f32 * net.cell as f32));
            let (mut all, mut over) = (zero, zero);
            for k in 0..sheets {
                let d = sub(up, foot[k]);
                let (low, mut v) = (unit(add(one, mul(d, num(7.0)))), unit(sub(one, mul(d, high[k]))));
                v = _mm256_blendv_ps(mul(v, v), mul(mul(low, low), sub(num(3.0), add(low, low))), _mm256_cmp_ps::<_CMP_LT_OQ>(d, zero));
                v = mul(v, bright[k]);
                all = add(all, v);
                over = add(over, mul(v, _mm256_max_ps(zero, d)));
            }
            let k = unit(add(_mm256_div_ps(mul(num(1.9), over), _mm256_max_ps(all, num(0.001))), hue));
            let a = mul(unit(mul(num(s.power), _mm256_min_ps(one, mul(all, num(1.5))))), num((255 * 64) as f32));
            let mut out = [[0f32; 8]; 4];
            let (from, to) = ([s.one.b, s.one.g, s.one.r], [s.two.b, s.two.g, s.two.r]);
            for c in 0..3 { _mm256_storeu_ps(out[c].as_mut_ptr(), mul(unit(add(num(from[c]), mul(num(to[c] - from[c]), k))), a)); }
            _mm256_storeu_ps(out[3].as_mut_ptr(), a);
            let mut q = 0;
            while q < 8 && n + q < along {
                let g = net.points.offset(if s.side { (n + q) as isize * net.w as isize + j as isize } else { j as isize * net.w as isize + (n + q) as isize } * 4);
                for c in 0..4 { *g.add(c) = int(out[c][q as usize]) as i16; }
                q += 1;
            }
        }
        n += 8;
    }
}
fn aurora(s: &Stage) {
    let t = s.t * 0.8;
    if wideSteps() {
        let net = Net::new(s, 4.4);
        unsafe { auroraWide(s, &net, t); }
        spread(s, &net);
        return;
    }
    const sheets: usize = 3;
    let mut last = -1e9f32;
    let (mut foot, mut bright, mut high, mut hue) = ([0f32; sheets], [0f32; sheets], [0f32; sheets], 0f32);
    field(s, 4.4, |x, up, c| {
        if x != last { // the same all the way up
            last = x;
            let m = s.touch(x, 120.0);
            for k in 0..sheets { // hanging curtains, each with folds and rays of its own
                let K = k as f32;
                let bend = x + 46.0 * wave(x * 0.0061 + t * (0.21 - 0.13 * K) + K * 2.3);
                let rays = 0.66 * half(bend * (0.071 + 0.017 * K) + 2.4 * wave(bend * 0.013 - t * 0.33) + t * (0.6 - 0.4 * K)) + 0.34 * half(bend * (0.31 - 0.05 * K) + 3.0 * wave(bend * 0.021 + t * 0.4) - t * 0.9);
                let i = half(bend * (0.0068 + 0.0017 * K) + t * (0.19 - 0.15 * K) + K * 1.9);
                foot[k] = 0.02 + 0.11 * K + 0.17 * half(bend * 0.0127 + t * 0.24 + (k * 4) as f32);
                bright[k] = i * i * (0.42 + 0.58 * rays) * (if k != 0 { 0.75 } else { 1.0 });
                bright[k] += 0.55 * m * (0.3 + 0.7 * rays);
                high[k] = 1.0 / (0.35 * m + 0.30 + 0.62 * rays * (0.35 + 0.65 * i) + 0.08 * K);
            }
            hue = 0.16 * wave(x * 0.0043 - t * 0.17);
        }
        let (mut all, mut over) = (0f32, 0f32);
        for k in 0..sheets {
            let d = up - foot[k];
            let mut v;
            if d < 0.0 { v = smooth(1.0 + d * 7.0); } else { v = clamp01(1.0 - d * high[k] * 0.62); v *= v; }
            v *= bright[k];
            all += v;
            over += v * max(0.0, d);
        }
        *c = mix(s.one, s.two, clamp01(1.9 * over / max(all, 0.001) - 0.12 + hue));
        s.power * min(1.0, all * 1.5)
    });
}
fn sea(s: &Stage) {
    let (t, T) = (s.t, s.thick() as f32 / s.u);
    for k in 0..3 {
        let K = k as f32;
        let f = 0.011 + 0.004 * K;
        let v = (0.9 + 0.35 * K) * (if k == 1 { -1.0 } else { 1.0 });
        let base = T * (0.62 - 0.17 * K);
        let high = T * (0.13 - 0.02 * K);
        hills(s, mix(s.two, s.one, K / 2.0), s.power * (0.32 + 0.1 * K), 0.9, |x| {
            let m = s.touch(x, 110.0);
            base + high * (wave(x * f + t * v + (k * 2) as f32) + 0.6 * wave(x * f * 1.9 - t * v * 0.7 + K)) + (if m > 0.0 { T * m * (0.13 + 0.05 * wave((x - s.mouse).abs() * 0.16 - t * 7.0 - K)) } else { 0.0 })
        });
    }
}
fn stars(s: &Stage) {
    let (t, L, T) = (s.t, s.length() as f32 / s.u, s.thick() as f32 / s.u);
    field(s, 10.0, |x, up, c| { // a faint cloud of light
        let a = half(x * 0.0037 + t * 0.06 + 2.0 * wave(x * 0.0011 + 1.0) + up * 1.4);
        *c = mix(s.one, s.two, half(x * 0.0023 - t * 0.05));
        s.power * (0.38 * a * a + 0.35 * s.touch(x, 130.0))
    });
    let white = if s.light { mix(s.one, rgb(0.0, 0.0, 0.0), 0.3) } else { rgb(1.0, 1.0, 1.0) };
    let n = int(L * T / 420.0);
    for i in 0..n {
        let x = (chance(i, 1) * L + t * (0.6 + 1.8 * chance(i, 3))) % L;
        let y = chance(i, 2) * T;
        let mut r = 0.5 + 1.1 * chance(i, 4) * chance(i, 5);
        let mut light = 0.35 + 0.65 * half(t * (0.7 + 2.4 * chance(i, 6)) + i as f32);
        let m = s.touch(x, 90.0);
        light = min(1.0, light + m);
        r += 0.7 * m;
        let (px, py) = ((if s.side { y } else { x }) * s.u, (if s.side { x } else { y }) * s.u);
        let c = mix(white, if i & 1 != 0 { s.one } else { s.two }, 0.35 * chance(i, 7));
        if r > 1.05 { dot(s, px, py, r * 3.2 * s.u, c, s.power * 0.35 * light, true); }
        dot(s, px, py, max(0.9, r * s.u), c, min(1.0, s.power * 1.2) * light, false);
    }
    let turn = int(t / 6.5); // a shooting star now and then
    let in_ = t - turn as f32 * 6.5;
    if in_ < 1.1 {
        let x = L * (0.1 + 0.7 * chance(turn, 11)) + in_ * 420.0;
        let y = T * (0.15 + 0.3 * chance(turn, 12)) + in_ * T * 0.45;
        let a = s.power * (in_ / 1.1 * 3.14).sin();
        if s.side { streak(s, y * s.u, (x - 70.0) * s.u, (y + 5.0) * s.u, x * s.u, 1.6 * s.u, white, 0.0, a, true); }
        else { streak(s, (x - 70.0) * s.u, (y - 6.0) * s.u, x * s.u, y * s.u, 1.6 * s.u, white, 0.0, a, true); }
    }
}
// Things that fall or rise on the screen, wherever the bar is. f(i, x, y, turn): x, y in units; y runs through the height and starts again.
fn fall(s: &Stage, n: i32, speed: f32, spread: f32, rise: bool, mut f: impl FnMut(i32, f32, f32, i32)) {
    let (W, H) = (s.w as f32 / s.u, s.h as f32 / s.u + 24.0);
    for i in 0..n {
        let way = chance(i, 21) * H + s.t * speed * (1.0 - spread + 2.0 * spread * chance(i, 22));
        let turn = int(way / H);
        let y = way - turn as f32 * H - 12.0;
        f(i, chance(i, turn.wrapping_add(40)) * (W + 40.0) - 20.0, if rise { H - 24.0 - y } else { y }, turn);
    }
}
// Moves something out of the way of the mouse, by at most that much
fn away(s: &Stage, x: &mut f32, y: &mut f32, most: f32) {
    let a = if s.side { y } else { x };
    let d = *a - s.mouse;
    *a += (if d < 0.0 { -1.0 } else { 1.0 }) * most * s.touch(*a, 70.0) * min(1.0, 0.4 + d.abs() / 20.0);
}
fn amount(s: &Stage, each: f32) -> i32 { max(4, min(900, int(s.w as f32 / s.u * s.h as f32 / s.u / each))) }
fn snow(s: &Stage) {
    let c = s.one;
    let H = s.h as f32 / s.u;
    fall(s, amount(s, if s.side { 330.0 } else { 230.0 }), 17.0, 0.45, false, |i, mut x, mut y, _| {
        let z = chance(i, 25);
        let r = 0.8 + 1.7 * z * z;
        x += 6.0 * wave(s.t * (0.6 + chance(i, 26)) + i as f32) + s.t * 3.0;
        x = (x + 20.0) % (s.w as f32 / s.u + 40.0) - 20.0;
        away(s, &mut x, &mut y, 30.0);
        let a = s.power * (0.45 + 0.55 * z);
        dot(s, x * s.u, y * s.u, (r + 0.6) * s.u, c, a, r > 1.6);
        if r > 1.6 { dot(s, x * s.u, y * s.u, r * 0.75 * s.u, c, a, false); }
    });
    if !s.side { // some of it stays on the ground
        for x in 0..s.w {
            let p = x as f32 / s.u;
            let h = (1.6 + 1.4 * half(p * 0.021) + 0.9 * half(p * 0.083 + 1.0)) * min(1.0, H / 40.0) * s.u;
            for up in 0..int(h.ceil()) { unsafe { put(&mut *s.px.offset((s.h - 1 - up) as isize * s.stride as isize + x as isize), c, s.power * 0.85 * clamp01(h - up as f32)); } }
        }
    }
}
fn rain(s: &Stage) {
    let H = s.h as f32 / s.u;
    fall(s, amount(s, 260.0), 150.0, 0.25, false, |i, x, y, _| {
        let z = chance(i, 25);
        let len = 7.0 + 9.0 * z;
        let dry = if s.side { 0.0 } else { min(1.0, 1.6 * s.touch(x, 46.0)) }; // the mouse has an umbrella
        streak(s, (x - len * 0.16) * s.u, (y - len) * s.u, x * s.u, y * s.u, (0.7 + 0.6 * z) * s.u, mix(s.one, s.two, chance(i, 27)), 0.0, s.power * (0.3 + 0.6 * z) * (1.0 - dry), true);
        let down = y - H;
        if down > 0.0 && down < 9.0 && !s.side && dry < 0.5 { // it splashes
            for k in [-1f32, 1.0] { dot(s, (x + k * down * 0.55) * s.u, (H - 1.0 - down * 0.7 * (1.0 - down / 12.0)) * s.u, 0.9 * s.u, s.one, s.power * 0.8 * (1.0 - down / 9.0), false); }
        }
    });
}
fn fireflies(s: &Stage) {
    let (t, W, H) = (s.t, s.w as f32 / s.u, s.h as f32 / s.u);
    let n = amount(s, 1500.0);
    for i in 0..n {
        let I = i as f32;
        let v = 0.25 + 0.4 * chance(i, 1);
        let mut x = chance(i, 2) * W + 34.0 * wave(t * v + I) + 15.0 * wave(t * v * 2.3 + (i * 2) as f32);
        let mut y = H * (0.5 + 0.42 * wave(t * v * 1.4 + I * 3.7));
        let mut light = smooth(half(t * (0.9 + chance(i, 3)) + I * 1.9) * 1.3 - 0.15);
        let along = if s.side { &mut y } else { &mut x }; // they are curious
        let m = s.touch(*along, 260.0);
        *along += (s.mouse - *along) * 0.62 * m;
        light = min(1.0, light + 0.6 * m);
        let c = mix(s.one, s.two, chance(i, 4));
        dot(s, x * s.u, y * s.u, (7.0 + 6.0 * chance(i, 5)) * s.u, c, s.power * 0.6 * light, true);
        dot(s, x * s.u, y * s.u, 1.7 * s.u, mix(c, if s.light { c } else { rgb(1.0, 1.0, 1.0) }, 0.6), min(1.0, s.power * 1.3) * light, false);
    }
}
fn lava(s: &Stage) {
    let (t, L, T) = (s.t * 0.55, s.length() as f32 / s.u, s.thick() as f32 / s.u);
    static BALLS: G<Vec<(f32, f32, f32)>> = G::new(Vec::new()); // bx, by, br
    let n = max(3, int(L / 62.0));
    let balls = BALLS.get();
    balls.resize(n as usize, (0.0, 0.0, 0.0));
    for i in 0..n {
        let I = i as f32;
        balls[i as usize] = (
            (I + 0.5) * L / n as f32 + 26.0 * wave(t * (0.4 + 0.3 * chance(i, 1)) + I),
            T * (0.5 + 0.62 * wave(t * (0.5 + 0.5 * chance(i, 2)) + I * 2.6)),
            T * (0.2 + 0.2 * chance(i, 3)));
    }
    let balls = balls.as_ptr();
    let z = s;
    contour(s, 4.0, 0.72, 3.2, |x, y| {
        let mut sum = 0f32;
        let y = y / z.u;
        let at = int(x * n as f32 / L);
        for i in max(0, at - 2)..=min(n - 1, at + 2) {
            let (bx, by, br) = unsafe { *balls.offset(i as isize) };
            let (dx, dy) = ((x - bx) * 0.72, y - by);
            sum += br * br / (dx * dx + dy * dy + 1.0);
        }
        if z.near_ > 0.0 { // one more, that follows the mouse
            let (r, dx, dy) = (T * 0.44 * z.near_, (x - z.mouse) * 0.72, y - T * 0.45);
            sum += r * r / (dx * dx + dy * dy + 1.0);
        }
        sum + 0.0045 * T * T / ((y + 2.0) * (y + 2.0)) // some of it always lies on the ground
    }, |v, c| {
        *c = mix(z.one, z.two, smooth(v * 1.5));
        z.power * clamp01(v * 14.0) * (0.8 + 0.2 * smooth(v * 3.0))
    });
}
fn grid(s: &Stage) { // a floor of light that runs towards you, under a glowing horizon
    let (t, L, T) = (s.t, s.length() as f32, s.thick() as f32);
    let (sky, u) = ((T * 0.66).floor(), s.u);
    let W = int(L);
    static LINE: G<Vec<u8>> = G::new(Vec::new());
    static GLOW: G<Vec<u8>> = G::new(Vec::new());
    let (line, glow) = (LINE.get(), GLOW.get());
    line.resize(W as usize, 0);
    glow.resize(W as usize, 0);
    for x in 0..W { let mid = 1.0 - (x as f32 - L / 2.0).abs() / (L * 0.5); glow[x as usize] = int(255.0 * min(1.0, 0.4 + 0.6 * mid * mid + 0.6 * s.touch(x as f32 / u, 170.0))) as u8; }
    let glow: &[u8] = glow;
    let mut lay = |up: i32, c: Tone, a: f32| {
        let k = int(clamp01(a) * 256.0);
        for (l, g) in line.iter_mut().zip(glow) { *l = (*g as i32 * k >> 8) as u8; }
        row(s, up, line, c);
    };
    for up in 0..int(T) {
        let U = up as f32;
        lay(up, s.two, if U >= sky { s.power * smooth(1.0 - (U - sky) / (T - sky)) * 0.75 } else { s.power * (0.05 + 0.3 * smooth(1.0 - (sky - U) / (T * 0.3))) });
    }
    let run = t * 0.9 - (t * 0.9).floor();
    for k in 0..8 {
        let z = 1.0 + ((k + 1) as f32 - run) * 0.55;
        let y = sky * (1.0 - 1.0 / z);
        let a = s.power * clamp01(1.15 - k as f32 * 0.13) * (if k != 0 { 1.0 } else { 1.0 - run * 0.3 });
        let y0 = int(y);
        lay(y0, s.one, a * (1.0 - (y - y0 as f32)));
        lay(y0 + 1, s.one, a * (y - y0 as f32));
    }
    let lines = int(L / (30.0 * u)) / 2 + 3;
    for i in -lines..=lines {
        for up in 0..int(sky) {
            let far_ = (i * 30) as f32 * u;
            let near_ = 1.0 - up as f32 / sky;
            let x = L / 2.0 + far_ + 60.0 * u * near_ * (far_ / (320.0 * u)).tanh();
            let x0 = int(x.floor());
            for q in 0..2 {
                if x0 + q >= 0 && x0 + q < W { unsafe { put(&mut *s.at(x0 + q, up), s.one, s.power * (0.12 + 0.68 * near_) * (if q != 0 { x - x0 as f32 } else { 1.0 - (x - x0 as f32) }) * glow[(x0 + q) as usize] as f32 / 255.0); } }
            }
        }
    }
    lay(int(sky), mix(s.two, rgb(1.0, 1.0, 1.0), 0.35), s.power * 1.4);
}
fn code(s: &Stage) { // falling signs
    static SIGNS: G<Vec<u8>> = G::new(Vec::new());
    static SIZE_: G<i32> = G::new(0);
    static text: &[u8; 32] = b"0123456789ABCDEFHKLNPRTXYZ+*<>=#";
    const kinds: i32 = 32;
    let signs = SIGNS.get();
    let z = max(6, int(10.0 * s.u));
    if SIZE_.v() != z { // drawn once
        SIZE_.set(z);
        let b = Bitmap::new(z, z * kinds, PixelFormat32bppPARGB);
        {
            let g = Graphics::fromImage(&b);
            for i in 0..kinds { drawText(&g, &[text[i as usize] as u16][..], &rc(0, i * z, z, i * z + z), "Consolas", z as f32 * 0.95, true, Color::rgb(255, 255, 255), 1, false); }
        }
        signs.clear();
        signs.resize(z as usize * z as usize * kinds as usize, 0);
        let mut d = BitmapData::default();
        let r = Rect::new(0, 0, z, z * kinds);
        if b.LockBits(&r, ImageLockModeRead, PixelFormat32bppPARGB, &mut d) == Ok_ {
            for y in 0..z * kinds { for x in 0..z { signs[y as usize * z as usize + x as usize] = unsafe { *(d.Scan0 as *const u8).offset((y * d.Stride + x * 4 + 3) as isize) }; } }
            b.UnlockBits(&mut d);
        }
    }
    let signs = signs.as_ptr();
    let (cols, rows) = (s.w / z + 1, s.h / z + 1);
    let tail = max(4, min(12, rows));
    for i in 0..cols {
        let round = (rows + tail + 6) as f32;
        let pos = s.t * (3.2 + 4.0 * chance(i, 1)) + chance(i, 2) * round;
        let head = pos - (pos / round).floor() * round;
        let m = if s.side { 0.0 } else { s.touch((i as f32 + 0.5) * z as f32 / s.u, 80.0) };
        if chance(i, 3) < 0.25 && m <= 0.0 { continue; }
        for j in max(0, int(head) - tail)..=min(rows - 1, int(head)) {
            let mut a = 1.0 - (head - j as f32) / (tail + 1) as f32;
            let first = j == int(head);
            let sign = int(chance(i * 131 + j, int(s.t * (if first { 9.0 } else { 1.2 }) + chance(i, j))) * kinds as f32) % kinds;
            a = min(1.0, a + 0.5 * m);
            let c = if first { mix(s.one, if s.light { s.two } else { rgb(1.0, 1.0, 1.0) }, 0.75) } else { mix(s.two, s.one, a) };
            for y in 0..z {
                let Y = j * z + y;
                if Y >= s.h { break; }
                let mut x = 0;
                while x < z && i * z + x < s.w {
                    unsafe {
                        let v = *signs.offset((sign * z + y) as isize * z as isize + x as isize);
                        if v != 0 { put(&mut *s.px.offset(Y as isize * s.stride as isize + (i * z + x) as isize), c, s.power * a * a * v as f32 / 255.0); }
                    }
                    x += 1;
                }
            }
        }
    }
}
fn sound(s: &Stage) { // from the middle outwards: now, and a moment ago
    let (L, T, step) = (s.length(), s.thick(), max(3, int(7.0 * s.u)));
    let wide = max(2, step * 2 / 3);
    let n = L / 2 / step + 1;
    let TF = T as f32;
    for k in 0..n {
        let K = k as f32;
        let far_ = K / n as f32;
        let v = soundLevel((far_ * 1.6) as f64) as f32;
        let shape = 0.55 + 0.45 * wave(K * 1.7 + s.t * 5.0) * wave(K * 0.61 - s.t * 2.3);
        let mut h = (0.06 + 0.94 * clamp01(v * 1.15 * shape) * (1.0 - 0.55 * far_)) * TF;
        let low = mix(s.one, s.two, far_);
        let high = mix(low, if s.light { low } else { rgb(1.0, 1.0, 1.0) }, 0.35);
        let plain = h;
        for side in 0..if k != 0 { 2 } else { 1 } {
            let x0 = L / 2 + (if side != 0 { -k } else { k }) * step - wide / 2;
            h = max(plain, TF * 0.8 * s.touch((x0 + wide / 2) as f32 / s.u, 75.0) * (0.75 + 0.25 * wave(K * 2.1 + s.t * 6.0)));
            for up in 0..min(T, int(h.ceil())) {
                let U = up as f32;
                for x in max(0, x0)..min(L, x0 + wide) { unsafe { put(&mut *s.at(x, up), mix(low, high, U / TF), s.power * clamp01(h - U) * (0.45 + 0.55 * U / max(1.0, h))); } }
            }
        }
    }
}
fn embers(s: &Stage) {
    let t = s.t;
    let (mut last, mut f) = (-1e9f32, 0f32);
    field(s, 8.0, |x, up, c| { // the glow of the fire below
        if x != last { // the same all the way up
            f = half(x * 0.021 + t * 1.3 + 2.0 * wave(x * 0.009 - t * 0.7)) * 0.6 + half(x * 0.053 - t * 2.1) * 0.4;
            f = min(1.6, f + 0.75 * s.touch(x, 100.0));
            last = x;
        }
        *c = mix(s.one, s.two, smooth(1.0 - up * 1.8));
        s.power * f * smooth(1.0 - up * (1.7 - 0.6 * f))
    });
    fall(s, amount(s, 420.0), 24.0, 0.5, true, |i, mut x, y, _| {
        let z = chance(i, 25);
        let left = clamp01(y / (s.h as f32 / s.u));
        x += 7.0 * wave(t * (1.0 + chance(i, 26)) + i as f32 * 1.3);
        let c = mix(s.one, s.two, chance(i, 27) * 0.7 + 0.3 * left);
        let a = s.power * left * (0.6 + 0.4 * half(t * 9.0 + i as f32));
        dot(s, x * s.u, y * s.u, (2.0 + 3.0 * z) * s.u, c, a * 0.6, true);
        dot(s, x * s.u, y * s.u, (0.8 + 0.8 * z) * s.u, mix(c, rgb(1.0, 1.0, 0.8), 0.5), a, false);
    });
}
fn bubbles(s: &Stage) {
    let t = s.t;
    field(s, 8.0, |x, up, c| {
        *c = mix(s.two, s.one, up);
        s.power * (0.25 + 0.3 * half(x * 0.013 + t * 0.6 + 3.0 * up + 1.5 * wave(x * 0.006 - t * 0.4)))
    });
    fall(s, amount(s, 900.0), 13.0, 0.5, true, |i, mut x, mut y, _| {
        away(s, &mut x, &mut y, 26.0);
        let z = chance(i, 25);
        let r = (1.6 + 5.0 * z * z) * s.u;
        let (X, Y) = ((x + 4.0 * wave(t * (0.8 + chance(i, 26)) + i as f32)) * s.u, y * s.u);
        let c = if s.light { mix(s.one, rgb(0.0, 0.0, 0.0), 0.2) } else { mix(s.one, rgb(1.0, 1.0, 1.0), 0.65) };
        let (x0, x1) = (max(0, int(X - r - 1.0)), min(s.w - 1, int(X + r + 1.0)));
        let (y0, y1) = (max(0, int(Y - r - 1.0)), min(s.h - 1, int(Y + r + 1.0)));
        for j in y0..=y1 {
            for k in x0..=x1 {
                let (dx, dy) = (k as f32 + 0.5 - X, j as f32 + 0.5 - Y);
                let d = (dx * dx + dy * dy).sqrt();
                let ring = clamp01(1.3 - (d - r + 0.8).abs());
                let in_ = if d < r { 0.12 + 0.25 * d / r } else { 0.0 };
                unsafe { put(&mut *s.px.offset(j as isize * s.stride as isize + k as isize), c, s.power * max(ring * 0.75, in_)); }
            }
        }
        dot(s, X - r * 0.35, Y - r * 0.35, max(1.0, r * 0.25), rgb(1.0, 1.0, 1.0), s.power * 0.8, false);
    });
}

// ---- on the bar ---------------------------------------------------------------------------
fn buttonDelay(d: &Design) -> i32 { // of animations on buttons, in ms; 0: there are none
    let mut least = if d.startStyle == 5 { pictureDelay(&d.startImage) } else { 0 };
    if least != 0 && !hasPart(d, Kind::Start) { least = 0; }
    let v = if d.buttonPicture.empty() { 0 } else { pictureDelay(&d.buttonPicture) };
    if v != 0 && (least == 0 || v < least) { least = v; }
    for k in [Kind::Own1, Kind::Own2, Kind::Own3] {
        let picture = d.txt(ownPart(ownIndex(k)).picture);
        let v = if picture.empty() || !hasPart(d, k) { 0 } else { pictureDelay(picture) };
        if v != 0 && (least == 0 || v < least) { least = v; }
    }
    least
}
fn drifts(d: &Design) -> bool { d.imageDrift != 0 && !d.image.empty() && (d.imageFit == 1 || d.imageFit == 2) }
pub fn showPause(d: &Design, mouse: bool) -> f64 {
    let mut picture = 0; // ms
    for v in [pictureDelay(&d.image).wrapping_mul(100) / max(1, d.imageSpeed), pictureDelay(&d.drawing), buttonDelay(d)] { if v != 0 && (picture == 0 || v < picture) { picture = v; } }
    if drifts(d) { let each = max(33, 1000 / d.imageDrift.abs()); picture = if picture != 0 { min(picture, each) } else { each }; }
    if d.show == 0 && d.rim == 0 { return max(picture, if picture != 0 { 33 } else { 0 }) as f64 / 1000.0; }
    // The slower and softer it is, the fewer pictures are enough. They cost most of the processor time.
    // Of the first two, a picture differs from the one before by three steps of 255 at most, even at 20 a second.
    let calm = max(12, min(32, d.showSpeed / 5));
    let each = [0, calm, calm, 41, 41, 48, 62, 41, 32, 48, 41, 62, 41, 41];
    let mut n = max(each[max(0, min(d.show, 13)) as usize], if d.rim == 1 { 62 } else if d.rim != 0 { 32 } else { 0 });
    if mouse && d.touch != 0 && d.show != 0 { n = max(n, 62); }
    if picture != 0 { min(1.0 / n as f64, max(picture, 33) as f64 / 1000.0) } else { 1.0 / n as f64 }
}
pub fn movesBehind(d: &Design) -> bool { d.show != 0 || d.rim != 0 || drifts(d) || pictureMoves(&d.image) || pictureMoves(&d.drawing) || buttonDelay(d) != 0 }

// Left on automatic, everything has the colours one expects of it.
fn coloursOf(d: &Design, t: &Theme, one: &mut Tone, two: &mut Tone) {
    const NONE: (Tone, Tone) = (rgb(0.0, 0.0, 0.0), rgb(0.0, 0.0, 0.0));
    static usual: [(Tone, Tone); 14] = [NONE, NONE, (rgb(0.16, 0.95, 0.62), rgb(0.50, 0.25, 0.95)), NONE, (rgb(0.35, 0.55, 1.0), rgb(0.75, 0.40, 1.0)), (rgb(1.0, 1.0, 1.0), rgb(0.8, 0.9, 1.0)),
        (rgb(0.55, 0.78, 1.0), rgb(0.35, 0.55, 0.95)), (rgb(1.0, 0.86, 0.35), rgb(0.62, 1.0, 0.45)), (rgb(0.95, 0.17, 0.10), rgb(0.98, 0.45, 0.08)), (rgb(0.10, 0.90, 1.0), rgb(1.0, 0.20, 0.75)),
        (rgb(0.35, 1.0, 0.50), rgb(0.05, 0.62, 0.25)), NONE, (rgb(1.0, 0.36, 0.08), rgb(1.0, 0.80, 0.25)), (rgb(0.25, 0.80, 0.95), rgb(0.08, 0.25, 0.70))];
    let p = usual.get(d.show as usize).copied().unwrap_or(NONE);
    let own = p.0.r + p.0.g + p.0.b > 0.0;
    *one = if d.show1 != 0 { tone(colourOf(d.show1)) } else if own { p.0 } else { tone(t.accent) };
    *two = if d.show2 != 0 { tone(colourOf(d.show2)) } else if own && d.show1 == 0 { p.1 } else { turned(*one, 0.16) };
    if d.show == 5 && d.show1 == 0 && t.light { *one = rgb(0.45, 0.62, 0.9); } // white snow does not show on a light bar
}
pub fn showColour(d: &Design, t: &Theme, which: i32) -> Color {
    let (mut one, mut two) = (Tone::default(), Tone::default());
    if d.show != 0 { coloursOf(d, t, &mut one, &mut two); }
    let c = if which != 0 { two } else { one };
    Color::rgb(int(c.r * 255.0 + 0.5), int(c.g * 255.0 + 0.5), int(c.b * 255.0 + 0.5))
}

#[inline] fn depth(i: f32, n: f32, r: f32) -> f32 { if i < r { r - i } else if i > n - r { i - (n - r) } else { 0.0 } }
// How much of a pixel is inside the round corners
#[inline] fn insideCorner(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let (dx, dy) = (depth(x, w, r), depth(y, h, r));
    if dx > 0.0 && dy > 0.0 { clamp01(r + 0.5 - (dx * dx + dy * dy).sqrt()) } else { 1.0 }
}

/// empties what is outside of its outline and round corners
pub fn clipToBar(b: &BarView, px: *mut u32, w: i32, h: i32) { clipToBarPart(b, px, w, w, h, &rc(0, 0, w, h)); }
/// only that part
pub fn clipToBarPart(b: &BarView, px: *mut u32, stride: i32, w: i32, h: i32, part: &RECT) {
    let line = b.px(b.d.border);
    let r = min(b.px(b.d.corner), min(w, h) / 2);
    let band = max(line, r);
    if band == 0 { return; }
    for y in part.top..part.bottom {
        let mut x = part.left;
        while x < part.right {
            if x >= band && x < w - band && y >= band && y < h - band { x = w - band; } // nothing to cut in the middle
            if x >= part.right { break; }
            let v = unsafe { &mut *px.offset(y as isize * stride as isize + x as isize) };
            if *v != 0 {
                let in_ = x >= line && x < w - line && y >= line && y < h - line;
                let k = if in_ { insideCorner(x as f32 + 0.5 - line as f32, y as f32 + 0.5 - line as f32, w as f32 - (2 * line) as f32, h as f32 - (2 * line) as f32, max(0, r - line) as f32) } else { 0.0 };
                if k < 1.0 { let q = int(k * 256.0) as u32; *v = ((*v & 0xFF00FF).wrapping_mul(q) >> 8 & 0xFF00FF) | ((*v >> 8 & 0xFF00FF).wrapping_mul(q) & 0xFF00FF00); }
            }
            x += 1;
        }
    }
}

// Corners and the outline: remembers them, or puts them back
unsafe fn keep(a: &ShowArea, line: i32, r: i32, band: i32, back: bool) {
    static KEPT: G<Vec<u32>> = G::new(Vec::new());
    if band == 0 { return; }
    let old = KEPT.get();
    if !back { old.clear(); }
    let mut n = 0;
    let mut rows = |from: i32, to: i32, ends: bool| {
        for y in from..to {
            let p = a.px.offset(y as isize * a.stride as isize);
            let mut piece = |x: i32, w: i32| {
                if !back { old.extend_from_slice(std::slice::from_raw_parts(p.offset(x as isize), w as usize)); return; }
                for i in 0..w {
                    let at = n;
                    n += 1;
                    let in_ = if line != 0 { if x + i >= line && x + i < a.w - line && y >= line && y < a.h - line { insideCorner((x + i) as f32 + 0.5 - line as f32, y as f32 + 0.5 - line as f32, a.w as f32 - (2 * line) as f32, a.h as f32 - (2 * line) as f32, max(0, r - line) as f32) } else { 0.0 } }
                        else { insideCorner((x + i) as f32 + 0.5, y as f32 + 0.5, a.w as f32, a.h as f32, r as f32) };
                    if in_ >= 1.0 { continue; }
                    let to = p.offset((x + i) as isize);
                    let (o, v, mut m) = (old[at], *to, 0u32);
                    for q in [0, 8, 16, 24] { m |= (o >> q & 255).wrapping_add(int(((v >> q & 255) as i32 - (o >> q & 255) as i32) as f32 * in_) as u32) << q; }
                    *to = m;
                }
            };
            if ends && band * 2 < a.w { piece(0, band); piece(a.w - band, band); } else { piece(0, a.w); }
        }
    };
    let whole = min(line, a.h / 2);
    rows(0, whole, false);
    rows(whole, a.h - whole, true);
    rows(a.h - whole, a.h, false);
}
pub fn paintShow(b: &BarView, a: &ShowArea, now: f64) {
    let d = &b.d;
    static shows: [Option<fn(&Stage)>; 14] = [None, Some(flow), Some(aurora), Some(sea), Some(stars), Some(snow), Some(rain), Some(fireflies), Some(lava), Some(grid), Some(code), Some(sound), Some(embers), Some(bubbles)];
    if d.show < 1 || d.show >= shows.len() as i32 { return; }
    let u = b.dpi as f32 / 96.0;
    let mut s = Stage {
        px: a.px, stride: a.stride, w: a.w, h: a.h, side: b.side(), edge: d.edge, u, t: (now * d.showSpeed as f64 / 100.0 % 86400.0) as f32, power: d.showPower as f32 / 100.0,
        one: Tone::default(), two: Tone::default(), light: b.theme.light,
        mouse: (b.mouse - b.at) / u, near_: if d.touch != 0 { b.near_ } else { 0.0 }, clip: rc(0, 0, a.w, a.h),
    };
    let (mut one, mut two) = (Tone::default(), Tone::default());
    coloursOf(d, &b.theme, &mut one, &mut two);
    s.one = one;
    s.two = two;

    // Corners and the outline stay as they are: they are put back afterwards.
    let line = b.px(d.border);
    let r = min(b.px(d.corner), min(a.w, a.h) / 2);
    let band = max(line, r);
    unsafe { keep(a, line, r, band, false); }
    if let Some(show) = shows[d.show as usize] { show(&s); }
    unsafe { keep(a, line, r, band, true); }
}

fn openRim(d: &Design) -> bool { d.corner == 0 && d.away == 0 && d.fit == 0 && d.length == 100 } // from one end of the monitor to the other: only the edge towards the desktop
fn rimBand(u: f32) -> i32 { int((max(1.0, 1.6 * u) + 9.0 * u).ceil()) }
pub fn rimArea(b: &BarView, w: i32, h: i32) -> RECT {
    let band = rimBand(b.dpi as f32 / 96.0);
    if !openRim(&b.d) || band >= min(w, h) { return rc(0, 0, w, h); }
    match b.d.edge {
        0 => rc(0, 0, w, band),
        1 => rc(0, h - band, w, h),
        2 => rc(w - band, 0, w, h),
        _ => rc(0, 0, band, h),
    }
}
pub fn paintRim(b: &BarView, a: &ShowArea, now: f64) {
    let d = &b.d;
    let u = b.dpi as f32 / 96.0;
    let r = min(b.px(d.corner), min(a.w, a.h) / 2) as f32;
    let (w, h) = (a.w as f32, a.h as f32);
    let open = openRim(d);
    let corner = 1.5707963 * r;
    let round = if open { if b.side() { h } else { w } } else { 2.0 * (w - 2.0 * r) + 2.0 * (h - 2.0 * r) + 4.0 * corner };
    let white = rgb(1.0, 1.0, 1.0);
    let one = tone(if d.rimColour != 0 { colourOf(d.rimColour) } else { b.theme.accent });
    let two = if d.rimColour != 0 { mix(one, white, 0.4) } else { turned(one, 0.18) };
    let t = now * d.showSpeed as f64 / 100.0;
    let n = max(1, int(round));
    static COLOUR: G<Vec<Tone>> = G::new(Vec::new());
    static LIGHT: G<Vec<f32>> = G::new(Vec::new());
    COLOUR.get().resize(n as usize + 1, Tone::default());
    LIGHT.get().resize(n as usize + 1, 0.0);
    let (colour, light) = (COLOUR.get().as_mut_ptr(), LIGHT.get().as_mut_ptr());
    let where_ = (t * 460.0 * u as f64 / round as f64 % 1.0) as f32;
    let beat = 0.3 + 0.7 * (0.5 + 0.5 * (t * 1.7).sin() as f32);
    let mut turns = max(1.0, round / (1400.0 * u)); // how often all colours come
    if !open { turns = (turns + 0.5).floor(); } // the end of the way round is its start
    let lights = max(1, int(round / (1900.0 * u))) as f32; // a long bar gets several
    unsafe {
        let spotAt = |i: i32| {
            let x = i as f32 / n as f32;
            let (l, c) = if d.rim == 1 {
                let mut behind = where_ * lights - x * lights;
                behind = (behind - behind.floor()) * round / lights / u; // in units
                let k = max(0.0, 1.0 - behind / 420.0);
                let ahead = round / lights / u - behind; // its front is short, but not cut off
                (if ahead < 26.0 { smooth(1.0 - ahead / 26.0) } else { k * k }, mix(two, mix(one, white, k * k * k * 0.5), k))
            } else if d.rim == 2 { (beat, mix(one, two, 0.5 + 0.5 * (x as f64 * 6.2831853 + t * 0.6).sin() as f32)) }
            else { (0.9, rainbow(((x * turns) as f64 - t * 0.16 % 1.0) as f32)) };
            *light.offset(i as isize) = l;
            *colour.offset(i as isize) = c;
        };
        let mut i = 0;
        while i <= n { // four at a time: straight pieces, too short to see
            spotAt(i);
            if i != 0 {
                let (from, to) = (*colour.offset(i as isize - 4), *colour.offset(i as isize));
                let (dim, lit) = (*light.offset(i as isize - 4), *light.offset(i as isize));
                let jump = (to.r - from.r).abs() + (to.g - from.g).abs() + (to.b - from.b).abs() > 0.15; // the front of a light
                for k in 1..4 {
                    if jump { spotAt(i - 4 + k); continue; }
                    *colour.offset((i - 4 + k) as isize) = mix(from, to, k as f32 / 4.0);
                    *light.offset((i - 4 + k) as isize) = dim + (lit - dim) * k as f32 / 4.0;
                }
            }
            i += 4;
        }
        for i in n / 4 * 4 + 1..=n { spotAt(i); }
        let (sharp, wide) = (max(1.0, 1.6 * u), 9.0 * u);
        let spot = |x: i32, y: i32, in_: f32, along: f32| {
            if in_ < 0.0 { return; }
            let i = max(0, min(n, int(along))) as isize;
            if *light.offset(i) <= 0.004 { return; }
            let k = if in_ < sharp { 1.0 } else { max(0.0, 1.0 - (in_ - sharp) / wide) };
            put(&mut *a.px.offset(y as isize * a.stride as isize + x as isize), *colour.offset(i), *light.offset(i) * (if in_ < sharp { 1.0 } else { 0.5 * k * k }));
        };
        let band = min(rimBand(u), min(a.w, a.h));
        if open {
            let L = if b.side() { a.h } else { a.w };
            static FULL: G<Vec<u32>> = G::new(Vec::new());
            static SOFT: G<Vec<u32>> = G::new(Vec::new());
            FULL.get().resize(L as usize, 0);
            SOFT.get().resize(L as usize, 0);
            let (full, soft) = (FULL.get().as_mut_ptr(), SOFT.get().as_mut_ptr());
            for i in 0..L { let to = &mut *full.offset(i as isize); *to = 0; put(to, *colour.offset(min(i, n) as isize), *light.offset(min(i, n) as isize)); }
            for k in 0..band {
                let in_ = k as f32;
                let f = max(0.0, 1.0 - (in_ - sharp) / wide);
                let mut line = full as *const u32;
                if in_ >= sharp {
                    let q = int(128.0 * f * f + 0.5) as u32;
                    if q == 0 { continue; }
                    for i in 0..L as isize { let v = *full.offset(i); *soft.offset(i) = ((v & 0xFF00FF).wrapping_mul(q) >> 8 & 0xFF00FF) | ((v >> 8 & 0xFF00FF).wrapping_mul(q) & 0xFF00FF00); }
                    line = soft;
                }
                if !b.side() {
                    let p = a.px.offset((if d.edge == 0 { k } else { a.h - 1 - k }) as isize * a.stride as isize);
                    blendOver(p, p, line, L);
                } else {
                    let p = a.px.offset((if d.edge == 2 { a.w - 1 - k } else { k }) as isize);
                    for i in 0..L as isize { let to = p.offset(i * a.stride as isize); blendOver(to, to, line.offset(i), 1); }
                }
            }
            return;
        }
        let R = max(band, int(r.ceil()));
        for y in 0..a.h {
            let ends = y >= R && y < a.h - R && 2 * R < a.w;
            let mut x = -1;
            loop { // C++: for (x = 0; x < a.w; x++), with x moved on inside
                x += 1;
                if x >= a.w { break; }
                if ends && x == band { x = a.w - band; }
                let (X, Y) = (x as f32 + 0.5, y as f32 + 0.5);
                let (dx, dy) = (depth(X, w, r), depth(Y, h, r));
                if dx > 0.0 && dy > 0.0 { // a corner; the way round starts at the top left, after its curve
                    let in_ = r - (dx * dx + dy * dy).sqrt();
                    let turn = dy.atan2(dx) / 1.5707963; // 0 at the side, 1 at the top or bottom
                    let (left, top) = (X < w / 2.0, Y < h / 2.0);
                    let at = if top { if left { round - corner * (1.0 - turn) } else { w - 2.0 * r + corner * (1.0 - turn) } }
                        else if left { round - corner - (h - 2.0 * r) - corner * turn } else { w - 2.0 * r + corner + h - 2.0 * r + corner * turn };
                    if in_ > -1.0 { spot(x, y, max(0.0, in_), at); }
                    continue;
                }
                let (up, down, l, e) = (Y, h - Y, X, w - X);
                let least = min(min(up, down), min(l, e));
                if least > band as f32 { if y >= band && y < a.h - band && x < a.w - band { x = max(x, a.w - band - 1); } continue; }
                let at = if least == up { X - r } else if least == e { w - 2.0 * r + corner + Y - r } else if least == down { w - 2.0 * r + corner + h - 2.0 * r + corner + (w - r - X) } else { round - corner - (Y - r) };
                spot(x, y, least, at);
            }
        }
    }
}
