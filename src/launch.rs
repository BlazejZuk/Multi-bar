//! Port of src/launch.cpp
//! Makes apps open on the monitor they were started from. Windows gives no
//! dependable way to ask for that, so RustyBar watches for the new window and
//! moves it if it turns up on the wrong monitor.
use crate::common::*;
use std::ops::Bound::{Excluded, Unbounded};
use windows::core::BOOL;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Storage::FileSystem::{CreateFileW, DeleteFileW, GetFileSize, MoveFileExW, ReadFile, WriteFile, CREATE_ALWAYS, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_MODE, FILE_SHARE_READ, MOVEFILE_REPLACE_EXISTING, OPEN_EXISTING};
use windows::Win32::System::Com::{CoAllowSetForegroundWindow, CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentProcessId, GetCurrentThreadId, GetProcessId, WaitForSingleObject};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Controls::LVM_GETSELECTEDCOUNT;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetDoubleClickTime, SendInput, INPUT, INPUT_KEYBOARD, INPUT_MOUSE, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_ESCAPE, VK_LBUTTON, VK_LWIN, VK_MENU, VK_RBUTTON, VK_RWIN};
use windows::Win32::UI::Shell::{ApplicationActivationManager, IApplicationActivationManager, IShellItem, IShellItemArray, SHCreateItemFromParsingName, SHCreateShellItemArrayFromShellItem, FOLDERID_LocalAppData, SEE_MASK_HMONITOR, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};

const NO_WINDOW: HWND = HWND(std::ptr::null_mut());
const NO_MONITOR: HMONITOR = HMONITOR(std::ptr::null_mut());
const NO_HANDLE: HANDLE = HANDLE(std::ptr::null_mut());

// Handles have no order in Rust; sets and maps of windows have them as numbers, in the order of std::set<HWND>.
fn key(h: HWND) -> usize { h.0 as usize }
fn windowOf(k: usize) -> HWND { HWND(k as *mut _) }
// GetAsyncKeyState(k) & 0x8000
fn held(k: VIRTUAL_KEY) -> bool { unsafe { GetAsyncKeyState(k.0 as i32) as u16 & 0x8000 != 0 } }
fn ticks() -> u64 { unsafe { GetTickCount64() } }
fn infoOf(m: HMONITOR, mi: &mut MONITORINFO) -> bool { mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32; unsafe { GetMonitorInfoW(m, mi).as_bool() } }

struct Launch {
    id: u32,
    app: App,
    pid: u32,
    proc: HANDLE,           // kept until the launch is forgotten
    exitedAt: u64,
    from: HMONITOR, mon: HMONITOR, // of the bar that was used, and where the window goes: null, it decides itself
    size: i32,              // one of appPlaces()
    started: u64, deadline: u64,
    before: BTreeSet<usize>, // windows that were already open
    existing: HWND,         // an old window the app brought forward instead
    existingAt: u64,
    placed: bool,
    owner: u32,             // the program of its first window
    front: HWND,            // what was in front when the user asked for the app
}
static g_launches: G<Vec<Launch>> = G::new(Vec::new());
struct Started { id: u32, error: u32, ok: bool, proc: HANDLE } // what became of it
static g_became: Parcels<Started> = Parcels::new();

#[derive(Clone, Copy)]
struct Hold { mon: HMONITOR, until: u64, how: i32, again: i32, at: u64, most: i32 } // how: as in place(); its size is checked again a few times. most: how often it may be maximized again, 0 if it was not
static g_pressed: G<u64> = G::new(0); // when a mouse button or the Windows key was last seen down
static g_holds: G<BTreeMap<usize, Hold>> = G::new(BTreeMap::new()); // windows to keep in place while they finish starting

// After the Start menu was used on a monitor, the next new window belongs there.
static g_startMon: G<HMONITOR> = G::new(NO_MONITOR);
static g_startUntil: G<u64> = G::new(0);
static g_startBefore: G<BTreeSet<usize>> = G::new(BTreeSet::new());
static g_startIgnored: G<u64> = G::new(0);     // Windows can still report Start after we closed it: not a new use of it
static g_fromDesktop: G<bool> = G::new(false); // it was the desktop, not Start
static g_desktop: G<HWND> = G::new(NO_WINDOW);

// Windows that have been seen. An app's own monitor counts only for new ones: later a window
// is where the person put it, also after it was hidden or on another virtual desktop.
static g_known: G<BTreeSet<usize>> = G::new(BTreeSet::new());
static g_knowing: G<bool> = G::new(false);
static g_fronts: G<[HWND; 2]> = G::new([NO_WINDOW; 2]); // the windows in front, now and before

fn appWindowsNow() -> BTreeSet<usize> {
    let mut s: BTreeSet<usize> = BTreeSet::new();
    unsafe extern "system" fn one(h: HWND, p: LPARAM) -> BOOL {
        if isAppWindow(h, false) { (*(p.0 as *mut BTreeSet<usize>)).insert(key(h)); }
        TRUE
    }
    unsafe { let _ = EnumWindows(Some(one), LPARAM(&mut s as *mut BTreeSet<usize> as isize)); }
    s
}

fn startedBy(mut pid: u32, ancestor: u32) -> bool {
    if ancestor == 0 { return false; }
    let mut parent: BTreeMap<u32, u32> = BTreeMap::new();
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut e = PROCESSENTRY32W::default();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(s, &mut e).is_ok();
        while ok { parent.insert(e.th32ProcessID, e.th32ParentProcessID); ok = Process32NextW(s, &mut e).is_ok(); }
        let _ = CloseHandle(s);
    }
    let mut i = 0;
    while i < 8 && pid != 0 {
        if pid == ancestor { return true; }
        let Some(&up) = parent.get(&pid) else { return false };
        pid = up;
        i += 1;
    }
    false
}

