//! Port of src/designer.cpp
use super::*;
use crate::ui_h::*;
use windows::core::{w as wide, BOOL};
use windows::Win32::Globalization::lstrcmpW;
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::{OleInitialize, CF_UNICODETEXT};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VIRTUAL_KEY, VK_CONTROL, VK_DELETE, VK_ESCAPE, VK_LEFT, VK_MENU, VK_RIGHT, VK_SHIFT, VK_TAB};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, ShellExecuteW, HDROP};

/// The text on the clipboard; the clipboard must be open. None when there is none.
unsafe fn clipboardText() -> Option<WString> {
    let Ok(m) = GetClipboardData(CF_UNICODETEXT.0 as u32) else { return None };
    let m = HGLOBAL(m.0);
    let s = GlobalLock(m) as *const u16;
    let t = if s.is_null() { None } else { Some(WString::fromPtr(s)) };
    let _ = GlobalUnlock(m);
    t
}

fn putOnClipboard(t: &WString) -> bool {
    unsafe {
        if OpenClipboard(Some(g_wnd.v())).is_err() { return false; }
        let _ = EmptyClipboard();
        let z = t.z();
        let mut done = false;
        if let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, z.len() * 2) {
            std::ptr::copy_nonoverlapping(z.as_ptr(), GlobalLock(m) as *mut u16, z.len());
            let _ = GlobalUnlock(m);
            done = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(m.0))).is_ok();
        }
        let _ = CloseClipboard();
        done
    }
}

fn cards(r: &RECT, y: &mut i32, gap: i32, v: &[NamedDesign], own: bool) {   // the lambda in designsPage
    let cols = max(1, (r.right - r.left + gap) / px(320));
    let (w, h, mut n) = ((r.right - r.left - gap * (cols - 1)) / cols, px(118), 0);
    let _all = together();
    for k in v {
        let q = rect(r.left + n % cols * (w + gap), *y + n / cols * (h + gap), w, h);
        n += 1;
        if away(&q) { continue; }
        let look = g_look.v();
        let on = if own { same(&k.d, &g_d.get()) } else { same(&dressed(&k.d, &g_d.get()), &g_d.get()) };
        box_(&q, 8.0, if inside(&q) { look.cardHot } else { look.card });
        drawCard(&k.d, &rect(q.left + px(4), q.top + px(4), w - px(8), px(72)));
        outline(&q, 8.0, if on { look.accent } else { look.line }, if on { 2.0 } else { 1.0 });
        label(if own { "Yours".ws() } else { k.about.clone() }, "");
        stop(&q, Role::Tile, &k.name, "", on);
        say(&k.name, &rc(q.left + px(12), q.top + px(78), q.right - px(30), q.top + px(97)), look.text, 0, 13.0, true, false);
        say(if own { "Yours".ws() } else { k.about.clone() }, &rc(q.left + px(12), q.top + px(96), q.right - px(8), q.top + px(113)), look.dim, 0, 11.0, false, false);
        if own {
            let xr = rc(q.right - px(30), q.top + px(80), q.right - px(8), q.top + px(102));
            if inside(&xr) { box_(&xr, 4.0, Color::rgb(196, 43, 28)); }
            say("\u{00D7}", &xr, if inside(&xr) { Color::rgb(255, 255, 255) } else { look.dim }, 1, 15.0, false, false);
            called(tr1("Delete your design \u{201C}%1\u{201D}", &k.name));
            if clicked(&xr) {
                let gone = k.name.clone();
                g_later.set(Some(Box::new(move || {
                    if unsafe { MessageBoxW(Some(g_wnd.v()), &tr1("Delete your design \u{201C}%1\u{201D}?", &gone).h(), &APP_TITLE.ws().h(), MB_OKCANCEL | MB_ICONQUESTION) } == IDOK {
                        deleteDesign(&gone);
                        g_own.set(savedDesigns());
                    }
                })));
                continue;
            }
        }
        if clicked(&q) { let d = if own { k.d.clone() } else { dressed(&k.d, &g_d.get()) }; useDesign(&d); }
    }
    *y += (n + cols - 1) / cols * (h + gap);
}
fn designsPage(r: &RECT, mut y: i32) -> i32 {
    static name: G<WString> = G::new(WString::new());
    const kinds: &str = "RustyBar designs\0*.rustybar;*.multibar\0All files\0*.*\0";
    let (gap, top, mut x) = (px(10), y, r.left);
    let box__ = rect(x, y, px(190), px(32));
    textBox("name", &box__, &mut name.get(), true, "Name for this design", 0);
    x += px(196);
    let mut place = |t: &str| {   // the next button in the row, or the first of a new row
        let w = widthOf(t, 13.0, false) + px(28);
        if x + w > r.right { x = r.left; y += px(40); }
        let q = rect(x, y, w, px(32));
        x += w + gap;
        q
    };
    if button("Save as my own", &place("Save as my own"), false, !name.get().empty()) {
        g_later.set(Some(Box::new(|| {
            let n = name.get().clone();
            if !goodDesignName(&n) { note("That name does not work for a file."); return; }
            if designSaved(&n) && unsafe { MessageBoxW(Some(g_wnd.v()), &tr1("You already have a design called \u{201C}%1\u{201D}. Replace it?", &n).h(), &APP_TITLE.ws().h(), MB_OKCANCEL | MB_ICONQUESTION | MB_DEFBUTTON2) } != IDOK { return; }
            if saveDesign(&n, &g_d.get()) { note(tr1("Saved as \u{201C}%1\u{201D}.", &n)); name.get().clear(); g_focus.get().clear(); }
            else { note("The design could not be saved."); }
            g_own.set(savedDesigns());
        })));
    }
    if button("Surprise me", &place("Surprise me"), false, true) { useDesign(&surprise()); }
    if button("Colours from my wallpaper", &place("Colours from my wallpaper"), false, true) {
        if !fromWallpaper() { note("There is no wallpaper picture to take colours from."); }
    }
    if button("Copy", &place("Copy"), false, true) {
        let t = designText(&g_d.get());
        if putOnClipboard(&t) { note("Copied as text. Anyone with RustyBar can paste it."); }
    }
    if button("Paste", &place("Paste"), false, true) {
        let mut t = WString::new();
        unsafe {
            if OpenClipboard(Some(g_wnd.v())).is_ok() {
                if let Some(s) = clipboardText() { t = s; }
                let _ = CloseClipboard();
            }
        }
        let mut n = Design::default();
        if readDesign(&t, &mut n) { note("Pasted."); useDesign(&safe(n)); }
        else { note("There is no RustyBar design on the clipboard."); }
    }
    if button("Open file\u{2026}", &place("Open file\u{2026}"), false, true) {
        g_later.set(Some(Box::new(|| {
            let mut p = WString::new();
            if !pickFile(g_wnd.v(), false, kinds, "rustybar", &mut p) { return; }
            bringPackage(&p, Box::new(|p| {
                let mut n = Design::default();
                if p.is_some_and(|p| readDesign(&p.design(), &mut n)) { useDesign(&safe(n)); commit(); }
                else { note("That file is not a RustyBar design."); }
            }));
        })));
    }
    if button("Save file\u{2026}", &place("Save file\u{2026}"), false, true) {
        g_later.set(Some(Box::new(|| {
            let mut p = tr("My design.rustybar");
            if pickFile(g_wnd.v(), true, kinds, "rustybar", &mut p) { note(if savePackage(&p, &narrow(&designText(&g_d.get())), &picturesOf(&g_d.get())) { "Saved." } else { "The file could not be saved." }); }
        })));
    }
    y += px(46);

    if !g_own.get().is_empty() {
        cards(r, &mut y, gap, &g_own.copy(), true); // a copy: a click on one can change the list
        y += px(6);
    }
    cards(r, &mut y, gap, readyDesigns(), false);
    y - top
}

