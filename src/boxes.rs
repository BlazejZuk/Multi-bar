//! Port of src/boxes.cpp
// Boxes around the buttons of apps: their shape, how they are filled and lined, and where the colour comes from.
use crate::common::*;
use std::sync::Weak;

fn with(c: Color, a: f32) -> Color { Color::argb(max(0.0, min(255.0, a)) as i32, c.GetR(), c.GetG(), c.GetB()) }
fn mix(a: Color, b: Color, k: f32) -> Color {
    let m = |x: i32, y: i32| (x as f32 + (y - x) as f32 * k + 0.5) as i32; // argb keeps the lowest 8 bits, as (BYTE) does
    Color::argb(m(a.GetA(), b.GetA()), m(a.GetR(), b.GetR()), m(a.GetG(), b.GetG()), m(a.GetB(), b.GetB()))
}

// The colour an icon has most of, bright enough to be seen on a bar. Greys count little, so a white sheet with a blue sign is blue.
fn colourIn(icon: &BitmapPtr, none: Color) -> Color {
    struct Seen { of: Weak<Bitmap>, c: Color, any: bool }
    static seen: G<BTreeMap<usize, Seen>> = G::new(BTreeMap::new());
    let Some(icon) = icon else { return none };
    let mut seen_ = seen.get();
    let key = Arc::as_ptr(icon) as usize;
    if let Some(it) = seen_.get(&key) { if it.of.upgrade().map_or(false, |of| Arc::ptr_eq(&of, icon)) { return if it.any { it.c } else { none }; } }
    if seen_.len() > 300 { seen_.clear(); }
    let (w, h) = (icon.GetWidth(), icon.GetHeight());
    let (mut r, mut g, mut b, mut sum) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut d = BitmapData::default();
    let all = Rect::new(0, 0, w, h);
    if icon.LockBits(&all, ImageLockModeRead, PixelFormat32bppARGB, &mut d) == Ok_ {
        let mut y = 0;
        while y < h {
            let mut x = 0;
            while x < w {
                let p = unsafe { *((d.Scan0 as *const u8).offset(y as isize * d.Stride as isize) as *const u32).add(x as usize) };
                let (R, G, B) = ((p >> 16 & 255) as i32, (p >> 8 & 255) as i32, (p & 255) as i32);
                let (most, least) = (max(R, max(G, B)), min(R, min(G, B)));
                let k = (p >> 24) as f64 / 255.0 * (most - least) as f64 * (most - least) as f64;
                r += R as f64 * k; g += G as f64 * k; b += B as f64 * k; sum += k;
                x += max(1, w / 32);
            }
            y += max(1, h / 32);
        }
        icon.UnlockBits(&mut d);
    }
    let mut s = Seen { of: Arc::downgrade(icon), c: none, any: sum > 40000.0 };
    if s.any {
        r /= sum; g /= sum; b /= sum;
        let most = max(r, max(g, b));
        let up = if most < 200.0 { 200.0 / max(1.0, most) } else { 1.0 };
        s.c = Color::rgb(min(255.0, r * up) as i32, min(255.0, g * up) as i32, min(255.0, b * up) as i32);
    }
    let to = if s.any { s.c } else { none };
    seen_.insert(key, s);
    to
}

