//! Port of src/custom.cpp
use crate::ui_h::*;
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::CF_BITMAP;
use windows::Win32::UI::Controls::Dialogs::{ChooseColorW, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_ESCAPE, VK_SHIFT};

pub fn pictureFields() -> Vec<Txt> {
    let mut v = Vec::new();
    for f in designFields() { if f.type_ == FieldType::Picture { v.extend(f.str); } }
    v
}
pub fn picturesOf(d: &Design) -> Vec<WString> {
    let mut v: Vec<WString> = Vec::new();
    for p in pictureFields() { if isKept(d.txt(p)) && !v.contains(d.txt(p)) { v.push(d.txt(p).clone()); } }
    v
}

// ---- bringing in a file -----------------------------------------------------------------
// In the background, because a long animation takes a while. The answer comes back as a message.
struct Brought {
    to: Option<Txt>,
    name: WString, problem: WString,
    package: Option<Box<dyn FnOnce(Option<Package>)>>, // for a file with designs
    is: Option<Package>, // that file, when it could be read
}
static g_brought: Parcels<Brought> = Parcels::new();
static g_bringing: G<bool> = G::new(false);
static g_paper: G<Paper> = G::new(Paper::new());
static g_ink: G<Ink> = G::new(Ink::new());
unsafe extern "system" fn broughtProc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg != WM_APP { return DefWindowProcW(h, msg, wp, lp); }
    let Some(mut b) = g_brought.take(wp) else { return LRESULT(0) };
    g_bringing.set(false);
    if let Some(package) = b.package.take() { package(b.is.take()); }
    else if b.name.empty() { note(&b.problem); }
    else if let Some(to) = b.to {
        *g_d.get().txtMut(to) = b.name.clone();
        if to == txt!(startImage) { g_d.get().startStyle = 5; }
        let p = openPicture(&b.name);
        note(match &p { Some(p) if p.frames() > 1 => trCount(p.frames(), "An animation with %1 picture.|An animation with %1 pictures."), _ => w("Here it is.") });
        commit();
    } else if let Some(p) = openPicture(&b.name) { // a stamp
        let f = min(1.0f64, 256.0 / max(p.w, p.h) as f64);
        let mut l = PictureLayer::new();
        let (w, h) = (max(1, (p.w as f64 * f) as i32), max(1, (p.h as f64 * f) as i32));
        if let Some(px) = l.paint(&b.name, &Lay { fit: 4, at: 50, ..Lay::default() }, w, h, 96, false, 0.0) {
            let mut paper = g_paper.get();
            paper.stamp = px[..w as usize * h as usize].to_vec();
            paper.stampW = w;
            paper.stampH = h;
        }
    }
    redraw();
    LRESULT(0)
}
/// the window that gets the answer; None while something else is on its way
fn bringing() -> Option<HWND> {
    if g_bringing.v() { note("Still busy with the last file."); return None; }
    static wnd: G<HWND> = G::new(HWND(std::ptr::null_mut()));
    if wnd.v().is_invalid() {
        unsafe {
            let inst = HINSTANCE(GetModuleHandleW(None).unwrap_or_default().0);
            let class = windows::core::w!("RustyBar.Brought");
            let wc = WNDCLASSW { lpfnWndProc: Some(broughtProc), hInstance: inst, lpszClassName: class, ..Default::default() };
            RegisterClassW(&wc);
            wnd.set(CreateWindowExW(WINDOW_EX_STYLE(0), class, windows::core::w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(inst), None).unwrap_or_default());
        }
    }
    g_bringing.set(!wnd.v().is_invalid());
    if g_bringing.v() { Some(wnd.v()) } else { None }
}
/// From the other thread to broughtProc
fn sendBrought(wnd: HWND, b: Brought) {
    let _ = g_brought.post(wnd, WM_APP, b);
}
/// a file with designs and their pictures
pub fn bringPackage(file: &WString, then: Box<dyn FnOnce(Option<Package>)>) {
    let Some(wnd) = bringing() else { return };
    let (file, then, wnd) = (file.clone(), Sent(then), Sent(wnd));
    std::thread::spawn(move || {
        let mut b = Brought { to: None, name: WString::new(), problem: WString::new(), package: Some(then.take()), is: None };
        b.is = openPackage(&file);
        sendBrought(wnd.take(), b);
    });
}
pub fn bringPicture(file: &WString, to: Txt) { bringTo(file, Some(to)) }
/// bringPicture; to: None where C++ has null, for a stamp
fn bringTo(file: &WString, to: Option<Txt>) {
    let Some(wnd) = bringing() else { return };
    note("Reading the picture\u{2026}");
    let (file, wnd) = (file.clone(), Sent(wnd));
    std::thread::spawn(move || {
        let mut b = Brought { to, name: WString::new(), problem: WString::new(), package: None, is: None };
        b.name = importPicture(&file, &mut b.problem);
        sendBrought(wnd.take(), b);
    });
}
/// Settings from before 0.13 can have the path of a picture. It is brought in once, like any other, and only from a drive of this PC.
/// In the background; the windows of RustyBar are told when something has changed.
pub fn oldPicturesBring() {
    let old = |d: &Design| pictureFields().into_iter().map(|p| d.txt(p).clone()).filter(|t| !t.empty() && !isKept(t)).collect::<Vec<_>>();
    let mut paths: Vec<WString> = vec![];
    let Kept::Text(t) = keptRead("design.txt") else { return };
    let (now, saved) = (Designs::parse(&t), savedDesigns());
    for d in std::iter::once(&now.all).chain(now.own.values()).chain(saved.iter().map(|n| &n.d)) { paths.extend(old(d)); }
    paths.sort();
    paths.dedup();
    if paths.len() != { paths.retain(onDrive); paths.len() } { logf!("a picture that is not on a drive of this PC stays away"); }
    if paths.is_empty() { return; }
    std::thread::spawn(move || {
        let mut names: BTreeMap<WString, WString> = BTreeMap::new();
        for p in paths { let n = importPicture(&p, &mut WString::new()); if !n.empty() { names.insert(p, n); } }
        logf!("pictures from old settings: {} brought in", names.len());
        if names.is_empty() { return; }
        let swap = |d: &mut Design| { let mut any = false; for p in pictureFields() { if let Some(n) = names.get(d.txt(p)) { *d.txtMut(p) = n.clone(); any = true; } } any };
        for mut n in savedDesigns() { if swap(&mut n.d) { saveDesign(&n.name, &n.d); } }
        let Kept::Text(t) = keptRead("design.txt") else { return }; // again: that took a while
        let mut now = Designs::parse(&t);
        let mut any = swap(&mut now.all);
        for d in now.own.values_mut() { any |= swap(d); }
        if !any || !now.save() { return; }
        tellBars();
        let open = designerWindow();
        if !open.0.is_null() { unsafe { let _ = PostMessageW(Some(open), RegisterWindowMessageW(windows::core::w!("RustyBar.DesignChanged")), WPARAM(0), LPARAM(0)); } }
    });
}
/// asks for a file and brings it in
pub fn choosePicture(to: Txt) { chooseTo(Some(to)) }
/// choosePicture; to: None where C++ has null, for a stamp
fn chooseTo(to: Option<Txt>) {
    g_later.set(Some(Box::new(move || {
        let mut p = WString::new();
        if pickFile(g_wnd.v(), false, kPictures, "", &mut p) { bringTo(&p, to); }
    })));
}