// Store apps cannot be given files on a command line. This is how Explorer does it.
fn openInStoreApp(id: WString, files: Vec<WString>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut hr: i32 = 0;
        match CoCreateInstance::<_, IApplicationActivationManager>(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER) {
            Err(e) => hr = e.code().0,
            Ok(am) => {
                let _ = CoAllowSetForegroundWindow(&am, None);
                for f in &files {
                    let mut si: Option<IShellItem> = None;
                    let mut arr: Option<IShellItemArray> = None;
                    hr = match SHCreateItemFromParsingName::<_, _, IShellItem>(&f.h(), None) { Ok(x) => { si = Some(x); 0 } Err(e) => e.code().0 };
                    if hr >= 0 { hr = match SHCreateShellItemArrayFromShellItem::<_, IShellItemArray>(si.as_ref()) { Ok(x) => { arr = Some(x); 0 } Err(e) => e.code().0 }; }
                    if hr >= 0 { hr = match am.ActivateForFile(&id.h(), arr.as_ref(), PCWSTR::null()) { Ok(_) => 0, Err(e) => e.code().0 }; }
                    drop(arr);
                    drop(si);
                }
                drop(am); // before CoUninitialize
            }
        }
        logf!("open files in store app: 0x{:08x}", hr as u32);
        CoUninitialize();
    }
}

// The one of the windows crate makes an Error of the result, which can change what GetLastError says.
fn shellExecute(ei: &mut SHELLEXECUTEINFOW) -> (bool, u32) {
    windows_core::link!("shell32.dll" "system" fn ShellExecuteExW(info: *mut SHELLEXECUTEINFOW) -> BOOL);
    unsafe {
        let ok = ShellExecuteExW(ei).as_bool();
        (ok, if ok { 0 } else { GetLastError().0 })
    }
}

pub fn launchApp(a: &App, mon: HMONITOR, owner: Option<&App>, files: Option<&[WString]>) {
    static nextId: G<u32> = G::new(0);
    nextId.set(nextId.v().wrapping_add(1));
    let id = nextId.v();
    let app = owner.unwrap_or(a).clone();
    let from = mon;
    let rule = ruleOf(&app);
    let own = if rule.strict { ruled(&app, &rule.monitor) } else { NO_MONITOR };
    let mon = if !own.0.is_null() { own } else if g_rules.v().bar != 0 { NO_MONITOR } else { mon };
    let before = appWindowsNow();
    let front = unsafe { GetForegroundWindow() };
    activateForget(); // an earlier button must not cover the new app
    let started = ticks();
    let l = Launch {
        id, app, pid: 0, proc: NO_HANDLE, exitedAt: 0, from, mon, size: rule.place, started, deadline: started + 30000,
        before, existing: NO_WINDOW, existingAt: 0, placed: false, owner: 0, front,
    };

    // Shell apps with only an app ID are opened through the Apps folder.
    let store = a.target.empty() || isStoreApp(a);
    if store {
        if let Some(files) = files {
            g_launches.get().push(l);
            let (id, files) = (a.aumid.clone(), files.to_vec());
            std::thread::spawn(move || openInStoreApp(id, files));
            return;
        }
    }
    // Registered first: a fast app can show its window before ShellExecute returns.
    g_launches.get().push(l);
    if startIsOpen() { closeStart(); } // it would keep the new window from coming to the front
    claimInput();
    // Windows can take a while to start something, and the bars should keep moving meanwhile.
    let file = if store { w("shell:AppsFolder\\") + &a.aumid } else { a.target.clone() };
    let args = if store { WString::new() } else { a.args.clone() };
    let dir = if store { WString::new() } else { a.dir.clone() };
    let mon = Sent(mon);
    std::thread::spawn(move || unsafe {
        let mon = mon.take();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let (fileZ, argsZ, dirZ) = (file.z(), args.z(), dir.z());
        let mut ei = SHELLEXECUTEINFOW::default();
        ei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        ei.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | (if !mon.0.is_null() { SEE_MASK_HMONITOR } else { 0 });
        ei.lpFile = PCWSTR(fileZ.as_ptr());
        ei.lpParameters = if args.empty() { PCWSTR::null() } else { PCWSTR(argsZ.as_ptr()) };
        ei.lpDirectory = if dir.empty() { PCWSTR::null() } else { PCWSTR(dirZ.as_ptr()) };
        ei.nShow = SW_SHOWNORMAL.0;
        ei.Anonymous.hMonitor = HANDLE(mon.0);
        let (ok, error) = shellExecute(&mut ei);
        if let Err(r) = g_became.post(g_mainWnd.v(), WM_STARTED, Started { id, error, ok, proc: ei.hProcess }) {
            if !r.proc.0.is_null() { let _ = CloseHandle(r.proc); }
        }
        CoUninitialize();
    });
}
pub fn launchStarted(wp: WPARAM) {
    let Some(mut r) = g_became.take(wp) else { return };
    let mut all = g_launches.get();
    if let Some(i) = all.iter().position(|x| x.id == r.id) {
        logf!("launch {}: {} (error {})", all[i].app.name, if r.ok { "ok" } else { "FAILED" }, r.error);
        if !r.ok { all.remove(i); drop(all); barsRepaint(); }
        else if !r.proc.0.is_null() {
            let it = &mut all[i];
            it.pid = unsafe { GetProcessId(r.proc) };
            it.proc = r.proc;
            r.proc = NO_HANDLE;
        }
    }
    if !r.proc.0.is_null() { unsafe { let _ = CloseHandle(r.proc); } }
}

pub fn launchSettings(page: &str, mon: HMONITOR) {
    let (mut a, mut settings) = (App::default(), App::default());
    settings.name = w("Settings");
    a.name = settings.name.clone();
    a.target = w(page);
    settings.aumid = w("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel");
    launchApp(&a, mon, Some(&settings), None);
}

