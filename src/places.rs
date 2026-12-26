//! Port of src/places.cpp
//! Puts windows back when their monitor returns. When a monitor is switched off, falls asleep or
//! loses its signal, Windows moves its windows to another one, and not all of them come back.
//! So the place of every window is remembered for each arrangement of monitors.
use crate::common::*;
use windows::core::BOOL;
use windows::Win32::Storage::FileSystem::{GetFileAttributesW, INVALID_FILE_ATTRIBUTES};
use windows::Win32::System::Environment::GetEnvironmentVariableW;
use windows::Win32::System::SystemInformation::GetTickCount64;

#[derive(Clone, Copy, Default)] struct Place { pid: u32, monitor: RECT, rc: RECT, wp: WINDOWPLACEMENT }
struct Arrangement { monitors: Vec<RECT>, places: BTreeMap<usize, Place> } // places: by HWND
static g_arrangements: G<Vec<Arrangement>> = G::new(Vec::new());

fn monitorsNow() -> Vec<RECT> {
    unsafe extern "system" fn each(_: HMONITOR, _: HDC, r: *mut RECT, p: LPARAM) -> BOOL { (*(p.0 as *mut Vec<RECT>)).push(*r); true.into() }
    let mut v: Vec<RECT> = vec![];
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut v as *mut _ as isize)); }
    v.sort_by_key(|r| (r.left, r.top));
    // For tests, which have a settings folder of their own: a file there pretends that the last monitor is off.
    static testing: L<bool> = L::new(|| unsafe { GetEnvironmentVariableW(&w("RUSTYBAR_HOME").h(), None) > 0 });
    if *testing.get() && v.len() > 1 && unsafe { GetFileAttributesW(&(dataDir() + "\\off.txt").h()) } != INVALID_FILE_ATTRIBUTES { v.pop(); }
    v
}
fn same(a: &[RECT], b: &[RECT]) -> bool { a.len() == b.len() && a.iter().zip(b).all(|(x, y)| sameRect(x, y)) }
fn monitorInfo(m: HMONITOR) -> Option<MONITORINFOEXW> {
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if unsafe { GetMonitorInfoW(m, &mut mi as *mut _ as *mut MONITORINFO) }.as_bool() { Some(mi) } else { None }
}

fn remember() -> BTreeMap<usize, Place> {
    let mut now = BTreeMap::new();
    for w in g_windows.get().iter() {
        let mut p = Place::default();
        p.wp.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        let Some(mi) = monitorInfo(monitorOf(w.hwnd)) else { continue };
        unsafe {
            if GetWindowPlacement(w.hwnd, &mut p.wp).is_err() || GetWindowRect(w.hwnd, &mut p.rc).is_err() { continue; }
            GetWindowThreadProcessId(w.hwnd, Some(&mut p.pid));
        }
        p.monitor = mi.monitorInfo.rcMonitor;
        now.insert(w.hwnd.0 as usize, p);
    }
    now
}

fn putBack(places: &BTreeMap<usize, Place>) {
    let (mut back, mut stayed) = (0, 0);
    for (&key, p) in places {
        let h = HWND(key as *mut _);
        let mut pid = 0u32;
        unsafe {
            if GetWindowThreadProcessId(h, Some(&mut pid)) == 0 || pid != p.pid || !isAppWindow(h, true) || IsHungAppWindow(h).as_bool() { continue; }
            let Some(is) = monitorInfo(monitorOf(h)) else { continue };
            let is = is.monitorInfo.rcMonitor;
            if sameRect(&is, &p.monitor) { continue; }
            let to = MonitorFromRect(&p.monitor, MONITOR_DEFAULTTONULL);
            if to.0.is_null() { continue; }
            let Some(was) = monitorInfo(to) else { continue };
            let mut r = RECT::default();
            if g_designs.get().of(&stableId(&WString::upTo0(&was.szDevice))).comeback == 0 || GetWindowRect(h, &mut r).is_err() { continue; }
            // A game that fills the screen chose its monitor itself.
            if sameRect(&r, &is) && GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0 { continue; }
            let ok;
            if IsIconic(h).as_bool() { // stays minimized, but comes back in its old place
                let mut wp = p.wp;
                wp.showCmd = SW_SHOWMINNOACTIVE.0 as u32;
                ok = SetWindowPlacement(h, &wp).is_ok();
                if let Some(w) = findWin(h) { w.moved = GetTickCount64(); }
            } else {
                ok = moveToMonitor(h, to);
                if ok && !IsZoomed(h).as_bool() && p.wp.showCmd == SW_SHOWNORMAL.0 as u32 {
                    let _ = SetWindowPos(h, None, p.rc.left, p.rc.top, p.rc.right - p.rc.left, p.rc.bottom - p.rc.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
                }
            }
            if ok { back += 1; } else { stayed += 1; }
        }
    }
    logf!("monitors are as before: {} windows put back, {} could not be moved", back, stayed);
}

pub fn placesTick() {
    static last: G<Vec<RECT>> = G::new(Vec::new());
    static changed: G<u64> = G::new(0);
    static noted: G<u64> = G::new(0);
    let tick = || unsafe { GetTickCount64() };
    let now = monitorsNow();
    if !same(&now, last.get()) {
        if !last.get().is_empty() { changed.set(tick()); logf!("monitors: {} now, {} before", now.len() as i32, last.get().len() as i32); }
        last.set(now.clone());
    }
    // Windows and the programs themselves come first, so that only what they leave out is moved.
    if now.is_empty() || (changed.v() != 0 && tick().wrapping_sub(changed.v()) < 4000) { return; }
    let find = || g_arrangements.get().iter().position(|x| same(&x.monitors, &now));
    if let Some(a) = find() {
        if changed.v() != 0 { let places = g_arrangements.get()[a].places.clone(); putBack(&places); } // a copy: windows move meanwhile
    } else {
        if g_arrangements.get().len() > 7 { g_arrangements.get().remove(0); }
        g_arrangements.get().push(Arrangement { monitors: now.clone(), places: BTreeMap::new() });
    }
    if changed.v() != 0 || tick().wrapping_sub(noted.v()) > 1900 {
        noted.set(tick());
        let places = remember();
        if let Some(a) = find() { g_arrangements.get()[a].places = places; }
    }
    changed.set(0);
}