fn usualHue(follow: i32) -> i32 { if follow == 3 || follow == 5 || follow == 9 || follow >= 12 { 0 } else { 1 } }   // water, grass, fire and animals have colours of their own
// What can follow the mouse: a pretend mouse shows it, until the real one comes.
fn followTiles(r: &RECT, y: i32) -> i32 {
    #[derive(Clone, Default)] struct Tile { back: Vec<u32>, pic: Vec<u32>, over: Vec<u32>, v: BarView }
    static tiles: G<Vec<Tile>> = G::new(Vec::new());
    static tilesAre: G<WString> = G::new(WString::new());
    let names = split(designFields().iter().filter(|o| o.num == Some(num!(follow))).next_back().map_or("", |f| f.choices));
    let (gap, h, n) = (px(8), px(76), names.len() as i32);
    let cols = max(2, (r.right - r.left + gap) / px(168));
    let w = (r.right - r.left - gap * (cols - 1)) / cols;
    let are = ws!("{} {}", w, g_dpi.v()) + designText(&g_d.get());
    if are != *tilesAre.get() { tilesAre.set(are); tiles.set(vec![Tile::default(); n as usize]); }
    let _all = together();
    for i in 0..n {
        let q = rect(r.left + i % cols * (w + gap), y + i / cols * (h + gap), w, h);
        let p = rect(q.left + px(4), q.top + px(4), w - px(8), px(46));
        if away(&q) { continue; }
        let look = g_look.v();
        let (on, hot) = (g_d.get().follow == i, inside(&q));
        if drawn(&q) {
            box_(&q, 8.0, if hot { look.cardHot } else { look.card });
            let (W, H) = (p.right - p.left, p.bottom - p.top);
            {
                let t = &mut tiles.get()[i as usize];
                if t.back.is_empty() {
                    t.back = vec![0; W as usize * H as usize];
                    t.v.d = g_d.get().clone();
                    let d = &mut t.v.d;
                    d.follow = i;
                    d.followHue = if i == g_d.get().follow { g_d.get().followHue } else { usualHue(i) };
                    d.edge = if d.edge >= 2 { 0 } else { d.edge };
                    d.corner = 0; d.border = 0; d.hairline = 0;
                    d.opacity = max(60, d.opacity);
                    d.motion = 1;
                    d.followSize = min(d.followSize, 100) * 2 / 3;   // a tile is much shorter than a bar
                    t.v.theme = themeOf(&t.v.d);
                    t.v.dpi = g_dpi.v();
                    t.v.size = sz(W, H);
                    t.v.space = W;
                    t.v.len = W as f32;
                    let canvas = Bitmap::over(W, H, W * 4, PixelFormat32bppPARGB, t.back.as_mut_ptr());
                    let g = Graphics::fromImage(&canvas);
                    drawBack(&g, &t.v, sz(W, H), true);
                }
            }
            let play: Rc<dyn Fn(bool) -> bool> = Rc::new(move |due| {
                let t = &mut tiles.get()[i as usize];
                if !due || t.back.is_empty() { return false; }
                let (mouse, now) = (g_in.get().p, g_now.v());
                let mut at = pt(mouse.x - p.left, mouse.y - p.top);
                if !ptIn(&p, mouse) { at = pt((W as f64 * (0.5 + 0.4 * (now * 1.3 + i as f64).sin())) as i32, (H as f64 * (0.55 + 0.25 * (now * 1.9 + (i * 2) as f64).sin())) as i32); }
                mouseOn(&mut t.v, at, true);
                t.v.near_ = 1.0;
                t.v.now = now;
                stepEffects(&mut t.v, true);
                t.v.fxDue = false;
                t.pic.clone_from(&t.back);
                let (mut lo, mut hi) = (0, 0);
                if effectsSpan(&t.v, &mut lo, &mut hi) {
                    lo = max(lo, 0);
                    hi = min(hi, W);
                    if lo < hi {
                        t.over.clear();
                        t.over.resize(W as usize * H as usize, 0);
                        paintEffects(&t.v, t.over.as_mut_ptr(), W, W, H, &rc(lo, 0, hi, H));
                        unsafe { blendOver(t.pic.as_mut_ptr(), t.back.as_ptr(), t.over.as_ptr(), W * H); }
                    }
                }
                putPixels(&p, t.pic.as_ptr(), W, false);
                true
            });
            play(true);
            if i != 0 { lives(&p, play, None); }
            outline(&q, 8.0, if on { look.accent } else { look.line }, if on { 2.0 } else { 1.0 });
            say(&names[i as usize], &rc(q.left + px(10), q.top + px(52), q.right - px(6), q.bottom - px(3)), look.text, 0, 12.0, on, false);
        }
        stop(&q, Role::Tile, &names[i as usize], "", on);
        if clicked(&q) && !on { g_d.get().follow = i; g_d.get().followHue = usualHue(i); }
    }
    (n + cols - 1) / cols * (h + gap)
}
// Ready-made boxes, each on the bar as it is now
fn boxesPage(r: &RECT, mut y: i32) -> i32 {
    static now: L<Design> = L::new(Design::default);   // the pictures wait until the mouse lets go of a slider
    if g_active.get().empty() { now.set(g_d.get().clone()); }
    let all = boxStyles();
    let (gap, h, top, n) = (px(8), px(88), y, all.len() as i32);
    let cols = max(2, (r.right - r.left + gap) / px(230));
    let w = (r.right - r.left - gap * (cols - 1)) / cols;
    let tiles = together();
    for i in 0..n {
        let q = rect(r.left + i % cols * (w + gap), y + i / cols * (h + gap), w, h);
        if away(&q) { continue; }
        let look = g_look.v();
        let one = &all[i as usize];
        let (mut d, mut mine) = (now.get().clone(), g_d.get().clone());
        useBoxes(&mut d, &one.d);
        useBoxes(&mut mine, &one.d);
        let on = same(&mine, &g_d.get()) || (i == 0 && g_d.get().appBox == 0);
        if d.edge >= 2 { d.edge = 0; }   // these pictures are wide
        d.left = "apps".ws(); d.centre = WString::new(); d.right = WString::new(); d.length = 100; d.fit = 0;   // only what this page is about
        box_(&q, 8.0, if inside(&q) { look.cardHot } else { look.card });
        drawCard(&d, &rect(q.left + px(4), q.top + px(4), w - px(8), px(56)));
        outline(&q, 8.0, if on { look.accent } else if inside(&q) { look.dim } else { look.line }, if on { 2.0 } else { 1.0 });
        say(one.name, &rc(q.left + px(10), q.top + px(62), q.right - px(6), q.bottom - px(3)), look.text, 0, 12.0, on, false);
        stop(&q, Role::Tile, one.name, "", on);
        if clicked(&q) { g_d.set(mine); }
    }
    drop(tiles);
    y += (n + cols - 1) / cols * (h + gap) + px(4);
    y + fieldsPage(r, y, 0) - top
}
// What a click on empty space starts. Every example clicks itself now and then
fn clickTiles(r: &RECT, y: i32) -> i32 {
    #[derive(Clone, Default)] struct Tile { back: Vec<u32>, pic: Vec<u32>, over: Vec<u32>, v: BarView, next: f64 }
    static tiles: G<Vec<Tile>> = G::new(Vec::new());
    static tilesAre: G<WString> = G::new(WString::new());
    let names = split(designFields().iter().filter(|o| o.num == Some(num!(clickShow))).next_back().map_or("", |f| f.choices));
    let (gap, h, n) = (px(8), px(76), names.len() as i32);
    let cols = max(2, (r.right - r.left + gap) / px(168));
    let w = (r.right - r.left - gap * (cols - 1)) / cols;
    let are = ws!("{} {}", w, g_dpi.v()) + designText(&g_d.get());
    if are != *tilesAre.get() { tilesAre.set(are); tiles.set(vec![Tile::default(); n as usize]); }
    let _all = together();
    for i in 0..n {
        let q = rect(r.left + i % cols * (w + gap), y + i / cols * (h + gap), w, h);
        let p = rect(q.left + px(4), q.top + px(4), w - px(8), px(46));
        if away(&q) { continue; }
        let look = g_look.v();
        let (on, hot) = (g_d.get().clickShow == i, inside(&q));
        if drawn(&q) {
            box_(&q, 8.0, if hot { look.cardHot } else { look.card });
            let (W, H) = (p.right - p.left, p.bottom - p.top);
            {
                let t = &mut tiles.get()[i as usize];
                if t.back.is_empty() {
                    t.back = vec![0; W as usize * H as usize];
                    t.v.d = g_d.get().clone();
                    let d = &mut t.v.d;
                    d.clickShow = i;
                    d.follow = 0; d.show = 0;
                    d.edge = if d.edge >= 2 { 0 } else { d.edge };
                    d.corner = 0; d.border = 0; d.hairline = 0;
                    d.opacity = max(60, d.opacity);
                    d.motion = 1;
                    d.clickSize = max(40, min(d.clickSize, 120) * 3 / 4);   // a tile is much shorter than a bar
                    t.v.theme = themeOf(&t.v.d);
                    t.v.dpi = g_dpi.v();
                    t.v.size = sz(W, H);
                    t.v.space = W;
                    t.v.len = W as f32;
                    t.next = g_now.v() + 0.2 + (i * 5 % 13) as f64 * 0.17;   // not all at once
                    let canvas = Bitmap::over(W, H, W * 4, PixelFormat32bppPARGB, t.back.as_mut_ptr());
                    let g = Graphics::fromImage(&canvas);
                    drawBack(&g, &t.v, sz(W, H), true);
                }
            }
            let play: Rc<dyn Fn(bool) -> bool> = Rc::new(move |due| {
                let t = &mut tiles.get()[i as usize];
                if !due || t.back.is_empty() { return false; }
                let now = g_now.v();
                let was = t.v.fxLive;
                t.v.now = now;
                if now >= t.next && !was {
                    clickOn(&mut t.v, pt(W * (3 + (now * 7.0) as i32 % 5) / 10, H / 2));
                    t.next = now + 2.6;
                }
                stepEffects(&mut t.v, true);
                t.v.fxDue = false;
                t.pic.clone_from(&t.back);
                let (mut lo, mut hi) = (0, 0);
                if effectsSpan(&t.v, &mut lo, &mut hi) {
                    lo = max(lo, 0);
                    hi = min(hi, W);
                    if lo < hi {
                        t.over.clear();
                        t.over.resize(W as usize * H as usize, 0);
                        paintEffects(&t.v, t.over.as_mut_ptr(), W, W, H, &rc(lo, 0, hi, H));
                        unsafe { blendOver(t.pic.as_mut_ptr(), t.back.as_ptr(), t.over.as_ptr(), W * H); }
                    }
                }
                putPixels(&p, t.pic.as_ptr(), W, false);
                was || t.v.fxLive
            });
            play(true);
            if i != 0 { lives(&p, play, None); }
            outline(&q, 8.0, if on { look.accent } else { look.line }, if on { 2.0 } else { 1.0 });
            say(&names[i as usize], &rc(q.left + px(10), q.top + px(52), q.right - px(6), q.bottom - px(3)), look.text, 0, 12.0, on, false);
        }
        stop(&q, Role::Tile, &names[i as usize], "", on);
        if clicked(&q) { g_d.get().clickShow = i; }
    }
    (n + cols - 1) / cols * (h + gap)
}
// The Animation page: what moves behind the buttons, at the mouse and on a click, to choose from in the colours of this design; then the rest
fn showsPage(r: &RECT, mut y: i32) -> i32 {
    #[derive(Clone, Default)] struct Tile { back: Vec<u32>, pic: Vec<u32>, v: BarView }
    static tiles: G<Vec<Tile>> = G::new(Vec::new());
    static tilesAre: G<WString> = G::new(WString::new());
    let names = split(designFields().iter().filter(|o| o.num == Some(num!(show))).next_back().map_or("", |f| f.choices));
    let (gap, h, top, n) = (px(8), px(76), y, names.len() as i32);
    let cols = max(2, (r.right - r.left + gap) / px(168));
    let w = (r.right - r.left - gap * (cols - 1)) / cols;
    let are = ws!("{} {}", w, g_dpi.v()) + designText(&g_d.get());
    if are != *tilesAre.get() { tilesAre.set(are); tiles.set(vec![Tile::default(); n as usize]); g_alive.get().clear(); }
    // The page is long, so its parts are named at the top
    static parts: G<[i32; 4]> = G::new([0; 4]);
    let mut x = r.left;
    for (k, t) in ["Behind the buttons", "Follows the mouse", "A click on empty space", "Buttons"].iter().enumerate() {
        let q = rect(x, y, widthOf(*t, 13.0, false) + px(28), px(32));
        if button(*t, &q, false, true) { g_scroll.set(parts.get()[k]); g_again.set(true); }
        x = q.right + px(8);
    }
    y += px(38);
    y += heading(r, y, "Behind the buttons", "");
    let all = together();
    for i in 0..n {
        let q = rect(r.left + i % cols * (w + gap), y + i / cols * (h + gap), w, h);
        let p = rect(q.left + px(4), q.top + px(4), w - px(8), px(46));
        if away(&q) { continue; }
        let look = g_look.v();
        let (on, hot) = (g_d.get().show == i, inside(&q));
        if drawn(&q) {
            box_(&q, 8.0, if hot { look.cardHot } else { look.card });
            let (W, H) = (p.right - p.left, p.bottom - p.top);
            {
                let t = &mut tiles.get()[i as usize];
                if t.back.is_empty() {
                    t.back = vec![0; W as usize * H as usize];
                    t.v.d = g_d.get().clone();
                    let d = &mut t.v.d;
                    d.show = i;
                    d.edge = if d.edge >= 2 { 0 } else { d.edge };
                    d.corner = 0; d.border = 0; d.hairline = 0;
                    d.opacity = max(60, d.opacity);
                    t.v.theme = themeOf(&t.v.d);
                    t.v.dpi = g_dpi.v();
                    let canvas = Bitmap::over(W, H, W * 4, PixelFormat32bppPARGB, t.back.as_mut_ptr());
                    let g = Graphics::fromImage(&canvas);
                    drawBack(&g, &t.v, sz(W, H), true);
                }
            }
            let play: Rc<dyn Fn(bool) -> bool> = Rc::new(move |due| {
                if !due { return false; }
                let t = &mut tiles.get()[i as usize];
                t.pic.clone_from(&t.back);
                // Never empty in practice, because a change of the design also clears g_alive; paintShow must not get no pixels.
                if t.pic.is_empty() { return true; }
                if i != 0 { paintShow(&t.v, &ShowArea { px: t.pic.as_mut_ptr(), stride: W, w: W, h: H }, g_now.v()); }
                putPixels(&p, t.pic.as_ptr(), W, false);
                true
            });
            play(true);
            if i != 0 { lives(&p, play, None); }
            outline(&q, 8.0, if on { look.accent } else { look.line }, if on { 2.0 } else { 1.0 });
            say(&names[i as usize], &rc(q.left + px(10), q.top + px(52), q.right - px(6), q.bottom - px(3)), look.text, 0, 12.0, on, false);
        }
        stop(&q, Role::Tile, &names[i as usize], "", on);
        if clicked(&q) { g_d.get().show = i; }
    }
    drop(all);
    y += (n + cols - 1) / cols * (h + gap) + px(4);
    let (shows, follows, clicks) = (fieldsOfNums(&[num!(show1), num!(show2), num!(showPower), num!(showSpeed), num!(touch), num!(rim), num!(rimColour)]),
        fieldsOfNums(&[num!(followHue), num!(followColour), num!(followSize), num!(followPower), num!(followStay)]),
        fieldsOfNums(&[num!(clickHue), num!(click1), num!(click2), num!(clickSize), num!(clickSpeed), num!(clickHop), num!(clickButtons)]));
    y += fieldList(r, y, &shows, 0) + px(6);
    parts.get()[1] = y - top;
    y += heading(r, y, "Follows the mouse on the bar", "Costs nothing while the mouse is elsewhere. Try it on the preview above.");
    y += followTiles(r, y) + px(4);
    y += fieldList(r, y, &follows, 0) + px(6);
    parts.get()[2] = y - top;
    y += heading(r, y, "A click on empty space", if g_d.get().motion == 4 { "Nothing plays now, because \u{201C}Buttons move\u{201D} below is set to \u{201C}Not at all\u{201D}." } else { "What happens when you click where the bar is empty. Try it on the preview above." });
    y += clickTiles(r, y) + px(4);
    y += fieldList(r, y, &clicks, 0) + px(6);
    parts.get()[3] = y - top;
    y += heading(r, y, "Buttons and everything else", "");
    let rest: Vec<&'static Field> = fieldsOf("Animation").into_iter().filter(|f| ![&shows, &follows, &clicks].iter().any(|v| v.iter().any(|o| std::ptr::eq(*o, *f)))).collect();
    y += fieldList(r, y, &rest, 0);
    y - top
}