fn pastePicture() {
    unsafe {
        if OpenClipboard(Some(g_wnd.v())).is_err() { return; }
        let mut name = WString::new();
        let mut any = false;
        if let Ok(m) = GetClipboardData(CF_BITMAP.0 as u32) { // Windows has read it already, so there is nothing left to be careful about
            let b = Bitmap::fromHBITMAP(HBITMAP(m.0));
            let (mut w, mut h) = (b.GetWidth(), b.GetHeight());
            any = b.GetLastStatus() == Ok_ && w > 0 && h > 0;
            let f = if any { min(1.0f64, 2560.0 / max(w, h) as f64) } else { 1.0 };
            w = max(1, (w as f64 * f) as i32);
            h = max(1, (h as f64 * f) as i32);
            let mut one = vec![Frame { px: vec![0; if any { w as usize * h as usize } else { 0 }], delay: 100 }];
            if any {
                {
                    let to = Bitmap::over(w, h, w * 4, PixelFormat32bppPARGB, one[0].px.as_mut_ptr());
                    let g = Graphics::fromImage(&to);
                    g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
                    g.DrawImage(&b, 0, 0, w, h);
                }
                name = keepPicture(&crate::base::w("Pasted"), w, h, &one);
            }
        }
        let _ = CloseClipboard();
        if !name.empty() { g_d.get().image = name; }
        else { note(if any { "The picture could not be saved." } else { "There is no picture on the clipboard." }); }
    }
}

/// Color(255, r, g, b) of 0xrrggbb
fn solid(c: u32) -> Color { Color(0xFF000000 | c & 0xFFFFFF) }

// Stamps that are always there, in the colour that is chosen
fn readyStamp(which: i32) {
    const z: i32 = 160;
    let mut px = vec![0u32; z as usize * z as usize];
    let colour = g_ink.get().colour;
    {
        let b = Bitmap::over(z, z, z * 4, PixelFormat32bppPARGB, px.as_mut_ptr());
        let g = Graphics::fromImage(&b);
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        let c = solid(colour);
        let fill = SolidBrush::new(c);
        let (m, pi) = (z as f32 / 2.0f32, 3.14159265f32);
        if which == 0 { // star
            let mut p = [PointF::default(); 10];
            for i in 0..10 {
                let (r, a) = (if i & 1 != 0 { 31.0f32 } else { 76.0f32 }, -pi / 2.0 + i as f32 * pi / 5.0);
                p[i as usize] = PointF::new(m + r * a.cos(), m + 5.0 + r * a.sin());
            }
            g.FillPolygon(&fill, &p);
        } else if which == 1 { // heart
            let p = GraphicsPath::new();
            p.AddBezier(80.0, 146.0, 10.0, 96.0, 0.0, 62.0, 16.0, 34.0);
            p.AddBezier(16.0, 34.0, 32.0, 8.0, 68.0, 12.0, 80.0, 42.0);
            p.AddBezier(80.0, 42.0, 92.0, 12.0, 128.0, 8.0, 144.0, 34.0);
            p.AddBezier(144.0, 34.0, 160.0, 62.0, 150.0, 96.0, 80.0, 146.0);
            g.FillPath(&fill, &p);
        } else if which == 2 { // snowflake
            let pen = Pen::new(c, 9);
            pen.SetLineCap(LineCapRound, LineCapRound, DashCapRound);
            for i in 0..6 {
                let a = i as f32 * pi / 3.0 + pi / 6.0;
                let at = |r: f32, turn: f32| PointF::new(m + r * (a + turn).cos(), m + r * (a + turn).sin());
                g.DrawLineP(&pen, PointF::new(m, m), at(70.0, 0.0));
                for s in [-1.0f32, 1.0f32] { g.DrawLineP(&pen, at(40.0, 0.0), at(62.0, s * 0.36f32)); }
            }
        } else if which == 4 { // moon
            let p = GraphicsPath::new();
            p.AddArc(14.0, 14.0, 132.0, 132.0, 50.0, 260.0);
            p.AddArc(52.0, 10.0, 104.0, 104.0, 293.0, -230.0);
            p.CloseFigure();
            g.FillPath(&fill, &p);
        } else if which == 5 { // lightning
            let p = [(94, 6), (34, 90), (74, 90), (58, 154), (126, 62), (84, 62)].map(|(x, y)| PointF::new(x, y));
            g.FillPolygon(&fill, &p);
        } else if which == 6 { // flower
            for i in 0..6 { let a = i as f32 * pi / 3.0; g.FillEllipse(&fill, m + 44.0 * a.cos() - 27.0, m + 44.0 * a.sin() - 27.0, 54.0, 54.0); }
            let heart = SolidBrush::new(if colour == 0xFFC400 { Color::argb(255, 139, 90, 43) } else { Color::argb(255, 255, 196, 0) });
            g.FillEllipse(&heart, m - 24.0, m - 24.0, 48.0, 48.0);
        } else if which == 7 { // paw
            g.FillEllipse(&fill, 42, 76, 76, 66);
            const toes: [[f32; 2]; 4] = [[10.0, 60.0], [38.0, 18.0], [84.0, 18.0], [114.0, 60.0]];
            for t in &toes { g.FillEllipse(&fill, t[0], t[1], 36.0, 46.0); }
        } else if which == 8 { // note
            g.FillEllipse(&fill, 14, 108, 50, 38);
            g.FillEllipse(&fill, 92, 94, 50, 38);
            let p = [(52, 30), (142, 12), (142, 116), (130, 116), (130, 44), (64, 57), (64, 128), (52, 128)].map(|(x, y)| PointF::new(x, y));
            g.FillPolygon(&fill, &p);
        } else if which == 9 { // cloud
            g.FillEllipse(&fill, 8, 68, 62, 62);
            g.FillEllipse(&fill, 38, 32, 78, 78);
            g.FillEllipse(&fill, 92, 62, 62, 68);
            g.FillRectangle(&fill, 38, 84, 86, 46);
        } else { // tree
            let trunk = SolidBrush::new(Color::argb(255, 122, 78, 42));
            g.FillRectangle(&trunk, 70, 128, 20, 26);
            for i in 0..3 {
                let (w, y) = (34.0f32 + (i * 17) as f32, 6.0f32 + (i * 34) as f32);
                let p = [PointF::new(m, y), PointF::new(m - w, y + 58.0), PointF::new(m + w, y + 58.0)];
                g.FillPolygon(&fill, &p);
            }
        }
    }
    let mut paper = g_paper.get();
    paper.stamp = px;
    paper.stampW = z;
    paper.stampH = z;
}

