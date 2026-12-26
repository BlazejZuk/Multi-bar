//! Port of test/probe.cpp
// probe list            every visible top-level window: class|title|rect|state|monitor
// probe click X Y [r|m] real mouse input;  probe drag X1 Y1 X2 Y2;  probe mons
#![allow(non_snake_case)]
use rb::common::*;
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use windows::core::{w as wz, BOOL};
use windows::Win32::System::Threading::Sleep;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// One printf of C++: a letter that does not fit into one byte ends it there, with what follows, as printf does with %ls
struct Line(Vec<u8>, bool);
impl Line {
    fn new() -> Line { Line(vec![], true) }
    fn t(mut self, t: &str) -> Line { if self.1 { self.0.extend(t.bytes()); } self }
    fn ls(mut self, t: &WString) -> Line { for &c in t.iter() { if c > 255 { self.1 = false; } if self.1 { self.0.push(c as u8); } } self }
    fn print(self) { let _ = std::io::stdout().write_all(&self.0); }
}
fn to(x: i32, y: i32) { unsafe { let _ = SetCursorPos(x, y); Sleep(60); } }
fn mouse(f: MOUSE_EVENT_FLAGS) { unsafe { mouse_event(f, 0, 0, 0, 0); } }
unsafe extern "system" fn list(h: HWND, _: LPARAM) -> BOOL {
    if !IsWindowVisible(h).as_bool() { return BOOL(1); }
    let (mut k, mut t, mut r) = ([0u16; 99], [0u16; 99], RECT::default());
    GetClassNameW(h, &mut k); GetWindowTextW(h, &mut t); let _ = GetWindowRect(h, &mut r);
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi);
    Line::new().ls(&WString::upTo0(&k)).t("|").ls(&WString::upTo0(&t)).t(&format!("|{},{},{},{}|{}{}{}|mon@{}\r\n", r.left, r.top, r.right, r.bottom,
        if IsIconic(h).as_bool() { "min" } else if IsZoomed(h).as_bool() { "max" } else { "normal" },
        if GetForegroundWindow() == h { " fg" } else { "" }, if GetWindowLongW(h, GWL_EXSTYLE) & 8 != 0 { " top" } else { "" }, mi.rcMonitor.left)).print();
    BOOL(1)
}
unsafe extern "system" fn mons(h: HMONITOR, _: HDC, _: *mut RECT, _: LPARAM) -> BOOL {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(h, &mut i);
    Line::new().t(&format!("{},{},{},{} work bottom {}\r\n", i.rcMonitor.left, i.rcMonitor.top, i.rcMonitor.right, i.rcMonitor.bottom, i.rcWork.bottom)).print();
    BOOL(1)
}
fn main() {
    let v: Vec<WString> = std::env::args_os().map(|a| WString(a.encode_wide().collect())).collect();
    let c = v.len();
    let m = &v[1];
    let n = |i: usize| v[i].toi();
    unsafe {
        if *m == "list" { let _ = EnumWindows(Some(list), LPARAM(0)); }
        if *m == "mons" { let _ = EnumDisplayMonitors(None, None, Some(mons), LPARAM(0)); }
        if *m == "put" { // put <title> <x> <y> <1 normal, 3 maximized, 6 minimized>: moves a window as Windows does when a monitor goes
            let h = FindWindowW(wz!("TestApp"), &v[2].h()).unwrap_or_default();
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(h, None, n(3), n(4), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            if n(5) != 1 { let _ = ShowWindow(h, if n(5) == 3 { SW_MAXIMIZE } else { SW_MINIMIZE }); }
        }
        if *m == "move" { to(n(2) - 3, n(3)); to(n(2), n(3)); }
        if *m == "click" {
            to(n(2), n(3));
            let is = |k: u8| c > 4 && v[4].first() == Some(&(k as u16));
            let d = if is(b'r') { MOUSEEVENTF_RIGHTDOWN } else if is(b'm') { MOUSEEVENTF_MIDDLEDOWN } else { MOUSEEVENTF_LEFTDOWN };
            mouse(d); Sleep(50); mouse(MOUSE_EVENT_FLAGS(d.0 * 2)); Sleep(100);
        }
        if *m == "drag" {
            let (a, b, x, y) = (n(2), n(3), n(4), n(5));
            to(a, b); mouse(MOUSEEVENTF_LEFTDOWN);
            for i in 1..=10 { to(a + (x - a) * i / 10, b + (y - b) * i / 10); }
            mouse(MOUSEEVENTF_LEFTUP); Sleep(100);
        }
    }
}