/// Where a part goes with one step to the left or right: past its neighbour, or into the next area
fn besidePart(zone: i32, at: i32, by: i32) -> Option<(i32, i32)> {
    let n = |z: i32| partsOf(zoneOf(&mut g_d.get(), z)).len() as i32;
    if at + by >= 0 && at + by < n(zone) { return Some((zone, at + by)); }
    let z = zone + by;
    if (0..3).contains(&z) { Some((z, if by > 0 { 0 } else { n(z) })) } else { None }
}
fn movePart(k: Kind, zone: i32, at: i32, to: i32, n: i32) {   // zone or to -1: the store
    if zone >= 0 {
        let mut v = partsOf(zoneOf(&mut g_d.get(), zone));
        if at < v.len() as i32 { v.remove(at as usize); }
        *zoneOf(&mut g_d.get(), zone) = zoneText(&v);
    }
    if to >= 0 {
        let mut v = partsOf(zoneOf(&mut g_d.get(), to));
        v.insert(max(0, min(n, v.len() as i32)) as usize, k);
        *zoneOf(&mut g_d.get(), to) = zoneText(&v);
    }
}
// Parts are dragged between three areas of the bar and the store below.
fn layoutPage(r: &RECT, mut y: i32) -> i32 {
    const names: [[&str; 3]; 2] = [["Left", "Centre", "Right"], ["Top", "Middle", "Bottom"]];
    let look = g_look.v();
    let (top, gap, h) = (y, px(8), px(34));
    let side = (g_d.get().edge >= 2) as usize;
    let quick = rect(r.left, y, min(px(420), r.right - r.left), px(42));
    box_(&quick, 8.0, look.card);
    say("Start and apps", &rc(quick.left + px(14), quick.top, quick.right, quick.bottom), look.text, 0, 13.0, false, false);
    let centred = appsCentred(&g_d.get()) as i32;
    let pick = segments(&[names[side][0].ws(), "In the middle".ws()], &rc(quick.right - px(240), quick.top + px(7), quick.right - px(10), quick.bottom - px(7)), centred);
    if pick >= 0 && pick != centred { centreApps(&mut g_d.get()); }
    let normal = "Everything back to normal";
    if button(normal, &rect(quick.right + gap, y + px(5), widthOf(normal, 13.0, false) + px(28), px(32)), false, true) {
        let n = Design::default();
        let mut d = g_d.get();
        d.left = n.left; d.centre = n.centre; d.right = n.right;
    }
    y += px(50);
    words(&rect(r.left, y, r.right - r.left, px(20)), "Tab leads to the parts and the arrow keys from one to the next. Ctrl with an arrow key moves a part, Delete takes it off the bar, Enter puts one back.", "");
    say("Drag the parts here, or on the bar above. The bottom row takes them off the bar. A right click on the bar leads to a part\u{2019}s settings.",
        &rect(r.left, y, r.right - r.left, px(20)), look.dim, 0, 12.0, false, false);
    y += px(26);
    let holding = g_held.get().kind != Kind::None;
    static went: G<Option<(Kind, i32, i32)>> = G::new(None);   // moved with the keys: the keyboard goes with it
    let chip = |k: Kind, q: &RECT, zone: i32, at: i32| -> Option<Box<dyn FnOnce()>> {
        let q = *q;
        if went.v() == Some((k, zone, at)) { went.set(None); hold(&q, true); }
        stop(&q, Role::Button, partLabel(k), "", false);
        let (key, ctrl) = (keyOn(&q), g_in.get().ctrl);
        let to = if zone < 0 { if pushed(&q) { Some((0, partsOf(zoneOf(&mut g_d.get(), 0)).len() as i32)) } else { None } }   // from the store to the end of the first area
            else if key == VK_DELETE { Some((-1, 0)) } else if ctrl && (key == VK_LEFT || key == VK_RIGHT) { besidePart(zone, at, if key == VK_LEFT { -1 } else { 1 }) } else { None };
        if let Some((z, n)) = to {
            keyDone();
            went.set(Some((k, z, n)));
            return Some(Box::new(move || movePart(k, zone, at, z, n)));
        }
        box_(&q, 6.0, if inside(&q) && !holding { look.cardHot } else { look.field });
        outline(&q, 6.0, look.line, 1.0);
        say(partLabel(k), &q, look.text, 1, 12.0, false, false);
        if hit(&q) && !holding { hold(&q, false); Some(Box::new(move || { let p = g_in.get().p; holdPart(k, zone, at, pt(p.x - q.left, p.y - q.top), sz(q.right - q.left, q.bottom - q.top)) })) }
        else { None }
    };
    let mut taken: Option<Box<dyn FnOnce()>> = None;   // only after everything is drawn, because it changes the zones
    let (zw, mut most) = ((r.right - r.left - 2 * gap) / 3, 1);
    for z in 0..3 {   // how tall the areas must be for their parts
        let (mut x, mut rows) = (px(8), 1);
        let parts = partsOf(zoneOf(&mut g_d.get(), z));
        for k in parts { let w = widthOf(partLabel(k), 12.0, false) + px(22); if x + w > zw - px(8) { x = px(8); rows += 1; } x += w + px(6); }
        most = max(most, rows);
    }
    let all = together();
    let zh = px(30) + most * (h + px(6)) + px(8);
    for z in 0..3 {
        let a = rect(r.left + z * (zw + gap), y, zw, zh);
        let over = holding && inside(&a);
        box_(&a, 8.0, if over { look.cardHot } else { look.card });
        outline(&a, 8.0, if over || (holding && g_held.get().zone == z) { look.accent } else { look.line }, 1.0);
        label(names[side][z as usize], "Ctrl and an arrow key move it, Delete takes it off the bar");
        say(names[side][z as usize], &rc(a.left + px(12), a.top + px(4), a.right, a.top + px(26)), look.dim, 0, 12.0, true, false);
        let mut chips: Vec<RECT> = Vec::new();
        let (mut x, mut cy) = (a.left + px(8), a.top + px(30));
        let parts = partsOf(zoneOf(&mut g_d.get(), z));
        for k in parts {
            let w = min(widthOf(partLabel(k), 12.0, false) + px(22), zw - px(16));
            if x + w > a.right - px(8) { x = a.left + px(8); cy += h + px(6); }
            let q = rect(x, cy, w, h);
            if let Some(t) = chip(k, &q, z, chips.len() as i32) { taken = Some(t); }
            chips.push(q);
            x += w + px(6);
        }
        if !over { continue; }
        let mut at = chips.len();
        let p = g_in.get().p;
        for i in (0..chips.len()).rev() {
            let q = &chips[i];
            if p.y < q.top - px(3) || (p.y <= q.bottom + px(3) && p.x < (q.left + q.right) / 2) { at = i; }
        }
        let mark = match chips.last() {
            None => rect(a.left + px(5), a.top + px(30), px(2), h),
            Some(_) if at < chips.len() => rect(chips[at].left - px(4), chips[at].top, px(2), h),
            Some(last) => rect(last.right + px(2), last.top, px(2), h),
        };
        box_(&mark, 1.0, look.accent);
        g_held.get().zone = z;
        g_held.get().at = at as i32;
    }
    drop(all);
    y += zh + gap;
    // The store: everything that is not on the bar
    let mut store: Vec<(Kind, RECT)> = Vec::new();
    let (mut x, mut cy) = (r.left + px(8), y + px(30));
    for p in parts() {
        let many = p.kind == Kind::Space || p.kind == Kind::Line;   // as many as you like
        if !many && (hasPart(&g_d.get(), p.kind) || p.kind == g_held.get().kind) { continue; }
        let w = widthOf(partLabel(p.kind), 12.0, false) + px(22);
        if x + w > r.right - px(8) { x = r.left + px(8); cy += h + px(6); }
        store.push((p.kind, rect(x, cy, w, h)));
        x += w + px(6);
    }
    let a = rc(r.left, y, r.right, cy + h + px(12));
    let over = holding && inside(&a);
    box_(&a, 8.0, if over { look.cardHot } else { look.side });
    outline(&a, 8.0, if over { look.accent } else { look.line }, 1.0);
    if over { g_held.get().zone = -2; }
    say("Not on the bar", &rc(a.left + px(12), a.top + px(4), a.right, a.top + px(26)), look.dim, 0, 12.0, true, false);
    label("Not on the bar", "Enter puts it on the bar");
    let _all = together();
    for s in &store { if let Some(t) = chip(s.0, &s.1, -1, 0) { taken = Some(t); } }
    if let Some(t) = taken { t(); g_again.set(true); }
    a.bottom + gap - top
}