fn textStamp(text: &WString, bold: bool) {
    g_paper.get().stamp.clear();
    g_paper.get().stampW = 0;
    g_paper.get().stampH = 0;
    if text.empty() { return; }
    const h: i32 = 120;
    let font = g_d.get().font.clone();
    let w = max(8, min(6000, measure(text, &font, 88.0, bold).Width.ceil() as i32 + 24));
    let mut px = vec![0u32; w as usize * h as usize];
    {
        let b = Bitmap::over(w, h, w * 4, PixelFormat32bppPARGB, px.as_mut_ptr());
        let g = Graphics::fromImage(&b);
        g.SetTextRenderingHint(TextRenderingHintAntiAlias);
        drawText(&g, text, &rc(0, 0, w, h), &font, 88.0, bold, solid(g_ink.get().colour), 1, false);
    }
    let mut paper = g_paper.get();
    paper.stamp = px;
    paper.stampW = w;
    paper.stampH = h;
}

// ---- the paper -----------------------------------------------------------------------------
static g_paperIs: G<WString> = G::new(WString::new()); // the drawing it holds
static g_underIs: G<WString> = G::new(WString::new()); // what lies under it
static g_under: G<Vec<u32>> = G::new(Vec::new()); // the bar without the drawing, its buttons pale
static g_ghosts: G<bool> = G::new(true);
static g_onion: G<bool> = G::new(true);
static g_zoomed: G<i32> = G::new(2);
static g_from: G<f32> = G::new(0.0); // the first pixel along the bar that shows
static g_sheet: G<RECT> = G::new(rc(0, 0, 0, 0)); // where the paper is in the window
static g_sheetClip: G<RECT> = G::new(rc(0, 0, 0, 0));
static g_view: G<Vec<u32>> = G::new(Vec::new());
fn lying() -> bool { g_paper.get().w >= g_paper.get().h } // a bar at the side is drawn lying down
fn along() -> i32 { if lying() { g_paper.get().w } else { g_paper.get().h } }
fn across() -> i32 { if lying() { g_paper.get().h } else { g_paper.get().w } }

