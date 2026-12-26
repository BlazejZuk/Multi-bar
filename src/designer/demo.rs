//! The small moving pictures behind the "?": pretend monitors with windows, a bar and a mouse, one variant for each choice of a setting.
//! Everything is worked out from the time alone, so any moment can be drawn. Places are in units of a picture that is kStage large.
use crate::common::*;
use crate::explain::Story;
use crate::render::fillShape;

pub const kStage: (i32, i32) = (424, 160);
/// How long one round takes, in seconds, and the moment that says most when nothing may move
pub fn lasts(s: Story) -> f32 { match s { Story::HideWhen | Story::Group | Story::Comeback => 5.4, Story::Middle | Story::StartOn | Story::RuleSize => 3.8, _ => 4.8 } }
pub fn bestMoment(s: Story) -> f32 {
    match s { Story::DesktopOne => 2.4, Story::StartOn => 2.6, Story::Comeback => 4.6, Story::Bring | Story::Middle | Story::RuleSize => 3.2, Story::AutoHide => 2.4, Story::HideWhen => 2.9, Story::Group => 2.5, _ => 2.2 }
}
/// What there is to see, in words
pub fn says(s: Story, variant: i32) -> &'static str {
    let one = |all: &[&'static str]| all[(variant.max(0) as usize).min(all.len() - 1)];
    match s {
        Story::DesktopOne => one(&["All monitors are cleared, as Windows does it.", "Only the monitor of that bar is cleared."]),
        Story::AllMonitors => one(&["Each bar lists the windows on its own monitor.", "Every bar lists all windows, wherever they are."]),
        Story::StartOn => one(&["Start opens where you are working, even if the mouse is elsewhere.", "Start opens where the mouse is.", "Start always opens on the main monitor."]),
        Story::Comeback => one(&["The windows stay where Windows has put them.", "The windows go back to their monitor by themselves."]),
        Story::Bring => one(&["The file opens on the monitor where its app already is.", "The window comes to the monitor where you opened the file."]),
        Story::AutoHide => one(&["The bar always stays where it is.", "The bar comes when the mouse touches the edge, and goes again."]),
        Story::HideWhen => one(&["The bar is hidden, whether there is a window or not.", "The bar goes as soon as a window reaches its place.", "The bar goes only when a window is maximized."]),
        Story::Reserve => one(&["The bar covers the lower edge of the window.", "The window ends at the bar, and nothing is covered."]),
        Story::Solid => one(&["The bar stays see-through beside the window.", "The bar is solid as long as the window is maximized."]),
        Story::Faint => "The bar is clear only while the mouse is on it.",
        Story::Group => one(&["Three windows, three buttons: one click takes you there.", "Three windows, one button: a click shows them, a second one picks."]),
        Story::GroupClick => one(&["Pictures of all windows appear, and you pick one.", "Every click brings the next window to the front.", "The click brings back the window you used last."]),
        Story::Middle => one(&["Another window of the same app opens.", "The window closes.", "Nothing happens.", "The window goes down to the bar.", "The window moves to the other monitor."]),
        Story::Wheel => one(&["Nothing happens.", "The volume goes up or down.", "Each notch goes to the next window.", "Turning up shows the window, turning down minimizes it."]),
        Story::Preview => one(&["Only the button lights up.", "A small picture of the window appears. A click on it takes you there."]),
        Story::RuleSize => one(&["The window keeps its size and its place on the monitor.", "The window keeps its size and goes to the middle.", "The window fills the monitor."]),
    }
}

type Box4 = [f32; 4]; // x, y, width, height
const kBar: f32 = 18.0; // how high the bars are
const kBlue: Color = Color::rgb(63, 140, 245);
const kOrange: Color = Color::rgb(244, 160, 54);
const kGreen: Color = Color::rgb(60, 176, 112);
const kInk: Color = Color::rgb(30, 32, 40);
fn seeing(c: Color, k: f32) -> Color { Color::argb((c.GetA() as f32 * k.clamp(0.0, 1.0) + 0.5) as i32, c.GetR(), c.GetG(), c.GetB()) }
fn mix(a: Box4, b: Box4, k: f32) -> Box4 { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k) }
/// From 0 to 1, softly, beginning then and taking so long
fn way(t: f32, from: f32, long: f32) -> f32 { let k = ((t - from) / long).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) }
fn during(t: f32, from: f32, to: f32) -> f32 { way(t, from, 0.25) * (1.0 - way(t, to, 0.25)) }
/// Where the mouse is: it rests at each place and is there at that time
fn along(t: f32, stops: &[(f32, f32, f32)]) -> (f32, f32) {
    let mut at = (stops[0].1, stops[0].2);
    for w in stops.windows(2) {
        let long = (w[1].0 - w[0].0).min(0.8);
        let k = way(t, w[1].0 - long, long);
        if k > 0.0 { at = (w[0].1 + (w[1].1 - w[0].1) * k, w[0].2 + (w[1].2 - w[0].2) * k); }
    }
    at
}
#[derive(Clone, Copy)]
struct Button { c: Color, on: bool, hot: f32, open: i32 } // on: its window is in use; open: how many windows
fn btn(c: Color, on: bool, hot: f32) -> Button { Button { c, on, hot, open: 1 } }
/// The middle of button i of n
fn buttonAt(m: Box4, i: usize, n: usize) -> (f32, f32) { (m[0] + m[2] / 2.0 + (i as f32 - (n as f32 - 1.0) / 2.0) * 19.0, m[1] + m[3] - kBar / 2.0) }
fn small(p: (f32, f32)) -> Box4 { [p.0 - 5.0, p.1 - 5.0, 10.0, 10.0] }