// ---- the window --------------------------------------------------------------------------------
// ---- what all sections share
const kStrip: i32 = 46;
fn findBox(q: &RECT) {
    let was = g_find.get().clone();
    let x = rc(q.right - px(26), q.top, q.right, q.bottom);
    let escape = *g_focus.get() == "find" && g_in.get().key == VK_ESCAPE.0 as i32;
    label("", "");
    if escape || (!g_find.get().empty() && hit(&x)) { g_find.get().clear(); g_focus.get().clear(); g_in.get().pressed = false; g_in.get().key = 0; }
    textBox("find", q, &mut g_find.get(), true, "Find a setting", 0);
    if !g_find.get().empty() { say("\u{00D7}", &x, if inside(&x) { g_look.v().text } else { g_look.v().dim }, 1, 14.0, false, false); }
    if was != *g_find.get() { g_scroll.set(0); g_again.set(true); }
}
fn sections() {
    let look = g_look.v();
    let (mut x, h) = (px(10), px(kStrip));
    box_(&rect(0, 0, g_clientW.v(), h), 0.0, look.side);
    box_(&rect(0, h - 1, g_clientW.v(), 1), 0.0, look.line);
    let mut mark = RECT::default();
    let all = together();
    for (s, name) in kSections {
        let on = s == g_section.v();
        let q = rect(x, px(6), widthOf(name, 14.0, true) + px(28), h - px(12));
        if inside(&q) && !on { box_(&q, 6.0, look.cardHot); }
        say(name, &q, if on { look.text } else { look.dim }, 1, 14.0, on, false);
        if on { mark = rect(q.left + px(12), h - px(3), q.right - q.left - px(24), px(3)); }
        stop(&q, Role::Tab, name, "", on);
        if clicked(&q) && !on { openSection(s); }
        x = q.right + px(4);
    }
    drop(all);
    box_(&mark, 1.0, look.accent);
    if g_live.v() && g_section.v() != Section::Designer {   // in the designer it is beside "Use on my bars"
        let w = widthOf("Stop preview", 13.0, false) + px(26);
        previewButton(&rect(g_clientW.v() - px(14) - w, px(6), w, h - px(12)));
    }
}
fn undoButtons(x: i32, y: i32) -> i32 {   // returns where they end
    let h = px(32);
    if button("Undo", &rect(x, y, px(64), h), false, !g_undo.get().is_empty()) { step(&g_undo, &g_redo); }
    if button("Redo", &rect(x + px(70), y, px(64), h), false, !g_redo.get().is_empty()) { step(&g_redo, &g_undo); }
    x + px(140)
}
fn monitorPicker(t: &str, mut x: i32, y: i32) -> i32 {   // whose design it is, and undo; returns where it ends
    let h = px(32);
    let mut names: Vec<WString> = vec!["All monitors".ws()];
    let mut current = 0;
    for (i, m) in g_monitors.get().iter().enumerate() {
        names.push(if g_edit.get().own.contains_key(&m.id) { tr1("%1 (own design)", &m.label) } else { m.label.clone() });
        if m.id == *g_target.get() { current = i as i32 + 1; }
    }
    say(t, &rect(x, y, px(100), h), g_look.v().dim, 0, 13.0, false, false);
    label(t, "");
    x += widthOf(t, 13.0, false) + px(12);
    let m = rect(x, y, px(220), h);
    if alone() { resting(&m, || chooser(&m, &names, current, Box::new(|_| {}))); }
    else { chooser(&m, &names, current, Box::new(|i| { let id = if i != 0 { g_monitors.get().get(i as usize - 1).map_or(WString::new(), |m| m.id.clone()) } else { WString::new() }; pickMonitor(&id); })); }
    x = m.right + px(8);
    label("", "");
    if !g_target.get().empty() && g_edit.get().own.contains_key(&*g_target.get()) {
        let t = "Use the shared one again";
        if button(t, &rect(x, y, widthOf(t, 13.0, false) + px(24), h), false, true) { g_edit.get().own.remove(&*g_target.get()); take(); }
        x += widthOf(t, 13.0, false) + px(32);
    }
    undoButtons(x, y)
}
fn scrolled(page: &RECT, page_: &dyn Fn(i32) -> i32) {   // page_ draws from there down and returns its height
    g_clip.set(*page);
    if inside(page) { g_scroll.set(g_scroll.v() - g_in.get().wheel * px(60) / WHEEL_DELTA as i32); }
    g_scroll.set(max(0, min(g_scroll.v(), g_pageHigh.v() - (page.bottom - page.top))));
    let old = Region::new();
    if let Some(g) = gg() {
        g.GetClip(&old);
        g.SetClipRect(Rect::new(page.left - px(2), page.top, page.right - page.left + px(4), page.bottom - page.top), CombineModeIntersect);
    }
    if *g_active.get() == "scroll" || g_dt.v() >= 1.0 { g_scrollAt.set(g_scroll.v() as f32); }
    else if g_scrollAt.v() != g_scroll.v() as f32 {
        g_scrollAt.set(g_scrollAt.v() + (g_scroll.v() as f32 - g_scrollAt.v()) * (1.0 - (-g_dt.v() / 0.045f32).exp()));
        if (g_scroll.v() as f32 - g_scrollAt.v()).abs() < 0.6 { g_scrollAt.set(g_scroll.v() as f32); } else { stir(page); }
    }
    let from = page.top - lround(g_scrollAt.v() as f64);
    let was = g_pageHigh.v();
    g_onPage.set(true);
    label("", "");
    g_pageHigh.set(page_(from) + px(10));
    g_onPage.set(false);
    if g_pageHigh.v() != was { g_again.set(true); }
    if let Some(g) = gg() { g.SetClipRegion(&old); }
    let view = page.bottom - page.top;
    g_clip.set(rc(0, 0, g_clientW.v(), g_clientH.v()));
    if g_pageHigh.v() > view {
        static grabbed: G<i32> = G::new(0);
        let track = rc(g_clientW.v() - px(12), page.top, g_clientW.v() - px(4), page.bottom - px(6));
        let th = track.bottom - track.top;
        let bh = max(px(24), th * view / g_pageHigh.v());
        let by = track.top + mulDiv(th - bh, g_scroll.v(), max(1, g_pageHigh.v() - view));
        let bar = rc(track.left + px(1), by, track.right - px(1), by + bh);
        if hit(&track) { g_active.set("scroll".ws()); grabbed.set(if ptIn(&bar, g_in.get().p) { g_in.get().p.y - by } else { bh / 2 }); }
        if *g_active.get() == "scroll" {
            g_scroll.set(mulDiv(g_in.get().p.y - grabbed.v() - track.top, g_pageHigh.v() - view, max(1, th - bh)));
            g_scroll.set(max(0, min(g_scroll.v(), g_pageHigh.v() - view)));
            g_again.set(g_again.v() | g_in.get().down);
        }
        box_(&bar, 3.0, if *g_active.get() == "scroll" || inside(&track) { g_look.v().dim } else { g_look.v().line });
    }
}
fn settingsFrame() {
    let (pad, mut y) = (px(14), px(kStrip) + px(8));
    let section = g_section.v();
    if section == Section::Home || section == Section::Monitors || section == Section::Behaviour { monitorPicker(if section == Section::Monitors { "Monitor" } else { "Settings for" }, pad, y); }
    else {
        let t = "Every change counts at once.";
        say(t, &rect(pad + px(2), y, px(300), px(32)), g_look.v().dim, 0, 12.0, false, false);
        if section != Section::Apps { undoButtons(pad + widthOf(t, 12.0, false) + px(18), y); }   // rules for apps have no undo
    }
    findBox(&rect(g_clientW.v() - pad - px(230), y, px(230), px(32)));
    y += px(42);
    let wide_ = min(g_clientW.v() - 2 * pad - px(6), px(1160));
    let left = pad + (g_clientW.v() - 2 * pad - px(6) - wide_) / 2;
    let page = rc(left, y, left + wide_, g_clientH.v());
    scrolled(&page, &|from| {
        if !g_find.get().empty() { let rules = defaultsFound(&page, from) + rulesFound(&page, from + defaultsHigh()); return rules + fieldsPage(&page, from + rules, 0); }
        match g_section.v() {
            Section::Home => homePage(&page, from),
            Section::Monitors => monitorsPage(&page, from),
            Section::Apps => appsPage(&page, from),
            Section::Behaviour => behaviourPage(&page, from),
            _ => generalPage(&page, from),
        }
    });
}
fn overlays(real: &Input, area: &RECT) {
    if unsafe { GetTickCount64() } < g_noteUntil.v() {
        let nw = widthOf(&*g_note.get(), 13.0, false) + px(32);
        let q = rect((g_clientW.v() - nw) / 2, if g_section.v() != Section::Designer { g_clientH.v() - px(52) } else if g_d.get().edge == 1 { area.bottom - px(48) } else { area.top + px(14) }, nw, px(34));   // not over the bar
        stop(&q, Role::Alert, &*g_note.get(), "", false);
        box_(&q, 17.0, Color::argb(235, 20, 22, 28));
        say(&*g_note.get(), &q, Color::rgb(255, 255, 255), 1, 13.0, false, false);
    }
    if g_pop.v() != Pop::None {
        g_in.set(real.clone());
        if g_popNew.v() { g_in.get().pressed = false; }
        stopsOver();
        popFrame();
        g_clip.set(rc(0, 0, g_clientW.v(), g_clientH.v()));
    }
    g_popNew.set(false);
    tipFrame();
    stopsEnd();
}