// 0 as the buttons, 1 square, 2 round ends, 3 cut corners, 4 slanted, 5 a tab: flat at the edge of the screen
fn shape(p: &GraphicsPath, d: &Design, r: RectF, rad: f32) {
    let (w, h, x, y) = (r.Width, r.Height, r.X, r.Y);
    let least = min(w, h);
    let P = |X: f32, Y: f32| PointF { X, Y };
    if d.boxShape == 3 {
        let c = least * 0.22;
        p.AddPolygon(&[P(x + c, y), P(x + w - c, y), P(x + w, y + c), P(x + w, y + h - c), P(x + w - c, y + h), P(x + c, y + h), P(x, y + h - c), P(x, y + c)]);
        return;
    }
    if d.boxShape == 4 {
        let s = least * 0.2;
        p.AddPolygon(&[P(x + s, y), P(x + w, y), P(x + w - s, y + h), P(x, y + h)]);
        return;
    }
    let mut k = if d.boxShape == 1 { 0.0 } else if d.boxShape == 2 { least / 2.0 } else { min(rad, least / 2.0) };
    let mut q = 2.0 * k;
    if d.boxShape == 5 { k = max(k, least * 0.16); q = 2.0 * k; }
    if q < 1.0 { p.AddRectangle(r); return; }
    // The corners from the upper left on; those of a tab at the edge of the screen are square
    const flat: [[bool; 4]; 4] = [[false, false, true, true], [true, true, false, false], [true, false, false, true], [false, true, true, false]];
    let at = [P(x, y), P(x + w - q, y), P(x + w - q, y + h - q), P(x, y + h - q)];
    let sharp = [P(x, y), P(x + w, y), P(x + w, y + h), P(x, y + h)];
    for i in 0..4 {
        if d.boxShape == 5 && flat[d.edge as usize][i] { p.AddLine(sharp[i].X, sharp[i].Y, sharp[i].X, sharp[i].Y); }
        else { p.AddArc(at[i].X, at[i].Y, q, q, 180.0f32 + (90 * i as i32) as f32, 90); }
    }
    p.CloseFigure();
}
fn place(b: &BarView, r: &RECT) -> RectF {
    let u = b.dpi as f32 / 96.0;
    let in_ = (b.d.boxSpace as f32 * u).floor();
    let mut f = RectF::new(r.left as f32 + in_, r.top as f32 + in_, (r.right - r.left) as f32 - 2.0 * in_, (r.bottom - r.top) as f32 - 2.0 * in_);
    if b.d.boxShape == 5 { // a tab reaches the edge
        if b.d.edge == 0 { f.Height += in_; }
        if b.d.edge == 1 { f.Y -= in_; f.Height += in_; }
        if b.d.edge == 2 { f.X -= in_; f.Width += in_; }
        if b.d.edge == 3 { f.Width += in_; }
    }
    f.Width = max(f.Width, 2.0);
    f.Height = max(f.Height, 2.0);
    f
}

