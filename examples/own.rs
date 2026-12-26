//! Port of test/own.cpp
// Checks the live values in the texts of own parts. Prints what is wrong and a count.
#![allow(non_snake_case, non_upper_case_globals, dead_code, unused, static_mut_refs)]
// #include "../src/own.cpp": the file itself, with these instead of the real ones
mod common {
    pub use rb::common::*;
    extern "C" { fn towlower(c: u16) -> u16; }
    pub fn hasPart(_: &Design, _: Kind) -> bool { true }
    pub fn lower(s: impl Ws) -> WString { let mut s = s.ws(); for c in s.0.iter_mut() { *c = unsafe { towlower(*c) }; } s }
    pub fn dateLocale() -> Option<&'static str> { None }
    pub static g_run: L<App> = L::new(App::default);
    pub static g_owner: G<WString> = G::new(WString::new());
    pub fn launchApp(a: &App, _: HMONITOR, owner: Option<&App>, _: Option<&[WString]>) { g_run.set(a.clone()); g_owner.set(owner.map_or(WString::new(), |o| o.target.clone())); }
}
#[path = "../src/own.rs"] mod own;
use common::*;
use own::{ownOpen, ownText};
use windows::Win32::System::Time::TzSpecificLocalTimeToSystemTime;

static bad: G<i32> = G::new(0);
static good: G<i32> = G::new(0);
fn is(got: impl Ws, want: impl Ws) { let (got, want) = (got.ws(), want.ws()); if got == want { good.set(good.v() + 1); return; } bad.set(bad.v() + 1); println!("got '{}', expected '{}'", got, want); }
fn day(wYear: u16, wMonth: u16, wDayOfWeek: u16, wDay: u16, wHour: u16, wMinute: u16, wSecond: u16, wMilliseconds: u16) -> SYSTEMTIME { SYSTEMTIME { wYear, wMonth, wDayOfWeek, wDay, wHour, wMinute, wSecond, wMilliseconds } }
fn main() {
    let mut s = Scene::default();
    s.now = day(2026, 12, 4, 24, 15, 7, 9, 0);
    s.load.cpu = 7; s.load.memory = 58; s.quick.volume = 45;
    fn t(s: &Scene, p: &str) -> WString { ownText(&w(p), s, false) }
    let utc = |s: &Scene| { let mut u = SYSTEMTIME::default(); let _ = unsafe { TzSpecificLocalTimeToSystemTime(None, &s.now, &mut u) }; u };
    let plus = |u: &SYSTEMTIME, h: i32| ws!("{:02}:{:02}", (u.wHour as i32 + h) % 24, u.wMinute);
    is(t(&s, "Week {week}"), "Week 52");
    s.now = day(2027, 1, 5, 1, 0, 0, 0, 0); is(t(&s, "{week}"), "53");
    s.now = day(2024, 12, 1, 30, 0, 0, 0, 0); is(t(&s, "{week}"), "1");
    s.now = day(2026, 12, 4, 24, 15, 7, 9, 0);
    is(t(&s, "{time HH:mm:ss}|{date yyyy}"), "15:07:09\n2026");
    is(t(&s, "a|b|c"), "a\nb|c");
    is(t(&s, "{days 2027-01-01} {days 2026-12-20} {days 2026-12-24}"), "8 4 0");
    is(t(&s, "{days soon} {nothing} {"), "{days soon} {nothing} {");
    is(t(&s, "{cpu} {memory} {volume} {battery}"), "7% 58% 45% \u{2013}");
    is(ownText(&w("{cpu}"), &s, true), "100%");
    let mut u = utc(&s);
    is(t(&s, "{time utc+9 HH:mm}"), plus(&u, 9));
    is(t(&s, "{time utc+99}"), "{time utc+99}");
    s.now = day(2026, 7, 3, 15, 12, 0, 0, 0); u = utc(&s); // summer there, winter below
    is(t(&s, "{time New York HH:mm}"), plus(&u, 20));
    s.now = day(2026, 1, 4, 15, 12, 0, 0, 0); u = utc(&s);
    is(t(&s, "{time new york HH:mm}"), plus(&u, 19));
    is(t(&s, "{time Tokyo HH:mm}"), plus(&u, 9));
    is(if t(&s, "{time Atlantis}").substrn(0, 1) == "{" { "kept" } else { "" }, "");
    is(t(&s, "{date yyyy}"), "2026");
    let run = |p: &str| { g_run.set(App::default()); ownOpen(&w(p), HMONITOR::default()); &g_run.get().target + "|" + &g_run.get().args };
    is(run("  notepad.exe a b "), "notepad.exe|a b");
    is(run("\"C:\\A b\\c.exe\"  -x y"), "C:\\A b\\c.exe|-x y");
    is(run("\"C:\\A b\\c.exe\""), "C:\\A b\\c.exe|");
    is(run("https://example.com/a b"), "https://example.com/a b|");
    is(run("www.example.com"), "https://www.example.com|");
    is(run("%windir%"), "C:\\windows|"); is(if g_owner.get().empty() { "none" } else { "explorer" }, "explorer");
    is(run("   "), "|");
    println!("own parts: {} right, {} wrong", good.v(), bad.v());
    std::process::exit(bad.v());
}
