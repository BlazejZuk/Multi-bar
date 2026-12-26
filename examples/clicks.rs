//! Port of test/clicks.cpp
// Draws the effects of a click at several moments into one picture, checks that they stay inside the part
// they report and end by themselves, and says how long a picture takes.
// clicks.exe <folder> [number of only one] [edge]
#![allow(non_snake_case, non_upper_case_globals)]
use rb::common::*;

fn main() {
    let argv: Vec<WString> = std::env::args_os().map(|a| WString(std::os::windows::ffi::OsStrExt::encode_wide(&*a).collect())).collect();
    let argc = argv.len();
    if argc < 2 { std::process::exit(1); }
    startup();
    let mut f = None;
    for o in designFields() { if o.num == Some(num!(clickShow)) { f = Some(o); } }
    let f = f.unwrap();
    let only = if argc > 2 { argv[2].toi() } else { 0 };
    let edge = if argc > 3 { argv[3].toi() } else { 0 };
    let mut bad = 0;
    let (W, H) = if edge >= 2 { (72, 1150) } else { (1150, 72) };
    let (moments, n) = (8, f.hi - 1); // the last one is any of the others
    let across = if edge >= 2 { moments } else if only != 0 { 1 } else { 2 };
    let SW = if edge >= 2 { (W + 6) * moments * n } else { (W + 6) * across };
    let SH = if edge >= 2 { H } else { (H + 6) * moments * (if only != 0 { 1 } else { (n + 1) / 2 }) };
    let mut sheet = vec![0xFF000000u32; SW as usize * SH as usize];
    let mut one = vec![0u32; W as usize * H as usize];
    let mut open = one.clone();
    let at = if edge >= 2 { pt(30, 420) } else { pt(420, 40) };
    let whole = rc(0, 0, W, H);
    for k in 1..=n {
        if only != 0 && k != only { continue; }
        let mut v = BarView::default();
        v.d.edge = edge;
        v.d.clickShow = k;
        v.d.mode = 1;
        v.d.accent = 0xFF4CC2FFu32 as i32;
        v.theme = themeOf(&v.d);
        v.dpi = 144;
        v.size = sz(W, H);
        v.space = max(W, H);
        v.at = 0.0;
        v.len = v.space as f32;
        clickOn(&mut v, at);
        let (mut all, mut spent, mut most) = (0.0f64, 0.0f64, 0.0f64);
        let (mut pictures, mut outside) = (0, 0);
        let mut count = v.clone();
        while stepClicks(&mut count, 0.005) && all < 20.0 { all += 0.005; }
        let (mut t, step) = (0.0f64, 1.0 / 100.0);
        let mut m = 0;
        while stepClicks(&mut v, step) && t < 20.0 {
            let (mut lo, mut hi) = (0, 0);
            if !clicksSpan(&v, &mut lo, &mut hi) { println!("no span"); bad += 1; }
            lo = max(lo, 0);
            hi = min(hi, v.space);
            let part = if edge >= 2 { rc(0, lo, W, hi) } else { rc(lo, 0, hi, H) };
            one.fill(0);
            let a = seconds();
            paintEffects(&v, one.as_mut_ptr(), W, W, H, &part);
            let e = seconds() - a;
            spent += e;
            most = max(most, e);
            pictures += 1;
            open.fill(0);
            paintEffects(&v, open.as_mut_ptr(), W, W, H, &whole);
            for i in 0..one.len() { outside += (one[i] != open[i]) as i32; }
            if m < moments && t >= all * (if m == 0 { 0.03 } else { m as f64 * 0.125 - 0.03 }) {
                let col = if edge >= 2 { (if only != 0 { 0 } else { k - 1 }) * moments + m } else if only != 0 { 0 } else { (k - 1) % 2 };
                let line = if edge >= 2 { 0 } else { (if only != 0 { 0 } else { (k - 1) / 2 }) * moments + m };
                let mut back = vec![0u32; W as usize * H as usize];
                { let c = Bitmap::over(W, H, W * 4, PixelFormat32bppPARGB, back.as_mut_ptr()); let g = Graphics::fromImage(&c); drawBack(&g, &v, sz(W, H), true); }
                for y in 0..H as usize {
                    let to = (line as usize * (H as usize + 6) + y) * SW as usize + col as usize * (W as usize + 6);
                    unsafe { blendOver(sheet.as_mut_ptr().add(to), back.as_ptr().add(y * W as usize), one.as_ptr().add(y * W as usize), W); }
                }
                m += 1;
            }
            t += step;
        }
        for _ in 0..40 { // other numbers throw everything elsewhere
            v.clicks = Clicks::default();
            clickOn(&mut v, at);
            let mut skip = 0.02;
            while stepClicks(&mut v, skip) {
                let (mut lo, mut hi) = (0, 0);
                clicksSpan(&v, &mut lo, &mut hi);
                lo = max(lo, 0);
                hi = min(hi, v.space);
                open.fill(0);
                paintEffects(&v, open.as_mut_ptr(), W, W, H, &whole);
                for y in 0..H { for x in 0..W { let i = if edge >= 2 { y } else { x }; outside += (open[y as usize * W as usize + x as usize] != 0 && (i < lo || i >= hi)) as i32; } }
                skip = all / 12.0;
            }
        }
        println!("click {:2}: {:.2} s, a picture takes {:.2} ms, the longest {:.2}, {} points outside", k, all, spent / pictures as f64 * 1000.0, most * 1000.0, outside);
        bad += (outside > 0 || all > 6.0) as i32;
    }
    let mut v = BarView::default(); // many clicks at once
    v.d.clickShow = f.hi;
    v.dpi = 144;
    v.size = sz(3840, 72);
    v.space = 3840;
    v.len = 3840.0;
    v.theme = themeOf(&v.d);
    for i in 0..40 { clickOn(&mut v, pt(100 + i * 90, 30)); }
    if v.clicks.n as usize != kMostClicks { println!("{} clicks are kept", v.clicks.n); bad += 1; }
    let mut big = vec![0u32; 3840 * 72];
    let (mut spent, mut most) = (0.0f64, 0.0f64);
    let mut pictures = 0;
    while stepClicks(&mut v, 0.01) {
        let a = seconds();
        big.fill(0);
        paintEffects(&v, big.as_mut_ptr(), 3840, 3840, 72, &rc(0, 0, 3840, 72));
        let e = seconds() - a;
        spent += e;
        most = max(most, e);
        pictures += 1;
    }
    println!("{} of 40 quick clicks at once: {:.2} ms, the longest {:.2}\n{}", kMostClicks, spent / max(1, pictures) as f64 * 1000.0, most * 1000.0, if bad != 0 { "FAIL" } else { "ok" });
    let png = GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
    let b = Bitmap::over(SW, SH, SW * 4, PixelFormat32bppPARGB, sheet.as_mut_ptr());
    b.Save(&(&argv[1] + "\\clicks.png"), &png);
    std::process::exit(if bad != 0 { 1 } else { 0 });
}