/// The arrow of a mouse, u times as large as usual here
pub fn drawArrow(g: &Graphics, x: f32, y: f32, u: f32) {
    let shape = [(0.0, 0.0), (0.0, 12.6), (3.0, 9.9), (4.9, 14.2), (6.9, 13.3), (5.0, 9.2), (9.0, 9.0)].map(|(a, b)| PointF::new(x + a * u, y + b * u));
    let path = GraphicsPath::new();
    path.AddPolygon(&shape);
    g.FillPath(&SolidBrush::new(Color::rgb(255, 255, 255)), &path);
    g.DrawPath(&Pen::new(Color::rgb(20, 20, 24), u), &path);
}
pub struct Theatre<'a> { pub g: &'a Graphics, pub look: Look }
use crate::ui_h::Look;
impl Theatre<'_> {
    fn fill(&self, r: Box4, rad: f32, c: Color) { fillShape(self.g, &RectF::new(r[0], r[1], r[2], r[3]), rad, c); }
    fn line(&self, r: Box4, rad: f32, c: Color, thick: f32) {
        let p = GraphicsPath::new();
        roundPath(&p, r[0], r[1], r[2], r[3], rad);
        self.g.DrawPath(&Pen::new(c, thick), &p);
    }
    fn text(&self, t: &str, r: Box4, size: f32, c: Color) { drawText(self.g, tr(t), &rc(r[0] as i32, r[1] as i32, (r[0] + r[2]) as i32, (r[1] + r[3]) as i32), "Segoe UI", size, false, c, 1, false); }
    fn within(&self, r: Box4, f: impl FnOnce()) {
        let was = self.g.Save();
        self.g.IntersectClip(Rect::new(r[0] as i32, r[1] as i32, r[2] as i32, r[3] as i32));
        f();
        self.g.Restore(was);
    }
    fn monitor(&self, m: Box4, on: f32) {
        self.fill([m[0] - 3.0, m[1] - 3.0, m[2] + 6.0, m[3] + 6.0], 4.0, if self.look.light { Color::rgb(86, 90, 104) } else { Color::rgb(8, 9, 12) });
        self.fill(m, 0.0, Color::rgb(14, 15, 19));
        if on <= 0.0 { return; }
        let (a, b) = if self.look.light { (Color::rgb(142, 178, 232), Color::rgb(214, 186, 226)) } else { (Color::rgb(38, 62, 122), Color::rgb(108, 62, 134)) };
        let b = LinearGradientBrush::new(PointF::new(m[0] - 1.0, m[1] - 1.0), PointF::new(m[0] + m[2] + 1.0, m[1] + m[3] + 1.0), seeing(a, on), seeing(b, on));
        self.g.FillRectangleF(&b, RectF::new(m[0], m[1], m[2], m[3]));
    }
    fn window(&self, r: Box4, c: Color, k: f32, front: bool) { // k: how much of it is there
        if k <= 0.02 || r[2] < 3.0 || r[3] < 3.0 { return; }
        let s = (r[2] / 80.0).min(1.0);
        if front { self.fill([r[0] - 1.5, r[1] - 0.5, r[2] + 3.0, r[3] + 3.0], 4.0, seeing(Color::argb(70, 0, 0, 0), k)); }
        self.fill(r, 3.0 * s, seeing(if front { Color::rgb(252, 252, 254) } else { Color::rgb(226, 229, 236) }, k));
        self.fill([r[0], r[1], r[2], (9.0 * s).min(r[3])], 3.0 * s, seeing(c, k * if front { 1.0 } else { 0.75 }));
        let mut y = r[1] + 15.0 * s;
        for (i, long) in [0.7, 0.85, 0.5, 0.75, 0.6, 0.8, 0.45, 0.7, 0.85, 0.65, 0.8, 0.4, 0.75, 0.6, 0.85, 0.5].iter().enumerate() {
            if y + 3.0 * s > r[1] + r[3] - 4.0 * s { break; }
            self.fill([r[0] + 7.0 * s, y, (r[2] - 14.0 * s) * long, 3.0 * s], 1.0, seeing(if i == 0 { Color::rgb(150, 156, 170) } else { Color::rgb(200, 205, 216) }, k));
            y += 7.0 * s;
        }
    }
    /// solid: how much of what is behind it the bar hides; down: how far it has slid out of the monitor, 0 to 1; desk: the mouse is on "Show desktop"
    fn bar(&self, m: Box4, all: &[Button], solid: f32, down: f32, desk: f32) {
        if down >= 1.0 { return; }
        let top = m[1] + m[3] - kBar + kBar * down;
        self.within(m, || {
            self.fill([m[0], top, m[2], kBar], 0.0, seeing(Color::rgb(24, 26, 33), solid));
            let k = if solid < 0.35 { solid / 0.35 } else { 1.0 };
            for (i, b) in all.iter().enumerate() {
                let (x, y) = (buttonAt(m, i, all.len()).0, top + kBar / 2.0);
                if b.on || b.hot > 0.0 { self.fill([x - 8.5, y - 8.0, 17.0, 16.0], 3.0, seeing(Color::rgb(255, 255, 255), k * if b.on { 0.2 } else { 0.0 } + k * 0.16 * b.hot)); }
                self.fill([x - 5.0, y - 6.5, 10.0, 10.0], 2.5, seeing(b.c, k));
                let long = if b.on { 7.0 } else { 3.5 };
                if b.open == 1 { self.fill([x - long / 2.0, y + 5.3, long, 1.6], 0.7, seeing(Color::rgb(220, 226, 240), k)); }
                if b.open > 1 { for n in 0..2 { self.fill([x - 4.0 + 4.5 * n as f32, y + 5.3, 3.5, 1.6], 0.7, seeing(Color::rgb(220, 226, 240), k)); } }
            }
            self.fill([m[0] + m[2] - 6.0, top + 1.0, 5.0, kBar - 2.0], 1.0, seeing(Color::rgb(255, 255, 255), k * (0.10 + 0.5 * desk)));
        });
    }
    fn mouse(&self, p: (f32, f32), clicks: &[f32], t: f32) {
        for &c in clicks {
            let age = t - c;
            if !(0.0..0.5).contains(&age) { continue; }
            let r = 4.0 + 16.0 * age;
            self.g.DrawEllipse(&Pen::new(seeing(Color::rgb(255, 210, 70), 1.0 - age * 2.0), 2.0), p.0 - r, p.1 - r, 2.0 * r, 2.0 * r);
        }
        drawArrow(self.g, p.0, p.1, 1.0);
    }
    /// A mouse as one holds it, to show what the hand does with the wheel. turn: up 1, down -1
    fn device(&self, x: f32, y: f32, press: f32, turn: f32) {
        self.fill([x, y, 20.0, 30.0], 10.0, Color::rgb(244, 245, 249));
        self.line([x, y, 20.0, 30.0], 10.0, kInk, 1.2);
        let wheel = [x + 7.0, y + 5.0, 6.0, 10.0];
        if press > 0.0 { self.fill([x + 7.0 - 4.0 * press, y + 5.0 - 4.0 * press, 6.0 + 8.0 * press, 10.0 + 8.0 * press], 6.0, seeing(Color::rgb(255, 190, 40), 0.55 * press)); }
        self.fill(wheel, 3.0, if press > 0.3 || turn != 0.0 { Color::rgb(240, 150, 20) } else { Color::rgb(110, 115, 128) });
        if turn == 0.0 { return; }
        let (cx, cy) = (x + 28.0, y + 10.0 - 3.0 * turn);
        let tip = [PointF::new(cx, cy - 6.0 * turn), PointF::new(cx - 5.0, cy + 2.0 * turn), PointF::new(cx + 5.0, cy + 2.0 * turn)];
        self.g.FillPolygon(&SolidBrush::new(Color::rgb(255, 190, 40)), &tip);
    }
    fn start(&self, m: Box4, k: f32) { // the menu, on its way up
        if k <= 0.0 { return; }
        let (w, h) = (58.0, 62.0);
        self.within([m[0], m[1], m[2], m[3] - kBar], || {
            let r = [m[0] + (m[2] - w) / 2.0, m[1] + m[3] - kBar - 3.0 - h + (h + 6.0) * (1.0 - k), w, h];
            self.fill(r, 4.0, Color::rgb(38, 41, 52));
            self.line(r, 4.0, Color::rgb(96, 102, 122), 1.0);
            self.fill([r[0] + 6.0, r[1] + 5.0, w - 12.0, 7.0], 3.0, Color::rgb(66, 71, 88));
            let c = [kBlue, kOrange, kGreen, Color::rgb(222, 92, 150), Color::rgb(140, 110, 235), Color::rgb(70, 180, 200)];
            for i in 0..12 { self.fill([r[0] + 7.0 + (i % 4) as f32 * 12.0, r[1] + 17.0 + (i / 4) as f32 * 13.0, 8.0, 8.0], 2.0, c[(i * 5 + i / 4) % 6]); }
        });
    }
}

