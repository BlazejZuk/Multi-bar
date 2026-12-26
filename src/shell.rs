//! Port of src/shell.cpp
// Everything that touches the Windows taskbar itself. RustyBar only hides and
// shows its windows; it changes no Windows setting, so an Explorer restart or a
// reboot also brings the original back.
use crate::common::*;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::Mutex;
use windows::core::{w as wz, BOOL, HRESULT, IUnknown, IUnknown_Vtbl};
use windows::Win32::Storage::FileSystem::{CreateFileW, DeleteFileW, GetFileAttributesW, CREATE_ALWAYS, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_MODE, INVALID_FILE_ATTRIBUTES};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, IServiceProvider, CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{CreateProcessW, GetCurrentProcessId, GetExitCodeProcess, OpenMutexW, OpenProcess, Sleep, WaitForSingleObject, INFINITE, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, STARTUPINFOW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, RegisterHotKey, SendInput, INPUT, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT};
use windows::Win32::UI::Shell::{IAppVisibility, IShellDispatch4, SHAppBarMessage, Shell, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA};

/// GetLastError() of a call that failed: the windows crate has taken it into its error
fn lastError(e: &windows::core::Error) -> u32 { e.code().0 as u32 & 0xFFFF }
pub(crate) fn monitorInfo(m: HMONITOR) -> (bool, MONITORINFO) {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let ok = unsafe { GetMonitorInfoW(m, &mut mi) }.as_bool();
    (ok, mi)
}

pub fn windowsTaskbars() -> Vec<WinTaskbar> {
    let mut out = Vec::new();
    for (cls, primary) in [(wz!("Shell_TrayWnd"), true), (wz!("Shell_SecondaryTrayWnd"), false)] {
        let mut h = HWND::default();
        unsafe {
            while let Ok(next) = FindWindowExW(None, Some(h), cls, PCWSTR::null()) {
                h = next;
                let mut pid = 0u32;
                GetWindowThreadProcessId(h, Some(&mut pid));
                if pid == GetCurrentProcessId() { continue; } // our own tray host
                let mut t = WinTaskbar { hwnd: h, primary, mon: MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), rc: RECT::default() };
                let _ = GetWindowRect(h, &mut t.rc);
                out.push(t);
            }
        }
    }
    out
}

pub fn windowsTaskbarAutoHides() -> bool {
    let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut d) as u32 & ABS_AUTOHIDE != 0 }
}

fn setVisible(show: bool) {
    for t in windowsTaskbars() {
        unsafe {
            if IsWindowVisible(t.hwnd).as_bool() != show {
                let _ = SetWindowPos(t.hwnd, None, 0, 0, 0, 0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS |
                        (if show { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW }));
            }
        }
    }
}
pub fn hideWindowsTaskbars() { setVisible(false); }
// While windows may use other space than Windows thinks, this file says so, for whoever
// has to put it right after a crash.
// Windows moves maximized windows along only when Explorer changes the space, so we do it.
struct Q { mon: HMONITOR, was: RECT, now: RECT, slack: i32 }
fn refit(mon: HMONITOR, was: &RECT, now: &RECT) {
    let q = Q { mon, was: *was, now: *now, slack: mulDiv(16, dpiOf(mon) as i32, 96) };
    if sameRect(was, now) { return; }
    unsafe extern "system" fn each(h: HWND, p: LPARAM) -> BOOL {
        let q = &*(p.0 as *const Q);
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == GetCurrentProcessId() || !IsWindowVisible(h).as_bool() || !IsZoomed(h).as_bool() || IsIconic(h).as_bool() || MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) != q.mon { return BOOL(1); }
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);
        for (s, was, now) in [(&mut r.left, q.was.left, q.now.left), (&mut r.top, q.was.top, q.now.top), (&mut r.right, q.was.right, q.now.right), (&mut r.bottom, q.was.bottom, q.now.bottom)] { // its frame reaches a little beyond the space
            if s.wrapping_sub(was).wrapping_abs() > q.slack { return BOOL(1); } // it did not fill the space: leave it
            *s = s.wrapping_add(now.wrapping_sub(was));
        }
        let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS);
        BOOL(1)
    }
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&q as *const Q as isize)); }
}
fn spaceFile() -> WString { dataDir() + "\\space.txt" }
pub fn showWindowsTaskbars() {
    setVisible(true);
    unsafe {
        if GetFileAttributesW(&spaceFile().h()) == INVALID_FILE_ATTRIBUTES { return; }
        let _ = DeleteFileW(&spaceFile().h());
        let hides = windowsTaskbarAutoHides();
        unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, hides: LPARAM) -> BOOL {
            let (ok, mi) = monitorInfo(m);
            if !ok { return BOOL(1); }
            let mut r = mi.rcMonitor;
            if hides.0 == 0 {
                for t in windowsTaskbars() {
                    if t.mon == m && t.rc.bottom == r.bottom && t.rc.left == r.left && t.rc.right == r.right { r.bottom = t.rc.top; }
                }
            }
            if sameRect(&r, &mi.rcWork) { return BOOL(1); }
            let mut now = r;
            let _ = SystemParametersInfoW(SPI_SETWORKAREA, 0, Some(&mut now as *mut RECT as *mut c_void), SPIF_SENDCHANGE);
            refit(m, &mi.rcWork, &r);
            BOOL(1)
        }
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(hides as isize));
    }
}