fn previewButton(q: &RECT) {   // on: the bars show the design; off: what they had before
    let on = g_live.v();
    if button(if on { "Stop preview" } else { "Preview" }, q, false, true) { setPreview(!on); g_again.set(true); }
    if on { outline(q, 6.0, g_look.v().accent, 2.0); }
}
// The preview shows the new design, or what the bars had before it. The switch lies on the picture, away from the bar, once there are two.
fn shownDesign() -> Design { if g_before.v() { g_saved.get().of(&g_target.get()).clone() } else { g_d.copy() } }
fn differs() -> bool { !same(&g_d.get(), g_saved.get().of(&g_target.get())) }
fn picture(area: &RECT) {
    if g_before.v() && (!differs() || g_held.get().kind != Kind::None) { g_before.set(false); }
    let (names, edge) = (["Before".ws(), "New design".ws()], g_d.get().edge);
    let w = 2 * (max(widthOf(&names[0], 12.0, false), widthOf(&names[1], 12.0, false)) + px(20));
    let q = rect(if edge == 3 { area.left + px(12) } else { area.right - px(12) - w }, if edge == 1 { area.bottom - px(40) } else { area.top + px(12) }, w, px(28));
    let both = differs() && !isEmpty(area);
    let real = g_in.get().clone();
    let quiet = g_quiet.v();
    g_quiet.set(true);
    let away = g_before.v() || (both && ptIn(&q, real.p));
    if away {   // that picture is only to look at, and a click on the switch is not one on the desktop
        let mut i = g_in.get();
        i.p = pt(-1000, -1000);
        i.pressed = false; i.right = false;
    }
    if g_before.v() {
        let now = g_d.get().clone();
        g_d.set(shownDesign());
        preview(area);
        g_d.set(now);
    } else { preview(area); }
    if away { let mut i = g_in.get(); i.p = real.p; i.pressed = real.pressed; i.right = real.right; }
    if !both { g_quiet.set(quiet); return; }
    let paint = g_paint.v();
    if g_only.v() { g_paint.set(g_changed.v()); }
    g_quiet.set(g_only.v());
    if !isEmpty(&g_paint.v()) || g_in.get().pressed {
        let hit = segments(&names, &q, !g_before.v() as i32);
        if hit >= 0 { g_before.set(hit == 0); g_again.set(true); }
    }
    g_paint.set(paint);
    g_quiet.set(quiet);
}

