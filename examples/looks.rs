//! Port of test/looks.cpp
// Draws everything that can move behind the buttons into one picture, and says how long that takes.
// looks.exe shows <folder> [number of only one] [first colour, as ffRRGGBB] [second colour]
// looks.exe stories <folder>: the moving pictures behind the "?" of the settings, a sheet for each, with their variants below each other.
// looks.exe designs <folder> writes every ready-made design as a file, for a design.txt.
#![allow(non_snake_case, non_upper_case_globals)]
use rb::common::*;
use rb::{num, ws};
use std::cell::{Cell, RefCell};
use std::io::Write;
use std::rc::Rc;
use std::sync::Arc;
use windows::core::GUID;
use windows::Win32::Foundation::SYSTEMTIME;

fn save(b: &Bitmap, file: &WString) {
    let png = GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
    b.Save(file, &png);
}
fn split(t: &str, n: i32) -> &str { t.split('|').nth(n as usize).unwrap_or("") }
fn evening() -> SYSTEMTIME { SYSTEMTIME { wYear: 2026, wMonth: 12, wDayOfWeek: 4, wDay: 24, wHour: 21, wMinute: 30, wSecond: 15, wMilliseconds: 0 } }
fn window(i: i32) -> Item {
    let mut it = Item::new();
    it.kind = Kind::Window;
    it.hwnd = HWND((i + 1) as isize as *mut _);
    it.all = vec![it.hwnd];
    it
}
fn stories(dir: &WString) {
    use rb::designer::demo::*;
    use rb::explain::*;
    let (cols, w, h) = (6, kStage.0, kStage.1);
    for e in allExplained() {
        let Demo::Play(s) = e.demo else { continue };
        let rows = variantsOf(e).split('|').count() as i32;
        for light in [false, true] {
            let sheet = Bitmap::new(cols * (w + 6), rows * (h + 6), PixelFormat32bppPARGB);
            let from = seconds();
            {
                let g = Graphics::fromImage(&sheet);
                g.SetSmoothingMode(SmoothingModeAntiAlias);
                let c = Color::rgb;
                let look = if light { rb::ui_h::Look { field: c(240, 241, 245), text: c(28, 29, 33), dim: c(108, 110, 120), light, ..rb::ui_h::Look::new() } } else { rb::ui_h::Look { field: c(29, 30, 35), text: c(240, 241, 245), dim: c(154, 157, 168), ..rb::ui_h::Look::new() } };
                for v in 0..rows { for i in 0..cols {
                    let was = g.Save();
                    g.TranslateTransform(i * (w + 6), v * (h + 6));
                    g.FillRectangle(&SolidBrush::new(look.field), 0, 0, w, h);
                    paintStory(&Theatre { g: &g, look }, s, v, lasts(s) * (i as f32 + 0.7) / cols as f32);
                    g.Restore(was);
                } }
            }
            println!("{:<12} {:.1} ms each", e.key, (seconds() - from) * 1000.0 / (cols * rows) as f64);
            save(&sheet, &(dir + "\\story_" + &e.key.replace(':', "_") + if light { "_light.png" } else { ".png" }));
        }
    }
}
// looks.exe cost x: what one second of a 4K bar with 20 buttons takes on a 240 Hz monitor, in several situations.
fn cost(dir: &WString) {
    let mut file = if *dir == "x" { None } else { std::fs::File::create((dir + "\\cost.raw").text()).ok() }; // one picture of every situation, to compare two versions of the program
    let mut icons: Vec<BitmapPtr> = Vec::new();
    for i in 0..20 {
        let b = Bitmap::new(48, 48, PixelFormat32bppPARGB);
        {
            let g = Graphics::fromImage(&b);
            let c = SolidBrush::new(Color::argb(255, 40 + i * 10, 200 - i * 8, 120));
            g.SetSmoothingMode(SmoothingModeAntiAlias);
            g.FillEllipse(&c, 2, 2, 44, 44);
        }
        icons.push(Some(Arc::new(b)));
    }
    struct Case { name: &'static str, show: i32, hover: i32, rim: i32, mouse: bool, corner: i32 }
    let case = |name, show, hover, rim, mouse| Case { name, show, hover, rim, mouse, corner: 0 };
    for c in [case("at rest, woken for nothing", 0, 0, 0, false), case("mouse, highlight", 0, 0, 0, true), case("mouse, neighbours grow", 0, 4, 0, true), case("mouse, a light", 0, 5, 0, true),
              case("flow", 1, 0, 0, false), case("northern lights", 2, 0, 0, false), case("waves", 3, 0, 0, false), case("lava", 8, 0, 0, false), case("embers", 12, 0, 0, false), case("bubbles", 13, 0, 0, false), case("rainbow edge", 0, 0, 3, false), case("running light", 0, 0, 1, false),
              case("northern lights, mouse", 2, 0, 0, true), case("northern lights, mouse, a light", 2, 5, 0, true), case("rainbow edge, mouse", 0, 0, 3, true),
              Case { corner: 18, ..case("rainbow all round", 0, 0, 3, false) }, Case { corner: 18, ..case("running light all round", 0, 0, 1, false) }] {
        let mut b = BarView::default();
        b.d.show = c.show;
        b.d.hoverStyle = c.hover;
        b.d.rim = c.rim;
        b.d.corner = c.corner;
        b.d.mode = 1;
        b.dpi = 144;
        b.theme = themeOf(&b.d);
        let mut s = Scene::default();
        s.quick.known = true;
        s.now = evening();
        for i in 0..20 { s.apps.push(window(i)); }
        let pictures_ = icons.clone();
        s.look = Some(Rc::new(move |it: &Item, _| { let mut k = ItemLook::default(); let n = it.hwnd.0 as isize as i32; k.icon = pictures_[n as usize - 1].clone(); k.title = ws!("Window {}", n); k.active = n == 3; k }));
        b.size = sz(3840, 72);
        layoutBar(&mut b, &s, 3840);
        b.space = 3840;
        settleBar(&mut b, &s);
        let mut canvas = BarCanvas::default();
        for _ in 0..100 { stepBar(&mut b, 0.01); }
        canvas.paint(&mut b, &s, true);
        let (mut took, mut showed, mut most, mut area) = (0f64, 0f64, 0f64, 0f64);
        let n = 240;
        let mut pictures = 0;
        for i in -n..n { // the first second only fills what is kept
            if i == 0 { pictures = 0; area = 0.0; most = 0.0; showed = 0.0; took = 0.0; }
            let (t, a) = (((i + n) % n) as f64 / 240.0, seconds());
            if c.mouse { b.hot = mouseOn(&mut b, pt(300 + (i + n) % n * 8, 36), true); }
            stepBar(&mut b, 1.0 / 240.0);
            b.now = 100.0 + t;
            let show = (c.show != 0 || c.rim != 0) && t - showed >= showPause(&b.d, b.near_ > 0.0) - 0.002;
            if show { showed = t; }
            let r = canvas.paint(&mut b, &s, show);
            let e = seconds() - a;
            took += e;
            most = max(most, e);
            area += (r.right - r.left) as f64 * (r.bottom - r.top) as f64;
            pictures += (r.right > r.left) as i32;
            if i == 120 { if let Some(file) = &mut file { let _ = file.write_all(unsafe { std::slice::from_raw_parts(canvas.pixels() as *const u8, canvas.size().cx as usize * canvas.size().cy as usize * 4) }); } }
        }
        println!("{:<34} {:6.1} ms a second, longest {:5.2}, {:3} pictures, {:5.1} million pixels handed over", c.name, took * 1000.0, most * 1000.0, pictures, area / 1e6);
    }
    drop(file);
    let mut b = BarView::default();
    b.dpi = 144;
    b.size = sz(3840, 72);
    b.theme = themeOf(&b.d);
    let mut s = Scene::default();
    s.quick.known = true;
    s.now = evening();
    for i in 0..40 { let mut it = window(i); it.slot = w("C:\\Program Files\\Some program\\program.exe||"); s.apps.push(it); }
    s.look = Some(Rc::new(move |_: &Item, _| { let mut k = ItemLook::default(); k.icon = icons[0].clone(); k.title = w("Window"); k }));
    let a = seconds();
    for _ in 0..1000 { b.size = sz(3840, 72); layoutBar(&mut b, &s, 3840); settleBar(&mut b, &s); }
    println!("finding out what changed, with 40 windows: {:.3} ms", seconds() - a);
}
// looks.exe follow <folder> [number of only one]: every effect that follows the mouse, while it moves, when it rests, after it left; and the cost
fn follow(dir: &WString, only: i32) {
    let f = designFields().iter().filter(|o| o.num == Some(num!(follow))).next_back().unwrap();
    let (n, W, H, rows) = (f.hi, 1700i32, 72i32, 4i32);
    let mut px = vec![0xFF000000u32; W as usize * (H + 4) as usize * n as usize * rows as usize];
    for k in 1..=n {
        if only != 0 && k != only { continue; }
        for wide in [1700, 3840] {
            let mut b = BarView::default();
            b.d.follow = k;
            b.d.mode = 1;
            b.d.back = 0xFF10131Cu32 as i32;
            b.d.right = w("");
            b.d.left = w("");
            if dir.last() == Some(&(b'0' as u16)) { b.d.followHue = 0; }
            b.dpi = 144;
            b.theme = themeOf(&b.d);
            let s = Scene::default();
            b.size = sz(wide, H);
            layoutBar(&mut b, &s, wide);
            b.space = wide;
            settleBar(&mut b, &s);
            let mut first = BarCanvas::default();
            first.paint(&mut b, &s, true);
            let (b, canvas) = (RefCell::new(b), RefCell::new(first));
            let (took, most, area) = (Cell::new(0f64), Cell::new(0f64), Cell::new(0f64));
            let (pictures, mut row) = (Cell::new(0), 0i32);
            let run = |i: i32, in_: bool, x: f32| {
                let (mut b, mut canvas) = (b.borrow_mut(), canvas.borrow_mut());
                let a = seconds();
                mouseOn(&mut b, pt(x as i32, 34 + (14.0 * (min(i, 124) as f64 * 0.05).sin()) as i32), in_);
                stepBar(&mut b, 1.0 / 125.0);
                b.now = 1000.0 + i as f64 / 125.0;
                let next = stepEffects(&mut b, true);
                let r = canvas.paint(&mut b, &s, false);
                let e = seconds() - a;
                took.set(took.get() + e);
                most.set(max(most.get(), e));
                area.set(area.get() + (r.right - r.left) as f64 * (r.bottom - r.top) as f64);
                pictures.set(pictures.get() + (r.right > r.left) as i32);
                next < 1e8
            };
            let mut keep = || {
                if wide == W { for y in 0..H { unsafe { std::ptr::copy_nonoverlapping(canvas.borrow().pixels().offset(y as isize * W as isize), &mut px[(((k - 1) * rows + row) * (H + 4) + y) as usize * W as usize], W as usize); } } }
                row += 1;
            };
            let mut i = 0;
            while i < 125 { run(i, true, 300.0 + (i * wide) as f32 * 0.0045); if i == 70 || i == 124 { keep(); } i += 1; }
            let end = 300.0 + (124 * wide) as f32 * 0.0045;
            if wide == 3840 { print!("{:<24} moving: {:6.1} ms a second, longest {:.2}, {:5.1} million pixels", split(f.choices, k), took.get() * 1000.0, most.get() * 1000.0, area.get() / 1e6); }
            let (mut rest, mut gone) = (0, 0);
            while rest < 3750 && run(i, true, end) { if rest == 30 { keep(); } i += 1; rest += 1; }
            if rest <= 30 { keep(); }
            while gone < 3750 && run(i, false, end) { if gone == 18 { keep(); } i += 1; gone += 1; }
            let (mut lo, mut hi) = (0, 0);
            if wide == 3840 { println!(", rests after {:.1} s, gone after {:.1} s{}", rest as f64 / 125.0, gone as f64 / 125.0, if effectsSpan(&b.borrow(), &mut lo, &mut hi) { " (stays)" } else { "" }); }
        }
    }
    let b = Bitmap::over(W, (H + 4) * n * rows, W * 4, PixelFormat32bppPARGB, px.as_mut_ptr());
    save(&b, &(dir + "\\follow.png"));
}
// looks.exe rim <folder>: the light along the edge, drawn where it moves, has to be the same as drawn whole. rim.raw has a picture of each kind
fn rim(dir: &WString) {
    let (mut same, mut all, mut raw) = (0, 0, Vec::new());
    for (corner, away, length) in [(0, 0, 100), (0, 8, 100), (12, 0, 100), (18, 8, 60), (50, 8, 30), (0, 0, 8)] {
        for edge in 0..4 { for rim in 1..=3 { for (dpi, space) in [(96, 2400), (144, 1500)] {
            let view = || {
                let mut b = BarView::default();
                (b.d.corner, b.d.away, b.d.edge, b.d.rim, b.d.mode, b.d.back, b.d.length) = (corner, away, edge, rim, 1, 0xFF10131Cu32 as i32, length);
                b.dpi = dpi;
                b.theme = themeOf(&b.d);
                let (long, thick) = (space * length / 100, 48 * dpi as i32 / 96);
                b.size = if b.side() { sz(thick, space) } else { sz(space, thick) };
                (b.space, b.at, b.len) = (space, ((space - long) / 2) as f32, long as f32);
                b
            };
            let (s, mut b, mut canvas) = (Scene::default(), view(), BarCanvas::default());
            let mut good = true;
            for i in 0..90 {
                b.now = 50.0 + i as f64 * 0.041;
                canvas.paint(&mut b, &s, true);
                if i % 15 != 14 { continue; }
                let (mut v, mut whole) = (view(), BarCanvas::default());
                v.now = b.now;
                whole.paint(&mut v, &s, true);
                let n = whole.size().cx as usize * whole.size().cy as usize;
                let of = |c: &BarCanvas| unsafe { std::slice::from_raw_parts(c.pixels(), n) }.to_vec();
                good &= of(&canvas) == of(&whole);
                if i == 29 { for p in of(&whole) { raw.extend_from_slice(&p.to_le_bytes()); } }
            }
            all += 1;
            same += good as i32;
            if !good { println!("not the same: corner {} away {} length {} edge {} rim {} dpi {}", corner, away, length, edge, rim, dpi); }
        } } }
    }
    let _ = std::fs::write((dir + "\\rim.raw").text(), raw);
    println!("light along the edge: {} of {} the same", same, all);
}
fn main() {
    let argv: Vec<WString> = std::env::args().map(|a| w(a)).collect();
    let argc = argv.len();
    if argc < 3 { std::process::exit(1); }
    rb::gdip::startup();
    let (what, dir) = (&argv[1], &argv[2]);
    rb::show::g_pretendSound.set(true);
    if *what == "rim" { rim(dir); return; }
    if *what == "stories" { stories(dir); return; }
    if *what == "shows" {
        let f = designFields().iter().filter(|o| o.num == Some(num!(show))).next_back().unwrap();
        let (n, W, H, each, only) = (f.hi, 1700i32, 72i32, 2i32, if argc > 3 { argv[3].toi() } else { 0 });
        let mut px = vec![0xFF000000u32; W as usize * (H + 6) as usize * n as usize * each as usize];
        for k in 1..=n {
            if only != 0 && k != only { continue; }
            for e in 0..each {
                let mut v = BarView::default();
                v.d.show = k;
                v.d.mode = 1;
                v.d.back = 0xFF10131Cu32 as i32;
                if argc > 4 { v.d.show1 = wcstoll(&argv[4], 16).0 as u32 as i32; }
                if argc > 5 { v.d.show2 = wcstoll(&argv[5], 16).0 as u32 as i32; }
                v.theme = themeOf(&v.d);
                v.dpi = 144;
                if e != 0 { v.near_ = 1.0; v.mouse = (W / 3) as f32; v.mouseAcross = 30.0; } // the second one with the mouse on it
                let mut one = vec![0u32; W as usize * H as usize];
                { let c = Bitmap::over(W, H, W * 4, PixelFormat32bppPARGB, one.as_mut_ptr()); let g = Graphics::fromImage(&c); drawBack(&g, &v, sz(W, H), true); }
                paintShow(&v, &ShowArea { px: one.as_mut_ptr(), stride: W, w: W, h: H }, 40.0 + e as f64 * 1.3 + k as f64);
                for y in 0..H { let (to, from, n) = (((((k - 1) * each + e) * (H + 6) + y) * W) as usize, (y * W) as usize, W as usize); px[to..to + n].copy_from_slice(&one[from..from + n]); }
            }
            let mut v = BarView::default(); // the time for a bar as long as a 4K monitor
            v.d.show = k;
            v.theme = themeOf(&v.d);
            v.dpi = 144;
            v.near_ = 1.0;
            v.mouse = 900.0;
            let mut big = vec![0xFF202020u32; 3840 * 72];
            let a = seconds();
            for i in 0..20 { paintShow(&v, &ShowArea { px: big.as_mut_ptr(), stride: 3840, w: 3840, h: 72 }, 50.0 + i as f64 / 60.0); }
            println!("show {:2}: {:.2} ms", k, (seconds() - a) * 1000.0 / 20.0);
        }
        let b = Bitmap::over(W, (H + 6) * n * each, W * 4, PixelFormat32bppPARGB, px.as_mut_ptr());
        save(&b, &(dir + "\\shows.png"));
    }
    if *what == "follow" { follow(dir, if argc > 3 { argv[3].toi() } else { 0 }); }
    if *what == "cost" { cost(dir); }
    if *what == "designs" {
        for p in readyDesigns() {
            let t: Vec<u8> = designText(&p.d).iter().map(|&c| c as u8).collect(); // plain letters only
            let _ = std::fs::write((dir + "\\" + &p.name + ".txt").text(), t);
        }
    }
    let _ = std::io::stdout().flush();
    std::process::exit(0);
}