// A second copy of the program waits for this one to end, however it ends, and then puts the
// Windows taskbar back. After a crash it also starts the bars again, and goes on watching those.
// It never does that when somebody ended the program: Exit gives 0, and Task Manager gives 1.
// A panic aborts the process, so it looks like any other crash from there.
const kReturns: [(usize, u64); 2] = [(2, 5 * 60 * 1000), (5, 24 * 60 * 60 * 1000)]; // so often at most within that many ms
fn mayReturn(returns: &[u64], now: u64) -> bool { kReturns.iter().all(|&(most, within)| returns.iter().filter(|&&t| now.wrapping_sub(t) < within).count() < most) }
fn wasCrash(code: u32) -> bool { // what Windows gives a program that failed starts with 0xC or higher; 3 is abort() of the C library
    (code >= 0xC0000000 && code != 0xC000013A /* ended from a console */ && code != 0xC0000142 /* started while Windows shuts down */) || code == 3
}
fn endingSession() -> bool { unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 } }
fn barsAreUp() -> bool { unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, wz!("RustyBar.Running")).map(|m| { let _ = CloseHandle(m); }).is_ok() } }
unsafe fn another(args: &str) -> Option<HANDLE> { // this program once more
    let exe = exePath();
    let mut cmd = (w("\"") + &exe + "\" " + args).z();
    let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut pi = PROCESS_INFORMATION::default();
    if let Err(e) = CreateProcessW(&toStart(&exe).h(), Some(PWSTR(cmd.as_mut_ptr())), None, None, false, PROCESS_CREATION_FLAGS(0), None, PCWSTR::null(), &si, &mut pi) {
        logf!("a second copy does not start: {}", lastError(&e));
        return None;
    }
    let _ = CloseHandle(pi.hThread);
    Some(pi.hProcess)
}
/// known: the number of the copy that started this one after a crash and watches it already, or 0
pub fn startWatchdog(known: u32) {
    let begin = || unsafe { another(&format!("--watch {}", GetCurrentProcessId())) };
    let there = if known != 0 { unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, known) }.ok() } else { None };
    let Some(first) = there.or_else(begin).map(Sent) else { return };
    // Without it a crash would leave no taskbar at all, so one that is gone is replaced
    std::thread::spawn(move || unsafe {
        let mut p = first.take();
        for _ in 0..5 {
            WaitForSingleObject(p, INFINITE);
            let _ = CloseHandle(p);
            if endingSession() { return; }
            logf!("the watchdog is gone, starting another");
            let Some(next) = begin() else { return };
            p = next;
        }
    });
}
pub fn runWatchdog(pid: u32) -> i32 {
    unsafe {
        let mut bars = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok();
        let mut returns: Vec<u64> = Vec::new(); // when it was started again
        loop {
            let mut code = 0u32;
            if let Some(p) = bars.take() {
                WaitForSingleObject(p, INFINITE);
                let _ = GetExitCodeProcess(p, &mut code);
                let _ = CloseHandle(p);
            }
            if barsAreUp() { return 0; } // a new copy has already taken over
            let crash = wasCrash(code) && !endingSession();
            let now = GetTickCount64();
            if crash && mayReturn(&returns, now) {
                logf!("RustyBar ended by an error ({:08x}), starting it again", code);
                showWindowsTaskbars(); // in case that does not work either
                returns.push(now);
                bars = another(&format!("--again {}", GetCurrentProcessId()));
                if bars.is_some() { continue; }
            }
            for _ in 0..5 { showWindowsTaskbars(); Sleep(200); }
            if crash {
                logf!("RustyBar ended by an error ({:08x}) and stays closed", code);
                languageLoad();
                MessageBoxW(None, &tr("RustyBar was closed by an error several times, so it stays closed for now. The Windows taskbar is back.\n\nYou can start RustyBar again at any time.").h(), wz!("RustyBar"), MB_OK | MB_ICONWARNING);
            }
            return 0;
        }
    }
}

