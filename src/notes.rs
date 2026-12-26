//! The list of notifications that opens at the bell of the other monitors, because Windows shows its own on the
//! main monitor only. It is read when the list opens and forgotten when it closes; nothing of it is kept or logged.
use crate::common::*;
use crate::shell::monitorInfo;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::UI::Accessibility::ROLE_SYSTEM_PUSHBUTTON;
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_DOWN, VK_UP};
use windows::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx, ENUM_DATE_FORMATS_FLAGS, TIME_NOSECONDS};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

const kWide: i32 = 360;
#[derive(Clone)] struct Row { note: Note, name: WString, when: WString, title: i32, body: i32, rc: RECT } // title, body: their heights
static g_rows: List<Row> = List::new();
static g_from: G<i32> = G::new(0); // the row at the top
static g_shown: G<i32> = G::new(0);
static g_link: G<RECT> = G::new(rc(0, 0, 0, 0));
fn px(v: i32) -> i32 { panelPx(v) }

fn whenOf(t: u64) -> WString { // the time, and the day unless it was today
    let f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    let (mut utc, mut at) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    let (mut day, mut time) = ([0u16; 64], [0u16; 64]);
    unsafe {
        if FileTimeToSystemTime(&f, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut at).is_err() { return WString::new(); }
        GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(&at), PCWSTR::null(), Some(&mut time));
        let now = GetLocalTime();
        if (now.wYear, now.wMonth, now.wDay) == (at.wYear, at.wMonth, at.wDay) { return WString::upTo0(&time); }
        let (locale, form) = (dateLocale().map(|l| w(l).z()), w("d MMM").z());
        GetDateFormatEx(locale.as_ref().map_or(PCWSTR::null(), |l| PCWSTR(l.as_ptr())), ENUM_DATE_FORMATS_FLAGS(0), Some(&at), PCWSTR(form.as_ptr()), Some(&mut day), PCWSTR::null());
    }
    WString::upTo0(&day) + ", " + WString::upTo0(&time)
}