// std::string's find and find_first_not_of, for the file of Task Manager
fn findIn(s: &[u8], t: &[u8], from: usize) -> usize {
    if from > s.len() || t.len() > s.len() - from { return NPOS; }
    s[from..].windows(t.len()).position(|x| x == t).map_or(NPOS, |i| i + from)
}
fn findNot(s: &[u8], set: &[u8], from: usize) -> usize { (from..s.len()).find(|&i| !set.contains(&s[i])).unwrap_or(NPOS) }
// atol
fn atol(s: &[u8]) -> i32 {
    let mut i = 0;
    while i < s.len() && (s[i] == b' ' || (9..=13).contains(&s[i])) { i += 1; }
    let neg = i < s.len() && s[i] == b'-';
    if i < s.len() && (s[i] == b'-' || s[i] == b'+') { i += 1; }
    let mut v = 0i64;
    while i < s.len() && s[i].is_ascii_digit() { v = (v * 10 + (s[i] - b'0') as i64).min(1 << 40); i += 1; }
    (if neg { -v } else { v }).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

// Task Manager runs with administrator rights, so Windows does not let us move its window.
// It does remember where it was last, in a small file of its own. Correcting that place
// before it starts makes it open here. Anything unexpected in the file: leave it alone.
fn placeTaskManager(mon: HMONITOR) {
    unsafe {
        let dir = knownFolder(&FOLDERID_LocalAppData);
        if dir.empty() { return; }
        let file = dir + "\\Microsoft\\Windows\\TaskManager\\settings.json";
        let Ok(f) = CreateFileW(&file.h(), GENERIC_READ.0, FILE_SHARE_READ, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return };
        let size = GetFileSize(f, None);
        let mut got = 0u32;
        let mut s = vec![0u8; if size < 1024 * 1024 { size as usize } else { 0 }];
        if !s.is_empty() { let _ = ReadFile(f, Some(&mut s[..]), Some(&mut got), None); }
        let _ = CloseHandle(f);
        let mut from = findIn(&s, b"\"FullPosition\"", 0);
        if s.is_empty() || got != size || from == NPOS { return; }
        from = findIn(&s, b"{", from);
        let to = if from == NPOS { from } else { findIn(&s, b"}", from) };
        if to == NPOS || to - from > 400 { return; }
        let mut part = s[from..to].to_vec();
        #[derive(Clone, Copy, Default)]
        struct Number { at: usize, len: usize, v: i32 }
        let number = |key: &str, n: &mut Number| -> bool {
            let mut p = findIn(&part, format!("\"{}\"", key).as_bytes(), 0);
            if p == NPOS { return false; }
            p = findIn(&part, b":", p);
            if p == NPOS { return false; }
            p = findNot(&part, b" \t\r\n", p + 1);
            if p == NPOS { return false; }
            let mut e = findNot(&part, b"-0123456789", p);
            if e == NPOS { e = part.len(); }
            *n = Number { at: p, len: e - p, v: atol(&part[p..]) };
            n.len > 0
        };
        let keys = ["Left", "Top", "Right", "Bottom"];
        let mut n = [Number::default(); 4];
        for i in 0..4 { if !number(keys[i], &mut n[i]) { return; } }
        let mut r = rc(n[0].v, n[1].v, n[2].v, n[3].v);
        let was = MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST);
        let (mut a, mut b) = (MONITORINFO::default(), MONITORINFO::default());
        if r.right.wrapping_sub(r.left) < 100 || r.bottom.wrapping_sub(r.top) < 100 || was == mon || !infoOf(was, &mut a) || !infoOf(mon, &mut b) { return; }
        r = placeOn(&r, &a.rcWork, &b.rcWork, dpiOf(was), dpiOf(mon), true);
        let v = [r.left, r.top, r.right, r.bottom];
        for _done in 0..4 { // from the back, so that earlier places stay right
            let mut last = NPOS;
            for i in 0..4 { if n[i].len != 0 && (last == NPOS || n[i].at > n[last].at) { last = i; } }
            if last == NPOS { break; } // never: all four have a length
            let end = min(n[last].at + n[last].len, part.len()); // like std::string::replace
            part.splice(n[last].at..end, v[last].to_string().into_bytes());
            n[last].len = 0;
        }
        s.splice(from..to, part);
        let tmp = &file + ".rustybar";
        let Ok(f) = CreateFileW(&tmp.h(), GENERIC_WRITE.0, FILE_SHARE_MODE(0), None, CREATE_ALWAYS, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return };
        let mut ok = WriteFile(f, Some(&s[..]), Some(&mut got), None).is_ok() && got as usize == s.len();
        let _ = CloseHandle(f);
        if !ok || MoveFileExW(&tmp.h(), &file.h(), MOVEFILE_REPLACE_EXISTING).is_err() { let _ = DeleteFileW(&tmp.h()); ok = false; }
        logf!("task manager will open here: {}", if ok { "ok" } else { "FAILED" });
    }
}
pub fn launchTaskManager(mon: HMONITOR) {
    let mut a = App::default();
    a.name = w("Task Manager");
    a.target = systemDir() + "\\Taskmgr.exe";
    let mut running = false;
    for w in g_windows.all() { running |= sameApp(&a, &w.app); }
    if !running && g_rules.v().bar == 0 { placeTaskManager(mon); }
    launchApp(&a, mon, None, None);
}