const kOurs: usize = 0x4D42; // marks key presses that we made ourselves
const kMask: u16 = 0xE8;     // a key code no keyboard uses

fn keyInput(vk: u16, fl: KEYBD_EVENT_FLAGS) -> INPUT {
    let mut i = INPUT::default();
    i.r#type = INPUT_KEYBOARD;
    i.Anonymous.ki.wVk = VIRTUAL_KEY(vk);
    i.Anonymous.ki.dwExtraInfo = kOurs;
    i.Anonymous.ki.dwFlags = fl;
    i
}
const DOWN: KEYBD_EVENT_FLAGS = KEYBD_EVENT_FLAGS(0);

pub fn pressWinKey(key: u16) { // Win+key, or just Win when 0
    let mut in_ = Vec::with_capacity(4);
    in_.push(keyInput(VK_LWIN.0, KEYEVENTF_EXTENDEDKEY));
    if key != 0 { in_.push(keyInput(key, DOWN)); in_.push(keyInput(key, KEYEVENTF_KEYUP)); }
    in_.push(keyInput(VK_LWIN.0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP));
    unsafe { SendInput(&in_, size_of::<INPUT>() as i32); }
}

/// Shows the desktop, or brings the windows back, on all monitors
pub fn showDesktop() {
    // Windows drops our keys while a program with administrator rights is in front. Explorer can be asked for the same then.
    let deaf = unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        pid != 0 && match OpenProcess(PROCESS_QUERY_INFORMATION, false, pid) { Ok(p) => { let _ = CloseHandle(p); false } Err(_) => true }
    };
    if deaf {
        let done = unsafe { CoCreateInstance::<_, IShellDispatch4>(&Shell, None, CLSCTX_INPROC_SERVER).and_then(|s| s.ToggleDesktop()) };
        logf!("show desktop: asked Explorer, {}", if done.is_ok() { "ok" } else { "FAILED" });
        if done.is_ok() { return; }
    } else { logf!("show desktop: pressed the keys"); }
    g_desktopAsked.set((unsafe { GetTickCount64() }, desktopNow()));
    pressWinKey(b'D' as u16);
}
// Whether the keys did anything, for the log: that they sometimes do not has been reported, but never been seen by us.
static g_desktopAsked: G<(u64, Vec<HWND>)> = G::new((0, Vec::new()));
fn desktopNow() -> Vec<HWND> { // the window in front, and all that can be seen
    let mut v = vec![unsafe { GetForegroundWindow() }];
    v.extend(g_windows.all().iter().map(|w| w.hwnd).filter(|&h| !unsafe { IsIconic(h) }.as_bool()));
    v
}
pub fn desktopTick() {
    let at = g_desktopAsked.get().0;
    if at == 0 { return; }
    if desktopNow() != g_desktopAsked.get().1 { g_desktopAsked.get().0 = 0; return; }
    if unsafe { GetTickCount64() } < at + 1500 { return; }
    g_desktopAsked.get().0 = 0;
    if g_desktopAsked.get().1.len() > 1 { logf!("show desktop: nothing changed after the keys"); }
}

pub fn isStartHost(h: HWND) -> bool {
    if className(h) != "Windows.UI.Core.CoreWindow" { return false; }
    let e = lower(baseName(appOf(h).target));
    e == "startmenuexperiencehost.exe" || e == "searchhost.exe" || e == "searchapp.exe"
}