static g_made: G<BTreeSet<WString>> = G::new(BTreeSet::new()); // drawings of this session
static g_steps: G<BTreeSet<WString>> = G::new(BTreeSet::new()); // those that were only steps on the way to another
/// deletes the steps on the way to a drawing
pub fn closePaper(needed: &[WString]) {
    for n in g_steps.get().iter() { if !needed.contains(n) { deletePicture(n); } }
}
/// One layer more over g_under
fn addUnder(px: &mut Vec<u32>, W: i32, H: i32, f: impl FnOnce(&Graphics), percent: i32) {
    px.fill(0);
    {
        let b = Bitmap::over(W, H, W * 4, PixelFormat32bppPARGB, px.as_mut_ptr());
        let g = Graphics::fromImage(&b);
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
        g.SetPixelOffsetMode(PixelOffsetModeHalf);
        f(&g);
    }
    fadePixels(px, percent);
    let under = g_under.get().as_mut_ptr();
    unsafe { blendOver(under, under, px.as_ptr(), W * H); }
}
fn preparePaper() {
    let mut d = g_d.get().clone();
    d.drawing.clear();
    let mut dpi = 96u32;
    let mut m = rc(0, 0, 1920, 1080);
    for (i, o) in g_monitors.get().iter().enumerate() { if i == 0 || o.id == *g_target.get() { m = o.rc; dpi = o.dpi; } }
    let is = designText(&d) + ws!("{} {} {}", dpi, m.right - m.left, m.bottom - m.top) + (if g_ghosts.v() { "g" } else { "" });
    if is != *g_underIs.get() {
        g_underIs.set(is);
        let mut v = BarView::default();
        v.d = d.clone();
        v.theme = themeOf(&d);
        v.dpi = dpi;
        let s = fakeScene(&d);
        let side = d.edge >= 2;
        let (thick, room) = (max(4, v.px(d.height)), min(3840, if side { m.bottom - m.top } else { m.right - m.left }));
        v.size = sz(if side { thick } else { room }, if side { room } else { thick });
        layoutBar(&mut v, &s, room);
        v.space = max(1, if side { v.size.cy } else { v.size.cx });
        let (W, H) = (v.size.cx, v.size.cy);
        g_under.set((0..W * H).map(|i| if (i % W / 6 + i / W / 6) & 1 != 0 { 0xFF6E7078 } else { 0xFF84868E }).collect()); // shows where the bar is see-through
        let mut px = vec![0u32; W as usize * H as usize];
        addUnder(&mut px, W, H, |g| drawBack(g, &v, v.size, true), 100);
        if g_ghosts.v() {
            settleBar(&mut v, &s);
            restBar(&mut v);
            for i in 0..v.acts.len() {
                let (mut lo, mut hi) = (v.acts[i].lo, v.acts[i].hi);
                let drawn_ = pictureOf(&v, &v.acts[i], i as i32, &mut lo, &mut hi);
                let a = &mut v.acts[i];
                a.lo = lo;
                a.hi = hi;
                a.drawn = drawn_;
            }
            let space = v.space;
            addUnder(&mut px, W, H, |g| drawItems(g, &mut v, &s, 0, space), 40);
        }
        if W != g_paper.get().w || H != g_paper.get().h {
            g_paper.get().load(&g_d.get().drawing, W, H);
            g_paperIs.set(g_d.get().drawing.clone());
        }
    }
    if *g_paperIs.get() != g_d.get().drawing && !g_paper.get().busy() { // undone, or another design
        let at = g_paper.get().at;
        let drawing = g_d.get().drawing.clone();
        if g_made.get().contains(&g_paperIs.get()) && g_made.get().contains(&drawing) { g_steps.get().insert(g_paperIs.get().clone()); g_steps.get().remove(&drawing); }
        let mut paper = g_paper.get();
        let (w, h, every) = (paper.w, paper.h, paper.every);
        paper.load(&drawing, w, h);
        if g_made.get().contains(&drawing) { paper.every = every; }
        paper.at = min(at, paper.frames.len() as i32 - 1);
        g_paperIs.set(drawing);
    }
}
fn keepPaper() {
    let name = g_paper.get().keep();
    if name.empty() && !g_paper.get().empty() { note("The drawing could not be saved."); return; }
    if !name.empty() {
        if g_made.get().contains(&g_paperIs.get()) && *g_paperIs.get() != name { g_steps.get().insert(g_paperIs.get().clone()); }
        g_made.get().insert(name.clone());
        g_steps.get().remove(&name);
    }
    g_paperIs.set(name.clone());
    g_d.get().drawing = name;
}
fn onPaper(p: POINT) -> Point2 {
    let (sheet, zoomed) = (g_sheet.v(), g_zoomed.v());
    let (a, b) = ((p.x - sheet.left) as f32 / zoomed as f32 + g_from.v(), (p.y - sheet.top) as f32 / zoomed as f32);
    if lying() { Point2 { x: a, y: b } } else { Point2 { x: b, y: a } }
}
fn showPaper() { // into the picture of the window
    let sheet = g_sheet.v();
    let (W, H) = (sheet.right - sheet.left, sheet.bottom - sheet.top);
    let paper = g_paper.get();
    if W <= 0 || H <= 0 || g_under.get().len() != paper.frames[paper.at as usize].px.len() { return; }
    let mut view = g_view.get();
    view.resize(W as usize * H as usize, 0);
    static g_one: G<Vec<u32>> = G::new(Vec::new());
    static g_line: G<Vec<u32>> = G::new(Vec::new());
    static g_before: G<Vec<u32>> = G::new(Vec::new());
    let (mut one, mut line, mut before) = (g_one.get(), g_line.get(), g_before.get());
    let (zoomed, from_, lies, long, thick, pw) = (g_zoomed.v(), g_from.v(), lying(), along(), across(), paper.w as usize);
    let n = min(long, W / zoomed + 2);
    let first = from_ as i32;
    let start = ((from_ - first as f32) * zoomed as f32) as i32;
    for v in [&mut *one, &mut *line, &mut *before] { v.clear(); v.resize(n as usize + 1, 0); }
    let top = &paper.frames[paper.at as usize].px;
    let old = if g_onion.v() && paper.at > 0 { Some(&paper.frames[paper.at as usize - 1].px) } else { None };
    let w = W as usize;
    for y in 0..H {
        let row = y as usize * w;
        if y % zoomed != 0 { view.copy_within(row - w..row, row); continue; }
        let b = min(thick - 1, y / zoomed) as usize;
        let take = |from: &[u32], v: &mut [u32]| {
            for i in 0..n { let a = min(long - 1, first + i) as usize; v[i as usize] = if lies { from[b * pw + a] } else { from[a * pw + b] }; }
        };
        take(&g_under.get(), &mut one);
        let onep = one.as_mut_ptr();
        if let Some(old) = old { take(old, &mut before); fadePixels(&mut before, 25); unsafe { blendOver(onep, onep, before.as_ptr(), n); } }
        take(top, &mut line);
        unsafe { blendOver(onep, onep, line.as_ptr(), n); }
        for (x, to) in view[row..row + w].iter_mut().enumerate() { *to = one[min(n - 1, (x as i32 + start) / zoomed) as usize]; }
    }
    let (p, ink) = (g_in.get().p, *g_ink.get());
    if ptIn(&sheet, p) && ink.tool != Tool::Fill { // how large the tool is
        let (r, cx, cy) = (max(1.5f32, ink.size * zoomed as f32 / 2.0), (p.x - sheet.left) as f32, (p.y - sheet.top) as f32);
        for y in max(0, (cy - r - 2.0) as i32)..min(H, (cy + r + 3.0) as i32) {
            for x in max(0, (cx - r - 2.0) as i32)..min(W, (cx + r + 3.0) as i32) {
                let d = ((x as f32 - cx).hypot(y as f32 - cy) - r).abs();
                if d < 0.8f32 { view[y as usize * w + x as usize] = if (x + y) & 2 != 0 { 0xFFFFFFFF } else { 0xFF000000 }; }
            }
        }
    }
    putPixels(&sheet, view.as_ptr(), W, false);
}
/// the mouse moved; true: that is dealt with
pub fn drawingOn(p: POINT) -> bool {
    let (sheet, clip) = (g_sheet.v(), g_sheetClip.v());
    let (draws, here) = (*g_active.get() == "paper" && g_paper.get().busy(), ptIn(&sheet, p) && ptIn(&clip, p));
    if !draws && (g_in.get().down || !here || !ptIn(&sheet, g_in.get().p)) { return false; }
    g_in.get().p = p;
    if draws { g_paper.get().move_(onPaper(p), unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0); }
    showNow(&sheet, &clip, showPaper);
    true
}