// Gives a window one of appPlaces() on that monitor.
fn sized(h: HWND, mon: HMONITOR, how: i32) {
    unsafe {
        let (mut r, mut seen) = (RECT::default(), RECT::default());
        let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
        let mut mi = MONITORINFO::default();
        if how == 0 || !infoOf(mon, &mut mi) || GetWindowRect(h, &mut r).is_err() || IsIconic(h).as_bool() || IsHungAppWindow(h).as_bool() { return; }
        if how == 2 && style & WS_MAXIMIZEBOX.0 != 0 { if !IsZoomed(h).as_bool() { let _ = ShowWindow(h, SW_MAXIMIZE); } return; }
        if IsZoomed(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); let _ = GetWindowRect(h, &mut r); }
        let (mut to, mut edge) = (mi.rcWork, RECT::default());
        let stretched = GetDpiForWindow(h) != dpiOf(mon); // an app without scaling of its own
        let (w, tall) = (to.right - to.left, to.bottom - to.top);
        if how == 3 { to.right = to.left + w / 2; }
        if how == 4 { to.left += w / 2; }
        if how == 5 { to.bottom = to.top + tall / 2; }
        if how == 6 { to.top += tall / 2; }
        if how > 1 && style & WS_THICKFRAME.0 != 0 { // its frame has invisible edges, which may lie outside
            if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut seen as *mut RECT as *mut _, std::mem::size_of::<RECT>() as u32).is_ok() && seen.right > seen.left {
                edge = rc(seen.left - r.left, seen.top - r.top, r.right - seen.right, r.bottom - seen.bottom);
            }
            let most = 16 * dpiOf(mon) as i32 / 96; // more than that: the window is just being scaled for another monitor
            for e in [edge.left, edge.top, edge.right, edge.bottom] { if e < 0 || e > most { edge = RECT::default(); break; } }
            if stretched { // Windows goes by the monitor of its corner, so that must not be on another one
                let other = |x: i32, y: i32| -> bool { let m = MonitorFromPoint(pt(x, y), MONITOR_DEFAULTTONULL); !m.0.is_null() && m != mon };
                if other(to.left - edge.left, to.top) { edge.left = 0; }
                if other(to.left, to.top - edge.top) { edge.top = 0; }
            }
            to = rc(to.left - edge.left, to.top - edge.top, to.right + edge.right, to.bottom + edge.bottom);
        } else { // in the middle of that part, not larger than it
            let may = style & WS_THICKFRAME.0 != 0;
            let (mut x, mut y) = (r.right - r.left, r.bottom - r.top);
            if may { x = min(x, to.right - to.left); y = min(y, to.bottom - to.top); }
            let (left, top) = (max(to.left, to.left + (to.right - to.left - x) / 2), max(to.top, to.top + (to.bottom - to.top - y) / 2));
            to = rc(left, top, left + x, top + y);
        }
        let near_ = |a: i32, b: i32| (a - b).abs() <= 2;
        if near_(r.left, to.left) && near_(r.top, to.top) && near_(r.right, to.right) && near_(r.bottom, to.bottom) { return; }
        // For a window that Windows stretches it gets place and size wrong when both come at once.
        let f = SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
        let _ = SetWindowPos(h, None, to.left, to.top, to.right - to.left, to.bottom - to.top, if stretched { f | SWP_NOSIZE } else { f });
        if stretched { let _ = SetWindowPos(h, None, 0, 0, to.right - to.left, to.bottom - to.top, f | SWP_NOMOVE); }
    }
}

// mon: null, it stays where it is. how: one of appPlaces(), 0 for what counts for all apps, -1 to leave its size alone.
fn place(h: HWND, mut mon: HMONITOR, why: &str, mut how: i32) {
    if mon.0.is_null() && how == 0 { return; }
    if how == 0 && g_rules.v().size != 0 { how = g_rules.v().size; } // both begin with the middle and the whole monitor
    how = max(how, 0);
    logf!("place {} ({})", baseName(&appOf(h).target), why);
    // A window without a title bar that fills its monitor is most likely a game. Leave it.
    let mut mi = MONITORINFO::default();
    let mut r = RECT::default();
    let most = unsafe { IsZoomed(h) }.as_bool();
    unsafe {
        let _ = GetWindowRect(h, &mut r);
        infoOf(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi);
        if sameRect(&r, &mi.rcMonitor) && (GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_CAPTION.0) != WS_CAPTION.0 { return; }
        if !mon.0.is_null() { moveToMonitor(h, mon); }
        else { mon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST); }
    }
    sized(h, mon, how);
    let now = ticks();
    let insist = g_rules.v().insist;
    if insist != 2 { g_holds.get().insert(key(h), Hold { mon, until: now + if insist != 0 { 10000 } else { 2500 }, how, again: if how != 0 { 4 } else { 0 }, at: now + 150, most: if most { 3 } else { 0 } }); }
}

// The monitor that a rule means, for a window of this app. Null: none, or it is not there now.
fn withMouse() -> HMONITOR {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
        MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST)
    }
}
fn mainMonitor() -> HMONITOR { unsafe { MonitorFromPoint(pt(0, 0), MONITOR_DEFAULTTOPRIMARY) } }
fn withOthers(a: &App, h: HWND) -> HMONITOR { // where its window is that was used last
    let mut m = NO_MONITOR;
    let mut used = 0u64;
    for w in g_windows.all() {
        if w.hwnd != h && unsafe { IsWindow(Some(w.hwnd)).as_bool() } && (m.0.is_null() || w.used > used) && sameApp(a, &w.app) { m = monitorOf(w.hwnd); used = w.used; }
    }
    m
}
fn ruled(a: &App, monitor: &WString) -> HMONITOR {
    if *monitor == "main" { return mainMonitor(); }
    if *monitor == "mouse" { return withMouse(); }
    if *monitor == "last" { monitorNamed(&lastMonitorOf(a)) } else { monitorNamed(monitor) }
}
fn byItself(a: &App, h: HWND) -> HMONITOR { // a window that nobody opened from a bar, Start or the desktop
    match g_rules.v().other {
        1 => return withMouse(),
        2 => {
            for f in g_fronts.v() { unsafe { if !f.0.is_null() && f != h && IsWindow(Some(f)).as_bool() && !IsIconic(f).as_bool() { return MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST); } } }
            return withMouse();
        }
        3 => return mainMonitor(),
        4 => return withOthers(a, h),
        5 => return ruled(a, &w("last")),
        _ => {}
    }
    NO_MONITOR
}