// ---- Start menu on a chosen monitor -------------------------------------
// Windows has no public call for this. These are Explorer's own interfaces, as
// documented by the RetroBar project (Apache 2.0). If a Windows update changes
// them the query fails, and the plain Windows key is used instead.
const CLSID_ImmersiveShell_: GUID = GUID::from_values(0xc2f03a33, 0x21f5, 0x47fa, [0xb4, 0xbb, 0x15, 0x63, 0x62, 0xa2, 0xf2, 0x39]);
const SID_MonitorManager: GUID = GUID::from_values(0x47094e3a, 0x0cf2, 0x430f, [0x80, 0x6f, 0xcf, 0x9e, 0x4f, 0x0f, 0x12, 0xdd]);
const SID_Launcher: GUID = GUID::from_values(0x6f86e01c, 0xc649, 0x4d61, [0xbe, 0x23, 0xf1, 0x32, 0x2d, 0xde, 0xca, 0x9d]);

const CLSID_AppVisibility_: GUID = GUID::from_values(0x7e5fe3d9, 0x985f, 0x4908, [0x91, 0xf9, 0xee, 0x19, 0xf9, 0xfd, 0x15, 0x14]);

#[windows::core::interface("4d4c1e64-e410-4faa-bafa-59ca069bfec2")]
unsafe trait MonitorManager: IUnknown {
    fn GetCount(&self, n: *mut u32) -> HRESULT;
    fn GetConnectedCount(&self, n: *mut u32) -> HRESULT;
    fn GetAt(&self, i: u32, out: *mut *mut c_void) -> HRESULT;
    fn GetFromHandle(&self, mon: HMONITOR, out: *mut *mut c_void) -> HRESULT;
}
#[windows::core::interface("d8d60399-a0f1-f987-5551-321fd1b49864")]
unsafe trait Launcher: IUnknown {
    fn ShowStartView(&self, method: i32, flags: i32) -> HRESULT;
    fn Dismiss(&self, a: i32) -> HRESULT;
    fn Dismiss2(&self, a: i32) -> HRESULT;
    fn DismissNow(&self) -> HRESULT;
    fn IsVisible(&self, out: *mut BOOL) -> HRESULT;
    fn OnStartButtonPressed(&self, a: i32, b: i32) -> HRESULT;
    fn SetForeground(&self) -> HRESULT;
    fn ConnectToMonitor(&self, mon: *mut c_void) -> HRESULT;
}

fn startOn(mon: HMONITOR, show: bool) -> HRESULT {
    unsafe {
        // Locals are dropped last to first, which is the order of the Release calls in C++: la, im, mm, sp
        let sp: IServiceProvider = match CoCreateInstance(&CLSID_ImmersiveShell_, None, CLSCTX_LOCAL_SERVER) { Ok(v) => v, Err(e) => return e.code() };
        let mm: MonitorManager = match sp.QueryService(&SID_MonitorManager) { Ok(v) => v, Err(e) => return e.code() };
        let mut raw: *mut c_void = std::ptr::null_mut();
        let mut hr = mm.GetFromHandle(mon, &mut raw);
        let _im: Option<IUnknown> = if raw.is_null() { None } else { Some(IUnknown::from_raw(raw)) };
        if hr.is_err() { return hr; }
        let la: Launcher = match sp.QueryService(&SID_Launcher) { Ok(v) => v, Err(e) => return e.code() };
        hr = la.ConnectToMonitor(raw);
        if hr.is_ok() && show { hr = la.ShowStartView(0xB /* start button */, 4 /* ignore focus error */); }
        hr
    }
}

pub fn startMenuMonitor() -> HMONITOR { // where Start is open, or null
    unsafe {
        let fg = GetForegroundWindow();
        if !fg.0.is_null() && isStartHost(fg) && !isCloaked(fg) { MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST) } else { HMONITOR::default() }
    }
}
// Windows' own word on whether Start is open. Slower than the check above, but it also
// holds when Start is on screen without being in front.
pub fn startIsOpen() -> bool {
    if !startMenuMonitor().0.is_null() { return true; }
    unsafe {
        let v: IAppVisibility = match CoCreateInstance(&CLSID_AppVisibility_, None, CLSCTX_INPROC_SERVER) { Ok(v) => v, Err(_) => return false };
        v.IsLauncherVisible().map_or(false, |open| open.as_bool())
    }
}