pub fn boxed(d: &Design, it: &Item) -> bool { d.appBox != 0 && (it.kind == Kind::Window || (it.kind == Kind::Pin && d.boxFor == 0)) }
pub fn fillBox(g: &Graphics, b: &BarView, r: &RECT, c: Color) {
    let p = GraphicsPath::new();
    shape(&p, &b.d, place(b, r), (b.d.buttonCorner as u32).wrapping_mul(b.dpi) as f32 / 96.0);
    let s = SolidBrush::new(c);
    g.FillPath(&s, &p);
}
/// light: `A` in C++
pub fn drawBox(g: &Graphics, b: &BarView, k: &ItemLook, r: &RECT, on: f32, light: f32) {
    let mut A = light;
    let d = &b.d;
    let t = &b.theme;
    if d.boxFor == 2 { A *= on; }
    if A <= 0.0 { return; }
    let white = Color::rgb(255, 255, 255);
    let black = Color::rgb(0, 0, 0);
    let u = b.dpi as f32 / 96.0;
    let thick = max(1.0, d.boxLine as f32 * u);
    let rad = d.buttonCorner as f32 * u;
    let mut base = if d.boxColour != 0 { colourOf(d.boxColour) } else { t.text };
    if d.boxFrom != 0 { base = colourIn(&k.icon, base); }
    let used = if d.boxUsed != 0 { colourOf(d.boxUsed) } else if d.boxFrom != 0 { base } else { t.accent };
    let c = mix(base, used, on);
    let fill = min(100.0, d.boxFill as f32 * (1.0 + 0.8 * on)) * 2.55 * A;
    let line = (150.0 + 105.0 * on) * A;
    if d.boxLineColour != 0 { let own = mix(colourOf(d.boxLineColour), used, on); base = own; }
    let lined = mix(if d.boxLineColour != 0 { base } else { c }, used, on);
    let f = place(b, r);
    let stroke = |wide: f32, c: Color, in_: f32| {
        let q = RectF::new(f.X + in_, f.Y + in_, f.Width - 2.0 * in_, f.Height - 2.0 * in_);
        if q.Width < 1.0 || q.Height < 1.0 { return; }
        let p = GraphicsPath::new();
        shape(&p, d, q, max(0.0, rad - in_));
        let pen = Pen::new(c, wide);
        pen.SetLineJoin(LineJoinRound);
        if d.boxShape == 1 { pen.SetLineJoin(LineJoinMiter); }
        g.DrawPath(&pen, &p);
    };
    let p = GraphicsPath::new();
    shape(&p, d, f, rad);
    if d.boxShadow != 0 {
        for i in [3.0f32, 2.0, 1.0] { // soft, and only below: the picture of a button ends at its edge
            let s = GraphicsPath::new();
            shape(&s, d, RectF::new(f.X + i * 0.3 * u, f.Y + i * u, f.Width - i * 0.6 * u, f.Height), rad);
            let dark = SolidBrush::new(with(black, 30.0 * A));
            g.FillPath(&dark, &s);
        }
    }
    if d.appBox == 1 || d.appBox == 3 { let s = SolidBrush::new(with(c, fill)); g.FillPath(&s, &p); }
    if d.appBox == 2 || d.appBox == 3 { stroke(thick, with(lined, line), thick / 2.0); }
    if d.appBox == 4 { // glass: light from above
        let s = LinearGradientBrush::new(PointF::new(f.X, f.Y - 1.0), PointF::new(f.X, f.Y + f.Height + 1.0), with(mix(c, white, 0.45), fill * 1.7), with(c, fill * 0.35));
        g.FillPath(&s, &p);
        stroke(thick, with(mix(lined, white, 0.4), line * 0.6), thick / 2.0);
    }
    if d.appBox == 5 { // raised, and pressed in while it is in use
        let (mut high, mut low) = (with(white, 0.0), with(black, 0.0));
        let s = LinearGradientBrush::new(PointF::new(f.X, f.Y - 1.0), PointF::new(f.X, f.Y + f.Height + 1.0), with(mix(c, white, 0.3 - 0.3 * on), max(fill, 60.0 * A)), with(mix(c, black, 0.45 - 0.3 * on), max(fill, 60.0 * A)));
        g.FillPath(&s, &p);
        high = with(high, 130.0 * A * (1.0 - on) + 30.0 * A * on);
        low = with(low, 150.0 * A);
        let mut st = g.Save(); // the upper and left edges are lit, the others dark; the other way round when pressed
        let (x0, y0, x1, y1) = (f.X - 1.0, f.Y - 1.0, f.X + f.Width + 1.0, f.Y + f.Height + 1.0);
        let m = min(x1 - x0, y1 - y0) / 2.0; // they meet in the corners, as on a picture frame
        let P = |X: f32, Y: f32| PointF { X, Y };
        let a = [P(x0, y1), P(x0, y0), P(x1, y0), P(x1 - m, y0 + m), P(x0 + m, y0 + m), P(x0 + m, y1 - m)];
        let z = [P(x0, y1), P(x1, y1), P(x1, y0), P(x1 - m, y0 + m), P(x1 - m, y1 - m), P(x0 + m, y1 - m)];
        let (upper, lower) = (GraphicsPath::new(), GraphicsPath::new());
        upper.AddPolygon(&a);
        lower.AddPolygon(&z);
        g.SetClipPath(&upper, CombineModeIntersect);
        stroke(thick, if on > 0.5 { low } else { high }, thick / 2.0);
        g.Restore(st);
        st = g.Save();
        g.SetClipPath(&lower, CombineModeIntersect);
        stroke(thick, if on > 0.5 { high } else { low }, thick / 2.0);
        g.Restore(st);
    }
    if d.appBox == 6 { // neon: a bright line in its own light
        let s = SolidBrush::new(with(c, fill * 0.6));
        g.FillPath(&s, &p);
        let in_ = 3.0 * u + thick / 2.0;
        for wide in [6.0f32, 4.0, 2.0] { stroke(thick + wide * u, with(lined, (26.0 + 20.0 * on) * A), in_); }
        stroke(thick, with(mix(lined, white, if t.light { 0.0 } else { 0.35 }), line), in_);
    }
    if d.appBox == 7 { // only the corners
        let s = SolidBrush::new(with(c, fill * 0.5));
        g.FillPath(&s, &p);
        let n = min(f.Width, f.Height) * (0.22 + 0.08 * on);
        let h = thick / 2.0;
        let (x0, y0, x1, y1) = (f.X + h, f.Y + h, f.X + f.Width - h, f.Y + f.Height - h);
        let pen = Pen::new(with(lined, line), thick);
        let P = |X: f32, Y: f32| PointF { X, Y };
        let v = [[P(x0, y0 + n), P(x0, y0), P(x0 + n, y0)], [P(x1 - n, y0), P(x1, y0), P(x1, y0 + n)], [P(x1, y1 - n), P(x1, y1), P(x1 - n, y1)], [P(x0 + n, y1), P(x0, y1), P(x0, y1 - n)]];
        for q in &v { g.DrawLines(&pen, q); }
    }
}