const kLeft: Box4 = [10.0, 18.0, 194.0, 124.0];
const kRight: Box4 = [220.0, 18.0, 194.0, 124.0];
const kOne: Box4 = [87.0, 6.0, 250.0, 148.0];
fn on(m: Box4, x: f32, y: f32, w: f32, h: f32) -> Box4 { [m[0] + x, m[1] + y, w, h] }

pub fn paintStory(p: &Theatre, s: Story, v: i32, t: f32) {
    let yes = v == 1;
    match s {
        Story::DesktopOne => {
            let k = way(t, 1.3, 0.4) * (1.0 - way(t, 3.5, 0.4)); // 1: cleared
            for (n, m) in [kLeft, kRight].into_iter().enumerate() {
                p.monitor(m, 1.0);
                let k = if n == 1 || !yes { k } else { 0.0 };
                let c = [kBlue, kOrange, kGreen, kBlue];
                for (i, r) in [on(m, 14.0, 12.0, 96.0, 66.0), on(m, 76.0, 32.0, 98.0, 68.0)].into_iter().enumerate() { p.window(mix(r, small(buttonAt(m, i, 2)), k), c[2 * n + i], 1.0 - k, i == 1); }
                p.bar(m, &[btn(c[2 * n], false, 0.0), btn(c[2 * n + 1], k < 0.5, 0.0)], 0.9, 0.0, if n == 1 { way(t, 0.9, 0.2) } else { 0.0 });
            }
            p.mouse(along(t, &[(0.0, 330.0, 70.0), (1.1, 409.0, 133.0)]), &[1.2, 3.4], t);
        }
        Story::AllMonitors => {
            let went = way(t, 2.0, 0.2);
            for (n, m) in [kLeft, kRight].into_iter().enumerate() {
                p.monitor(m, 1.0);
                if n == 0 {
                    let (a, b) = (on(m, 14.0, 12.0, 100.0, 68.0), on(m, 72.0, 34.0, 100.0, 66.0));
                    let up = yes && went > 0.5;
                    if up { p.window(b, kOrange, 1.0, false); p.window(a, kBlue, 1.0, true); } else { p.window(a, kBlue, 1.0, false); p.window(b, kOrange, 1.0, true); }
                    if up { p.line(a, 3.0, seeing(Color::rgb(255, 210, 70), 1.0 - way(t, 3.0, 0.8)), 2.0); }
                } else { p.window(on(m, 44.0, 18.0, 110.0, 74.0), kGreen, 1.0, true); }
                let blue = yes && went > 0.5;
                let point = if n == 1 { during(t, 1.2, 3.8) } else { 0.0 };
                if yes { p.bar(m, &[btn(kBlue, blue && n == 0, point), btn(kOrange, !blue && n == 0, 0.0), btn(kGreen, n == 1, 0.0)], 0.9, 0.0, 0.0); }
                else if n == 0 { p.bar(m, &[btn(kBlue, false, 0.0), btn(kOrange, true, 0.0)], 0.9, 0.0, 0.0); }
                else { p.bar(m, &[btn(kGreen, true, point)], 0.9, 0.0, 0.0); }
            }
            let at = if yes { buttonAt(kRight, 0, 3) } else { buttonAt(kRight, 0, 1) };
            p.mouse(along(t, &[(0.0, 380.0, 60.0), (1.4, at.0, at.1 - 1.0)]), if yes { &[1.9] } else { &[] }, t);
        }
        Story::StartOn => {
            let all = [[8.0, 14.0, 130.0, 84.0], [147.0, 14.0, 130.0, 84.0], [286.0, 14.0, 130.0, 84.0]];
            let to = match v { 0 => 0, 1 => 2, _ => 1 };
            let k = way(t, 1.5, 0.35) * (1.0 - way(t, 3.4, 0.2));
            for (n, m) in all.into_iter().enumerate() {
                p.monitor(m, 1.0);
                if n == 0 { let r = on(m, 18.0, 10.0, 92.0, 50.0); p.window(r, kBlue, 1.0, true); }
                p.bar(m, &[btn(Color::rgb(110, 180, 255), false, 0.0), btn(if n == 0 { kBlue } else { kOrange }, n == 0, 0.0), btn(kGreen, false, 0.0)], 0.9, 0.0, 0.0);
                if n == to { p.start(m, k); }
                let name = ["The window in use", "The main monitor", "The mouse"][n];
                p.text(name, [m[0] - 4.0, m[1] + m[3] + 6.0, m[2] + 8.0, 16.0], 11.0, if n == to { p.look.text } else { p.look.dim });
            }
            p.mouse((372.0 + 2.0 * (t * 1.7).sin(), 44.0 + 2.0 * (t * 1.3).cos()), &[], t);
            let down = during(t, 1.0, 1.4); // the key
            let r = [200.0, 126.0 + 2.0 * down, 24.0, 24.0];
            p.fill([200.0, 130.0, 24.0, 24.0], 4.0, Color::rgb(120, 125, 138));
            p.fill(r, 4.0, if down > 0.4 { Color::rgb(255, 214, 110) } else { Color::rgb(244, 245, 249) });
            for i in 0..4 { p.fill([r[0] + 6.5 + 6.0 * (i % 2) as f32, r[1] + 6.5 + 6.0 * (i / 2) as f32, 5.0, 5.0], 0.0, kInk); }
        }
        Story::Comeback => {
            let dark = way(t, 0.9, 0.2) * (1.0 - way(t, 2.6, 0.3));
            let here = way(t, 1.2, 0.5) * if yes { 1.0 - way(t, 3.5, 0.6) } else { 1.0 };
            p.monitor(kLeft, 1.0);
            p.monitor(kRight, 1.0 - dark);
            p.window(on(kLeft, 12.0, 10.0, 88.0, 62.0), kGreen, 1.0, false);
            let away = here > 0.5;
            p.bar(kLeft, &if away { vec![btn(kGreen, false, 0.0), btn(kBlue, false, 0.0), btn(kOrange, true, 0.0)] } else { vec![btn(kGreen, false, 0.0)] }, 0.9, 0.0, 0.0);
            if dark < 0.5 { p.bar(kRight, &if away { vec![] } else { vec![btn(kBlue, false, 0.0), btn(kOrange, true, 0.0)] }, 0.9, 0.0, 0.0); }
            p.window(mix(on(kRight, 14.0, 12.0, 92.0, 64.0), on(kLeft, 40.0, 24.0, 92.0, 64.0), here), kBlue, 1.0, false);
            p.window(mix(on(kRight, 82.0, 30.0, 94.0, 66.0), on(kLeft, 86.0, 36.0, 94.0, 66.0), here), kOrange, 1.0, true);
            if dark > 0.5 { p.text("Off", on(kRight, 0.0, 50.0, 194.0, 22.0), 13.0, Color::rgb(150, 154, 166)); }
        }
        Story::Bring => {
            let opened = way(t, 1.7, 0.2);
            let k = if yes { way(t, 1.8, 0.6) } else { 0.0 };
            for m in [kLeft, kRight] { p.monitor(m, 1.0); }
            for (i, y) in [14.0, 44.0].into_iter().enumerate() { // files on the desktop
                let q = on(kRight, 160.0, y, 18.0, 22.0);
                if i == 0 { p.fill([q[0] - 4.0, q[1] - 3.0, 26.0, 28.0], 3.0, seeing(Color::rgb(255, 255, 255), 0.30 * way(t, 0.9, 0.2) * (1.0 - way(t, 3.0, 0.4)))); }
                p.fill(q, 2.0, Color::rgb(250, 250, 252));
                p.fill([q[0], q[1] + 13.0, 18.0, 6.0], 0.0, if i == 0 { Color::rgb(214, 60, 60) } else { kGreen });
            }
            let r = mix(on(kLeft, 34.0, 14.0, 122.0, 84.0), on(kRight, 20.0, 14.0, 122.0, 84.0), k);
            p.window(r, kBlue, 1.0, true);
            p.fill([r[0] + 5.0, r[1] + 2.0, 26.0, 7.0], 2.0, Color::rgb(235, 242, 254)); // its tabs: the file gets one
            if opened > 0.0 {
                p.fill([r[0] + 34.0, r[1] + 2.0, 26.0, 7.0], 2.0, seeing(Color::rgb(255, 255, 255), opened));
                p.fill([r[0] + 36.0, r[1] + 4.0, 5.0, 3.0], 0.0, seeing(Color::rgb(214, 60, 60), opened));
                p.fill([r[0] + 4.0, r[1] + 11.0, r[2] - 8.0, r[3] - 15.0], 1.0, seeing(Color::rgb(250, 250, 252), opened));
                p.fill([r[0] + 12.0, r[1] + 18.0, 40.0, 7.0], 1.0, seeing(Color::rgb(214, 60, 60), opened));
                for i in 0..5 { p.fill([r[0] + 12.0, r[1] + 32.0 + 8.0 * i as f32, if i == 4 { 60.0 } else { 98.0 }, 3.0], 1.0, seeing(Color::rgb(196, 201, 212), opened)); }
                if !yes { p.line(r, 3.0, seeing(Color::rgb(255, 210, 70), 1.0 - way(t, 2.8, 0.8)), 2.0); }
            }
            p.bar(kLeft, &if k < 0.5 { vec![btn(kBlue, true, 0.0)] } else { vec![] }, 0.9, 0.0, 0.0);
            p.bar(kRight, &if k < 0.5 { vec![] } else { vec![btn(kBlue, true, 0.0)] }, 0.9, 0.0, 0.0);
            p.mouse(along(t, &[(0.0, 330.0, 100.0), (1.1, 387.0, 46.0)]), &[1.3, 1.55], t);
        }
        Story::AutoHide => {
            p.monitor(kOne, 1.0);
            p.window(on(kOne, 26.0, 14.0, 198.0, 126.0), kBlue, 1.0, true);
            let there = way(t, 1.6, 0.25) * (1.0 - way(t, 3.6, 0.3));
            p.bar(kOne, &[btn(kBlue, true, 0.0), btn(kOrange, false, during(t, 2.4, 3.0)), btn(kGreen, false, 0.0)], 0.92, if yes { 1.0 - there } else { 0.0 }, 0.0);
            let b = buttonAt(kOne, 1, 3);
            p.mouse(along(t, &[(0.0, 250.0, 60.0), (1.5, 236.0, kOne[1] + kOne[3] - 2.0), (2.4, b.0, b.1), (3.2, b.0, b.1), (3.8, 190.0, 70.0)]), &[], t);
        }
        Story::HideWhen => {
            p.monitor(kOne, 1.0);
            let (down, full) = (way(t, 1.5, 0.8), way(t, 3.4, 0.35));
            let r = mix(mix(on(kOne, 60.0, 12.0, 120.0, 76.0), on(kOne, 76.0, 62.0, 120.0, 76.0), down), kOne, full);
            p.window(r, kBlue, 1.0, true);
            let gone = match v { 0 => 1.0, 1 => way(t, 2.0, 0.3), _ => way(t, 3.4, 0.3) };
            p.bar(kOne, &[btn(kBlue, true, 0.0), btn(kOrange, false, 0.0), btn(kGreen, false, 0.0)], 0.92, gone, 0.0);
            let title = [r[0] + r[2] * 0.6, r[1] + 5.0];
            p.mouse(if t < 2.6 { (title[0], title[1]) } else { let k = way(t, 2.6, 0.5); let x = [r[0] + r[2] - 8.0, r[1] + 4.0]; if t < 3.4 { (title[0] + (x[0] - title[0]) * k, title[1] + (x[1] - title[1]) * k) } else { (kOne[0] + 188.0, kOne[1] + 66.0) } }, &[3.25], t);
        }
        Story::Reserve => {
            p.monitor(kOne, 1.0);
            let k = way(t, 1.2, 0.35);
            let r = mix(on(kOne, 40.0, 18.0, 140.0, 86.0), if yes { [kOne[0], kOne[1], kOne[2], kOne[3] - kBar] } else { kOne }, k);
            p.window(r, kBlue, 1.0, true);
            p.fill([r[0], r[1] + r[3] - 11.0, r[2], 11.0], 0.0, Color::rgb(208, 214, 226)); // its last line, which should not be lost
            p.fill([r[0] + 6.0, r[1] + r[3] - 7.5, 44.0, 4.0], 1.0, Color::rgb(120, 128, 146));
            p.fill([r[0] + r[2] - 40.0, r[1] + r[3] - 7.5, 32.0, 4.0], 1.0, Color::rgb(60, 176, 112));
            p.bar(kOne, &[btn(kBlue, true, 0.0), btn(kOrange, false, 0.0), btn(kGreen, false, 0.0)], if yes { 0.92 } else { 0.86 }, 0.0, 0.0);
            if t > 1.6 { let y = kOne[1] + kOne[3] - if yes { kBar + 11.0 } else { 11.0 }; p.line([kOne[0] + 1.0, y, kOne[2] - 2.0, 10.0], 1.0, seeing(if yes { Color::rgb(60, 176, 112) } else { Color::rgb(235, 90, 80) }, 0.5 + 0.5 * (t * 5.0).sin().abs()), 1.6); }
            p.mouse(along(t, &[(0.0, 230.0, 80.0), (0.9, 260.0, 27.0)]), &[1.1], t);
        }
        Story::Solid => {
            p.monitor(kOne, 1.0);
            let k = way(t, 1.2, 0.35) * (1.0 - way(t, 3.7, 0.35));
            p.window(mix(on(kOne, 50.0, 18.0, 130.0, 80.0), [kOne[0], kOne[1], kOne[2], kOne[3] - kBar], k), kBlue, 1.0, true);
            p.bar(kOne, &[btn(kBlue, true, 0.0), btn(kOrange, false, 0.0), btn(kGreen, false, 0.0)], 0.35 + if yes { 0.65 * k } else { 0.0 }, 0.0, 0.0);
        }
        Story::Faint => {
            p.monitor(kOne, 1.0);
            p.window(on(kOne, 40.0, 14.0, 160.0, 100.0), kBlue, 1.0, true);
            let k = way(t, 1.4, 0.3) * (1.0 - way(t, 3.3, 0.5));
            p.bar(kOne, &[btn(kBlue, true, 0.0), btn(kOrange, false, during(t, 1.4, 3.1)), btn(kGreen, false, 0.0)], 0.10 + 0.82 * k, 0.0, 0.0);
            let b = buttonAt(kOne, 1, 3);
            p.mouse(along(t, &[(0.0, 250.0, 60.0), (1.4, b.0, b.1 - 1.0), (3.0, b.0, b.1 - 1.0), (3.8, 280.0, 60.0)]), &[], t);
        }
        Story::Group | Story::GroupClick => {
            p.monitor(kOne, 1.0);
            let shades = [kBlue, Color::rgb(40, 96, 205), Color::rgb(120, 180, 255)]; // three windows of one app
            let at = [on(kOne, 16.0, 12.0, 112.0, 74.0), on(kOne, 66.0, 26.0, 112.0, 74.0), on(kOne, 118.0, 42.0, 112.0, 74.0)];
            let one = s == Story::GroupClick || yes; // one button for all of them
            let list = s == Story::Group && yes || s == Story::GroupClick && v == 0;
            let mut order = vec![0usize, 1, 2]; // the last is in front
            let n = if one { 2 } else { 4 };
            let mut other = false; // the window of the other app is in front
            let clicks: Vec<f32>;
            let mut stops = vec![(0.0, 300.0, 40.0)];
            let b = buttonAt(kOne, if one { 0 } else { 1 }, n);
            stops.push((1.2, b.0, b.1 - 1.0));
            let picks = [kOne[0] + kOne[2] / 2.0 - 8.0, kOne[1] + kOne[3] - kBar - 24.0]; // the middle one of the small pictures
            if list { clicks = vec![1.3, 2.9]; stops.push((2.7, picks[0], picks[1])); if t > 3.0 { order = vec![0, 2, 1]; } }
            else if s == Story::Group { clicks = vec![1.6]; if t > 1.7 { order = vec![0, 2, 1]; } }
            else if v == 1 { clicks = vec![1.4, 2.4, 3.4]; for c in &clicks { if t > c + 0.05 { let f = order.remove(0); order.push(f); } } }
            else { clicks = vec![1.6]; order = vec![0, 2, 1]; other = t < 1.65; }
            let mine = on(kOne, 40.0, 20.0, 150.0, 92.0);
            if !other && s == Story::GroupClick && v == 2 { p.window(mine, kOrange, 1.0, false); }
            for (k, &i) in order.iter().enumerate() {
                p.window(at[i], shades[i], 1.0, k == 2 && !other);
                p.text(["1", "2", "3"][i], [at[i][0] + at[i][2] - 26.0, at[i][1] + at[i][3] - 26.0, 22.0, 22.0], 15.0, shades[i]);
            }
            if other { p.window(mine, kOrange, 1.0, true); }
            let hot = way(t, 1.0, 0.2) * if list { 1.0 - way(t, 2.0, 0.3) } else { 1.0 };
            let front = order[2];
            let all = if one { vec![Button { c: kBlue, on: !other, hot, open: 3 }, btn(kOrange, other, 0.0)] }
                      else { (0..3).map(|i| btn(shades[i], i == front, if i == 1 { hot } else { 0.0 })).chain([btn(kOrange, false, 0.0)]).collect() };
            p.bar(kOne, &all, 0.92, 0.0, 0.0);
            let k = if list { way(t, 1.4, 0.2) * (1.0 - way(t, 3.0, 0.2)) } else { 0.0 };
            if k > 0.0 {
                let q = [picks[0] - 66.0, kOne[1] + kOne[3] - kBar - 44.0 + 6.0 * (1.0 - k), 132.0, 40.0];
                p.fill(q, 4.0, seeing(Color::rgb(34, 37, 47), k));
                for i in 0..3 {
                    let r = [q[0] + 6.0 + 41.0 * i as f32, q[1] + 6.0, 38.0, 28.0];
                    if i == 1 && t > 2.5 { p.fill([r[0] - 2.5, r[1] - 2.5, 43.0, 33.0], 3.0, seeing(Color::rgb(255, 255, 255), 0.35 * k)); }
                    p.window(r, shades[i], k, true);
                    p.text(["1", "2", "3"][i], [r[0] + 20.0, r[1] + 12.0, 16.0, 16.0], 11.0, seeing(shades[i], k));
                }
            }
            p.mouse(along(t, &stops), &clicks, t);
        }
        Story::Middle => {
            let k = way(t, 1.6, 0.4);
            for m in [kLeft, kRight] { p.monitor(m, 1.0); }
            let r = on(kRight, 30.0, 14.0, 116.0, 76.0);
            let b = buttonAt(kRight, 0, 2);
            match v {
                0 => { p.window(r, kBlue, 1.0, k < 0.5); let n = on(kRight, 62.0, 28.0, 116.0, 76.0); p.window(mix([n[0] + 40.0, n[1] + 28.0, 36.0, 24.0], n, k), kBlue, k, true); }
                1 => p.window(mix(r, [r[0] + 12.0, r[1] + 8.0, r[2] - 24.0, r[3] - 16.0], k), kBlue, 1.0 - k, true),
                3 => p.window(mix(r, small(b), k), kBlue, 1.0 - k, true),
                4 => p.window(mix(r, on(kLeft, 30.0, 14.0, 116.0, 76.0), k), kBlue, 1.0, true),
                _ => p.window(r, kBlue, 1.0, true),
            }
            let gone = k > 0.5;
            let hot = way(t, 0.9, 0.2);
            p.bar(kLeft, &if v == 4 && gone { vec![btn(kGreen, false, 0.0), btn(kBlue, true, 0.0)] } else { vec![btn(kGreen, false, 0.0)] }, 0.9, 0.0, 0.0);
            let mut first = btn(kBlue, !gone || v == 0 || v == 2, hot);
            if v == 0 && gone { first.open = 2; }
            if v == 1 && gone { first.open = 0; }
            p.bar(kRight, &if v == 4 && gone { vec![btn(kOrange, false, 0.0)] } else { vec![first, btn(kOrange, false, 0.0)] }, 0.9, 0.0, 0.0);
            p.mouse(along(t, &[(0.0, 370.0, 70.0), (1.1, b.0, b.1 - 1.0)]), &[1.4], t);
            p.device(384.0, 100.0, during(t, 1.3, 1.6), 0.0);
        }
        Story::Wheel => {
            p.monitor(kOne, 1.0);
            let at = [on(kOne, 16.0, 12.0, 112.0, 76.0), on(kOne, 66.0, 24.0, 112.0, 76.0), on(kOne, 118.0, 40.0, 112.0, 76.0)];
            let c = [kBlue, kOrange, kGreen];
            let notches = [1.4, 2.1, 2.8, 3.5];
            let done = notches.iter().filter(|&&n| t > n).count();
            let turning = notches.iter().any(|n| (0.0..0.35).contains(&(t - n)));
            let up = if v == 3 { done % 2 == 0 } else { v != 1 || done < 3 }; // of the last notch
            let mut order = vec![0usize, 1, 2];
            let mut down = 0.0;
            if v == 2 { order.rotate_left(done % 3); }
            if v == 3 { order = vec![0, 2, 1]; for (i, n) in notches.iter().enumerate() { let k = way(t, n + 0.05, 0.3); down = if i % 2 == 0 { if t > *n { k } else { down } } else if t > *n { 1.0 - k } else { down }; } }
            let front = if v == 3 { if down > 0.5 { 2 } else { 1 } } else { order[2] };
            for &i in &order { let k = if v == 3 && i == 1 { down } else { 0.0 }; p.window(mix(at[i], small(buttonAt(kOne, i, 3)), k), c[i], 1.0 - k, i == front); }
            let b = buttonAt(kOne, 1, 3);
            p.bar(kOne, &[0, 1, 2].map(|i| btn(c[i], i == front, if i == 1 { way(t, 0.9, 0.2) } else { 0.0 })), 0.92, 0.0, 0.0);
            if v == 1 { // the display of the volume
                let k = way(t, 1.4, 0.2);
                let loud = (30.0 + [0.0, 12.0, 24.0, 36.0, 24.0][done] + 0.0) / 100.0;
                let q = [kOne[0] + kOne[2] / 2.0 - 48.0, kOne[1] + kOne[3] - kBar - 24.0, 96.0, 18.0];
                p.fill(q, 9.0, seeing(Color::rgb(34, 37, 47), k));
                p.fill([q[0] + 12.0, q[1] + 7.5, 72.0, 3.0], 1.5, seeing(Color::rgb(92, 98, 116), k));
                p.fill([q[0] + 12.0, q[1] + 7.5, 72.0 * loud, 3.0], 1.5, seeing(Color::rgb(110, 180, 255), k));
                p.fill([q[0] + 9.0 + 72.0 * loud, q[1] + 6.0, 6.0, 6.0], 3.0, seeing(Color::rgb(255, 255, 255), k));
            }
            p.mouse(along(t, &[(0.0, 290.0, 50.0), (1.1, b.0, b.1 - 1.0)]), &[], t);
            p.device(352.0, 64.0, 0.0, if turning { if up { 1.0 } else { -1.0 } } else { 0.0 });
        }
        Story::Preview => {
            p.monitor(kOne, 1.0);
            let picked = yes && t > 3.3;
            let (a, o) = (on(kOne, 26.0, 12.0, 130.0, 88.0), on(kOne, 92.0, 26.0, 134.0, 86.0));
            if picked { p.window(o, kOrange, 1.0, false); p.window(a, kBlue, 1.0, true); } else { p.window(a, kBlue, 1.0, false); p.window(o, kOrange, 1.0, true); }
            let b = buttonAt(kOne, 0, 3);
            p.bar(kOne, &[btn(kBlue, picked, way(t, 0.9, 0.2)), btn(kOrange, !picked, 0.0), btn(kGreen, false, 0.0)], 0.92, 0.0, 0.0);
            let k = if yes { way(t, 1.5, 0.2) * (1.0 - way(t, 3.4, 0.2)) } else { 0.0 };
            let q = [b.0 - 38.0, kOne[1] + kOne[3] - kBar - 60.0 + 6.0 * (1.0 - k), 76.0, 56.0];
            if k > 0.0 {
                p.fill(q, 4.0, seeing(Color::rgb(34, 37, 47), k));
                if t > 2.6 { p.line([q[0] + 1.0, q[1] + 1.0, 74.0, 54.0], 4.0, seeing(Color::rgb(110, 180, 255), k), 1.4); }
                p.window([q[0] + 6.0, q[1] + 9.0, 64.0, 41.0], kBlue, k, true);
            }
            let mut stops = vec![(0.0, 290.0, 50.0), (1.1, b.0, b.1 - 1.0)];
            if yes { stops.push((2.8, b.0 + 6.0, b.1 - 38.0)); }
            p.mouse(along(t, &stops), if yes { &[3.2] } else { &[] }, t);
        }
        Story::RuleSize => {
            for m in [kLeft, kRight] { p.monitor(m, 1.0); }
            let from = on(kLeft, 12.0, 12.0, 104.0, 66.0);
            let to = match v { 0 => on(kRight, 12.0, 12.0, 104.0, 66.0), 1 => on(kRight, 45.0, 21.0, 104.0, 66.0), _ => [kRight[0], kRight[1], kRight[2], kRight[3] - kBar] };
            let k = way(t, 1.3, 0.7);
            let gone = k > 0.5;
            p.bar(kLeft, &if gone { vec![] } else { vec![btn(kBlue, true, 0.0)] }, 0.9, 0.0, 0.0);
            p.bar(kRight, &if gone { vec![btn(kBlue, true, 0.0)] } else { vec![] }, 0.9, 0.0, 0.0);
            p.window(mix(from, to, k), kBlue, way(t, 0.3, 0.3), true);
        }
    }
}