/// Which of the started apps this window belongs to
fn launchOf(h: HWND, a: &App, now: u64) -> Option<u32> {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
    let waiting: Vec<_> = g_launches.get().iter().rev().filter(|l| now <= l.deadline && !l.before.contains(&key(h))).map(|l| (l.id, l.owner, l.pid, l.app.clone())).collect();
    // Once it is here, another copy of the same app that somebody else starts is not ours.
    waiting.into_iter().find(|(_, owner, started, app)| (if *owner != 0 { pid == *owner || startedBy(pid, *owner) } else { sameApp(app, a) }) || startedBy(pid, *started)).map(|l| l.0)
}
/// Where a window belongs that was not started from a bar, why, and the size its app always gets
fn homeOf(h: HWND, a: &App, isNew: bool, startOpen: bool) -> (HMONITOR, &'static str, i32) {
    // A window that comes with the mouse button down is being pulled out of another, like a browser tab.
    let fresh = isNew && !held(VK_LBUTTON);
    let rule = if fresh { ruleOf(a) } else { AppRule::default() };
    let home = if fresh { ruled(a, &rule.monitor) } else { NO_MONITOR };
    if !home.0.is_null() { return (home, "always opens there", rule.place); }
    if startOpen && !g_startBefore.get().contains(&key(h)) {
        let rules = g_rules.v();
        let how = if g_fromDesktop.v() { rules.desktop + (rules.desktop > 0) as i32 } else { rules.start }; // the desktop has no "with the mouse"
        let m = match how { 0 => g_startMon.v(), 1 => withMouse(), 2 => mainMonitor(), _ => NO_MONITOR };
        return (m, if g_fromDesktop.v() { "opened from the desktop" } else { "started from Start" }, rule.place);
    }
    if !fresh { return (NO_MONITOR, "", rule.place); }
    let m = byItself(a, h);
    (m, if !m.0.is_null() { "opened by itself" } else { "has a place of its own" }, rule.place)
}
fn startWasOpen(now: u64) -> bool { !g_startMon.v().0.is_null() && now < g_startUntil.v() }

// Windows' own windows, such as Settings, open where they were last and are ready there a moment before they can be seen:
// store apps are cloaked until then, those of Explorer hidden but in front already. Moved in that moment, they never show on
// the wrong monitor. It is a matter of milliseconds, so launchOnShown looks again and does all the rest.
static g_unseen: G<(HWND, HWINEVENTHOOK, u64)> = G::new((NO_WINDOW, HWINEVENTHOOK(std::ptr::null_mut()), 0)); // a cloaked window whose moves we hear of, and until when
unsafe extern "system" fn onUnseenMoved(_: HWINEVENTHOOK, _: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
    if obj == OBJID_WINDOW.0 && child == CHILDID_SELF as i32 && h == g_unseen.v().0 { launchUnseen(h); }
}
fn unseenEnds() {
    let (_, hook, _) = g_unseen.v();
    g_unseen.set((NO_WINDOW, HWINEVENTHOOK(std::ptr::null_mut()), 0));
    if !hook.0.is_null() { unsafe { let _ = UnhookWinEvent(hook); } }
}
/// It says that it is shown or in front, and may still be invisible
pub fn launchUnseen(h: HWND) {
    let now = ticks();
    let cloaked = isCloaked(h);
    unsafe {
        if !cloaked && IsWindowVisible(h).as_bool() { if g_unseen.v().0 == h { unseenEnds(); } return; }
        // Without a title bar it may be a game, or the helper of a program that has only a tray icon.
        if GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0 { return; }
    }
    if !g_knowing.v() || g_known.get().contains(&key(h)) || g_holds.get().contains_key(&key(h)) || !wouldBeAppWindow(h, false) { return; }
    let a = appOf(h);
    let started = launchOf(h, &a, now);
    let m = match started {
        Some(id) => g_launches.get().iter().find(|l| l.id == id).map_or(NO_MONITOR, |l| l.mon),
        None => homeOf(h, &a, true, startWasOpen(now)).0,
    };
    if m.0.is_null() { return; }
    if cloaked && g_unseen.v().0 != h { // it gets its place only after it says that it is shown
        unseenEnds();
        let mut pid = 0u32;
        unsafe {
            let thread = GetWindowThreadProcessId(h, Some(&mut pid));
            let hook = SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(onUnseenMoved), pid, thread, WINEVENT_OUTOFCONTEXT);
            g_unseen.set((h, hook, now + 3000));
        }
    }
    if moveUnseen(h, m) { logf!("moved {} before it is shown", baseName(&a.target)); }
}

pub fn launchOnShown(h: HWND) {
    let now = ticks();
    let startOpen = startWasOpen(now);
    if g_holds.get().contains_key(&key(h)) || !isAppWindow(h, false) { return; }
    let isNew = g_known.get().insert(key(h)) && g_knowing.v();
    if g_launches.get().is_empty() && !startOpen && !isNew { return; }
    let a = appOf(h);
    if let Some(id) = launchOf(h, &a, now) {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
        let mut all = g_launches.get();
        let Some(l) = all.iter_mut().find(|l| l.id == id) else { return };
        l.placed = true;
        if l.owner == 0 { l.owner = pid; }
        // Stay alert a little longer for a main window that follows a splash screen.
        l.deadline = min(l.deadline, now + 6000);
        l.before.insert(key(h));
        let (m, size) = (l.mon, l.size);
        let (front, fg) = (l.front, unsafe { GetForegroundWindow() });
        drop(all); // moving a window can start anything
        place(h, m, "started from taskbar", size);
        // Over a full-screen game the new window can end up behind it.
        if !fg.0.is_null() && fg != h && (fg == front || isStartHost(fg)) && isAppWindow(h, true) { activateWindow(h); }
        return;
    }
    let (m, why, size) = homeOf(h, &a, isNew, startOpen);
    if startOpen && !g_startBefore.get().contains(&key(h)) { g_startMon.set(NO_MONITOR); }
    if !m.0.is_null() || size != 0 { place(h, m, why, size); }
}