// Ready-made ones to start from; each changes only the boxes.
pub fn boxStyles() -> &'static [BoxStyle] {
    static v: std::sync::OnceLock<Vec<BoxStyle>> = std::sync::OnceLock::new();
    v.get_or_init(|| {
        let mut v_: Vec<BoxStyle> = Vec::new();
        let mut add = |name: &'static str, style: i32, shape: i32, fill: i32, line: i32, space: i32, from: i32, shadow: i32, who: i32| {
            let mut d = Design::default();
            d.appBox = style; d.boxShape = shape; d.boxFill = fill; d.boxLine = line; d.boxSpace = space; d.boxFrom = from; d.boxShadow = shadow; d.boxFor = who;
            v_.push(BoxStyle { name, d });
        };
        add("No box", 0, 0, 14, 1, 1, 0, 0, 0);
        add("Soft box", 1, 0, 12, 1, 1, 0, 0, 0);
        add("Thin frame", 2, 0, 14, 1, 1, 0, 0, 0);
        add("Colour of the app", 3, 0, 24, 1, 1, 1, 0, 0);
        add("Pills", 1, 2, 16, 1, 2, 0, 0, 0);
        add("Colour pills", 3, 2, 30, 2, 2, 1, 0, 0);
        add("Glass", 4, 0, 26, 1, 1, 0, 1, 0);
        add("Raised keys", 5, 0, 30, 1, 1, 0, 1, 0);
        add("Neon", 6, 0, 12, 2, 0, 1, 0, 0);
        add("Corners", 7, 1, 8, 2, 3, 0, 0, 0);
        add("Tabs", 3, 5, 18, 1, 2, 0, 0, 1);
        add("Slanted", 1, 4, 22, 1, 1, 1, 0, 0);
        add("Cut corners", 3, 3, 14, 2, 1, 0, 0, 0);
        add("Only the one in use", 3, 0, 28, 2, 1, 1, 0, 2);
        v_
    })
}
pub fn useBoxes(d: &mut Design, from: &Design) {
    for m in [num!(appBox), num!(boxFor), num!(boxShape), num!(boxFill), num!(boxLine), num!(boxSpace), num!(boxFrom), num!(boxShadow)] { *d.numMut(m) = from.num(m); }
}