// The design shown belongs to a monitor that is there. With only one there is nothing to choose: its own design, or the shared one.
fn fitTarget() {
    let one = if alone() { g_monitors.get().first().map(|m| m.id.clone()) } else { None };
    let want = match one {
        Some(id) => if g_edit.get().own.contains_key(&id) { id } else { WString::new() },
        None => if g_monitors.get().iter().any(|m| m.id == *g_target.get()) { return } else { WString::new() },
    };
    if want != *g_target.get() { pickMonitor(&want); }
}
pub(super) fn frame() {
    fitTarget();
    g_again.set(false);
    g_spots.get().clear();
    stopsStart();
    marksStart();
    g_alive.get().retain(|a| !drawn(&a.r));   // what is still there comes back below
    let paint = g_paint.v();
    if let Some(g) = gg() { g.SetClipRect(Rect::new(paint.left, paint.top, paint.right - paint.left, paint.bottom - paint.top), CombineModeReplace); }
    g_held.get().zone = -1;
    let look = g_look.v();
    let all = rc(0, 0, g_clientW.v(), g_clientH.v());
    g_clip.set(all);
    box_(&all, 0.0, look.bg);
    let real = g_in.get().clone();
    if g_pop.v() != Pop::None {   // what is under an open pop-up gets no mouse
        let mut i = g_in.get();
        if i.pressed && !g_popNew.v() && !ptIn(&g_popRc.v(), i.p) { g_pop.set(Pop::None); }
        i.p = pt(-1000, -1000);
        i.pressed = false; i.right = false;
        i.wheel = 0;
        i.key = 0;
        if *g_focus.get() == "hex" { i.key = 0; i.chars.clear(); }
    }

    sections();
    if g_section.v() != Section::Designer { g_area.set(RECT::default()); settingsFrame(); overlays(&real, &all); return; }

    // top row
    let (pad, mut y, h) = (px(14), px(kStrip) + px(8), px(32));
    monitorPicker("Design for", pad, y);
    let mut x = g_clientW.v() - pad;
    let (running, changed) = (!barsWindow().0.is_null(), !sameAll(&g_edit.get(), &g_saved.get()));
    let go = if running { "Use on my bars" } else { "Save design" };
    let mut w = widthOf(go, 13.0, true) + px(32);
    if button(go, &rect(x - w, y, w, h), true, changed || g_live.v()) { putDesign(); apply(false); }
    x -= w + px(10);
    if !running {
        let t = "Start RustyBar";
        w = widthOf(t, 13.0, false) + px(26);
        if button(t, &rect(x - w, y, w, h), false, true) {
            g_later.set(Some(Box::new(|| {
                if !sameAll(&g_edit.get(), &g_saved.get()) { apply(true); }
                unsafe { ShellExecuteW(None, PCWSTR::null(), &exePath().h(), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL); }
            })));
        }
    } else {
        w = max(widthOf("Preview", 13.0, false), widthOf("Stop preview", 13.0, false)) + px(26);
        previewButton(&rect(x - w, y, w, h));
    }
    y += h + px(12);

    // the preview and its switches
    let lower = max(max(px(270), g_clientH.v() * 45 / 100), min((kPageCount + 1) * px(24) + px(12), g_clientH.v() - y - px(44) - px(190)));   // room for all names of pages, if the preview can spare it
    let area = rc(pad, y, g_clientW.v() - pad, g_clientH.v() - lower - px(44));
    g_area.set(area);
    g_quiet.set(true);
    picture(&area);
    g_quiet.set(false);
    y = area.bottom + px(8);
    x = pad;
    let mut group = |t: &str, v: &[&str], on: i32, wide_: i32| -> i32 {
        say(t, &rect(x, y, px(90), px(28)), look.dim, 0, 12.0, false, false);
        label(t, "");
        x += widthOf(t, 12.0, false) + px(8);
        let v: Vec<WString> = v.iter().map(|t| t.ws()).collect();
        let hit = segments(&v, &rect(x, y, px(wide_), px(28)), on);
        x += px(wide_) + px(16);
        hit
    };
    let mut hit = group("Windows", &["None", "Few", "Many"], g_crowd.v(), 150);
    if hit >= 0 { g_crowd.set(hit); g_full.set(false); fillDesktop(); }
    hit = group("Behind", &["Mine", "Light", "Dark"], g_wall.v(), 150);
    if hit >= 0 { g_wall.set(hit); }
    hit = group("View", &[if g_d.get().edge < 2 { "Actual size" } else { "Close up" }, "Whole screen"], g_zoom.v(), 180);
    if hit >= 0 { g_zoom.set(hit); }
    let mut flip = |t: &str, v: &G<bool>| -> bool {
        let wide_ = widthOf(t, 12.0, false) + px(48);
        let q = rect(x, y, wide_, px(28));
        say(t, &q, look.dim, 0, 12.0, false, false);
        label(t, "");
        x += wide_ + px(16);
        if toggle(&q, v.v()) { v.set(!v.v()); return true; }
        false
    };
    if flip("Badges and progress", &g_extras) { fillDesktop(); }
    flip("Full screen", &g_full);
    y += px(36);

    // pages
    let (sw, row) = (px(168), min(px(34), (g_clientH.v() - y - px(6)) / (kPageCount + 1)));
    let side = rc(0, y, sw + pad, g_clientH.v());
    box_(&rc(0, y, g_clientW.v(), g_clientH.v()), 0.0, look.side);
    let now = if g_find.get().empty() { g_page.v() } else { -1 };
    findBox(&rect(px(8), side.top + px(6), sw - px(10), min(row - px(2), px(28))));
    let all = together();
    for i in 0..kPageCount {
        let q = rect(px(8), side.top + px(6) + (i + 1) * row, sw - px(2), row - px(2));
        if i == now { box_(&q, 6.0, look.card); }
        else if inside(&q) { box_(&q, 6.0, look.cardHot); }
        if i == now { box_(&rect(q.left, (q.top + q.bottom) / 2 - px(8), px(3), px(16)), 2.0, look.accent); }
        say(kPages[i as usize], &rc(q.left + px(14), q.top, q.right, q.bottom), look.text, 0, if row < px(23) { 12.0 } else { 13.0 }, i == now, false);
        stop(&q, Role::Tab, kPages[i as usize], "", i == now);
        if clicked(&q) && i != now { openPage(i); }
    }
    drop(all);
    let page = rc(side.right + px(4), y + px(10), g_clientW.v() - pad - px(6), g_clientH.v());
    scrolled(&page, &|from| {
        if !g_find.get().empty() { return fieldsPage(&page, from, 0); }
        match g_page.v() {
            0 => designsPage(&page, from),
            1 => layoutPage(&page, from),
            kAppsPage => iconsPage(&page, from),
            kBoxPage => boxesPage(&page, from),
            kOwnPage => ownPage(&page, from),
            kShowPage => showsPage(&page, from),
            kPicturePage => customPage(&page, from),
            _ => fieldsPage(&page, from, 0),
        }
    });

    heldPart();
    overlays(&real, &area);
}

// only: that part of the window; nothing: all of it. The preview can also be drawn alone.
static g_wantAll: G<bool> = G::new(false);
static g_wantPreview: G<bool> = G::new(false);
static g_took: G<[Took; 3]> = G::new([Took::new(); 3]);   // the preview alone, parts of the page, everything
static g_wantPart: G<RECT> = G::new(rc(0, 0, 0, 0));
pub(super) fn show(r: &RECT) {
    let Some(q) = intersect(r, &rc(0, 0, g_clientW.v(), g_clientH.v())) else { return };
    unsafe {
        let screen = GetDC(Some(g_wnd.v()));
        let _ = BitBlt(screen, q.left, q.top, q.right - q.left, q.bottom - q.top, Some(g_dc.v()), q.left, q.top, SRCCOPY);
        ReleaseDC(Some(g_wnd.v()), screen);
    }
}
fn fitPicture() -> bool {
    static w: G<i32> = G::new(0);
    static h: G<i32> = G::new(0);
    static bmp: G<HBITMAP> = G::new(HBITMAP(std::ptr::null_mut()));
    if !g_bits.v().is_null() && w.v() == g_clientW.v() && h.v() == g_clientH.v() { return true; }
    unsafe {
        if g_dc.v().0.is_null() { g_dc.set(CreateCompatibleDC(None)); }
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: g_clientW.v(), biHeight: -g_clientH.v(), biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let now = CreateDIBSection(Some(g_dc.v()), &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap_or_default();
        if now.0.is_null() { return !g_bits.v().is_null(); }
        SelectObject(g_dc.v(), now.into());
        if !bmp.v().0.is_null() { let _ = DeleteObject(bmp.v().into()); }
        bmp.set(now);
        g_bits.set(bits as *mut u32);
    }
    w.set(g_clientW.v());
    h.set(g_clientH.v());
    true
}
pub(super) fn draw(only: Option<&RECT>, preview_: bool) {
    static busy: G<bool> = G::new(false);
    static pageMoved: G<bool> = G::new(false);
    static last: G<f64> = G::new(0.0);
    if busy.v() || g_clientW.v() <= 0 || g_clientH.v() <= 0 || !fitPicture() { return; }
    busy.set(true);
    let all = rc(0, 0, g_clientW.v(), g_clientH.v());
    g_now.set(seconds());
    if !preview_ {
        g_dt.set(if pageMoved.v() { min(0.05, g_now.v() - last.v()) as f32 } else { 1.0 / 120.0f32 });
        last.set(g_now.v());
        g_moving.set(false);
        g_movingRc.set(RECT::default());
    }
    if only.is_none() && !preview_ { g_wantAll.set(false); g_wantPart.set(RECT::default()); }
    {
        let canvas = Bitmap::over(g_clientW.v(), g_clientH.v(), g_clientW.v() * 4, PixelFormat32bppPARGB, g_bits.v());
        let g = Graphics::fromImage(&canvas);
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
        g_g.set(&g);
        if preview_ {
            g_paint.set(all);
            g_clip.set(all);
            g_only.set(true);
            g_quiet.set(true);
            let now = g_d.get().clone();
            picture(&g_area.v());
            g_only.set(false);
            g_quiet.set(false);
            g_paint.set(g_changed.v());
            if g_again.v() || !same(&now, &g_d.get()) { g_wantAll.set(true); }
        } else {
            g_paint.set(only.copied().unwrap_or(all));
            if let Some(o) = only { if intersect(o, &g_area.v()).is_some() { g_paint.set(union(o, &g_area.v())); } }   // the preview is always drawn whole
            let mut before = g_d.get().clone();
            for _ in 0..3 {   // again after a change, so the picture is never one step behind
                frame();
                g_dt.set(0.0);
                let (released, wasDown);
                {
                    let mut i = g_in.get();
                    (released, wasDown) = (i.released, i.down);
                    i.pressed = false; i.released = false; i.right = false;
                    i.wheel = 0; i.key = 0; i.ctrl = false; i.shift = false;
                    i.chars.clear();
                }
                stopsSpent();
                if released { g_active.get().clear(); }
                if !wasDown && g_active.get().empty() { commit(); }
                if !g_again.v() && same(&before, &g_d.get()) { break; }
                before = g_d.get().clone();
                g_paint.set(all);
            }
        }
        g_g.set(std::ptr::null());
    }
    if !preview_ { stopsTell(); }
    if !isEmpty(&g_paint.v()) { show(&g_paint.v()); }
    g_took.get()[if preview_ { 0 } else if only.is_some() { 1 } else { 2 }].add(seconds() - g_now.v());
    busy.set(false);
    if !preview_ {
        pageMoved.set(g_moving.v());
        if g_moving.v() { g_movingRc.set(union(&g_movingRc.v(), &g_wantPart.v())); g_wantPart.set(g_movingRc.v()); }
    }
    let later = g_later.take();
    if let Some(f) = later {
        f();
        g_in.set(Input::new());
        g_wantAll.set(true);
    }
    plan();
}
// Is any of the window to be seen? It need not be the one in use: people look at it beside other windows.
fn seen() -> bool {
    static asked: G<f64> = G::new(-10.0);
    static is: G<bool> = G::new(true);
    let h = g_wnd.v();
    unsafe {
        if GetForegroundWindow() == h || !panelMonitor().0.is_null() { asked.set(-10.0); return true; }
        if seconds() - asked.v() < 0.3 { return is.v(); }
        asked.set(seconds());
        is.set(false);
        if IsIconic(h).as_bool() { return false; }
        for n in 0..48 {   // points all over it: which window is on top there?
            let mut p = pt(g_clientW.v() * (2 * (n % 8) + 1) / 16, g_clientH.v() * (2 * (n / 8) + 1) / 12);
            let _ = ClientToScreen(h, &mut p);
            if WindowFromPoint(p) == h { is.set(true); break; }
        }
    }
    is.v()
}
// When the next picture is needed
static g_follows: G<bool> = G::new(false);
fn plan() {
    if g_wantAll.v() || !isEmpty(&g_wantPart.v()) || g_barMoves.v() || g_follows.v() { frameNext(0.0); return; }
    // What moves all the time needs fewer pictures, and none while nobody can see the window.
    if !seen() { return; }
    let (mut pause, now) = (1e9f64, seconds());
    let d = shownDesign();
    if g_section.v() == Section::Designer && movesBehind(&d) { pause = g_showed.v() + showPause(&d, g_bar.get().stirred()) - 0.002 - now; }
    if g_alive.get().iter().any(|a| a.pop == (g_pop.v() != Pop::None)) && g_held.get().kind == Kind::None { pause = min(pause, g_aliveAt.v() + kAlivePause - now); }
    if pause < 1e8 { frameNext(max(0.0, pause)); }
}
fn tick(preview_: bool) {   // time for another picture
    if unsafe { IsIconic(g_wnd.v()) }.as_bool() { return; }
    if g_wantAll.v() { draw(None, false); return; }
    if !isEmpty(&g_wantPart.v()) {
        let r = g_wantPart.v();
        g_wantPart.set(RECT::default());
        draw(Some(&r), false);
        if g_wantAll.v() || intersect(&r, &g_area.v()).is_some() { return; }
    }
    let seen = seen();
    g_follows.set(seen && playAlive());
    if g_section.v() != Section::Designer { g_barMoves.set(false); plan(); return; }
    let d = shownDesign();
    if !preview_ && !g_barMoves.v() && !(movesBehind(&d) && seen && seconds() >= g_showed.v() + showPause(&d, g_bar.get().stirred()) - 0.003) { plan(); return; }
    let over = unsafe { GetTickCount64() } < g_noteUntil.v() || g_pop.v() != Pop::None || g_held.get().kind != Kind::None || tipOver(&g_area.v());   // something lies on the preview
    if over { let area = g_area.v(); draw(Some(&area), false); }
    else { draw(None, true); }
}
fn ask() { unsafe { let _ = InvalidateRect(Some(g_wnd.v()), None, false); } }   // drawn once for however many requests are waiting
pub fn redraw() { g_wantAll.set(true); ask(); }

fn findMonitors() {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, _: LPARAM) -> BOOL {
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if !GetMonitorInfoW(m, &mut mi as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool() { return BOOL(1); }
        let d = WString::upTo0(&mi.szDevice);
        let mut label = monitorLabel(m, false);
        if !label.empty() { CharUpperBuffW(&mut label[0..1]); }
        let one = Monitor { id: stableId(&d), label, h: m, rc: mi.monitorInfo.rcMonitor, dpi: dpiOf(m) };
        g_monitors.get().push(one);
        BOOL(1)
    }
    g_monitors.get().clear();
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(0)); }
}

