//! Port of src/calendar.cpp
//! The calendar that opens at the clock, on the monitor of its bar.
use crate::common::*;
use windows::Win32::Globalization::*;
use windows::Win32::UI::Accessibility::{ROLE_SYSTEM_LISTITEM, ROLE_SYSTEM_PUSHBUTTON};
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_NEXT, VK_PRIOR};
use windows::Win32::System::SystemInformation::GetLocalTime;

static g_month: G<i32> = G::new(0); // the month that is shown
static g_year: G<i32> = G::new(0);
static g_days: G<[RECT; 42]> = G::new([rc(0, 0, 0, 0); 42]);
static g_back: G<RECT> = G::new(rc(0, 0, 0, 0));
static g_next: G<RECT> = G::new(rc(0, 0, 0, 0));
static g_title: G<RECT> = G::new(rc(0, 0, 0, 0));
static g_link: G<RECT> = G::new(rc(0, 0, 0, 0));
static g_first: G<SYSTEMTIME> = G::new(SYSTEMTIME { wYear: 0, wMonth: 0, wDayOfWeek: 0, wDay: 0, wHour: 0, wMinute: 0, wSecond: 0, wMilliseconds: 0 }); // the day in the upper left
fn px(v: i32) -> i32 { panelPx(v) }
fn in_(r: &RECT) -> bool { let p = panelMouse(); ptIn(r, p) }
fn dayOf(year: i32, month: i32, day: i32) -> SYSTEMTIME { SYSTEMTIME { wYear: year as u16, wMonth: month as u16, wDay: day as u16, ..Default::default() } }

fn date(t: &SYSTEMTIME, format: Option<&str>) -> WString {
    let mut b = [0u16; 100];
    let (locale, f) = (dateLocale().map(|l| w(l).z()), format.map(|f| w(f).z()));
    let p = |v: &Option<Vec<u16>>| PCWSTR(v.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()));
    unsafe { GetDateFormatEx(p(&locale), if format.is_some() { ENUM_DATE_FORMATS_FLAGS(0) } else { DATE_LONGDATE }, Some(t), p(&f), Some(&mut b), PCWSTR::null()); }
    WString::upTo0(&b)
}
fn today() -> SYSTEMTIME {
    let t = unsafe { GetLocalTime() };
    addDays(&dayOf(t.wYear as i32, t.wMonth as i32, t.wDay as i32), 0)
}
fn turn(months: i32) {
    let n = g_year.v() * 12 + g_month.v() - 1 + months;
    if n < 1700 * 12 || n > 9000 * 12 { return; }
    g_year.set(n / 12);
    g_month.set(n % 12 + 1);
    panelPlace();
}
fn open(_: HWND) {
    let t = today();
    g_year.set(t.wYear as i32);
    g_month.set(t.wMonth as i32);
    panelPlace();
}
fn close() {}