// A file on the desktop can open in a window that is already there, such as a PDF in the browser.
// That window comes to the front and is brought to the monitor of the file, unless it seems that
// the person went to it: with the mouse, Alt+Tab or the Windows key.
fn openedFromDesktop(h: HWND) -> bool {
    if !g_fromDesktop.v() || g_startMon.v().0.is_null() || ticks() > g_startUntil.v() || !g_startBefore.get().contains(&key(h)) || monitorOf(h) == g_startMon.v() || !isAppWindow(h, false) { return false; }
    for k in [VK_MENU, VK_LWIN, VK_RWIN] { if held(k) { return false; } }
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        if GetAncestor(WindowFromPoint(p), GA_ROOT) == h { return false; }
        let view = FindWindowExW(Some(g_desktop.v()), None, windows::core::w!("SHELLDLL_DefView"), None).unwrap_or(NO_WINDOW);
        let list = if !view.0.is_null() { FindWindowExW(Some(view), None, windows::core::w!("SysListView32"), None).unwrap_or(NO_WINDOW) } else { NO_WINDOW };
        let mut selected = 1usize; // a click beside the icons selects none
        if !list.0.is_null() { SendMessageTimeoutW(list, LVM_GETSELECTEDCOUNT, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 100, Some(&mut selected)); }
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        selected > 0 && g_rules.v().desktop != 2 && GetMonitorInfoW(g_startMon.v(), &mut mi as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool() && g_designs.get().of(&stableId(&WString::upTo0(&mi.szDevice))).bring != 0
    }
}

pub fn launchOnForeground(h: HWND) {
    let now = ticks();
    if h != g_fronts.v()[0] && isAppWindow(h, false) { let mut f = g_fronts.get(); f[1] = f[0]; f[0] = h; }
    if isStartHost(h) {
        if now < g_startIgnored.v() { return; }
        g_startMon.set(unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) });
        g_startUntil.set(now + 120000);
        g_startBefore.set(appWindowsNow());
        g_fromDesktop.set(false);
    } else if !g_startMon.v().0.is_null() && now < g_startUntil.v() && g_startUntil.v() - now > 8000 &&
              (held(VK_LBUTTON) | held(VK_ESCAPE)) {
        // Escape, or a click beside Start, closes it while the key or button goes down. An app
        // is started when it comes up.
        g_startMon.set(NO_MONITOR);
    } else if !g_startMon.v().0.is_null() {
        g_startUntil.set(min(g_startUntil.v(), now + 8000));
    }
    // appOf may call other programs, and what comes meanwhile may change the list
    let asked: Vec<_> = g_launches.get().iter().filter(|l| !l.placed && l.existing.0.is_null() && now < l.started + 5000 && l.before.contains(&key(h))).map(|l| (l.id, l.app.clone())).collect();
    for (id, app) in &asked { if sameApp(app, &appOf(h)) { isThere(*id, h, now); } }
}

fn isThere(id: u32, h: HWND, now: u64) { // what was started then had a window already
    if let Some(l) = g_launches.get().iter_mut().find(|l| l.id == id) {
        l.existing = h;
        l.existingAt = now;
    }
}
// Start and its search say that they are in front while they are still invisible and on the monitor where they were open last.
// Windows brings them over just before it shows them, so only then it is known where they are.
pub fn launchStartShown(h: HWND) {
    if g_startMon.v().0.is_null() || g_fromDesktop.v() || ticks() > g_startUntil.v() || !isStartHost(h) { return; }
    g_startMon.set(unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) });
}
pub fn launchStartOpens() { g_startIgnored.set(0); }
pub fn launchStartClosed() {
    g_startMon.set(NO_MONITOR);
    g_startIgnored.set(ticks() + 1500);
}

// Apps opened from an icon or the menu of the desktop belong to that monitor too. There is no
// event for a click there, so this looks at the mouse buttons and at what is under the pointer.
pub fn launchDesktopTick() {
    static was: G<bool> = G::new(false);
    static last: G<u64> = G::new(0);
    // The lowest bit: pressed and let go again since the last look.
    let (left, right) = unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16, GetAsyncKeyState(VK_RBUTTON.0 as i32) as u16) };
    let down = (left | right) & 0x8000 != 0;
    let press = !was.v() && (down || (left | right) & 1 != 0);
    was.set(down);
    if press || down || held(VK_LWIN) || held(VK_RWIN) { g_pressed.set(ticks()); }
    if g_startMon.v().0.is_null() { g_fromDesktop.set(false); }
    if g_fromDesktop.v() { // going to another window by keyboard
        for k in [VK_MENU, VK_LWIN, VK_RWIN] { if held(k) { g_fromDesktop.set(false); } }
    }
    static front: G<HWND> = G::new(NO_WINDOW);
    let fg = unsafe { GetForegroundWindow() };
    let other = fg != front.v();
    front.set(fg);
    if !press {
        if !other || !openedFromDesktop(fg) { return; }
        let m = if g_rules.v().desktop == 1 { mainMonitor() } else { g_startMon.v() };
        g_startMon.set(NO_MONITOR);
        place(fg, m, "shows something from the desktop", -1);
        return;
    }
    let mut p = POINT::default();
    let mut h;
    unsafe {
        let _ = GetCursorPos(&mut p);
        if left & 1 != 0 || left & 0x8000 != 0 { barsCovered(true); }
        h = WindowFromPoint(p);
        if !h.0.is_null() { h = GetAncestor(h, GA_ROOT); }
    }
    let c = className(h);
    let now = ticks();
    if c == "Progman" || c == "WorkerW" {
        if !g_fromDesktop.v() || now.wrapping_sub(last.v()) > unsafe { GetDoubleClickTime() } as u64 { g_startBefore.set(appWindowsNow()); }
        g_desktop.set(h);
        g_startMon.set(unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) });
        g_fromDesktop.set(true);
    } else if !g_fromDesktop.v() { return; }
    else if isAppWindow(h, false) || c.isAt(0, 9, "RustyBar.") { g_startMon.set(NO_MONITOR); g_fromDesktop.set(false); return; }
    // Anything else is the desktop's own menu.
    g_startUntil.set(now + 6000);
    last.set(now);
}