static g_startTurn: AtomicU32 = AtomicU32::new(0); // a newer request ends an older one
pub fn closeStart() { // only while it is open: the key would open it otherwise
    g_startTurn.fetch_add(1, SeqCst);
    launchStartClosed();
    pressWinKey(0);
}
pub fn openStart(mon: HMONITOR) {
    activateForget();
    if startMenuMonitor() == mon { closeStart(); return; } // already open here
    launchStartOpens();
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(FindWindowW(wz!("Progman"), PCWSTR::null()).unwrap_or_default(), Some(&mut pid));
        if pid != 0 { let _ = AllowSetForegroundWindow(pid); }
    }
    // Off the UI thread, so a slow Explorer cannot freeze the bars.
    let turn = g_startTurn.fetch_add(1, SeqCst).wrapping_add(1);
    let mon = Sent(mon);
    std::thread::spawn(move || unsafe {
        let mon = mon.take();
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        // Explorer can say yes and still not show it, so look, and ask once more.
        for go in 1..=2 {
            let hr = startOn(mon, true);
            let mut shown = false;
            let mut ms = 0;
            while hr.is_ok() && !shown && ms < 600 && turn == g_startTurn.load(SeqCst) { Sleep(30); shown = startIsOpen(); ms += 30; }
            logf!("start menu on chosen monitor: 0x{:08x}, {} after {} ms", hr.0 as u32, if shown { "open" } else { "not open" }, ms);
            if shown || turn != g_startTurn.load(SeqCst) { break; }
            if hr.is_err() || go == 2 { pressWinKey(0); break; }
        }
        CoUninitialize();
    });
}

// Search has no call of its own. It opens where Start was last told to be.
pub fn openSearch(mon: HMONITOR) {
    activateForget();
    launchStartOpens();
    let mon = Sent(mon);
    std::thread::spawn(move || unsafe {
        let mon = mon.take();
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let hr = startOn(mon, false);
        logf!("search on chosen monitor: 0x{:08x}", hr.0 as u32);
        pressWinKey(b'S' as u16);
        CoUninitialize();
    });
}

// ---- the Windows key ---------------------------------------------------------
// Explorer opens Start on the main monitor for a lone press of the Windows key, and starts
// its own pins for Windows key + number. For just these, we press a key that does not exist
// while the Windows key is still down. That makes Explorer see a shortcut it does not know,
// and the same shortcut is registered as ours, which also gives us the right to put a window
// in front. Every other shortcut, such as Win+E, is left alone. While a program that runs as
// administrator is in front, Windows hides keys from us and its own behaviour stays.
const kKeyT: u32 = b'T' as u32;
const kKeyB: u32 = b'B' as u32;
static g_digits: Mutex<VecDeque<i32>> = Mutex::new(VecDeque::new()); // numbers pressed and not handled yet, and those two

fn press(keys: &[(u16, KEYBD_EVENT_FLAGS)]) -> bool {
    let in_: Vec<INPUT> = keys.iter().map(|k| keyInput(k.0, k.1)).collect();
    unsafe { SendInput(&in_, size_of::<INPUT>() as i32) as usize == in_.len() }
}
fn isDown(vk: u32) -> bool { unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 } }