fn build() -> SIZE {
    let (cell, high, left, top) = (px(36), px(32), px(8) + px(30), px(88));
    let wide = left + 7 * cell + px(10);
    let mut monday = [0u16; 2]; // the first day of a week: 0 is Monday, 6 is Sunday. A DWORD, given as two letters
    unsafe { GetLocaleInfoEx(PCWSTR::null() /* LOCALE_NAME_USER_DEFAULT */, LOCALE_IFIRSTDAYOFWEEK | LOCALE_RETURN_NUMBER, Some(&mut monday)); }
    let monday = monday[0] as u32 | (monday[1] as u32) << 16;
    let one = addDays(&dayOf(g_year.v(), g_month.v(), 1), 0);
    g_first.set(addDays(&one, -(((one.wDayOfWeek as i32 + 6) % 7 - monday as i32 + 7) % 7)));
    for i in 0..42i32 { g_days.get()[i as usize] = rc(left + i % 7 * cell, top + i / 7 * high, left + (i % 7 + 1) * cell, top + (i / 7 + 1) * high); }
    let next = rc(wide - px(44), px(34), wide - px(12), px(64));
    let back = rc(next.left - px(34), next.top, next.left - px(2), next.bottom);
    g_next.set(next);
    g_back.set(back);
    g_title.set(rc(px(10), next.top, back.left - px(6), next.bottom));
    let y = top + 6 * high + px(13);
    g_link.set(rc(px(8), y, wide - px(8), y + px(34)));
    sz(wide, y + px(42))
}
fn distance(days: i32) -> WString {
    let n = days.abs();
    if n == 0 { return tr("today"); }
    let t = if n >= 14 && n % 7 == 0 { trCount(n / 7, "%1 week|%1 weeks") } else { trCount(n, "%1 day|%1 days") };
    tr1(if days > 0 { "in %1" } else { "%1 ago" }, t)
}
fn paint(g: &Graphics, c: &RECT) {
    let t = g_theme.v();
    let font = popupFont();
    let now = today();
    let (days, first, month) = (*g_days.get(), g_first.v(), g_month.v());
    let (title, link) = (g_title.v(), g_link.v());
    let mut hot = -1;
    for i in 0..42 { if in_(&days[i as usize]) { hot = i; } }
    let told = if hot >= 0 { addDays(&first, hot) } else { now };
    let mut line = date(&told, None);
    let away = daysBetween(&now, &told);
    if away != 0 { line += w(", ") + distance(away); }
    drawText(g, line, &rc(px(14), px(8), c.right - px(10), px(32)), &font, px(12) as f32, false, t.accent, 0, false);
    if in_(&title) { fillRound(g, &title, px(5) as f32, t.hover); }
    drawText(g, date(&dayOf(g_year.v(), month, 1), Some("MMMM yyyy")), &rc(title.left + px(4), title.top, title.right, title.bottom), &font, px(15) as f32, true, t.text, 0, false);
    let pen = Pen::new(t.text, px(3) as f32 / 2.0);
    pen.SetStartCap(LineCapRound);
    pen.SetEndCap(LineCapRound);
    for side in [-1, 1] {
        let r = if side < 0 { g_back.v() } else { g_next.v() };
        if in_(&r) { fillRound(g, &r, px(5) as f32, t.hover); }
        let (x, y, d) = ((r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0, px(5) as f32 * 0.9);
        let side = side as f32;
        let p = [PointF::new(x - side * d / 2.0, y - d), PointF::new(x + side * d / 2.0, y), PointF::new(x - side * d / 2.0, y + d)];
        g.DrawLines(&pen, &p);
    }
    for i in 0..7 {
        let r = days[i as usize];
        drawText(g, date(&addDays(&first, i), Some("ddd")), &rc(r.left - px(4), r.top - px(24), r.right + px(4), r.top), &font, px(11) as f32, false, t.dim, 1, false);
    }
    for i in 0..42 {
        let d = addDays(&first, i);
        let r = days[i as usize];
        let (is, other) = (daysBetween(&now, &d) == 0, d.wMonth as i32 != month);
        if i % 7 == 0 { drawText(g, ws!("{}", weekOf(&addDays(&d, 3))), &rc(px(6), r.top, r.left - px(4), r.bottom), &font, px(10) as f32, false, t.dim, 1, false); }
        let q = rc(r.left + px(2), r.top + px(1), r.right - px(2), r.bottom - px(1));
        if is { fillRound(g, &q, px(6) as f32, t.accent); }
        else if i == hot { fillRound(g, &q, px(6) as f32, t.hover); }
        // Dark on a light accent, light on a dark one.
        let bright = (t.accent.GetR() * 299 + t.accent.GetG() * 587 + t.accent.GetB() * 114) / 1000;
        drawText(g, ws!("{}", d.wDay), &r, &font, px(12) as f32, is, if is { if bright > 140 { Color::rgb(20, 20, 20) } else { Color::rgb(255, 255, 255) } } else if other { t.dim } else { t.text }, 1, false);
    }
    let edge = Pen::new(g_theme.v().line, 1.0);
    g.DrawLine(&edge, px(12), link.top - px(6), c.right - px(12), link.top - px(6));
    if in_(&link) { fillRound(g, &link, px(5) as f32, t.hover); }
    drawText(g, tr("Notifications"), &rc(link.left + px(8), link.top, link.right, link.bottom), &font, px(12) as f32, false, t.text, 0, false);
}

fn down(_: POINT) {}
fn move_(_: POINT) {}
fn up(p: POINT) {
    if ptIn(&g_back.v(), p) { turn(-1); }
    else if ptIn(&g_next.v(), p) { turn(1); }
    else if ptIn(&g_title.v(), p) { open(HWND::default()); } // back to this month
    else if ptIn(&g_link.v(), p) { panelNotes(); }
}
fn wheel(_: POINT, steps: i32) { turn(-steps); }
fn parts() -> Vec<Told> {
    let button = |r: RECT, name: WString| Told { rc: r, role: ROLE_SYSTEM_PUSHBUTTON, state: ABLE, name, does: "Press", ..Told::default() };
    let (first, now) = (g_first.v(), today());
    let mut all = vec![
        Told { about: tr("Back to this month"), ..button(g_title.v(), date(&dayOf(g_year.v(), g_month.v(), 1), Some("MMMM yyyy"))) },
        button(g_back.v(), tr("Previous month")),
        button(g_next.v(), tr("Next month")),
    ];
    for i in 0..42 {
        let d = addDays(&first, i);
        let is = daysBetween(&now, &d);
        all.push(Told { rc: g_days.get()[i as usize], role: ROLE_SYSTEM_LISTITEM, state: ABLE | if is == 0 { STATE_SYSTEM_SELECTED } else { 0 }, name: date(&d, None), about: distance(is), ..Told::default() });
    }
    all.push(button(g_link.v(), tr("Notifications")));
    all
}
fn key(_: i32, key: VIRTUAL_KEY) -> bool {
    match key { VK_PRIOR => turn(-1), VK_NEXT => turn(1), _ => return false }
    true
}
pub static kCalendarPanel: PanelKind = PanelKind { name: "Calendar", parts, key, open: Some(open), close: Some(close), build: Some(build), paint: Some(paint), down: Some(down), move_: Some(move_), up: Some(up), wheel: Some(wheel) };
