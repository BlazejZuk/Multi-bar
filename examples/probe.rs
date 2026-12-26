//! Port of test/probe.cpp
// probe list            every visible top-level window: class|title|rect|state|monitor
// probe click X Y [r|m] real mouse input;  probe drag X1 Y1 X2 Y2;  probe mons
// probe post CLASS MESSAGE WPARAM LPARAM: a message from a stranger to the first window of that class, and to message-only ones
// probe crash CLASS     lets the program of that window run into memory that is not there, as a real fault does
// probe during X Y TITLE A B: a click while that window comes to the front (below)
// probe pid CLASS       the number of the program that window belongs to
#![allow(non_snake_case)]
use rb::common::*;
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use windows::core::{w as wz, BOOL};
use windows::Win32::System::Threading::{CreateRemoteThread, OpenProcess, Sleep, PROCESS_ALL_ACCESS};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// One line for the output, in UTF-8
struct Line(String);
impl Line {
    fn new() -> Line { Line(String::new()) }
    fn t(mut self, t: &str) -> Line { self.0 += t; self }
    fn ls(self, t: &WString) -> Line { self.t(&t.text()) }
    fn print(self) { let _ = std::io::stdout().write_all(self.0.as_bytes()); }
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
        if *m == "post" || *m == "crash" || *m == "pid" {
            let mut h = FindWindowW(&v[2].h(), PCWSTR::null()).unwrap_or_default();
            if h.0.is_null() { h = FindWindowExW(Some(HWND_MESSAGE), None, &v[2].h(), PCWSTR::null()).unwrap_or_default(); }
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if *m == "post" { Line::new().t(if !h.0.is_null() && PostMessageW(Some(h), n(3) as u32, WPARAM(n(4) as usize), LPARAM(n(5) as isize)).is_ok() { "sent\r\n" } else { "not sent\r\n" }).print(); }
            if *m == "pid" { Line::new().t(&format!("{}\r\n", pid)).print(); }
            if *m == "crash" {
                if let Ok(p) = OpenProcess(PROCESS_ALL_ACCESS, false, pid) {
                    let nowhere: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32 = std::mem::transmute(16usize);
                    let _ = CreateRemoteThread(p, None, 0, Some(nowhere), None, 0, None);
                    let _ = CloseHandle(p);
                }
            }
        }
        if *m == "wheel" { to(n(2), n(3)); mouse_event(MOUSEEVENTF_WHEEL, 0, 0, n(4), 0); Sleep(100); } // wheel X Y <120 is one step up>
        if *m == "move" { to(n(2) - 3, n(3)); to(n(2), n(3)); }
        if *m == "click" {
            to(n(2), n(3));
            let is = |k: u8| c > 4 && v[4].first() == Some(&(k as u16));
            let d = if is(b'r') { MOUSEEVENTF_RIGHTDOWN } else if is(b'm') { MOUSEEVENTF_MIDDLEDOWN } else { MOUSEEVENTF_LEFTDOWN };
            mouse(d); Sleep(50); mouse(MOUSE_EVENT_FLAGS(d.0 * 2)); Sleep(100);
        }
        if *m == "during" { // during <x> <y> <title> <ms> <ms>: brings that window to the front, clicks the first time later and holds the button for the second time; before 0 the button goes down first
            to(n(2), n(3));
            let front = || { let _ = SetForegroundWindow(FindWindowW(wz!("TestApp"), &v[4].h()).unwrap_or_default()); };
            if n(5) > 0 { front(); Sleep(n(5) as u32); }
            mouse(MOUSEEVENTF_LEFTDOWN);
            if n(5) <= 0 { front(); }
            Sleep(n(6) as u32); mouse(MOUSEEVENTF_LEFTUP); Sleep(100);
        }
        if *m == "drag" {
            let (a, b, x, y) = (n(2), n(3), n(4), n(5));
            to(a, b); mouse(MOUSEEVENTF_LEFTDOWN);
            for i in 1..=10 { to(a + (x - a) * i / 10, b + (y - b) * i / 10); }
            mouse(MOUSEEVENTF_LEFTUP); Sleep(100);
        }
    }
}