// Only what the mouse enters or leaves looks different afterwards.
pub fn showNow(r: &RECT, within: &RECT, f: fn()) {   // straight into the window, without drawing the page
    let (clip, paint) = (g_clip.v(), g_paint.v());
    if g_bits.v().is_null() { return; }
    let Some(q) = intersect(r, within) else { return };
    g_clip.set(*within);
    g_paint.set(q);
    f();
    g_clip.set(clip);
    g_paint.set(paint);
    show(&q);
}
fn moveMouse(p: POINT) {
    if g_section.v() == Section::Designer && g_page.v() == kPicturePage && g_find.get().empty() && g_pop.v() == Pop::None && !g_wantAll.v() && drawingOn(p) { return; }
    let was = g_in.get().p;
    g_in.get().p = p;
    if g_in.get().down || g_held.get().kind != Kind::None { redraw(); return; }
    let mut some = false;
    for r in g_spots.get().iter() {
        if ptIn(r, was) != ptIn(r, p) {
            let r = rc(r.left - px(4), r.top - px(4), r.right + px(4), r.bottom + px(4));
            g_wantPart.set(union(&g_wantPart.v(), &r));
            some = true;
        }
    }
    if g_pop.v() == Pop::None && (ptIn(&g_area.v(), was) || ptIn(&g_area.v(), p)) { some = true; g_wantPreview.set(true); }
    if some { ask(); }
}

pub fn changeLanguage(n: i32) {
    if !languageChoose(n) { note("The language could not be saved."); return; }
    showLanguage();
    tellBars();
}
/// More than the designs has changed, by a copy of the settings or by undo
pub fn settingsReplaced() {
    g_cfg.get().load();
    appChoicesLoad();
    rulesLoad();
    g_own.set(savedDesigns());
    languageLoad();
    showLanguage();
    tellBars();
}
fn showLanguage() {
    unsafe { let _ = SetWindowTextW(g_wnd.v(), &tr("RustyBar settings").h()); }
    findMonitors();   // their names
    loadApps();
    fillDesktop();
    redraw();
}

