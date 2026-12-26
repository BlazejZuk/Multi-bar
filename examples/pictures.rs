//! Port of test/pictures.cpp
//! Own pictures: brings files in the way the designer does, and draws them on a bar.
//! pictures.exe <folder> [file...]: one line for each file, and <folder>\pictures.png with all of them.
//! It is its own helper process, as RustyBar.exe is for the designer.
#![allow(non_snake_case, non_upper_case_globals)]
use rb::app::*;
use rb::canvas::*;
use rb::common::*;
use rb::design::*;
use rb::design_h::*;
use rb::motion::*;
use rb::pictures::*;
use rb::render::*;
use rb::{gdip, util::*, ws};
use std::cell::Cell;
use std::rc::Rc;
use windows::core::GUID;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::ExitProcess;

// rand() of Microsoft's library: the damaged files are to be the same as those of the C++ test
thread_local! { static SEED: Cell<u32> = const { Cell::new(1) }; }
fn srand(v: u32) { SEED.set(v); }
fn rand() -> usize { let v = SEED.get().wrapping_mul(214013).wrapping_add(2531011); SEED.set(v); (v >> 16 & 0x7FFF) as usize }

fn readFile(path: &WString) -> Vec<u8> {
    unsafe {
        let Ok(h) = CreateFileW(&path.h(), GENERIC_READ.0, FILE_SHARE_READ, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return Vec::new() };
        let mut raw = vec![0u8; GetFileSize(h, None) as usize];
        let _ = ReadFile(h, Some(&mut raw), Some(&mut 0), None);
        let _ = CloseHandle(h);
        raw
    }
}
fn writeFile(path: &WString, bytes: &[u8]) {
    unsafe {
        let Ok(o) = CreateFileW(&path.h(), GENERIC_WRITE.0, FILE_SHARE_NONE, None, CREATE_ALWAYS, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return };
        let _ = WriteFile(o, Some(bytes), Some(&mut 0), None);
        let _ = CloseHandle(o);
    }
}
fn kept(name: &WString) -> WString { dataDir() + "\\pictures\\" + name.substr(1) + ".mbpic" }
fn at0(p: Option<&[u32]>, i: usize) -> u32 { p.map_or(0, |p| p[i]) }