// ---- all pictures there are ----------------------------------------------------------------
fn thumb(name: &WString, w: i32, h: i32) -> BitmapPtr {
    let p = openPicture(name)?;
    let mut px: Vec<u32> = Vec::new();
    if !isDrawing(name) || !p.rows(0, 0, p.h, &mut px) { return firstFrame(name, max(w, h), 0); }
    let mut in_ = rc(p.w, p.h, 0, 0); // a drawing is long and mostly empty: only the part with something on it
    for y in 0..p.h {
        for x in 0..p.w {
            if px[y as usize * p.w as usize + x as usize] >> 24 > 8 { in_.left = min(in_.left, x); in_.right = max(in_.right, x + 1); in_.top = min(in_.top, y); in_.bottom = max(in_.bottom, y + 1); }
        }
    }
    if in_.right <= in_.left { return None; }
    let (W, H) = (in_.right - in_.left, in_.bottom - in_.top);
    let f = min(1.0f32, min(w as f32 / W as f32, h as f32 / H as f32));
    let b = Bitmap::new(max(1, (W as f32 * f) as i32), max(1, (H as f32 * f) as i32), PixelFormat32bppPARGB);
    {
        let from = Bitmap::over(p.w, p.h, p.w * 4, PixelFormat32bppPARGB, px.as_mut_ptr());
        let g = Graphics::fromImage(&b);
        g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
        g.DrawImagePart(&from, RectF::new(0, 0, b.GetWidth(), b.GetHeight()), in_.left, in_.top, W, H, None);
    }
    Some(Arc::new(b))
}
static g_listed: L<WString> = L::new(|| w("?")); // allPictures: listed
static g_small: G<BTreeMap<WString, BitmapPtr>> = G::new(BTreeMap::new()); // allPictures: small_
fn allPictures(r: &RECT, mut y: i32) -> i32 {
    static all: G<Vec<KeptPicture>> = G::new(Vec::new());
    static more: G<bool> = G::new(false);
    let now = &g_d.get().image + &g_d.get().drawing;
    if *g_listed.get() != now {
        g_listed.set(now);
        let mut v = keptPictures();
        v.retain(|k| !g_steps.get().contains(&k.name));
        all.set(v);
    }
    if all.get().is_empty() { return 0; }
    let look = g_look.v();
    let (top, gap) = (y, px(8));
    let cols = max(2, (r.right - r.left + gap) / px(150));
    let (w, h, n) = ((r.right - r.left - gap * (cols - 1)) / cols, px(78), all.get().len() as i32);
    y += heading(r, y, "Your pictures", "Click one to use it again. A drawing goes over the picture, so both can be on the bar.");
    let show = if more.v() { n } else { min(n, cols * 2) };
    let row = together();
    for i in 0..show {
        let name = all.get()[i as usize].name.clone();
        let q = rect(r.left + i % cols * (w + gap), y + i / cols * (h + gap), w, h);
        if away(&q) { continue; }
        let use_ = if isDrawing(&name) { txt!(drawing) } else { txt!(image) };
        let (on, hot) = (*g_d.get().txt(use_) == name, inside(&q));
        let x = rc(q.right - px(24), q.top + px(4), q.right - px(4), q.top + px(24));
        if drawn(&q) {
            if !g_small.get().contains_key(&name) { let t = thumb(&name, w - px(12), px(48)); g_small.get().insert(name.clone(), t); }
            let t = g_small.get().get(&name).cloned().flatten();
            box_(&q, 8.0, if hot { look.cardHot } else { look.card });
            if let Some(t) = &t {
                let (W, H) = (t.GetWidth() as f32, t.GetHeight() as f32);
                let f = min(1.0f32, min((w - px(12)) as f32 / W, px(48) as f32 / H));
                if let Some(g) = gg() { g.DrawImageF(t, RectF::new(q.left as f32 + (w as f32 - W * f) / 2.0, (q.top + px(5)) as f32 + (px(48) as f32 - H * f) / 2.0, W * f, H * f)); }
            }
            outline(&q, 8.0, if on { look.accent } else { look.line }, if on { 2.0 } else { 1.0 });
            let d = pictureDelay(&name);
            say(tr(pictureTitle(&name)) + (if d != 0 { " \u{25B8}" } else { "" }), &rc(q.left + px(8), q.top + px(55), q.right - px(6), q.bottom - px(3)), look.text, 0, 11.0, false, false);
            if hot { box_(&x, 4.0, if inside(&x) { Color::rgb(196, 43, 28) } else { look.side }); say("\u{00D7}", &x, if inside(&x) { Color::rgb(255, 255, 255) } else { look.text }, 1, 14.0, false, false); }
        }
        let title = tr(pictureTitle(&name));
        label("Your pictures", "");
        stop(&q, Role::Tile, &title, "", on);
        called(tr1("%1: delete", &title));
        if clicked(&x) {
            g_later.set(Some(Box::new(move || {
                let mut used = false;
                let mut check = |d: &Design| for p in picturesOf(d) { used |= p == name; };
                check(&g_edit.get().all);
                for o in g_edit.get().own.values() { check(o); }
                for o in savedDesigns() { check(&o.d); }
                if used { note("A design uses it, so it stays."); return; }
                if unsafe { MessageBoxW(Some(g_wnd.v()), &tr1("Delete \u{201C}%1\u{201D}? The original file is not touched.", tr(pictureTitle(&name))).h(), &HSTRING::from(APP_TITLE), MB_OKCANCEL | MB_ICONQUESTION) } != IDOK { return; }
                deletePicture(&name);
                g_small.get().remove(&name);
                g_listed.set(crate::base::w("?"));
            })));
        } else if clicked(&q) { *g_d.get().txtMut(use_) = if on { WString::new() } else { name }; }
    }
    drop(row);
    label("", "");
    y += (show + cols - 1) / cols * (h + gap);
    if n > cols * 2 {
        let t = if more.v() { tr("Show fewer") } else { tr1("Show all %1", ws!("{}", n)) };
        if button(&t, &rect(r.left, y, widthOf(&t, 13.0, false) + px(28), px(30)), false, true) { more.set(!more.v()); }
        y += px(36);
    }
    y - top + px(4)
}