fn fills(h: HWND) -> bool { // the whole monitor, as a full screen does
    let (mut r, mut mi) = (RECT::default(), MONITORINFO::default());
    unsafe { GetWindowRect(h, &mut r).is_ok() && infoOf(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi) && sameRect(&r, &mi.rcMonitor) }
}
pub fn launchWaits(a: &App, mon: HMONITOR) -> bool { // it was started from that monitor and has not shown a window yet
    let now = ticks();
    for l in g_launches.get().iter() {
        if l.from == mon && !l.placed && l.existing.0.is_null() && now.wrapping_sub(l.started) < 12000 && !(l.exitedAt != 0 && now.wrapping_sub(l.exitedAt) > 1500) && sameApp(a, &l.app) { return true; }
    }
    false
}
pub fn launchTick() {
    let now = ticks();
    if !g_unseen.v().0.0.is_null() && now > g_unseen.v().2 { unseenEnds(); }
    if !g_knowing.v() {
        g_knowing.set(true);
        unsafe extern "system" fn one(h: HWND, _: LPARAM) -> BOOL { if IsWindowVisible(h).as_bool() { g_known.get().insert(key(h)); } TRUE }
        unsafe { let _ = EnumWindows(Some(one), LPARAM(0)); } // cloaked ones too
    }
    let fg = unsafe { GetForegroundWindow() };
    let (mut asked, mut bring) = (Vec::new(), Vec::new());
    for l in g_launches.get().iter_mut() {
        // Its window may have had the focus all along, which raises no event.
        // The started copy ending soon means it handed over to the one already running.
        if !l.proc.0.is_null() && l.exitedAt == 0 && unsafe { WaitForSingleObject(l.proc, 0) } == WAIT_OBJECT_0 { l.exitedAt = now; }
        let settled = (l.exitedAt != 0 && now > l.exitedAt + 1000) || now > l.started + 4000;
        if !l.placed && l.existing.0.is_null() && settled && now < l.started + 6000 && l.before.contains(&key(fg)) {
            asked.push((l.id, l.app.clone())); // as in launchOnForeground
        }
        // Apps that allow one window only just bring it forward. Bring it over here too.
        if !l.existing.0.is_null() && !l.placed && now > l.existingAt + 700 {
            l.placed = true;
            l.deadline = now;
            bring.push((l.existing, l.mon));
        }
    }
    for (id, app) in &asked { if sameApp(app, &appOf(fg)) { isThere(*id, fg, now); } }
    for (existing, mon) in bring {
        if !mon.0.is_null() && unsafe { IsWindow(Some(existing)).as_bool() } && monitorOf(existing) != mon { place(existing, mon, "already open", -1); }
    }
    g_launches.get().retain(|l| {
        if now < l.deadline { return true; }
        if !l.proc.0.is_null() { unsafe { let _ = CloseHandle(l.proc); } }
        false
    });
    // Some apps jump back to where they were last time. Undo that, unless the user is dragging.
    let mouse = held(VK_LBUTTON);
    let mut it = g_holds.get().iter().next().map(|(&k, &o)| (k, o));
    while let Some((k, o)) = it {
        let h = windowOf(k);
        unsafe {
            if now > o.until || !IsWindow(Some(h)).as_bool() { g_holds.get().remove(&k); }
            else {
                if !mouse && IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() &&
                    MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) != o.mon {
                    moveToMonitor(h, o.mon);
                }
                // Moving a maximized window takes it out of that state for a moment. An app that is still starting can
                // answer that late and end up small, and would then open small from now on. A little later than that: the click that started the app can be noticed after its window.
                let since = o.until.saturating_sub(if g_rules.v().insist != 0 { 10000 } else { 2500 });
                if IsZoomed(h).as_bool() { if let Some(o) = g_holds.get().get_mut(&k) { if o.how == 0 && o.most == 0 { o.most = 3; } } }
                else if o.how == 0 && o.most > 0 && g_pressed.v() < since + 500 && IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && !IsHungAppWindow(h).as_bool() && !fills(h) {
                    let _ = ShowWindowAsync(h, SW_MAXIMIZE);
                    logf!("maximized {} again", baseName(&appOf(h).target));
                    if let Some(o) = g_holds.get().get_mut(&k) { o.most = if o.most > 1 { o.most - 1 } else { -1 }; }
                }
                // Its size too, worked out anew: on a monitor with other scaling Windows and the app change it once more.
                let mut again = None;
                if let Some(o) = g_holds.get().get_mut(&k) {
                    if !mouse && o.again > 0 && now >= o.at {
                        o.again -= 1;
                        o.at = now + 300;
                        again = Some(*o);
                    }
                }
                if let Some(o) = again { sized(h, o.mon, o.how); }
            }
        }
        it = g_holds.get().range((Excluded(k), Unbounded)).next().map(|(&k, &o)| (k, o));
    }
}

pub fn launchGone(h: HWND) { if g_unseen.v().0 == h { unseenEnds(); } g_known.get().remove(&key(h)); }

pub fn launchForget(h: HWND) {
    g_holds.get().remove(&key(h));
    let a = appOf(h);
    for l in g_launches.get().iter_mut() {
        if sameApp(&l.app, &a) { l.placed = true; }
    }
}

// ---- bringing a window to the front ----------------------------------------
// Windows only lets the program that had the last input do this, and otherwise just makes
// the button flash. Over a full-screen game that rule is easily missed: the game and a
// closing Start menu both claim the front at the same moment. So we make sure of the last
// input, look whether it worked, and try again for a second.
static g_want: G<HWND> = G::new(NO_WINDOW);
static g_front: G<HWND> = G::new(NO_WINDOW);
static g_wantUntil: G<u64> = G::new(0);
static g_tries: G<i32> = G::new(0);

pub fn launchBusy() -> bool { !g_launches.get().is_empty() || !g_holds.get().is_empty() || !g_want.v().0.is_null() || !g_waking.v().0.0.is_null() }