fn main() {
    let args: Vec<WString> = std::env::args_os().map(|a| { use std::os::windows::ffi::OsStrExt; WString(a.encode_wide().collect()) }).collect();
    let argc = args.len();
    if argc > 3 && (args[1] == "--picture" || args[1] == "--icon") { unsafe { ExitProcess(runPictureHelper(HANDLE(wcstoll(&args[2], 10).0 as usize as *mut _), HANDLE(wcstoll(&args[3], 10).0 as usize as *mut _), args[1] == "--icon") as u32) } }
    if argc < 2 { std::process::exit(1); }
    gdip::startup();
    const W: i32 = 1700;
    const H: i32 = 72;
    const fits: i32 = 5;
    let mut rows: Vec<Vec<u32>> = Vec::new();
    for i in 2..argc {
        if let Some(from) = args[i].starts("icon=").then(|| args[i].substr(5)) { // as the icon of an app
            let a = seconds();
            let file = importIcon(&from);
            let px = if file.empty() { None } else { keptIcon(&file, 32) };
            println!("icon {}: {}, corner {:08X}, middle {:08X}, {:.0} ms", baseName(&from), if px.is_some() { "kept" } else { "refused" }, at0(px.as_deref(), 0), at0(px.as_deref(), 16 * 32 + 16), (seconds() - a) * 1000.0);
            if px.is_none() { continue; }
            // Damaged, and read here instead of in the helper, so that a crash is seen
            let raw = readFile(&from);
            let (mut read, mut refused) = (0, 0);
            srand(7);
            let (dir, start) = (dataDir() + "\\damaged", if raw.starts_with(b"MZ") { u32::from_le_bytes(raw[60..64].try_into().unwrap()) as usize } else { 0 });
            for i in 0..200usize {
                let mut bad = raw.clone();
                for _ in 0..=i % 4 { let v = rand() as u8; let n = bad.len() - start; bad[start + (rand() << 15 | rand()) % if i % 2 != 0 { min(600, n) } else { n }] = v; }
                if i % 5 == 0 { let n = (rand() << 15 | rand()) % bad.len(); bad.truncate(max(n, 1)); }
                writeFile(&dir, &bad);
                unsafe {
                    let in_ = CreateFileW(&dir.h(), GENERIC_READ.0, FILE_SHARE_READ, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).unwrap();
                    let out = CreateFileW(&(dir.clone() + ".out").h(), GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_NONE, None, CREATE_ALWAYS, FILE_FLAGS_AND_ATTRIBUTES(0), None).unwrap();
                    if runPictureHelper(in_, out, true) == 0 { read += 1; } else { refused += 1; }
                    let _ = CloseHandle(in_);
                    let _ = CloseHandle(out);
                }
            }
            println!("damaged {}: {} read, {} refused", baseName(&from), read, refused);
            continue;
        }
        let mut problem = WString::new();
        let a = seconds();
        let name = importPicture(&args[i], &mut problem);
        let p = openPicture(&name);
        println!("{}: {}, {} x {}, {} frames, {:.0} ms, {:.0} ms to read {}", baseName(&args[i]), if p.is_some() { "kept" } else { "refused" }, p.as_ref().map_or(0, |p| p.w), p.as_ref().map_or(0, |p| p.h), p.as_ref().map_or(0, |p| p.frames()),
            p.as_ref().map_or(0.0, |p| p.length * 1000.0), (seconds() - a) * 1000.0, problem);
        let Some(p) = p else { continue };
        for fit in 0..fits {
            let mut v = BarView::default();
            v.d.mode = 1;
            v.d.image = name.clone();
            v.d.imageFit = fit;
            v.d.corner = 16;
            v.d.border = 2;
            v.d.borderColour = 0xFFFFFFFFu32 as i32;
            v.d.rim = (fit == 4) as i32;
            v.d.height = H * 96 / 144;
            v.dpi = 144;
            v.theme = themeOf(&v.d);
            v.size = sz(W, H);
            v.space = W;
            v.len = W as f32;
            let s = Scene::default();
            let mut c = BarCanvas::default();
            v.now = 0.3;
            c.paint(&mut v, &s, true);
            rows.push(unsafe { std::slice::from_raw_parts(c.pixels(), W as usize * H as usize) }.to_vec());
        }
        for width in [1700, 3840] { // what a frame costs on a bar
            for fit in [0, 2] {
                let mut l = PictureLayer::new();
                let (mut most, mut first, mut sum) = (0f64, 0f64, 0f64);
                let n = min(40, p.frames());
                for turn in 0..2 {
                    for k in 0..n {
                        let mut t = 0.0;
                        let b = seconds();
                        for q in 0..k { t += p.delays[q as usize] as f64 / 1000.0; }
                        l.paint(&name, &Lay { fit, at: 50, ..Default::default() }, width, H, 144, false, t + 0.001);
                        let took = (seconds() - b) * 1000.0;
                        if turn != 0 { sum += took; most = max(most, took); } else { first = max(first, took); }
                    }
                }
                println!("   {} wide, fit {}: {:.2} ms a frame, longest {:.2}, first round {:.2}", width, fit, sum / n as f64, most, first);
            }
        }
    }
    // Damaged files of our own format must be refused or drawn, never crash
    let mut f = Frame { px: vec![0xFF336699u32; 50 * 40], delay: 100 };
    for i in (0..50 * 40).step_by(7) { f.px[i] = 0x80400000u32 + i as u32; }
    let good = keepPicture(&w("test"), 50, 40, &[f.clone(), f.clone(), f.clone()]);
    let file = kept(&good);
    let mut back = Vec::new();
    println!("own format: {}", if openPicture(&good).is_some() && openPicture(&good).is_some_and(|p| p.rows(1, 0, 40, &mut back)) && back == f.px { "the same comes back" } else { "WRONG" });
    let raw = readFile(&file);
    let (mut refused, mut drawn) = (0, 0);
    srand(5);
    for i in 0..400usize {
        let mut bad = raw.clone();
        // C++17 works out the right side of an assignment first
        for _ in 0..=i % 4 { let v = rand() as u8; let n = if i % 2 != 0 { 80 } else { bad.len() }; bad[rand() % n] = v; }
        if i % 5 == 0 { let n = rand() % bad.len(); bad.truncate(n); }
        let name = ws!(":bad {}", i);
        let path = kept(&name);
        writeFile(&path, &bad);
        let p = openPicture(&name);
        let mut l = PictureLayer::new();
        let mut any = false;
        if let Some(p) = &p { let mut k = 0; while k < p.frames() && k < 4 { any |= l.paint(&name, &Lay { fit: k, at: 50, ..Default::default() }, 300, 48, 96, false, k as f64 * 0.1).is_some(); k += 1; } }
        if any { drawn += 1; } else { refused += 1; }
        drop(p);
        drop(l);
        unsafe { let _ = DeleteFileW(&path.h()); }
    }
    println!("damaged files: {} refused, {} drawn", refused, drawn);
    let mut ways = 0;
    for t in [":..\\x", ":a/b", ":.x", "C:\\x", ":", ":a:b", "\\\\pc\\x"] { ways += isKept(&w(t)) as i32; }
    println!("names that lead elsewhere: {}", ways);
    // The short preview of a long bar shows the ends of a drawing, and its middle when there are buttons
    {
        let mut right = 0;
        for side in [false, true] {
            let mut f = Frame { px: vec![0; 2000 * 40], delay: 0 };
            for i in 0..2000 * 40 {
                let along = if side { i / 40 } else { i % 2000 };
                f.px[i] = if along < 500 { 0xFFFF0000 } else if along < 1500 { 0xFF00FF00 } else { 0xFF0000FF };
            }
            let name = if side { keepPicture(&w("long"), 40, 2000, &[f]) } else { keepPicture(&w("long"), 2000, 40, &[f]) };
            let mut l = PictureLayer::new();
            for middle in [false, true] {
                let p = l.paint(&name, &Lay { fit: 3, at: 50, real: 2000, middle, ..Default::default() }, if side { 40 } else { 600 }, if side { 600 } else { 40 }, 96, side, 0.0);
                right += p.is_some_and(|p| {
                    let at = |i: usize| if side { p[i * 40 + 20] } else { p[20 * 600 + i] };
                    at(0) == 0xFFFF0000 && at(599) == 0xFF0000FF && at(300) == (if middle { 0xFF00FF00 } else { 0xFFFF0000 })
                }) as i32;
            }
            deletePicture(&name);
        }
        println!("short preview: {} of 4", right);
    }
    // One that slides along: a dot in a tile of 100, 40 to the left after two seconds at -20; and the changes to its colours
    {
        let mut f = Frame { px: vec![0xFF400000; 100 * 40], delay: 0 };
        for y in 0..40 { f.px[y * 100 + 50] = 0xFFFFFFFF; }
        let name = keepPicture(&w("tile"), 100, 40, &[f]);
        let (mut l, mut dark, mut grey, mut soft) = (PictureLayer::new(), PictureLayer::new(), PictureLayer::new(), PictureLayer::new());
        let mut lay = Lay { fit: 2, at: 50, ..Default::default() };
        lay.drift = -20.0;
        let mut dots = |t: f64| { let mut s = String::new(); if let Some(p) = l.paint(&name, &lay, 300, 40, 96, false, t) { for x in 0..300 { if p[x] == 0xFFFFFFFF { s += &format!("{} ", x); } } } s };
        let (first, later, round) = (dots(0.0), dots(2.0), dots(5.0));
        println!("sliding: {}| {}| {}| {}", first, later, round, if l.changes(5.01) { "too often" } else if l.changes(5.06) { "in time" } else { "never" });
        let mut a = Lay { fit: 2, at: 50, ..Default::default() };
        let (mut b, mut c) = (a, a);
        a.dark = 50; b.tint = 0xFFFFFFFF; c.blur = 5;
        let (p, q, r) = (dark.paint(&name, &a, 300, 40, 96, false, 0.0), grey.paint(&name, &b, 300, 40, 96, false, 0.0), soft.paint(&name, &c, 300, 40, 96, false, 0.0));
        println!("changed colours: {:08X} {:08X} {}", at0(p, 50), at0(q, 0), if r.is_some_and(|r| (r[50] >> 8 & 255) > (r[45] >> 8 & 255) && r[45] != 0xFF400000 && r[10] == 0xFF400000) { "soft" } else { "WRONG" });
        deletePicture(&name);
    }
    // Drawing: every tool leaves something, also on the other half, and a drawing moves by itself
    {
        let (mut tools, mut halves, mut lives) = (0, 0, 0);
        for side in [false, true] {
            for t in [Tool::Pen, Tool::Soft, Tool::Neon, Tool::Spray, Tool::Line, Tool::Box, Tool::Round, Tool::Stamp, Tool::Text] {
                let mut p = Paper::new();
                p.clear(if side { 48 } else { 600 }, if side { 600 } else { 48 });
                p.stamp = vec![0xFFFFFFFF; 40 * 20];
                p.stampW = 40;
                p.stampH = 20;
                let mut ink = Ink::new();
                ink.tool = t;
                ink.mirror = true;
                let at = |a: f32, b: f32| if side { Point2 { x: b, y: a } } else { Point2 { x: a, y: b } };
                p.down(&ink, at(60.0, 14.0));
                p.move_(at(90.0, 30.0), false);
                p.move_(at(130.0, 34.0), false);
                p.up();
                let (mut one, mut two) = (false, false);
                for y in 0..p.h { for x in 0..p.w { let i = (y * p.w + x) as usize; if p.px()[i] >> 24 > 100 { if (if side { y } else { x }) < 300 { one = true; } else { two = true; } } } }
                tools += one as i32;
                halves += two as i32;
                if t != Tool::Box { continue; }
                for l in [Life::Wave, Life::Pulse, Life::Bounce, Life::Twinkle, Life::Colours] {
                    let mut q = p.clone();
                    let mut good = q.animate(l) && q.frames.len() == 16 && (q.frames[0].px != q.frames[4].px || l == Life::Colours); // white has no colour to change
                    for f in &q.frames { for &v in &f.px { good &= (v >> 24) >= max(max(v >> 16 & 255, v >> 8 & 255), v & 255); } }
                    lives += good as i32;
                }
            }
        }
        println!("drawing: {} of 18 tools, {} halves, {} of 10 move", tools, halves, lives);
    }
    // A stroke on a drawing that moves is on all of its pictures; one drawn picture by picture stays as it was
    {
        let (mut all, mut single) = (0, 0);
        for t in [Tool::Pen, Tool::Neon, Tool::Spray, Tool::Line, Tool::Round, Tool::Fill, Tool::Stamp, Tool::Eraser] {
            for own in [false, true] {
                let mut p = Paper::new();
                p.clear(600, 48);
                p.stamp = vec![0xFFFFFFFF; 40 * 20];
                p.stampW = 40;
                p.stampH = 20;
                let mut ink = Ink::new();
                p.down(&ink, Point2 { x: 20.0, y: 24.0 });
                p.move_(Point2 { x: 500.0, y: 24.0 }, false);
                p.up();
                p.animate(Life::Colours);
                if own { p.addFrame(true); }
                let was = p.frames.clone();
                ink.tool = t;
                ink.size = 30.0;
                p.down(&ink, Point2 { x: 300.0, y: 20.0 });
                p.move_(Point2 { x: 340.0, y: 30.0 }, false);
                p.up();
                let n = p.frames.iter().zip(&was).filter(|(a, b)| a.px != b.px).count();
                all += (!own && n == 16) as i32;
                single += (own && n == 1) as i32;
            }
        }
        println!("strokes on a moving drawing: {} of 8 on all, {} of 8 on one", all, single);
    }
    // Letters are dark on a bright picture and white on a dark one, unless a colour is chosen
    {
        let mut s = String::new();
        for c in [0xFFFFFFFFu32, 0xFFE0D0F0, 0xFF101840, 0x20FFFFFF & 0x20202020] {
            let mut d = Design::default();
            d.mode = if c == 0xFF101840 { 2 } else { 1 };
            d.image = keepPicture(&w("tone"), 40, 40, &[Frame { px: vec![c; 1600], delay: 0 }]);
            s += if themeOf(&d).text.GetR() > 128 { "white " } else { "dark " };
            d.imageDark = 80;
            s += if themeOf(&d).text.GetR() > 128 { "white " } else { "dark " };
            d.text = 0xFF00FF00u32 as i32;
            if themeOf(&d).text.GetG() != 255 || themeOf(&d).text.GetR() != 0 { s += "WRONG "; }
            deletePicture(&d.image);
        }
        println!("letters: {}", s);
    }
    // Tray icons as bright as the picture behind them get an edge; and a film that starts dark counts as bright
    {
        let mut seen = String::new();
        for back in [0xFFFFFFFFu32, 0xFF101010] {
            for of in [0xFFFFFFFFu32, 0xFF181818, 0xFF2070E0] {
                let mut v = BarView::default();
                v.d.mode = 1;
                v.d.right = w("tray");
                v.d.left.clear();
                v.d.image = keepPicture(&w("tone"), 40, 40, &[Frame { px: vec![back; 1600], delay: 0 }]);
                v.theme = themeOf(&v.d);
                v.size = sz(300, 48);
                v.space = 300;
                let icon = Arc::new(Bitmap::new(16, 16, PixelFormat32bppPARGB));
                { let g = Graphics::fromImage(&icon); let b = SolidBrush::new(Color(of)); g.SetSmoothingMode(SmoothingModeAntiAlias); g.FillEllipse(&b, 1, 4, 14, 9); }
                let mut s = Scene::default();
                let mut i = Item::new();
                i.kind = Kind::Icon;
                i.id = 1;
                s.icons.push(i);
                s.look = Some(Rc::new(move |_: &Item, _| { let mut k = ItemLook::default(); k.icon = Some(icon.clone()); k }));
                layoutBar(&mut v, &s, 300);
                v.space = max(1, v.size.cx);
                settleBar(&mut v, &s);
                restBar(&mut v);
                let mut c = BarCanvas::default();
                c.paint(&mut v, &s, true);
                let mut r = RECT::default();
                for q in &v.items { if q.kind == Kind::Icon { r = q.rc; } }
                let mut most = 0; // the largest difference from the picture, in light
                for y in r.top..r.bottom { for x in r.left..r.right { most = max(most, ((unsafe { *c.pixels().add((y * v.space + x) as usize) } >> 8 & 255) as i32 - (back >> 8 & 255) as i32).abs()); } }
                seen += &if most > 90 { "seen ".to_string() } else { format!("GONE {} ", most) };
                deletePicture(&v.d.image);
            }
        }
        let mut film = vec![Frame { px: vec![0xFFF0F0F0; 1600], delay: 50 }; 20];
        film[0].px = vec![0xFF000000; 1600];
        let mut d = Design::default();
        d.mode = 1;
        d.image = keepPicture(&w("tone"), 40, 40, &film);
        println!("tray icons: {}{}", seen, if themeOf(&d).text.GetR() < 128 { "dark letters" } else { "WHITE LETTERS" });
        deletePicture(&d.image);
    }
    // A design file that carries its pictures, also a broken one
    {
        let mut d = Design::default();
        d.image = good.clone();
        d.drawing = good.clone();
        let pack = &args[1] + "\\pack.rustybar";
        let t = designText(&d);
        let mut other = WString::new();
        let saved = savePackage(&pack, &t, &[good.clone()]);
        unsafe { let _ = DeleteFileW(&file.h()); }
        let mut n = Design::default();
        let opened = openPackage(&pack, &mut other) && readDesign(&other, &mut n);
        println!("design with pictures: {}", if saved && opened && n.image == good && n.drawing == good && unsafe { GetFileAttributesW(&file.h()) } != INVALID_FILE_ATTRIBUTES { "comes back whole" } else { "WRONG" });
        let all = readFile(&pack);
        for i in 0..200usize {
            let mut bad = all.clone();
            for _ in 0..3 { let v = rand() as u8; let n = if i % 2 != 0 { 260 } else { bad.len() }; bad[rand() % n] = v; }
            if i % 3 == 0 { let n = rand() % bad.len(); bad.truncate(n); }
            writeFile(&pack, &bad);
            openPackage(&pack, &mut other);
        }
        let mut fd = WIN32_FIND_DATAW::default();
        let mut temp = 0;
        unsafe {
            if let Ok(f) = FindFirstFileW(&(dataDir() + "\\pictures\\*.tmp").h(), &mut fd) { loop { temp += 1; if FindNextFileW(f, &mut fd).is_err() { break; } } let _ = FindClose(f); }
        }
        println!("broken design files: survived, {} left behind", temp);
    }
    if !rows.is_empty() {
        let line = W as usize * (H as usize + 6);
        let mut px = vec![0xFF000000u32; line * rows.len()];
        for i in 0..rows.len() { unsafe { let p = px.as_mut_ptr().add(i * line); blendOver(p, p, rows[i].as_ptr(), W * H); } }
        let b = Bitmap::over(W, (H + 6) * rows.len() as i32, W * 4, PixelFormat32bppPARGB, px.as_mut_ptr());
        let png = GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
        b.Save(&(&args[1] + "\\pictures.png"), &png);
    }
    use std::io::Write;
    let _ = std::io::stdout().flush();
    unsafe { ExitProcess(0) }
}