fn open(_: HWND) { g_from.set(0); panelPlace(); }
fn close() { g_rows.clear(); }
fn build() -> SIZE {
    let font = popupFont();
    let (wide, room) = (px(kWide), (px(kWide) - px(52) - px(16)) as f32);
    // As many as fit on two thirds of the monitor; the mouse wheel shows the others.
    let screen = monitorInfo(panelMonitor()).1.rcWork;
    let most = max(px(200), (screen.bottom - screen.top) * 2 / 3) - px(100);
    // Laid out beside the list: measuring a text calls Windows.
    let mut rows: Vec<Row> = g_rows.all().iter().map(|r| (**r).clone()).collect();
    for r in rows.iter_mut() {
        let lines = |t: &WString, size: i32, bold: bool| if t.empty() { 0 } else if measure(t, &font, px(size) as f32, bold).Width > room { 2 } else { 1 };
        r.title = lines(&r.note.title, 13, true) * px(18);
        r.body = lines(&r.note.text, 12, false) * px(17);
        r.rc = RECT::default();
    }
    let mut y = px(42);
    let mut shown = 0;
    for r in rows.iter_mut().skip(g_from.v() as usize) {
        let high = px(12) + px(18) + r.title + r.body;
        if shown > 0 && y - px(42) + high > most { break; }
        r.rc = rc(px(8), y, wide - px(8), y + high);
        y += high + px(4);
        shown += 1;
    }
    g_shown.set(shown);
    if rows.is_empty() { y += px(40); }
    y += px(9);
    g_rows.set(rows);
    g_link.set(rc(px(8), y, wide - px(8), y + px(34)));
    sz(wide, y + px(42))
}
fn paint(g: &Graphics, c: &RECT) {
    let t = g_theme.v();
    let font = popupFont();
    let mouse = panelMouse();
    drawText(g, tr("Notifications"), &rc(px(18), px(8), c.right - px(10), px(38)), &font, px(14) as f32, true, t.text, 0, false);
    let rows = g_rows.all();
    let (from, shown, n) = (g_from.v(), g_shown.v(), rows.len() as i32);
    if n > shown { drawText(g, ws!("{}\u{2013}{} / {}", from + 1, from + shown, n), &rc(px(18), px(8), c.right - px(18), px(38)), &font, px(11) as f32, false, t.dim, 2, false); }
    if n == 0 { drawText(g, tr("No notifications"), &rc(px(18), px(42), c.right - px(18), px(82)), &font, px(12) as f32, false, t.dim, 0, false); }
    for r in rows.iter().skip(from as usize).take(shown as usize) {
        let q = r.rc;
        if ptIn(&q, mouse) { fillRound(g, &q, px(5) as f32, t.hover); }
        if let Some(b) = appIcon(&r.note.app, 32) { g.DrawImageF(&b, RectF::new((q.left + px(10)) as f32, (q.top + px(10)) as f32, px(24) as f32, px(24) as f32)); }
        let (left, right, mut y) = (q.left + px(44), q.right - px(8), q.top + px(6));
        let wide = measure(&r.when, &font, px(11) as f32, false).Width.ceil() as i32;
        drawText(g, &r.name, &rc(left, y, right - wide - px(8), y + px(18)), &font, px(11) as f32, false, t.dim, 0, false);
        drawText(g, &r.when, &rc(right - wide - px(2), y, right, y + px(18)), &font, px(11) as f32, false, t.dim, 2, false);
        y += px(18);
        let draw = |s: &WString, q: RECT, size: i32, bold: bool, line: i32| if q.bottom - q.top > line { drawLines(g, s, &q, &font, px(size) as f32, bold, t.text) } else { drawText(g, s, &q, &font, px(size) as f32, bold, t.text, 0, false) };
        draw(&r.note.title, rc(left, y, right, y + r.title), 13, true, px(18));
        y += r.title;
        draw(&r.note.text, rc(left, y, right, y + r.body), 12, false, px(17));
    }
    let link = g_link.v();
    let edge = Pen::new(g_theme.v().line, 1.0);
    g.DrawLine(&edge, px(12), link.top - px(5), c.right - px(12), link.top - px(5));
    if ptIn(&link, mouse) { fillRound(g, &link, px(5) as f32, t.hover); }
    drawText(g, tr("Open on the main monitor"), &rc(link.left + px(10), link.top, link.right, link.bottom), &font, px(12) as f32, false, t.text, 0, false);
}
fn down(_: POINT) {}
fn move_(_: POINT) {}
fn up(p: POINT) {
    if ptIn(&g_link.v(), p) { panelClose(); notifySeen(); pressWinKey(b'N' as u16); return; }
    let Some(app) = g_rows.find(|r| ptIn(&r.rc, p)).map(|r| r.note.app.clone()) else { return };
    let mon = panelMonitor();
    panelClose();
    // Its window, the one on this monitor if it has several
    let mut to = None;
    for w in g_windows.all() { if sameApp(&app, &w.app) && (to.is_none() || w.mon == mon) { to = Some(w.hwnd); } }
    match to { Some(h) => activateWindow(h), None => launchApp(&app, mon, None, None) }
}
fn wheel(_: POINT, steps: i32) {
    if steps < 0 && g_from.v() + g_shown.v() >= g_rows.len() as i32 { return; }
    let to = max(0, min(g_from.v() - steps, g_rows.len() as i32 - 1));
    if to != g_from.v() { g_from.set(to); panelPlace(); }
}
fn parts() -> Vec<Told> {
    let button = |r: RECT, name: WString| Told { rc: r, role: ROLE_SYSTEM_PUSHBUTTON, state: ABLE, name, does: "Open", ..Told::default() };
    let mut all: Vec<Told> = g_rows.all().iter().skip(g_from.v() as usize).take(g_shown.v() as usize).map(|r| {
        let mut name = r.name.clone();
        for t in [&r.note.title, &r.note.text, &r.when] { if !t.empty() { name = name + ", " + t; } }
        button(r.rc, name)
    }).collect();
    if all.is_empty() { all.push(toldWords(&rc(px(18), px(42), px(kWide) - px(18), px(82)), tr("No notifications"))); }
    all.push(button(g_link.v(), tr("Open on the main monitor")));
    all
}
fn key(i: i32, key: VIRTUAL_KEY) -> bool { // at the ends of the list the next one comes in
    let (from, shown, n) = (g_from.v(), g_shown.v(), g_rows.len() as i32);
    if key == VK_DOWN && i == shown - 1 && from + shown < n { wheel(POINT::default(), -1); return true; }
    if key == VK_UP && i == 0 && from > 0 { wheel(POINT::default(), 1); return true; }
    false
}
static kNotesPanel: PanelKind = PanelKind { name: "Notifications", parts, key, open: Some(open), close: Some(close), build: Some(build), paint: Some(paint), down: Some(down), move_: Some(move_), up: Some(up), wheel: Some(wheel) };

/// A click on the bell, or on the link of our calendar. Windows' own list where it opens on this monitor anyway, when
/// the settings say so (windows), or when ours cannot be read.
pub fn notesOpen(windows: bool, mon: HMONITOR, dpi: u32, anchor: &RECT, edge: i32) {
    let main = mon == unsafe { MonitorFromPoint(pt(0, 0), MONITOR_DEFAULTTOPRIMARY) };
    let notes = if main || windows { None } else { readNotes() };
    if let Some(notes) = notes {
        panelToggle(&kNotesPanel, mon, dpi, anchor, edge); // this empties the rows of one that was open
        if !panelMonitor().0.is_null() {
            g_rows.set(notes.into_iter().map(|n| { let name = appName(&n.app); Row { name: if name.empty() { n.from.clone() } else { name }, when: whenOf(n.at), note: n, title: 0, body: 0, rc: RECT::default() } }).collect());
            panelPlace();
        }
        notifySeen();
        return;
    }
    panelClose();
    notifySeen();
    pressWinKey(b'N' as u16);
}