fn slideEnds() {   // the key that moved a slider is up: that was one change
    if !g_sliding.v() { return; }
    g_in.get().released = true;
    draw(None, false);
    g_sliding.set(false);
}
const WM_OPEN: u32 = WM_APP + 20;       // from a second copy: show that section, for that monitor
unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let loword = |v: usize| (v & 0xFFFF) as u16;
    let hiword = |v: usize| (v >> 16 & 0xFFFF) as u16;
    let at = pt(loword(lp.0 as usize) as i16 as i32, hiword(lp.0 as usize) as i16 as i32);   // GET_X_LPARAM, GET_Y_LPARAM
    const ZERO: LRESULT = LRESULT(0);
    static changed: G<u32> = G::new(0);
    if changed.v() == 0 { changed.set(RegisterWindowMessageW(wide!("RustyBar.DesignChanged"))); }
    if msg == changed.v() && msg != 0 { takeChanges(); redraw(); return ZERO; }
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let part = !isEmpty(&g_wantPart.v());
            if !g_bits.v().is_null() && !g_wantAll.v() && !part && !g_wantPreview.v() { let _ = BitBlt(dc, 0, 0, g_clientW.v(), g_clientH.v(), Some(g_dc.v()), 0, 0, SRCCOPY); }   // it was covered
            let _ = EndPaint(h, &ps);
            if g_wantAll.v() || g_bits.v().is_null() { draw(None, false); }
            else if part { let r = g_wantPart.v(); g_wantPart.set(RECT::default()); draw(Some(&r), false); }
            else if g_wantPreview.v() { tick(true); }
            g_wantPreview.set(false);
            return ZERO;
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOVE => panelClose(),
        WM_ACTIVATE => if loword(wp.0) as u32 == WA_INACTIVE { panelClose(); } else { g_starts.set(-1); appChoicesLoad(); rulesLoad(); redraw(); },   // the bars' menu can change it too
        WM_SIZE => {
            panelClose();
            g_clientW.set(loword(lp.0 as usize) as i32);
            g_clientH.set(hiword(lp.0 as usize) as i32);
            g_pop.set(Pop::None);
            draw(None, false);
            return ZERO;
        }
        WM_GETMINMAXINFO => {   // no larger than the monitor it is on
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi);
            (*(lp.0 as *mut MINMAXINFO)).ptMinTrackSize = pt(min(px(1000), mi.rcWork.right - mi.rcWork.left), min(px(660), mi.rcWork.bottom - mi.rcWork.top));
            return ZERO;
        }
        WM_DPICHANGED => {
            let Some(r) = pointedAt::<RECT>(lp) else { return ZERO };
            g_dpi.set(loword(wp.0) as u32);
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            return ZERO;
        }
        WM_DISPLAYCHANGE => { findMonitors(); redraw(); return ZERO; }
        WM_SETTINGCHANGE => { if lp.0 != 0 && lstrcmpW(PCWSTR(lp.0 as *const u16), wide!("ImmersiveColorSet")) == 0 || wp.0 == SPI_SETHIGHCONTRAST.0 as usize { loadLook(); redraw(); } return ZERO; }
        WM_OPEN => {
            if lp.0 > 0 && lp.0 <= g_monitors.get().len() as isize {
                let id = g_monitors.get()[lp.0 as usize - 1].id.clone();
                if g_edit.get().own.contains_key(&id) { pickMonitor(&id); }
            }
            if wp.0 <= Section::General as usize { openSection(kSections[wp.0].0); }   // kSections has the order of Section
            redraw();
            return ZERO;
        }
        WM_FRAME => { framesStart(); tick(false); softFrame(); return ZERO; }
        WM_TIMER => {
            if wp.0 == 2 { let _ = KillTimer(Some(h), 2); draw(None, false); return ZERO; }
            static turn: G<i32> = G::new(0);   // the clock of the preview; now and then also whether the bars are running
            turn.set(turn.v().wrapping_add(1));
            if turn.v() % 4 == 0 { catchUp(); draw(None, false); } else { tick(true); }
            return ZERO;
        }
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
            moveMouse(at);
            return ZERO;
        }
        WM_MOUSELEAVE => { if !g_in.get().down { moveMouse(pt(-1000, -1000)); } return ZERO; }
        WM_LBUTTONDOWN => {
            SetCapture(h);
            byMouse();
            { let mut i = g_in.get(); i.p = at; i.pressed = true; i.down = true; i.shift = wp.0 & 4 != 0; } // MK_SHIFT
            draw(None, false);
            return ZERO;
        }
        WM_LBUTTONUP => {
            if !g_in.get().down { return ZERO; }
            { let mut i = g_in.get(); i.p = at; i.down = false; i.released = true; }
            let _ = ReleaseCapture();
            draw(None, false);
            return ZERO;
        }
        WM_RBUTTONUP => { g_in.get().p = at; g_in.get().right = true; draw(None, false); return ZERO; }
        WM_CAPTURECHANGED => { if g_in.get().down { g_in.get().down = false; g_in.get().released = true; draw(None, false); } return ZERO; }
        WM_MOUSEWHEEL => { g_in.get().wheel += hiword(wp.0) as i16 as i32; draw(None, false); return ZERO; }
        WM_CHAR => {
            if wp.0 < 32 || stopLetter(wp.0 as u16) { return ZERO; }
            g_in.get().chars.push(wp.0 as u16);
            redraw();
            return ZERO;
        }
        WM_KEYDOWN => {
            let key = |c: char| wp.0 == c as usize;
            let down = |k: VIRTUAL_KEY| GetKeyState(k.0 as i32) as u16 & 0x8000 != 0;
            let shift = down(VK_SHIFT);
            g_in.get().shift = shift;
            if down(VK_CONTROL) && !down(VK_MENU) {   // both together are AltGr, which writes letters
                let text = !g_focus.get().empty();
                if key('Z') && !text { step(&g_undo, &g_redo); }
                if key('Y') && !text { step(&g_redo, &g_undo); }
                if key('F') { let had = g_find.copy(); typeIn("find", &had, true); }
                if key('S') { putDesign(); apply(false); }
                if text && (key('C') || key('X')) {
                    let t = selectedText(false);
                    if !t.empty() && putOnClipboard(&t) && key('X') { selectedText(true); }
                }
                if key('V') && text && OpenClipboard(Some(h)).is_ok() {
                    if let Some(s) = clipboardText() { g_in.get().chars += s.substrn(0, 200); }
                    let _ = CloseClipboard();
                }
                if wp.0 == VK_TAB.0 as usize && g_pop.v() == Pop::None { nextSection(shift); }
                g_in.get().ctrl = true;
                g_in.get().key = wp.0 as i32;
                draw(None, false);
                return ZERO;
            }
            if wp.0 == VK_ESCAPE.0 as usize && g_pop.v() != Pop::None && *g_focus.get() != "hex" { g_pop.set(Pop::None); }
            else if stopKey(VIRTUAL_KEY(wp.0 as u16), shift) { return ZERO; }
            else { g_in.get().key = wp.0 as i32; }
            draw(None, false);
            return ZERO;
        }
        WM_KEYUP => { slideEnds(); return ZERO; }
        WM_KILLFOCUS => slideEnds(),
        WM_GETOBJECT => if let Some(a) = answer(h, wp, lp) { return a; },
        WM_SYSCOLORCHANGE => { loadLook(); redraw(); }
        WM_CLOSE => {
            putDesign();
            if !sameAll(&g_edit.get(), &g_saved.get()) {
                let r = MessageBoxW(Some(h), &tr(if g_live.v() { "Your bars only show a preview of this design. Use it on them from now on?\n\nNo: the previous design comes back." } else { "Keep the changes to your bars?" }).h(), &APP_TITLE.ws().h(), MB_YESNOCANCEL | MB_ICONQUESTION);
                if r == IDCANCEL { return ZERO; }
                if r == IDYES { apply(true); if !sameAll(&g_edit.get(), &g_saved.get()) { return ZERO; } }   // it could not be saved
            }
            if g_live.v() { g_live.set(false); endPreview(); tellBars(); }
            let _ = DestroyWindow(h);
            return ZERO;
        }
        WM_DESTROY => {
            let t = *g_took.get();
            logf!("designer pictures: {} of the preview ({:.1} ms, longest {:.0}), {} of parts ({:.1}, {:.0}), {} of everything ({:.1}, {:.0})", t[0].n, t[0].each(), t[0].most * 1000.0,
                  t[1].n, t[1].each(), t[1].most * 1000.0, t[2].n, t[2].each(), t[2].most * 1000.0);
            {   // the steps of a drawing, and too many old pictures
                let mut needed = picturesOf(&g_saved.get().all);
                for o in g_saved.get().own.values() { needed.extend(picturesOf(o)); }
                for o in savedDesigns() { needed.extend(picturesOf(&o.d)); }
                closePaper(&needed);
                tidyPictures(&needed);
            }
            PostQuitMessage(0);
            return ZERO;
        }
        WM_DROPFILES => {   // one picture, for the background
            let mut f = [0u16; 1024];
            let drop = HDROP(wp.0 as *mut _);
            DragQueryFileW(drop, 0, Some(&mut f));
            DragFinish(drop);
            if f[0] != 0 { bringPicture(&WString::upTo0(&f), txt!(image)); openDesignerPage("Own pictures"); redraw(); }
            return ZERO;
        }
        _ => {}
    }
    DefWindowProcW(h, msg, wp, lp)
}

pub fn runDesigner(inst: HINSTANCE, monitor: &WString, settings: bool) -> i32 {
    let section = if settings { Section::Home } else { Section::Designer };
    unsafe {
        let open = FindWindowW(wide!("RustyBar.Designer"), PCWSTR::null()).unwrap_or_default();
        if !open.0.is_null() {   // one is enough
            let mut at = 0;
            findMonitors();
            for (i, m) in g_monitors.get().iter().enumerate() { if m.id == *monitor { at = i as isize + 1; } }
            let _ = PostMessageW(Some(open), WM_OPEN, WPARAM(section as usize), LPARAM(at));
            let _ = ShowWindow(open, if IsIconic(open).as_bool() { SW_RESTORE } else { SW_SHOW });
            let _ = SetForegroundWindow(open);
            return 0;
        }
        g_section.set(section);
        super::g_inst.set(inst);
        let _ = OleInitialize(None);
        gdip::startup();
        g_cfg.get().load();
        endPreview();   // of a window that ended without cleaning up
        g_unread.set(!g_designs.get().load());
        rulesLoad();
        g_pretendSound.set(true);
        g_theme.set(themeOf(&g_designs.get().all));
        g_done.set(g_designs.get().clone());
        g_edit.set(g_designs.get().clone());
        g_saved.set(g_designs.get().clone());
        findMonitors();
        if g_edit.get().own.contains_key(monitor) { g_target.set(monitor.clone()); }
        take();
        g_own.set(savedDesigns());
        appChoicesLoad();
        loadApps();
        fillDesktop();
        if barsWindow().0.is_null() { oldPicturesBring(); } // otherwise the bars have done it

        let class = wide!("RustyBar.Designer");
        let mut wc = WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, ..Default::default() };
        wc.lpfnWndProc = Some(proc);
        wc.hInstance = inst;
        wc.hCursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        wc.hIcon = LoadIconW(Some(inst), PCWSTR(1 as *const u16)).unwrap_or_default();
        wc.lpszClassName = class;
        RegisterClassExW(&wc);
        // On the monitor whose bar was used, at most as large as fits.
        let mut m = HMONITOR::default();
        for o in g_monitors.get().iter() { if o.id == *monitor { m = o.h; } }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        if m.0.is_null() { m = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY); }
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut mi);
        g_dpi.set(dpiOf(m));
        let (W, H) = (min(mi.rcWork.right - mi.rcWork.left - px(20), px(1280)), min(mi.rcWork.bottom - mi.rcWork.top - px(20), px(860)));
        g_wnd.set(CreateWindowExW(WINDOW_EX_STYLE(0), class, &tr("RustyBar settings").h(), WS_OVERLAPPEDWINDOW, (mi.rcWork.left + mi.rcWork.right - W) / 2,
                                  (mi.rcWork.top + mi.rcWork.bottom - H) / 2, W, H, None, None, Some(inst), None).unwrap_or_default());
        if g_wnd.v().0.is_null() { return 1; }
        DragAcceptFiles(g_wnd.v(), true);
        loadLook();
        framesTell(g_wnd.v());
        SetTimer(Some(g_wnd.v()), 1, 500, None);
        if keptAnyBusy() { notSaved(""); }
        else if keptAnyBroken() { note("A file with your settings was damaged. The version before your last change is in use."); }
        let _ = ShowWindow(g_wnd.v(), SW_SHOWNORMAL);
        let _ = SetForegroundWindow(g_wnd.v());
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    0
}