fn isInFront(h: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        !fg.0.is_null() && (fg == h || GetAncestor(fg, GA_ROOTOWNER) == h)
    }
}
pub fn claimInput() {
    let mut i = INPUT::default();
    i.r#type = INPUT_MOUSE; // a mouse event that moves nothing
    unsafe { SendInput(&[i], std::mem::size_of::<INPUT>() as i32); }
}
// Windows ends a ban on changing the front window when Alt is pressed. The second key, which
// no keyboard has, keeps the Alt press from opening a menu.
fn pressAlt(down: bool) {
    let mut i = [INPUT::default(); 2];
    const NO_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
    unsafe {
        i[0].r#type = INPUT_KEYBOARD;
        i[1].r#type = INPUT_KEYBOARD;
        i[0].Anonymous.ki.wVk = if down { VK_MENU } else { NO_KEY };
        i[1].Anonymous.ki.wVk = if down { NO_KEY } else { VK_MENU };
        if !down { i[0].Anonymous.ki.dwFlags = KEYEVENTF_KEYUP; i[1].Anonymous.ki.dwFlags = KEYEVENTF_KEYUP; }
        SendInput(&i, std::mem::size_of::<INPUT>() as i32);
    }
}
fn bringForward(h: HWND) {
    unsafe {
        let (mut top, fg) = (GetLastActivePopup(h), GetForegroundWindow());
        if top.0.is_null() || !IsWindowVisible(top).as_bool() { top = h; }
        claimInput();
        if SetForegroundWindow(top).as_bool() && isInFront(h) { return; }
        let (other, me) = (if !fg.0.is_null() { GetWindowThreadProcessId(fg, None) } else { 0 }, GetCurrentThreadId());
        if g_tries.v() >= 2 && other != 0 && other != me && !IsHungAppWindow(fg).as_bool() && AttachThreadInput(me, other, true).as_bool() {
            let _ = SetForegroundWindow(top); // sharing the front program's input lifts the rule
            let _ = AttachThreadInput(me, other, false);
            if isInFront(h) { return; }
        }
        if g_tries.v() >= 1 && g_tries.v() <= 4 && !held(VK_MENU) {
            pressAlt(true);
            let _ = SetForegroundWindow(top);
            pressAlt(false);
            if isInFront(h) { return; }
        }
        // This one restores a minimized window by itself. Together with the restoring that activateWindow has asked for,
        // a maximized window was restored twice, and the second time makes it small. So let the app do the first one.
        if g_waking.v().0 == h && IsIconic(h).as_bool() { return; }
        SwitchToThisWindow(top, true);
    }
}
static g_startWait: G<u64> = G::new(0); // Start was open: until when we wait for it to go away
static g_overStart: G<bool> = G::new(false);
static g_waking: G<(HWND, u64)> = G::new((NO_WINDOW, 0)); // a minimized window that was asked to come back, and when; until it does
// Brings a minimized window back as it was. The app may be slow, so this can come twice before it answers, and
// SW_RESTORE would then take a window that is maximized again out of that state.
fn wakeWindow(h: HWND) {
    unsafe {
        if !IsIconic(h).as_bool() { g_waking.set((NO_WINDOW, 0)); return; }
        if g_waking.v().0 == h && ticks() < g_waking.v().1 + 2000 { return; }
        let mut wp = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        let most = GetWindowPlacement(h, &mut wp).is_ok() && wp.flags.0 & WPF_RESTORETOMAXIMIZED.0 != 0;
        let asked = ShowWindowAsync(h, if most { SW_SHOWMAXIMIZED } else { SW_RESTORE }).as_bool(); // not for a window with administrator rights
        g_waking.set(if asked { (h, ticks()) } else { (NO_WINDOW, 0) });
    }
}
pub fn activateWindow(h: HWND) {
    wakeWindow(h);
    g_want.set(h);
    g_front.set(unsafe { GetForegroundWindow() });
    g_tries.set(0);
    // While Start is open, Windows lets no program put a window in front. Windows' own
    // taskbar closes Start first, and so do we.
    let now = ticks();
    g_overStart.set(startIsOpen());
    g_startWait.set(if g_overStart.v() { now + 700 } else { 0 });
    g_wantUntil.set(now + if g_overStart.v() { 2500 } else { 1200 });
    if g_overStart.v() { logf!("closing start to show {}", baseName(&appOf(h).target)); closeStart(); }
    else { bringForward(h); }
}
pub fn activateForget() { g_want.set(NO_WINDOW); }
pub fn activating(h: HWND) -> bool { !g_want.v().0.is_null() && g_want.v() == h }
pub fn activateTick() {
    if !g_waking.v().0.0.is_null() && !unsafe { IsIconic(g_waking.v().0) }.as_bool() { g_waking.set((NO_WINDOW, 0)); }
    if g_want.v().0.is_null() { return; }
    unsafe {
        let fg = GetForegroundWindow();
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        // A third window in front means the user has moved on. After Start closes, Windows itself
        // puts another window in front, so then only a click elsewhere counts.
        let mut elsewhere = !fg.0.is_null() && fg != g_front.v() && pid != GetCurrentProcessId() && !isStartHost(fg);
        if g_overStart.v() && elsewhere {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let mut under = 0u32;
            GetWindowThreadProcessId(WindowFromPoint(p), Some(&mut under));
            elsewhere = held(VK_LBUTTON) && under != GetCurrentProcessId();
        }
        if g_startWait.v() != 0 && !isInFront(g_want.v()) && !elsewhere && ticks() < g_startWait.v() && startIsOpen() { return; }
        g_startWait.set(0);
        if !IsWindow(Some(g_want.v())).as_bool() || isInFront(g_want.v()) || elsewhere {
            if (g_tries.v() != 0 || g_overStart.v()) && isInFront(g_want.v()) { logf!("brought {} to the front after {} more tries", baseName(&appOf(g_want.v()).target), g_tries.v()); }
            g_want.set(NO_WINDOW);
        } else if ticks() > g_wantUntil.v() {
            logf!("could not bring {} to the front of {}", baseName(&appOf(g_want.v()).target), baseName(&appOf(fg).target));
            g_want.set(NO_WINDOW);
        } else {
            g_tries.set(g_tries.v() + 1);
            bringForward(g_want.v());
        }
    }
}