// ---- the page ----------------------------------------------------------------------------------
fn toolOf(n: i32) -> Tool { [Tool::Pen, Tool::Soft, Tool::Neon, Tool::Spray, Tool::Eraser, Tool::Line, Tool::Box, Tool::Round, Tool::Fill, Tool::Stamp, Tool::Text][n as usize] }
/// The lambda flip of customPage; returns what v is now
fn flip(x: &mut i32, y: i32, line: i32, t: &str, v: bool) -> bool {
    let q = rect(*x, y, widthOf(t, 12.0, false) + px(48), line);
    say(t, &q, g_look.v().text, 0, 12.0, false, false);
    called(t);
    let now = if toggle(&q, v) { !v } else { v };
    *x = q.right + px(14);
    now
}
/// The lambda slide of customPage
fn slide(x: &mut i32, y: i32, line: i32, t: &str, id: &str, v: &mut i32, lo: i32, hi: i32, unit: &str) {
    let w = widthOf(t, 12.0, false) + px(6);
    say(t, &rect(*x, y, w, line), g_look.v().dim, 0, 12.0, false, false);
    let q = rect(*x + w, y, px(120), line);
    called(t);
    stop(&q, Role::Slider, "", ws!("{}{}", *v, unit), false);
    slider(id, &q, v, lo, hi);
    say(ws!("{}{}", *v, unit), &rect(*x + w + px(126), y, px(52), line), g_look.v().text, 0, 12.0, false, false);
    *x += w + px(182);
}
/// The lambda swatch of customPage
fn swatch(x: &mut i32, y: i32, line: i32, d: i32, c: u32, on: bool) -> bool {
    let look = g_look.v();
    let q = rect(*x, y + (line - d) / 2, d, d);
    box_(&q, 13.0, solid(c));
    outline(&q, 13.0, if on { look.accent } else if inside(&q) { look.dim } else { look.line }, if on { 3.0 } else { 1.0 });
    *x += d + px(5);
    stop(&q, Role::Tile, colourName(solid(c)), "", on);
    clicked(&q)
}
pub fn customPage(r: &RECT, mut y: i32) -> i32 {
    let look = g_look.v();
    let (top, wide, gap, line) = (y, r.right - r.left, px(8), px(30));
    let (mut picture, mut drawing): (Vec<&'static Field>, Vec<&'static Field>) = (Vec::new(), Vec::new()); // those of the drawing come below it, so that the paper stays in its place
    for f in fieldsOf("Own pictures") { if !f.key.starts_with("drawing") { picture.push(f); } else { drawing.push(f); } }
    y += heading(r, y, "Your own picture or animation", "A photo, a pattern, a GIF, or a video (its first 20 seconds, without sound). You can also drop a file on this window. RustyBar keeps its own copy.") + px(2);
    let mut bx = r.left;
    let mut press = |t: &str, strong: bool| {
        let q = rect(bx, y, widthOf(t, 13.0, strong) + px(30), px(32));
        bx = q.right + px(8);
        button(t, &q, strong, true)
    };
    if press("Choose a picture or animation\u{2026}", g_d.get().image.empty()) { choosePicture(txt!(image)); }
    if press("Paste a picture", false) { pastePicture(); }
    if !g_d.get().image.empty() {
        if press("Take the colours of the picture", false) { let name = g_d.get().image.clone(); if let Some(p) = firstFrame(&name, 256, 0) { coloursFrom(&p, true); } }
        if press("Remove it", false) { g_d.get().image.clear(); }
    }
    y += px(42);
    if !g_d.get().image.empty() { y += fieldList(r, y, &picture, 0); }
    y += px(6);
    say("Draw on the bar", &rect(r.left + px(2), y, px(240), line), look.text, 0, 15.0, true, false);
    say("Shift keeps it straight. A right click takes the colour under the mouse.", &rect(r.left + px(150), y, wide - px(150), line), look.dim, 0, 12.0, false, false);
    y += line + px(4);
    preparePaper();

    // Tools
    static tools: L<Vec<WString>> = L::new(|| ["Pencil", "Soft brush", "Neon", "Spray", "Eraser", "Line", "Box", "Circle", "Fill", "Stamp", "Text"].iter().map(|t| w(t)).collect());
    label("Tool", "");
    let hit = segments(&tools.get(), &rect(r.left, y, min(wide, px(880)), line), g_ink.get().tool as i32);
    static other: G<f32> = G::new(28.0); // stamps and text have a size of their own
    let prints = |t: Tool| t == Tool::Stamp || t == Tool::Text;
    if hit >= 0 {
        let (mut ink, hit) = (g_ink.get(), toolOf(hit));
        if prints(hit) != prints(ink.tool) { ink.size = other.put(ink.size); }
        if hit != ink.tool && prints(hit) { g_paper.get().stamp.clear(); } // the other one's
        ink.tool = hit;
    }
    y += line + gap;

    // Colours
    const colours: [u32; 13] = [0xFFFFFF, 0x9AA0A6, 0x202124, 0xFF3B30, 0xFF7A1A, 0xFFC400, 0x7ED321, 0x10B981, 0x00D5FF, 0x2F6BFF, 0x7C4DFF, 0xFF4FD8, 0x8B5A2B];
    let (mut x, d) = (r.left, px(26));
    let mut known = false;
    label("Colour", "");
    let all = together();
    for c in colours {
        let on = !g_ink.get().rainbow && c == g_ink.get().colour;
        known |= on;
        if swatch(&mut x, y, line, d, c, on) { let mut ink = g_ink.get(); ink.colour = c; ink.rainbow = false; if ink.tool == Tool::Eraser { ink.tool = Tool::Pen; } }
    }
    if !known && !g_ink.get().rainbow { swatch(&mut x, y, line, d, g_ink.get().colour, true); }
    drop(all);
    if button("Other\u{2026}", &rect(x, y, px(68), line), false, true) { g_later.set(Some(Box::new(|| {
        static own: G<[COLORREF; 16]> = G::new([COLORREF(0); 16]);
        let colour = g_ink.get().colour;
        let mut c = CHOOSECOLORW { lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32, ..Default::default() };
        c.hwndOwner = g_wnd.v();
        let mut mine = own.v();
        c.lpCustColors = mine.as_mut_ptr();
        c.rgbResult = COLORREF((colour >> 16 & 255) | (colour >> 8 & 255) << 8 | (colour & 255) << 16);
        c.Flags = CC_FULLOPEN | CC_RGBINIT;
        let chosen = unsafe { ChooseColorW(&mut c) }.as_bool();
        own.set(mine);
        if chosen { let v = c.rgbResult.0; g_ink.get().colour = (v & 255) << 16 | (v >> 8 & 255) << 8 | (v >> 16 & 255); g_ink.get().rainbow = false; }
    }))); }
    x += px(68) + gap;
    let v = flip(&mut x, y, line, "Rainbow", g_ink.get().rainbow);
    g_ink.get().rainbow = v;
    let v = flip(&mut x, y, line, "Both halves alike", g_ink.get().mirror);
    g_ink.get().mirror = v;
    y += line + gap;

    label("Draw on the bar", "");
    // What only some tools have. The line is always there, so that the paper stays in its place.
    x = r.left;
    let tool = g_ink.get().tool;
    if tool == Tool::Box || tool == Tool::Round { let v = flip(&mut x, y, line, "Filled", g_ink.get().filled); g_ink.get().filled = v; }
    else if tool == Tool::Stamp {
        static ready: G<i32> = G::new(0); // -1: one's own picture
        static in_: G<u32> = G::new(1);
        static names: L<Vec<WString>> = L::new(|| ["Star", "Heart", "Snowflake", "Tree", "Moon", "Lightning", "Flower", "Paw", "Note", "Cloud"].iter().map(|t| w(t)).collect());
        let most = min(px(720), wide - px(112));
        let hit = segments(&names.get(), &rect(x, y, most, line), ready.v());
        x += most + gap;
        if hit >= 0 { ready.set(hit); }
        if button("My picture\u{2026}", &rect(x, y, px(100), line), false, true) { ready.set(-1); chooseTo(None); }
        let colour = g_ink.get().colour;
        if hit >= 0 || (ready.v() >= 0 && in_.v() != colour) || (g_paper.get().stamp.is_empty() && !g_bringing.v()) { ready.set(max(0, ready.v())); readyStamp(ready.v()); in_.set(colour); }
    } else if tool == Tool::Text {
        static text: L<WString> = L::new(|| tr("Hello"));
        static was: G<WString> = G::new(WString::new());
        static bold: G<bool> = G::new(true);
        textBox("paperText", &rect(x, y, px(260), line), &mut text.get(), true, "What to write", 0);
        x += px(270);
        let v = flip(&mut x, y, line, "Bold", bold.v());
        bold.set(v);
        say("Click on the bar to place it. The font is the one of the bar.", &rect(x, y, wide - (x - r.left), line), look.dim, 0, 12.0, false, false);
        let is = &*text.get() + "|" + ws!("{}", g_ink.get().colour) + (if bold.v() { "b" } else { "" }) + &g_d.get().font;
        if is != *was.get() || g_paper.get().stamp.is_empty() { was.set(is); textStamp(&text.get(), bold.v()); }
    } else { say(if tool == Tool::Fill { "Click on a closed shape, or on the empty bar." } else { "Hold the mouse button and draw." }, &rect(x + px(2), y, wide, line), look.dim, 0, 12.0, false, false); }
    y += line + gap;

    // Size, strength and view
    x = r.left;
    let mut size = lround(g_ink.get().size as f64);
    slide(&mut x, y, line, "Size", "inkSize", &mut size, 1, max(40, across() * 2), " px");
    g_ink.get().size = size as f32;
    let mut opacity = g_ink.get().opacity;
    slide(&mut x, y, line, "Strength", "inkPower", &mut opacity, 5, 100, "%");
    g_ink.get().opacity = opacity;
    say("Zoom", &rect(x, y, px(38), line), look.dim, 0, 12.0, false, false);
    x += px(40);
    let middle = g_from.v() + wide as f32 / g_zoomed.v() as f32 / 2.0;
    let (most, was) = (max(1, px(300) / max(1, across())), g_zoomed.v());
    called("Zoom out");
    if button("\u{2212}", &rect(x, y, line, line), false, g_zoomed.v() > 1) { g_zoomed.set(g_zoomed.v() - 1); }
    x += line + px(4);
    called("Zoom in");
    if button("+", &rect(x, y, line, line), false, g_zoomed.v() < most) { g_zoomed.set(g_zoomed.v() + 1); }
    x += line + px(16);
    g_zoomed.set(max(1, min(most, g_zoomed.v())));
    if was != g_zoomed.v() { g_from.set(middle - wide as f32 / g_zoomed.v() as f32 / 2.0); }
    let v = flip(&mut x, y, line, "Show the buttons", g_ghosts.v());
    g_ghosts.set(v);
    if button("Clear", &rect(x, y, px(64), line), false, !g_d.get().drawing.empty()) { { let mut paper = g_paper.get(); let (w, h) = (paper.w, paper.h); paper.clear(w, h); } keepPaper(); }
    y += line + gap;

    // The paper itself
    let zoomed = g_zoomed.v();
    let shows = min(wide, along() * zoomed);
    g_from.set(max(0.0f32, min(g_from.v(), along() as f32 - shows as f32 / zoomed as f32)));
    let sheet = rect(r.left + (wide - shows) / 2, y, shows, across() * zoomed);
    g_sheet.set(sheet);
    g_sheetClip.set(g_clip.v());
    if g_in.get().right && inside(&sheet) {
        let p = onPaper(g_in.get().p);
        let (pw, ph) = (g_paper.get().w, g_paper.get().h);
        let i = max(0, min(ph - 1, p.y as i32)) as usize * pw as usize + max(0, min(pw - 1, p.x as i32)) as usize;
        let mut c = g_paper.get().px()[i];
        if (c >> 24) < 128 { c = g_under.get()[i]; }
        let a = max(1u32, c >> 24);
        let mut ink = g_ink.get();
        ink.colour = min(255u32, (c >> 16 & 255) * 255 / a) << 16 | min(255u32, (c >> 8 & 255) * 255 / a) << 8 | min(255u32, (c & 255) * 255 / a);
        ink.rainbow = false;
    }
    words(&sheet, "Your drawing", "It needs the mouse. A picture can be chosen above without one.");
    if crate::designer::hit(&sheet) {
        g_active.set(w("paper"));
        let p = onPaper(g_in.get().p);
        g_paper.get().down(&g_ink.get(), p);
        if g_ink.get().tool == Tool::Fill { keepPaper(); }
    }
    if g_paper.get().busy() {
        if g_in.get().key == VK_ESCAPE.0 as i32 { g_paper.get().cancel(); }
        else if !g_in.get().down { g_paper.get().up(); keepPaper(); }
    }
    if drawn(&sheet) { showPaper(); outline(&sheet, 0.0, look.line, 1.0); }
    y = sheet.bottom + px(6);
    if shows < along() * zoomed { // all of the bar, and which part of it shows above
        let h = max(px(12), min(px(28), across() * wide / along()));
        let all = rect(r.left, y, wide, h);
        if crate::designer::hit(&all) { g_active.set(w("paperPart")); }
        if *g_active.get() == "paperPart" {
            g_from.set((g_in.get().p.x - all.left) as f32 / wide as f32 * along() as f32 - shows as f32 / zoomed as f32 / 2.0);
            g_from.set(max(0.0f32, min(g_from.v(), along() as f32 - shows as f32 / zoomed as f32)));
        }
        if drawn(&all) {
            static small_: G<Vec<u32>> = G::new(Vec::new());
            let mut small = small_.get();
            small.resize(wide as usize * h as usize, 0);
            let (lies, long, thick, pw) = (lying(), along(), across(), g_paper.get().w as usize);
            let (under, mut paper) = (g_under.get(), g_paper.get());
            let top_ = paper.px();
            for j in 0..h {
                for i in 0..wide {
                    let (a, b) = ((i as i64 * long as i64 / wide as i64) as usize, (j * thick / h) as usize);
                    let k = if lies { b * pw + a } else { a * pw + b };
                    unsafe { blendOver(&mut small[j as usize * wide as usize + i as usize], &under[k], &top_[k], 1); }
                }
            }
            putPixels(&all, small.as_ptr(), wide, false);
            let (a, w) = ((g_from.v() / long as f32 * wide as f32) as i32, max(px(10), (shows as f32 / zoomed as f32 / long as f32 * wide as f32) as i32));
            outline(&rect(all.left + a, all.top, w, h), 2.0, look.accent, 2.0);
        }
        y = all.bottom + px(8);
    }

    // More than one picture makes it move
    x = r.left;
    let n = g_paper.get().frames.len() as i32;
    say(if n > 1 { tr2("Picture %1 of %2", ws!("{}", g_paper.get().at + 1), ws!("{}", n)) } else { w("To make it move, add a second picture:") }, &rect(x, y, px(230), line), look.text, 0, 12.0, false, false);
    x += if n > 1 { px(90) } else { px(236) };
    let mut changed = false;
    if n > 1 {
        called("The picture before");
        if button("\u{2039}", &rect(x, y, line, line), false, true) { let mut paper = g_paper.get(); paper.at = (paper.at + n - 1) % n; }
        x += line + px(4);
        called("The next picture");
        if button("\u{203A}", &rect(x, y, line, line), false, true) { let mut paper = g_paper.get(); paper.at = (paper.at + 1) % n; }
        x += line + gap;
    }
    if button("Add a copy", &rect(x, y, px(96), line), false, n < 24) { g_paper.get().addFrame(true); changed = true; }
    x += px(96) + px(4);
    if button("Add an empty one", &rect(x, y, px(130), line), false, n < 24) { g_paper.get().addFrame(false); changed = true; }
    x += px(130) + px(4);
    if n > 1 {
        if button("Remove", &rect(x, y, px(76), line), false, true) { g_paper.get().dropFrame(); changed = true; }
        x += px(76) + px(12);
        static each: G<i32> = G::new(0);
        if *g_active.get() != "paperTime" { each.set(g_paper.get().frames[0].delay); }
        slide(&mut x, y, line, "Each", "paperTime", &mut each.get(), 40, 1000, " ms");
        if *g_active.get() == "paperTime" && g_in.get().released { for f in g_paper.get().frames.iter_mut() { f.delay = each.v(); } changed = true; }
        let v = flip(&mut x, y, line, "See the one before", g_onion.v());
        g_onion.set(v);
        let v = flip(&mut x, y, line, "Draw on all", g_paper.get().every);
        g_paper.get().every = v;
    }
    y += line + gap;
    x = r.left;
    say("Or let the drawing move by itself:", &rect(x, y, px(230), line), look.text, 0, 12.0, false, false);
    x += px(236);
    const ways: [(&str, Life); 5] = [("Wave", Life::Wave), ("Pulse", Life::Pulse), ("Bounce", Life::Bounce), ("Twinkle", Life::Twinkle), ("Change colours", Life::Colours)];
    for (t, life) in ways {
        let w = widthOf(t, 13.0, false) + px(26);
        if button(t, &rect(x, y, w, line), false, !g_d.get().drawing.empty()) { changed |= g_paper.get().animate(life); }
        x += w + px(4);
    }
    if changed { keepPaper(); }
    y += line + px(12);
    if !drawing.is_empty() { y += fieldList(r, y, &drawing, 0) + px(4); }
    y += allPictures(r, y);
    y - top
}