unsafe extern "system" fn keyHook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // only the thread of the hook gets here
    static alone: G<bool> = G::new(false);
    static held: G<bool> = G::new(false);
    static digit: G<u32> = G::new(0); // the number key whose release is ours too
    const LWIN: u32 = VK_LWIN.0 as u32;
    const RWIN: u32 = VK_RWIN.0 as u32;
    const CONTROL: u32 = VK_CONTROL.0 as u32;
    const SHIFT: u32 = VK_SHIFT.0 as u32;
    const MENU: u32 = VK_MENU.0 as u32;
    if code != HC_ACTION as i32 { return CallNextHookEx(None, code, wp, lp); }
    let k = *(lp.0 as *const KBDLLHOOKSTRUCT);
    if k.dwExtraInfo == kOurs { return CallNextHookEx(None, code, wp, lp); }
    let win = k.vkCode == LWIN || k.vkCode == RWIN;
    let up = k.flags.0 & LLKHF_UP.0 != 0;
    if win && !up {
        // Whether it was already down is Windows' word, not ours: a key-up can be missed,
        // for example on the lock screen.
        if !isDown(k.vkCode) {
            alone.set(!isDown(CONTROL) && !isDown(SHIFT) && !isDown(MENU));
            digit.set(0);
        }
        held.set(true);
    } else if win {
        let open = held.v() && alone.v();
        alone.set(false);
        held.set(false);
        if open && press(&[(kMask, DOWN), (kMask, KEYEVENTF_KEYUP), (k.vkCode as u16, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY)]) {
            return LRESULT(1); // ours replaces this key-up
        }
    } else if up {
        if digit.v() == k.vkCode { digit.set(0); return LRESULT(1); }
    } else {
        alone.set(false);
        let number = k.vkCode >= b'0' as u32 && k.vkCode <= b'9' as u32;
        if number && (isDown(LWIN) || isDown(RWIN)) && !isDown(CONTROL) && !isDown(MENU) {
            if digit.v() == k.vkCode { return LRESULT(1); } // the key repeating itself
            digit.set(k.vkCode);
            g_digits.lock().unwrap().push_back(if k.vkCode == b'0' as u32 { 10 } else { (k.vkCode - b'0' as u32) as i32 });
            press(&[(kMask, DOWN), (kMask, KEYEVENTF_KEYUP)]);
            return LRESULT(1);
        }
        // To the bar by keyboard: Windows would bring it to its own taskbar, which is hidden.
        if (k.vkCode == kKeyT || k.vkCode == kKeyB) && (isDown(LWIN) || isDown(RWIN)) && !isDown(CONTROL) && !isDown(MENU) && !isDown(SHIFT) {
            if digit.v() == k.vkCode { return LRESULT(1); }
            digit.set(k.vkCode);
            g_digits.lock().unwrap().push_back(k.vkCode as i32);
            press(&[(kMask, DOWN), (kMask, KEYEVENTF_KEYUP)]);
            return LRESULT(1);
        }
    }
    CallNextHookEx(None, code, wp, lp)
}
pub fn watchWinKey() {
    unsafe {
        let both = RegisterHotKey(Some(g_mainWnd.v()), HOTKEY_WIN, MOD_WIN | MOD_NOREPEAT, kMask as u32)
            .and_then(|_| RegisterHotKey(Some(g_mainWnd.v()), HOTKEY_WIN_SHIFT, MOD_WIN | MOD_SHIFT | MOD_NOREPEAT, kMask as u32));
        if let Err(e) = both {
            logf!("windows key stays with Windows: {}", lastError(&e));
            return;
        }
    }
    // Its own thread, so that typing never waits for the bars.
    std::thread::spawn(|| unsafe {
        if let Err(e) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyHook), Some(HINSTANCE(GetModuleHandleW(None).unwrap_or_default().0)), 0) {
            logf!("windows key hook failed: {}", lastError(&e));
            return;
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 { DispatchMessageW(&m); }
    });
}

pub fn monitorInUse() -> HMONITOR {
    unsafe {
        let fg = GetForegroundWindow();
        let has = !fg.0.is_null();
        let c = if has { className(fg) } else { WString::new() };
        if has && c != "Progman" && c != "WorkerW" && !c.isAt(0, 6, "Shell_") { return MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST); }
        let mut p = POINT::default(); // no window in use: go by the mouse
        let _ = GetCursorPos(&mut p);
        MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST)
    }
}
fn deviceOf(mon: HMONITOR) -> WString {
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if unsafe { GetMonitorInfoW(mon, &mut mi as *mut MONITORINFOEXW as *mut MONITORINFO) }.as_bool() { WString::upTo0(&mi.szDevice) } else { w("?") }
}
pub fn onWinNumber(newWindow: bool) {
    loop {
        let Some(n) = g_digits.lock().unwrap().pop_front() else { return };
        let mon = monitorInUse();
        if n == kKeyT as i32 || n == kKeyB as i32 {
            logf!("windows key + {} on {}", n as u8 as char, deviceOf(mon));
            barsKeys(n == kKeyT as i32, mon);
            continue;
        }
        logf!("windows key + {} on {}", n % 10, deviceOf(mon));
        barsNumber(n, newWindow, mon);
    }
}
pub fn onWinKey() {
    let number = !g_digits.lock().unwrap().is_empty();
    if number { onWinNumber(false); return; }
    if startIsOpen() { // the key closes it, as always
        logf!("windows key: close start");
        closeStart();
        return;
    }
    let mut mon = monitorInUse();
    let mut p = POINT::default();
    let startOn = g_designs.get().all.startOn;
    unsafe {
        if startOn == 1 { let _ = GetCursorPos(&mut p); }
        if startOn != 0 { mon = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY); }
    }
    logf!("windows key: start on {}", deviceOf(mon));
    openStart(mon);
}

