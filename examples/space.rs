//! Port of test/space.cpp
// Asks real Windows two questions that its documentation leaves open. Run it while Multi-bar runs
// with its standard design:   space <testapp.exe> [space] [quick]
//   space  how long a changed work area lasts, with and without telling other programs
//   quick  whether quick settings can be moved to the other monitor
// Everything is put back at the end; nothing is saved anywhere.
#![allow(non_snake_case, non_upper_case_globals)]
use mb::common::*;
use std::ffi::c_void;
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use windows::core::{w as wz, BOOL};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{CreateProcessW, Sleep, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, STARTUPINFOW};
use windows::Win32::UI::HiDpi::{GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

static g_mons: G<Vec<HMONITOR>> = G::new(Vec::new());
macro_rules! printf { ($($t:tt)*) => { let _ = std::io::stdout().write_all(format!($($t)*).as_bytes()); } } // the ends of lines are \r\n, as C++ writes them
fn flush() { let _ = std::io::stdout().flush(); }
fn info(m: HMONITOR) -> MONITORINFO { let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; unsafe { let _ = GetMonitorInfoW(m, &mut i); } i }
fn print(what: &str, r: &RECT) { printf!("{} {},{} to {},{}\r\n", what, r.left, r.top, r.right, r.bottom); flush(); }
fn windowRect(h: HWND, r: &mut RECT) { unsafe { let _ = GetWindowRect(h, r); } }
fn passed(t: u32) -> u32 { unsafe { GetTickCount() }.wrapping_sub(t) }
fn setArea(r: &RECT, flags: SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS) -> bool { let mut x = *r; unsafe { SystemParametersInfoW(SPI_SETWORKAREA, 0, Some(&mut x as *mut RECT as *mut c_void), flags).is_ok() } }
fn watch(m: HMONITOR, ms: i32) { // every change, with its time
    let mut last = info(m).rcWork;
    printf!("    at once: "); print("", &last);
    let t = unsafe { GetTickCount() };
    while (passed(t) as i32) < ms {
        unsafe { Sleep(5); }
        let r = info(m).rcWork;
        if r != last { printf!("    after {} ms: ", passed(t)); print("", &r); last = r; }
    }
}
fn maximized(app: &WString, mon: &RECT, name: &str) -> HWND {
    let c = w("\"") + app + "\" " + name + ws!(" {} {} aware max", mon.left + 200, mon.top + 200);
    let mut c = c.z();
    let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut pi = PROCESS_INFORMATION::default();
    unsafe {
        if CreateProcessW(PCWSTR::null(), Some(PWSTR(c.as_mut_ptr())), None, None, false, PROCESS_CREATION_FLAGS(0), None, PCWSTR::null(), &si, &mut pi).is_err() { return HWND::default(); }
        let _ = CloseHandle(pi.hThread); let _ = CloseHandle(pi.hProcess);
        let mut h = HWND::default();
        for _ in 0..60 { if !h.0.is_null() { break; } Sleep(50); h = FindWindowW(wz!("TestApp"), &w(name).h()).unwrap_or_default(); }
        Sleep(500);
        h
    }
}
fn space(app: &WString) {
    for m in g_mons.get().iter().copied() {
        let was = info(m);
        print("monitor", &was.rcMonitor); print("  work area", &was.rcWork);
        let (mut top, mut thick) = (was.rcMonitor, was.rcMonitor);
        top.top += 60; thick.bottom -= 140;
        let before = maximized(app, &was.rcMonitor, "Before");
        for flags in [SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0), SPIF_SENDCHANGE] {
            for (n, r) in [top, thick].iter().enumerate() {
                printf!("  {}, {}\r\n", if n != 0 { "thick bar" } else { "top bar" }, if flags.0 != 0 { "telling everyone" } else { "quietly" });
                printf!("    ok {}\r\n", setArea(r, flags) as i32);
                watch(m, 2500);
                let mut w = RECT::default();
                windowRect(before, &mut w); print("    a window that was maximized already:", &w);
                let h = maximized(app, &was.rcMonitor, "After");
                windowRect(h, &mut w); print("    a window maximized now:", &w);
                unsafe {
                    if !h.0.is_null() { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
                    Sleep(400);
                }
                printf!("    then: "); print("", &info(m).rcWork);
            }
        }
        setArea(&was.rcWork, SPIF_SENDCHANGE);
        unsafe { Sleep(800); }
        print("  put back", &info(m).rcWork);
        unsafe {
            if !before.0.is_null() { let _ = PostMessageW(Some(before), WM_CLOSE, WPARAM(0), LPARAM(0)); }
            Sleep(500);
        }
    }
}
fn press(a: VIRTUAL_KEY, b: VIRTUAL_KEY) {
    let mut i: Vec<INPUT> = vec![];
    let mut add = |k: VIRTUAL_KEY, f: KEYBD_EVENT_FLAGS| {
        if k.0 == 0 { return; }
        let mut x = INPUT::default();
        x.r#type = INPUT_KEYBOARD; x.Anonymous.ki.wVk = k; x.Anonymous.ki.dwFlags = f;
        i.push(x);
    };
    add(a, KEYBD_EVENT_FLAGS(0)); add(b, KEYBD_EVENT_FLAGS(0)); add(b, KEYEVENTF_KEYUP); add(a, KEYEVENTF_KEYUP);
    unsafe { SendInput(&i, size_of::<INPUT>() as i32); }
}
fn centre() -> HWND {
    let h = unsafe { GetForegroundWindow() };
    let mut c = [0u16; 80];
    unsafe { GetClassNameW(h, &mut c); }
    if WString::upTo0(&c) == "ControlCenterWindow" { h } else { HWND::default() }
}
fn quick() {
    let mons = g_mons.get().clone();
    if mons.len() < 2 { return; }
    unsafe {
        press(VK_LWIN, VK_A);
        let mut h = HWND::default();
        for _ in 0..60 { if !h.0.is_null() { break; } Sleep(50); h = centre(); }
        if h.0.is_null() { printf!("quick settings did not come to the front\r\n"); return; }
        Sleep(600);
        let mut r = RECT::default();
        windowRect(h, &mut r);
        print("quick settings", &r);
        printf!("  style {:08x}, more {:08x}, dpi {}\r\n", GetWindowLongW(h, GWL_STYLE), GetWindowLongW(h, GWL_EXSTYLE), GetDpiForWindow(h));
        let now = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let to = if mons[0] == now { mons[1] } else { mons[0] };
        let (a, b) = (info(now), info(to));
        let (x, y) = (b.rcMonitor.right - (a.rcMonitor.right - r.left), b.rcMonitor.bottom - (a.rcMonitor.bottom - r.top));
        let ok = SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        printf!("  moving it to {},{}: ok {}, error {}\r\n", x, y, ok.is_ok() as i32, ok.map_or_else(|e| e.code().0 as u32 & 0xFFFF, |_| 0));
        let mut last = RECT::default();
        let t = GetTickCount();
        while passed(t) < 2000 {
            windowRect(h, &mut r);
            if r != last { printf!("  after {} ms: ", passed(t)); print("", &r); last = r; }
            Sleep(5);
        }
        printf!("  still open {}, dpi {}. LOOK AT THE SCREEN NOW: is it drawn there, whole?\r\n", (centre() == h) as i32, GetDpiForWindow(h));
        flush();
        Sleep(4000); // time for a picture
        press(VK_ESCAPE, VIRTUAL_KEY(0));
        Sleep(800);
        press(VK_LWIN, VK_A); // does it come back to where it was?
        Sleep(1500);
        h = centre();
        if !h.0.is_null() { windowRect(h, &mut r); print("  opened again:", &r); press(VK_ESCAPE, VIRTUAL_KEY(0)); }
    }
}
unsafe extern "system" fn each(h: HMONITOR, _: HDC, _: *mut RECT, _: LPARAM) -> BOOL { g_mons.get().push(h); BOOL(1) }
fn main() {
    let v: Vec<WString> = std::env::args_os().map(|a| WString(a.encode_wide().collect())).collect();
    if v.len() < 3 { printf!("space <testapp.exe> [space] [quick]\r\n"); flush(); std::process::exit(1); }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(0));
    }
    for a in &v[2..] {
        if *a == "space" { space(&v[1]); }
        if *a == "quick" { quick(); }
    }
}