// ---- quick settings ------------------------------------------------------------
// Windows opens them on the main monitor when they are not opened from its own taskbar, so
// they are carried over. Only between monitors with the same scaling: otherwise the panel cuts
// itself off at its old size, whatever the order of moving and sizing, and half of it is missing.
static g_panelMon: G<HMONITOR> = G::new(HMONITOR(std::ptr::null_mut()));
static g_panelUntil: G<u64> = G::new(0);
static g_panelRc: G<RECT> = G::new(rc(0, 0, 0, 0));
static g_panelMoves: G<i32> = G::new(0);
pub fn quickFits(mon: HMONITOR) -> bool { dpiOf(mon) == dpiOf(unsafe { MonitorFromPoint(pt(0, 0), MONITOR_DEFAULTTOPRIMARY) }) }
pub fn openQuick(mon: HMONITOR) {
    g_panelMon.set(mon);
    g_panelUntil.set(unsafe { GetTickCount64() } + 2500);
    g_panelMoves.set(0);
    pressWinKey(b'A' as u16);
}
pub fn panelTick() { // also right when a window comes to the front
    if g_panelMon.v().0.is_null() { return; }
    unsafe {
        if GetTickCount64() > g_panelUntil.v() { g_panelMon.set(HMONITOR::default()); return; }
        let h = GetForegroundWindow();
        if h.0.is_null() || className(h) != "ControlCenterWindow" || g_panelMoves.v() >= 6 { return; }
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);
        let from = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        if g_panelMoves.v() == 0 {
            if from == g_panelMon.v() || dpiOf(from) != dpiOf(g_panelMon.v()) { return; }
            let a = monitorInfo(from).1;
            let b = monitorInfo(g_panelMon.v()).1;
            let mut to = r;
            let _ = OffsetRect(&mut to, b.rcWork.right - a.rcWork.right, b.rcWork.bottom - a.rcWork.bottom);
            g_panelRc.set(to);
            g_panelUntil.set(GetTickCount64() + 700); // it may still put itself somewhere else
        } else if sameRect(&r, &g_panelRc.v()) { return; }
        g_panelMoves.set(g_panelMoves.v() + 1);
        let to = g_panelRc.v();
        let ok = SetWindowPos(h, None, to.left, to.top, to.right - to.left, to.bottom - to.top, SWP_NOZORDER | SWP_NOACTIVATE).is_ok();
        let to = g_panelRc.v();
        logf!("quick settings to {},{}-{},{}: {}", to.left, to.top, to.right, to.bottom, if ok { "ok" } else { "FAILED" });
    }
}

// ---- the space windows may use ------------------------------------------------
// Only for a bar that is not exactly where Windows has its own. Nothing is saved: Windows
// works the space out again at the next start, when screens change, and when we put it back.
pub fn setWorkArea(area: &RECT) -> bool {
    unsafe {
        if let Ok(f) = CreateFileW(&spaceFile().h(), GENERIC_WRITE.0, FILE_SHARE_MODE(0), None, CREATE_ALWAYS, FILE_FLAGS_AND_ATTRIBUTES(0), None) { let _ = CloseHandle(f); }
        let mut r = *area;
        let mon = MonitorFromRect(area, MONITOR_DEFAULTTONEAREST);
        let was = monitorInfo(mon).1;
        // Quietly: when Explorer hears of the change, it puts its own space back at once.
        let ok = SystemParametersInfoW(SPI_SETWORKAREA, 0, Some(&mut r as *mut RECT as *mut c_void), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_ok();
        if ok { refit(mon, &was.rcWork, area); }
        logf!("space for windows is now {},{}-{},{}: {}", r.left, r.top, r.right, r.bottom, if ok { "ok" } else { "FAILED" });
        ok
    }
}
