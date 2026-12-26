// The big test for a real PC with two monitors. It works only with its own copies of testapp and a
// settings folder of its own (RUSTYBAR_HOME), and stops when a file named "stop" appears in the work folder.
//   pctest <RustyBar.exe> <testapp.exe> <work folder> [part ...]     parts: see parts in main; none is all
// It never prints window titles of other programs.
#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types, dead_code, unused_must_use, unused_variables)]
use rb::base::*;
use rb::ws;
use std::os::windows::ffi::OsStrExt;
use windows::core::{BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::{Com::*, Console::*, Environment::*, Performance::*, Power::*, SystemInformation::GetTickCount, Threading::*, WindowsProgramming::MulDiv};
use windows::Win32::UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*};
type S = WString;
const Start_: i32 = 1; const Search_: i32 = 2; const TaskView_: i32 = 3; const Widgets_: i32 = 4; const Apps_: i32 = 5; const Pin_: i32 = 6; const Window_: i32 = 7; const Tray_: i32 = 8; const Quick_: i32 = 9;
const Clock_: i32 = 10; const Bell_: i32 = 11; const Desktop_: i32 = 12; const Icon_: i32 = 13; const Space_: i32 = 14; const Line_: i32 = 15; const Music_: i32 = 16; const Load_: i32 = 17;
#[derive(Clone, Default)] struct Item { rc: RECT, kind: i32, exe: S, windows: i32 }
#[derive(Clone, Default)] struct Bar { rc: RECT, dpi: i32, away: bool, items: Vec<Item> }
#[derive(Clone)] struct Mon { h: HMONITOR, rc: RECT, work: RECT, dpi: u32 }
static exe: G<S> = G::new(S::new());
static app: G<S> = G::new(S::new());
static home: G<S> = G::new(S::new());
static mons: G<Vec<Mon>> = G::new(Vec::new());
static passed: G<i32> = G::new(0);
static failed: G<i32> = G::new(0);
static expected: G<POINT> = G::new(POINT { x: -1, y: -1 });
static bars: L<PROCESS_INFORMATION> = L::new(|| PROCESS_INFORMATION::default());
fn on(h: HWND) -> bool { !h.0.is_null() }   // if (h)
fn found(r: windows::core::Result<HWND>) -> HWND { r.unwrap_or_default() }

// ---- results
// printf of the C++ program: lines end with \r\n. Text that Windows gave is written like its %ls: letters above 255 end the output of that call.
fn outBytes(t: &[u8]) {
    let mut b = Vec::with_capacity(t.len() + 2);
    for &c in t { if c == b'\n' { b.push(b'\r'); } b.push(c); }
    unsafe { let mut got = 0; WriteFile(GetStdHandle(STD_OUTPUT_HANDLE).unwrap_or_default(), Some(&b), Some(&mut got), None); }
}
fn out(t: &str) { outBytes(t.as_bytes()); }
fn outWide(before: &str, t: &S) {
    let mut b = before.as_bytes().to_vec();
    for &c in t.iter() { if c > 255 { return outBytes(&b); } b.push(c as u8); }
    b.push(b'\n');
    outBytes(&b);
}
fn check(what: &str, ok: bool, more: impl Ws) {
    let more = more.ws();
    outWide(&format!("{}  {}{}", if ok { "ok  " } else { "FAIL" }, what, if more.empty() { "" } else { ": " }), &more);
    if ok { *passed.get() += 1 } else { *failed.get() += 1 }
}
// The C++ compiler works out the last argument first, so what is printed behind a check is the state before its waiting. The same here.
macro_rules! check { ($what:expr, $ok:expr, $more:expr) => {{ let more = $more.ws(); let ok = $ok; check($what, ok, more) }} }
fn info(what: &str, more: impl Ws) { outWide(&format!("info  {}: ", what), &more.ws()); }
fn stop(why: &str) -> ! { expected.get().x = -1; out(&format!("STOPPED: {}\n", why)); cleanUp(); out(&format!("{} passed, {} failed\n", passed.v(), failed.v())); unsafe { ExitProcess(2) } }

// ---- input
fn sleep(ms: i32) { unsafe { Sleep(ms as u32) } }
fn cls(h: HWND) -> S { let mut b = [0u16; 128]; unsafe { GetClassNameW(h, &mut b); } S::upTo0(&b) }
fn title(h: HWND) -> S { let mut b = [0u16; 128]; unsafe { GetWindowTextW(h, &mut b); } S::upTo0(&b) }
fn exeOf(h: HWND) -> S {
    unsafe {
        let mut pid = 0; GetWindowThreadProcessId(h, Some(&mut pid));
        let mut b = [0u16; MAX_PATH as usize]; let mut n = MAX_PATH;
        if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) { QueryFullProcessImageNameW(p, PROCESS_NAME_FORMAT(0), PWSTR(b.as_mut_ptr()), &mut n); CloseHandle(p); }
        let mut s = S::upTo0(&b); s = s.substr(s.find_last_of("\\").wrapping_add(1));
        for c in s.iter_mut() { if (65..=90).contains(c) { *c += 32; } }   // towlower without a locale
        s
    }
}
// Only our own windows may be clicked, and only they and Windows' own Start and quick settings may get keys.
fn ours(h: HWND) -> bool {
    let h = if on(h) { unsafe { GetAncestor(h, GA_ROOT) } } else { HWND::default() };
    if !on(h) { return false; }
    let (c, e) = (cls(h), exeOf(h));
    c == "TestApp" || (e == "solo.exe" && c == "WorkerW") || (e == "rustybar.exe" && (c.isAt(0, 9, "RustyBar.") || c == "#32768"))
}
fn shell(h: HWND) -> bool {
    let (c, e) = (cls(h), exeOf(h));
    e == "startmenuexperiencehost.exe" || e == "searchhost.exe" || e == "searchapp.exe" || e == "shellexperiencehost.exe" || e == "shellhost.exe" ||
        (e == "explorer.exe" && c != "CabinetWClass")
}
static bumps: G<i32> = G::new(0);
fn cursor() -> Option<POINT> { let mut p = POINT::default(); unsafe { GetCursorPos(&mut p) }.ok().map(|_| p) }
fn astray() -> bool { let e = expected.v(); cursor().map_or(false, |p| e.x >= 0 && ((p.x - e.x).abs() > 3 || (p.y - e.y).abs() > 3)) }
fn watch() {   // a file named "stop" in the work folder ends the test and puts everything back
    if cursor().is_none() { stop("no access to the desktop (locked?)"); }
    if unsafe { GetFileAttributesW(&(home.get().clone() + "\\stop").h()) } != INVALID_FILE_ATTRIBUTES { stop("asked to"); }
}
fn spot(p: POINT) -> S { ws!("{},{}", p.x, p.y) }
fn hold() -> bool {   // a bumped desk or a mouse tool must not make a click miss; false: the pointer will not stay
    for _ in 0..15 {
        if !astray() { sleep(20); if !astray() { return true; } }
        let p = cursor().unwrap_or_default();
        let mut c = RECT::default(); unsafe { GetClipCursor(&mut c); }
        *bumps.get() += 1;
        out(&format!("info  the mouse was at {} instead of {}, put back ({}); allowed area {},{} to {},{}\n", spot(p), spot(expected.v()), bumps.v(), c.left, c.top, c.right, c.bottom));
        unsafe { ClipCursor(None); }   // some mouse tools keep the pointer on one monitor for a moment
        unsafe { SetCursorPos(expected.v().x, expected.v().y); } sleep(40);
    }
    !astray()
}
fn moveTo(x: i32, y: i32) { unsafe { ClipCursor(None); SetCursorPos(x, y); } expected.set(POINT { x, y }); sleep(40); }
fn glide(x: i32, y: i32) { watch(); moveTo(x - 6, y); moveTo(x - 2, y); moveTo(x, y); }
fn button(f: MOUSE_EVENT_FLAGS) { let mut i = INPUT::default(); i.r#type = INPUT_MOUSE; i.Anonymous.mi = MOUSEINPUT { dwFlags: f, ..Default::default() }; unsafe { SendInput(&[i], size_of::<INPUT>() as i32); } }
fn mayClick() -> bool {   // looks at where the pointer really is, right before the press
    if !hold() { let p = cursor().unwrap_or_default(); check("not clicked, the pointer does not stay", false, spot(p) + " instead of " + spot(expected.v())); return false; }
    let p = cursor().unwrap_or_default();
    let h = unsafe { WindowFromPoint(p) };
    if ours(h) { return true; }
    let r = if on(h) { unsafe { GetAncestor(h, GA_ROOT) } } else { HWND::default() };
    check("not clicked, another window is there", false, if on(r) { exeOf(r) + " (" + cls(r) + ") at " + spot(p) } else { w("nothing") });
    false
}
fn click(x: i32, y: i32, right: bool) {
    glide(x, y);
    if !mayClick() { return; }
    button(if right { MOUSEEVENTF_RIGHTDOWN } else { MOUSEEVENTF_LEFTDOWN }); sleep(50);
    button(if right { MOUSEEVENTF_RIGHTUP } else { MOUSEEVENTF_LEFTUP }); sleep(80);
    if astray() { hold(); }
}
fn mid(r: &RECT) -> POINT { POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 } }
fn clickRect(r: &RECT, right: bool) { let p = mid(r); click(p.x, p.y, right); }
fn drag(a: POINT, b: POINT) {
    glide(a.x, a.y);
    hold();
    if !mayClick() { return; }
    button(MOUSEEVENTF_LEFTDOWN); sleep(80);
    for i in 1..=14 { moveTo(a.x + (b.x - a.x) * i / 14, a.y + (b.y - a.y) * i / 14); }
    sleep(150); button(MOUSEEVENTF_LEFTUP); sleep(150);
}
fn keys(v: &[VIRTUAL_KEY]) {   // held down together
    watch();
    let f = unsafe { GetForegroundWindow() };
    // Not even Windows' own desktop gets Ctrl keys: Ctrl+Z there would undo a file operation.
    if v[0] != VK_LWIN && !ours(f) && (v[0] == VK_CONTROL || !shell(f)) { check("not typed, another window is in front", false, if on(f) { exeOf(f) + " (" + cls(f) + ")" } else { w("nothing") }); return; }
    let one = |k: VIRTUAL_KEY, up: bool| {
        let mut i = INPUT::default(); i.r#type = INPUT_KEYBOARD;
        i.Anonymous.ki = KEYBDINPUT { wVk: k, wScan: unsafe { MapVirtualKeyW(k.0 as u32, MAPVK_VK_TO_VSC) } as u16,
            dwFlags: KEYBD_EVENT_FLAGS(if up { KEYEVENTF_KEYUP.0 } else { 0 } | if k == VK_LWIN { KEYEVENTF_EXTENDEDKEY.0 } else { 0 }), ..Default::default() };
        unsafe { SendInput(&[i], size_of::<INPUT>() as i32); } sleep(if k == VK_ESCAPE { 60 } else { 25 });
    };
    for &k in v { one(k, false); }
    for &k in v.iter().rev() { one(k, true); }
}
fn until(ms: i32, mut f: impl FnMut() -> bool) -> bool { let mut t = 0; while t <= ms { if f() { return true; } sleep(50); if t % 500 == 0 { watch(); } t += 50; } false }

// ---- looking around
fn monOf(h: HWND) -> i32 { if !on(h) { return -1; } let m = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) }; mons.get().iter().position(|x| x.h == m).map_or(-1, |i| i as i32) }
fn cloaked(h: HWND) -> bool { let mut c = 0u32; unsafe { DwmGetWindowAttribute(h, DWMWINDOWATTRIBUTE(14), &mut c as *mut u32 as _, 4); } c != 0 }
fn visible(h: HWND) -> bool { unsafe { IsWindowVisible(h).as_bool() } }
/// EnumWindows; the closure says whether to go on
fn eachWindow(mut f: impl FnMut(HWND) -> bool) {
    unsafe extern "system" fn step(h: HWND, p: LPARAM) -> BOOL { let f = &mut *(p.0 as *mut &mut dyn FnMut(HWND) -> bool); f(h).into() }
    let mut d: &mut dyn FnMut(HWND) -> bool = &mut f;
    unsafe { EnumWindows(Some(step), LPARAM(&mut d as *mut _ as isize)); }
}
fn mine(name: impl Ws) -> HWND {   // a testapp window by its title
    let (n, mut r) = (name.ws(), HWND::default());
    eachWindow(|h| { if visible(h) && cls(h) == "TestApp" && title(h) == n { r = h; return false; } true });
    r
}
fn count(name: impl Ws) -> i32 {
    let (n, mut c) = (name.ws(), 0);
    eachWindow(|h| { if visible(h) && cls(h) == "TestApp" && (n.empty() || title(h) == n) { c += 1; } true });
    c
}
fn fg() -> HWND { unsafe { GetForegroundWindow() } }
fn front(name: impl Ws) -> bool { let f = fg(); on(f) && cls(f) == "TestApp" && title(f) == name.ws() }
fn where_(h: HWND) -> S { if on(h) { exeOf(h) + " (" + cls(h) + ") on monitor " + ws!("{}", monOf(h) + 1) } else { w("nothing") } }
fn startOn() -> i32 {   // the monitor Start or Search is open on, or -1
    let f = fg();
    if !on(f) || cls(f) != "Windows.UI.Core.CoreWindow" || cloaked(f) { return -1; }
    let e = exeOf(f);
    if e == "startmenuexperiencehost.exe" || e == "searchhost.exe" || e == "searchapp.exe" { monOf(f) } else { -1 }
}
fn launcherOpen() -> bool {
    static av: G<Option<IAppVisibility>> = G::new(None);
    unsafe {
        if av.get().is_none() { av.set(CoCreateInstance(&AppVisibility, None, CLSCTX_INPROC_SERVER).ok()); }
        av.get().as_ref().map_or(false, |v| v.IsLauncherVisible().map_or(false, |b| b.as_bool())) || startOn() >= 0
    }
}
fn closeStart() { if launcherOpen() { keys(&[VK_ESCAPE]); if !until(800, || !launcherOpen()) { keys(&[VK_ESCAPE]); sleep(500); } } }
fn explorerBar(second: bool) -> HWND {   // Windows' own taskbar, not the hidden one RustyBar makes for tray icons
    let mut h = HWND::default();
    loop {
        h = found(unsafe { FindWindowExW(None, Some(h), &w(if second { "Shell_SecondaryTrayWnd" } else { "Shell_TrayWnd" }).h(), None) });
        if !on(h) || exeOf(h) == "explorer.exe" { return h; }
    }
}
fn findWindow(c: &str) -> HWND { found(unsafe { FindWindowW(&w(c).h(), None) }) }

// ---- RustyBar
fn write(name: &str, text: impl Ws) {
    let text = text.ws();
    unsafe {
        let f = CreateFileW(&(home.get().clone() + "\\" + name).h(), GENERIC_WRITE.0, FILE_SHARE_MODE(0), None, CREATE_ALWAYS, FILE_FLAGS_AND_ATTRIBUTES(0), None).unwrap_or(INVALID_HANDLE_VALUE);
        let mut u = vec![0u8; text.size() * 3 + 1];
        let n = WideCharToMultiByte(CP_UTF8, 0, &text, Some(&mut u), None, None);
        let mut got = 0; WriteFile(f, Some(&u[..n as usize]), Some(&mut got), None); CloseHandle(f);
    }
}
fn read(name: &str) -> S {
    unsafe {
        let Ok(f) = CreateFileW(&(home.get().clone() + "\\" + name).h(), GENERIC_READ.0, FILE_SHARE_MODE(7), None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return S::new() };
        let mut u = vec![0u8; GetFileSize(f, None) as usize]; let mut got = 0;
        if !u.is_empty() { ReadFile(f, Some(&mut u), Some(&mut got), None); }
        CloseHandle(f);
        let mut t = WString(vec![0; u.len()]); let n = MultiByteToWideChar(CP_UTF8, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), &u, Some(&mut t.0)); t.resize(n as usize);
        t
    }
}
fn barsMain() -> HWND { findWindow("RustyBar.Main") }
fn look() -> Vec<Bar> {
    unsafe {
        DeleteFileW(&(home.get().clone() + "\\report.txt").h());
        SendMessageTimeoutW(barsMain(), RegisterWindowMessageW(&w("RustyBar.Report").h()), WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 3000, None);
    }
    let t = read("report.txt");
    let mut v: Vec<Bar> = Vec::new();
    let mut a = 0;
    loop {
        let b = t.findc('\n', a); if b == NPOS { break; }
        let mut f = vec![S::new()];
        for i in a..b { if t[i] == b'\r' as u16 { continue; } if t[i] == b'\t' as u16 { f.push(S::new()); } else { f.last_mut().unwrap().push(t[i]); } }
        a = b + 1;
        if f.len() < 7 { continue; }
        let r = RECT { left: f[1].toi(), top: f[2].toi(), right: f[3].toi(), bottom: f[4].toi() };
        if f[0] == "bar" { v.push(Bar { rc: r, dpi: f[5].toi(), away: f[6] == "away", items: Vec::new() }); }
        else if !v.is_empty() && f.len() > 7 { v.last_mut().unwrap().items.push(Item { rc: r, kind: f[5].toi(), exe: f[6].clone(), windows: f[7].toi() }); }
    }
    let mut sorted = vec![Bar::default(); mons.get().len()];   // in the order of the monitors
    for x in &v { for m in 0..mons.get().len() { let mut q = RECT::default(); if unsafe { IntersectRect(&mut q, &x.rc, &mons.get()[m].rc) }.as_bool() { sorted[m] = x.clone(); } } }
    sorted
}
fn item(mon: i32, kind: i32, o: &mut Item, name: &str, mut nth: i32) -> bool {
    let v = look();
    for i in &v[mon as usize].items { if i.kind == kind && (name.is_empty() || unsafe { lstrcmpiW(&i.exe.h(), &w(name).h()) } == 0) && { nth -= 1; nth + 1 == 0 } { *o = i.clone(); return true; } }
    false
}
fn itemS(mon: i32, kind: i32, o: &mut Item, name: &S) -> bool { item(mon, kind, o, &name.text(), 0) }
fn clickItem(mon: i32, kind: i32, name: &str, right: bool) -> bool {
    let mut i = Item::default();
    if !item(mon, kind, &mut i, name, 0) {
        let mut have = S::new(); let v = look(); for x in &v[mon as usize].items { have += ws!(" {}", x.kind) + if x.exe.empty() { S::new() } else { w(":") + &x.exe }; }
        info("not on the bar", ws!("{} {}", kind, name) + ", there is" + have); return false;
    }
    clickRect(&i.rc, right);
    true
}
fn startBars() {
    unsafe {
        SetEnvironmentVariableW(&w("RUSTYBAR_HOME").h(), &home.get().h());
        let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
        let mut c = (w("\"") + exe.get() + "\" --quiet").z();
        CreateProcessW(&exe.get().h(), Some(PWSTR(c.as_mut_ptr())), None, None, false, PROCESS_CREATION_FLAGS(0), None, None, &si, &mut *bars.get());
    }
    until(8000, || on(barsMain()) && look()[0].dpi != 0);
    sleep(1500);
}
fn endBars() -> bool {
    let h = barsMain();
    if !on(h) { return true; }
    close(h);
    until(6000, || !on(barsMain()))
}
fn close(h: HWND) { unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); } }
fn design(text: impl Ws) {
    let text = text.ws();
    write("design.txt", if text.empty() { S::new() } else { w("rustybar design 1\n") + text });
    unsafe { PostMessageW(Some(barsMain()), RegisterWindowMessageW(&w("RustyBar.DesignChanged").h()), WPARAM(0), LPARAM(0)); }
    sleep(1200);
}
fn folder() -> S { home.get().clone() + "\\apps\\" }
fn run(name: &str, args: impl Ws) {
    let mut c = (w("\"") + folder() + name + ".exe\" " + args).z();
    let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() }; let mut pi = PROCESS_INFORMATION::default();
    unsafe { if CreateProcessW(None, Some(PWSTR(c.as_mut_ptr())), None, None, false, PROCESS_CREATION_FLAGS(0), None, &folder().h(), &si, &mut pi).is_ok() { CloseHandle(pi.hThread); CloseHandle(pi.hProcess); } }
}
fn open(name: &str, t: impl Ws, mon: i32, x: i32, y: i32, more: impl Ws) -> HWND {   // x and y inside the monitor
    let t = t.ws();
    unsafe { AllowSetForegroundWindow(ASFW_ANY); }
    let q = mons.get()[mon as usize].rc;
    run(name, t.clone() + ws!(" {} {}", q.left + x, q.top + y) + " aware " + more);
    until(4000, || on(mine(&t)));
    sleep(600);
    mine(&t)
}
fn closeApps() {   // only our own test windows
    for _ in 0..3 {
        eachWindow(|h| { if cls(h) == "TestApp" { close(h); } true });
        if until(1500, || count("") == 0) { break; }
    }
    sleep(300);
}
static gameExe: G<S> = G::new(S::new());   // a full-screen program that is running; out of the way in every part but its own
fn gameWindow() -> HWND {
    let mut r = HWND::default();
    if !gameExe.get().empty() { eachWindow(|h| { if visible(h) && !on(found(unsafe { GetWindow(h, GW_OWNER) })) && exeOf(h) == *gameExe.get() { r = h; return false; } true }); }
    r
}
fn iconic(h: HWND) -> bool { unsafe { IsIconic(h).as_bool() } }
fn showGame(show: bool) {
    let g = gameWindow();
    if !on(g) || !iconic(g) == show { return; }
    unsafe { ShowWindowAsync(g, if show { SW_RESTORE } else { SW_MINIMIZE }); }
    let mut i = 0; while i < 40 && !iconic(g) != show { sleep(100); i += 1; }
    sleep(1000);
}
fn cleanUp() {
    unsafe { DeleteFileW(&(home.get().clone() + "\\stop").h()); }   // or the waiting below would stop again
    button(MOUSEEVENTF_LEFTUP);
    let d = findWindow("RustyBar.Designer");
    if on(d) && exeOf(d) == "rustybar.exe" { unsafe { let mut pid = 0; GetWindowThreadProcessId(d, Some(&mut pid)); if let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid) { TerminateProcess(p, 0); CloseHandle(p); } } }
    closeApps();
    endBars();
    showGame(true);
}
fn popup(c: &str) -> bool { let h = findWindow(c); on(h) && visible(h) }
fn rectOf(h: HWND) -> RECT { let mut r = RECT::default(); unsafe { GetWindowRect(h, &mut r); } r }
fn placement(h: HWND) -> WINDOWPLACEMENT { let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() }; unsafe { GetWindowPlacement(h, &mut p); } p }
fn mainMonitor() -> HMONITOR { unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) } }
fn nMons() -> i32 { mons.get().len() as i32 }

// ---- the parts
fn tBars() {
    let v = look();
    for m in 0..mons.get().len() {
        let (r, q, dpi) = (v[m].rc, mons.get()[m].rc, mons.get()[m].dpi);
        check("a bar lies along the bottom of the monitor", r.left == q.left && r.right == q.right && r.bottom == q.bottom, ws!("monitor {}, height {}", m + 1, r.bottom - r.top));
        check("it has the size for the monitor's scaling", v[m].dpi == dpi as i32 && r.bottom - r.top == unsafe { MulDiv(48, dpi as i32, 96) }, "");
    }
    let (a, b) = (explorerBar(false), explorerBar(true));
    check("Windows' own taskbars are hidden", on(a) && !visible(a) && (!on(b) || !visible(b)), "");
    for m in 0..mons.get().len() {
        let h = open("left", "Full", m as i32, 200, 200, "max");
        let r = rectOf(h);
        check("a maximized window stops at the bar", on(h) && (r.bottom - v[m].rc.top).abs() <= 16, ws!("{} against {}", r.bottom, v[m].rc.top));
        closeApps();
    }
}
fn launchOn(m: i32) {
    clickItem(m, Pin_, "left.exe", false);
    let up = until(5000, || on(mine("Left")));
    sleep(700);
    check!("a pinned app opens on the monitor of its bar", up && monOf(mine("Left")) == m, where_(mine("Left")));
    check!("and it is in front", front("Left"), where_(fg()));
    closeApps();
    clickItem(m, Pin_, "jumpy.exe", false);
    until(5000, || on(mine("Jumpy")));
    sleep(2500);
    check!("also an app that moves itself back to the main monitor", monOf(mine("Jumpy")) == m, where_(mine("Jumpy")));
    closeApps();
}
fn tLaunch() { for m in 0..nMons() { launchOn(m); } }
fn tRight() { for _ in 0..4 { launchOn(1); } }   // clicks on the right monitor only
fn tWindows() {
    sleep(6500);   // for a few seconds, RustyBar still places new windows of an app that was started from a bar
    for m in 0..nMons() {
        open("left", "One", m, 200, 200, ""); open("solo", "Two", m, 900, 300, "");
        clickItem(m, Window_, "left.exe", false);
        check!("a click brings a window to the front", until(1500, || front("One")), where_(fg()));
        clickItem(m, Window_, "left.exe", false);
        check("a second click minimizes it", until(1500, || iconic(mine("One"))), "");
        { let wp = placement(mine("One")); info("place while minimized", ws!("{}", wp.rcNormalPosition.left)); sleep(700); }
        clickItem(m, Window_, "left.exe", false);
        check!("a third brings it back", until(1500, || !iconic(mine("One")) && front("One")), where_(fg()));
        let other = (m + 1) % nMons();
        let mut i = Item::default(); let to = look()[other as usize].clone();
        if item(m, Window_, &mut i, "left.exe", 0) {
            let mut gap = to.rc; for x in &to.items { if x.kind == Pin_ || x.kind == Window_ { gap.left = max(gap.left, x.rc.right); } }
            drag(mid(&i.rc), POINT { x: gap.left + 60, y: mid(&to.rc).y });
            check!("dragging a button to the other bar moves the window", until(2500, || monOf(mine("One")) == other), where_(mine("One")));
        }
        closeApps();
    }
    open("left", "One", 0, 200, 200, "");
    let mut i = Item::default();
    if item(0, Window_, &mut i, "left.exe", 0) {
        glide(900, 700); let p = mid(&i.rc); glide(p.x, p.y);
        check("resting on a button shows a preview", until(2500, || popup("RustyBar.Preview")), "");
        let h = findWindow("RustyBar.Preview"); let r = rectOf(h);
        info("preview size", ws!("{} x {}", r.right - r.left, r.bottom - r.top));
        glide(p.x, mons.get()[0].rc.top + 60);
        check("and it goes away again", until(2500, || !popup("RustyBar.Preview")), "");
    }
    closeApps();
}
fn tStart() {
    closeStart();
    for m in 0..nMons() {
        clickItem(m, Start_, "", false);
        let up = until(2500, || startOn() == m);
        check("the Start button opens Start on its monitor", up, where_(fg()));
        sleep(500);
        clickItem(m, Start_, "", false);
        check!("and closes it", until(2000, || !launcherOpen()), where_(fg()));
        closeStart();
    }
    for m in 0..nMons() {
        open("left", "One", m, 300, 300, "");
        let (mut first, mut right, mut closed, tries) = (0, 0, 0, 10); let mut slow = S::new();
        for k in 0..tries {
            let r = rectOf(mine("One"));
            click(r.left + 200, r.top + 150, false);
            sleep(250 + k * 60);
            let t = unsafe { GetTickCount() };
            keys(&[VK_LWIN]);
            if until(2000, || launcherOpen()) { first += 1; slow += ws!("{} ", unsafe { GetTickCount() }.wrapping_sub(t)); }
            until(600, || startOn() == m);
            if startOn() == m { right += 1; }
            sleep(300);
            keys(&[VK_LWIN]);
            if until(2000, || !launcherOpen()) { closed += 1; }
            closeStart();
        }
        let n = ws!(" of {} on monitor {}", tries, m + 1);
        check("the Windows key opens Start with the first press", first == tries, ws!("{}", first) + &n);
        info("milliseconds until Start is open", slow);
        check("on the monitor in use", right == tries, ws!("{}", right) + &n);
        check("and the next press closes it", closed == tries, ws!("{}", closed) + &n);
        closeApps();
    }
    for m in 0..nMons() {
        open("left", "One", m, 200, 200, ""); open("solo", "Two", m, 900, 300, "");
        let mut good = 0; let mut got = S::new();
        for k in 0..6 {
            keys(&[VK_LWIN]); until(2000, || launcherOpen()); sleep(k * 150);
            let want = if k % 2 != 0 { "Two" } else { "One" };
            clickItem(m, Window_, if k % 2 != 0 { "solo.exe" } else { "left.exe" }, false);
            let ok = until(3000, || front(want) && !launcherOpen());
            good += ok as i32; if !ok { got += where_(fg()) + "; "; }
            closeStart();
        }
        check("with Start open, a click on a button shows that app", good == 6, ws!("{} of 6 ", good) + got);
        keys(&[VK_LWIN]); until(2000, || launcherOpen()); sleep(300);
        clickItem(m, Pin_, "jumpy.exe", false);
        check!("and a click on a pin starts that app in front", until(5000, || front("Jumpy")), where_(fg()));
        closeStart(); closeApps();
    }
}
fn tNumbers() {
    for m in 0..nMons() {
        let base = open("solo", "Base", m, 300, 300, ""); let r = rectOf(base); click(r.left + 200, r.top + 150, false);
        keys(&[VK_LWIN, VK_1]);
        check!("Win+1 starts the first pin on the monitor in use", until(5000, || on(mine("Left")) && monOf(mine("Left")) == m), where_(mine("Left")));
        sleep(600); check("Start stays closed", !launcherOpen(), "");
        keys(&[VK_LWIN, VK_1]);
        check("Win+1 again minimizes it", until(2000, || iconic(mine("Left"))), "");
        closeApps();
    }
}
fn tFull() {
    for m in 0..nMons() {
        let q = mons.get()[m as usize].rc;
        open("left", "One", m, 200, 200, "");
        let g = open("solo", "Game", m, 0, 0, ws!("w={} h={}", q.right - q.left, q.bottom - q.top));
        unsafe { SetForegroundWindow(g); }
        let barAt = |m: usize| { let r = look()[m].rc; let p = POINT { x: r.left + 5, y: mid(&r).y }; let h = unsafe { WindowFromPoint(p) }; on(h) && cls(h) == "RustyBar.Bar" };
        let barThere = || barAt(m as usize);
        check("a full-screen window covers the bar", until(3000, || !barThere()), "");
        check("the other monitor keeps its bar", barAt((m as usize + 1) % mons.get().len()), "");
        let mut good = 0; let mut got = S::new();
        for _ in 0..4 {
            click(q.right - 300, q.top + 500, false); until(1500, || front("Game")); sleep(400);
            keys(&[VK_LWIN]); until(2500, || launcherOpen() && barThere()); sleep(200);
            clickItem(m, Window_, "left.exe", false);
            let ok = until(3500, || front("One") && !launcherOpen());
            good += ok as i32; if !ok { got += where_(fg()) + "; "; }
            closeStart();
        }
        check("over it, the Windows key and a click on a button show that app", good == 4, ws!("{} of 4 ", good) + got);
        closeApps();
        check("without it the bar is back", until(3000, barThere), "");
    }
}
/// h = a window of this class, and it is there and visible
fn shown(h: &mut HWND, c: &str) -> bool { *h = findWindow(c); on(*h) && visible(*h) }
fn whereOr(h: HWND) -> S { if on(h) { where_(h) } else { w("no window") } }
fn tTray() {
    open("solo", "Tray", 0, 400, 300, "realtray realbadge");
    sleep(1500);
    let log = read("log.txt");
    check("a tray icon made the normal way arrives", log.find("tray icon added: solo.exe", 0) != NPOS, "");
    for m in 0..nMons() {
        clickItem(m, Tray_, "", false);
        let mut h = HWND::default(); let up = until(2000, || shown(&mut h, "RustyBar.Tray"));
        check("the arrow opens the hidden icons on its monitor", up && monOf(h) == m, whereOr(h));
        clickItem(m, Tray_, "", false); sleep(600);
        check("and closes them", !(on(h) && unsafe { IsWindow(Some(h)) }.as_bool() && visible(h)), "");
    }
    let opens = |kind: i32, what: &str| {
        for m in 0..nMons() {
            let before = fg();
            let mut mainDpi = 96;
            for x in mons.copy() { if x.h == mainMonitor() { mainDpi = x.dpi; } }
            if !clickItem(m, kind, "", false) { continue; }
            if mons.get()[m as usize].dpi != mainDpi {   // Windows' own would be cut off here, so it is our panel
                let mut h = HWND::default();
                check!("the status icons open the panel for sound on their monitor", until(2500, || shown(&mut h, "RustyBar.Panel")) && monOf(h) == m, whereOr(h));
                sleep(800); let r = rectOf(h); info("the panel is at", spot(POINT { x: r.left, y: r.top }) + " to " + spot(POINT { x: r.right, y: r.bottom }));
                clickItem(m, kind, "", false); sleep(500);
                check("and close it", !popup("RustyBar.Panel"), "");
                continue;
            }
            until(2500, || { let f = fg(); on(f) && f != before && cls(f) != "RustyBar.Bar" });
            sleep(500);
            let f = fg(); let r = rectOf(f);
            check(what, f != before && monOf(f) == m, where_(f) + ", " + spot(POINT { x: r.left, y: r.top }) + " to " + spot(POINT { x: r.right, y: r.bottom }));
            keys(&[VK_ESCAPE]); sleep(700);
        }
    };
    opens(Quick_, "the status icons open quick settings on their monitor");
    // On the main monitor the clock, and everywhere the bell, would show private notifications.
    for m in 0..nMons() {
        if mons.get()[m as usize].h == mainMonitor() || !clickItem(m, Clock_, "", false) { continue; }
        let mut h = HWND::default();
        check!("the clock of the other monitor opens a calendar there", until(2500, || shown(&mut h, "RustyBar.Panel")) && monOf(h) == m, whereOr(h));
        sleep(800); clickItem(m, Clock_, "", false); sleep(500);
        check("and closes it", !popup("RustyBar.Panel"), "");
    }
    closeApps();
}
fn tDesktop() {   // a window of ours with the class of the desktop stands in for it, so no icon of anybody is touched
    let real = findWindow("Progman"); let icons = if on(real) { found(unsafe { FindWindowExW(Some(real), None, &w("SHELLDLL_DefView").h(), None) }) } else { HWND::default() };
    info("the icons of the real desktop are in", if on(icons) { "Progman" } else { "another window" });
    sleep(6500);
    for m in 0..nMons() {
        let other = (m + 1) % nMons();
        let (here, there_) = (mons.get()[m as usize].rc, mons.get()[other as usize].rc);
        run("solo", ws!("Desk {} {} aware cls=WorkerW", here.left + 300, here.top + 300));
        let mut desk = HWND::default();
        until(4000, || { desk = found(unsafe { FindWindowW(&w("WorkerW").h(), &w("Desk").h()) }); on(desk) });
        sleep(800);
        let r = rectOf(desk);
        clickRect(&r, false); clickRect(&r, false);
        let mut h = open("left", "Icon", other, 200, 200, "");
        check!("an app from the desktop opens on that monitor", until(2000, || monOf(mine("Icon")) == m), where_(h));
        h = open("left", "Later", other, 260, 260, "");
        check!("and only that one", !until(1500, || monOf(mine("Later")) == m), where_(h));
        h = open("jumpy", "Once", other, 320, 320, "single");
        open("solo", "Front", other, 380, 380, "");
        let i = mine("Icon"); if on(i) { close(i); }   // it covers the desktop
        sleep(6500);
        let there = monOf(h) == other;
        clickRect(&r, false); clickRect(&r, false);
        run("jumpy", ws!("Once {} {} aware single", there_.left + 320, there_.top + 320));
        check!("a window that was open comes to the desktop that was used", there && until(4000, || monOf(h) == m), where_(h));
        if on(desk) { close(desk); }
        closeApps();
    }
}
fn entry(h: HMENU, text: &str) -> i32 {
    unsafe {
        for i in 0..GetMenuItemCount(Some(h)) { let mut t = [0u16; 80]; GetMenuStringW(h, i as u32, Some(&mut t), MF_BYPOSITION); if lstrcmpW(PCWSTR(t.as_ptr()), &w(text).h()) == 0 { return i; } }
    }
    -1
}
fn openMenu() -> (bool, HWND) { let mut menu = HWND::default(); (until(2000, || shown(&mut menu, "#32768")), menu) }
fn menuOf(menu: HWND) -> HMENU { if on(menu) { HMENU(unsafe { SendMessageW(menu, 0x01E1 /* MN_GETHMENU */, None, None) }.0 as _) } else { HMENU::default() } }
fn itemRect(h: HMENU, at: i32, r: &mut RECT) -> bool { unsafe { GetMenuItemRect(None, h, at as u32, r) }.is_ok() }
fn choose(text: &str) -> bool {   // from the menu that is open
    let (_, menu) = openMenu();
    let h = menuOf(menu);
    let at = if !h.0.is_null() { entry(h, text) } else { -1 };
    let mut r = RECT::default();
    if at < 0 || !itemRect(h, at, &mut r) { if on(menu) { keys(&[VK_ESCAPE]); } return false; }
    clickRect(&r, false);
    sleep(500);
    true
}
fn tHome() {   // an app with a monitor of its own
    sleep(6500);
    for m in 0..nMons() {
        let other = (m + 1) % nMons();
        clickItem(m, Pin_, "left.exe", true);
        check("an app gets a monitor", choose("Always open on this monitor"), "");
        let mut h = open("left", "Home", other, 200, 200, "");
        check!("it opens there", until(2000, || monOf(mine("Home")) == m), where_(h));
        h = open("left", "Big", other, 200, 200, "max");
        check!("also maximized", until(2000, || monOf(mine("Big")) == m && unsafe { IsZoomed(mine("Big")) }.as_bool()), where_(h));
        h = open("solo", "Else", other, 300, 300, "");
        check!("other apps do not", monOf(h) == other, where_(h));
        closeApps();
        clickItem(other, Pin_, "left.exe", false);
        check!("a click on the other bar opens it on that monitor", until(5000, || on(mine("Left")) && monOf(mine("Left")) == other), where_(mine("Left")));
        closeApps();
        sleep(6500);
        clickItem(m, Pin_, "left.exe", true);
        choose("Always open on this monitor");
        h = open("left", "Free", other, 200, 200, "");
        check!("and it can be switched off", monOf(h) == other, where_(h));
        closeApps();
    }
}
fn tComeback() {   // RustyBar pretends that the last monitor is off while a file off.txt exists; we move the windows as Windows would
    let (mut last, mut first) = (0i32, 0i32);
    let left = |m: i32| mons.get()[m as usize].rc.left;
    for m in 0..nMons() { if left(m) > left(last) { last = m; } if left(m) < left(first) { first = m; } }
    if last == first { return; }
    let names = ["Plain", "Big", "Small"];
    let mut h = [HWND::default(); 3]; let (mut was, mut now) = ([RECT::default(); 3], [RECT::default(); 3]);
    for i in 0..3 { h[i] = open("left", names[i], last, 200 + 80 * i as i32, 200 + 60 * i as i32, if i == 1 { "max" } else { "" }); }
    unsafe { ShowWindow(h[2], SW_MINIMIZE); }
    sleep(1500);
    for i in 0..3 { let p = placement(h[i]); unsafe { GetWindowRect(h[i], &mut was[i]); } if i == 2 { was[i] = p.rcNormalPosition; } }
    let file = (home.get().clone() + "\\off.txt").h();
    unsafe { if let Ok(f) = CreateFileW(&file, GENERIC_WRITE.0, FILE_SHARE_MODE(0), None, CREATE_ALWAYS, FILE_FLAGS_AND_ATTRIBUTES(0), None) { CloseHandle(f); } }
    sleep(1200);
    let q = mons.get()[first as usize].rc;
    for i in 0..3 {
        unsafe {
            ShowWindow(h[i], SW_SHOWNOACTIVATE);
            SetWindowPos(h[i], None, q.left + 300 + 50 * i as i32, q.top + 300, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            if i != 0 { ShowWindow(h[i], if i == 1 { SW_MAXIMIZE } else { SW_MINIMIZE }); }
        }
    }
    sleep(1500);
    check("the windows are on the other monitor now", monOf(h[0]) == first && monOf(h[1]) == first, "");
    unsafe { DeleteFileW(&file); }
    sleep(7000);
    for i in 0..3 { let p = placement(h[i]); unsafe { GetWindowRect(h[i], &mut now[i]); } if i == 2 { now[i] = p.rcNormalPosition; } }
    let text = |r: &RECT| ws!("{},{} to {},{}", r.left, r.top, r.right, r.bottom);
    let same = |i: usize| unsafe { EqualRect(&was[i], &now[i]) }.as_bool();
    let both = |i: usize| text(&now[i]) + ", was " + text(&was[i]);
    check("a window returns with its monitor", same(0), both(0));
    check("a maximized one too", unsafe { IsZoomed(h[1]) }.as_bool() && same(1), both(1));
    check("a minimized one stays minimized", iconic(h[2]), "");
    unsafe { ShowWindow(h[2], SW_RESTORE); } sleep(600);
    check("and opens in its old place", monOf(h[2]) == last && same(2), both(2));
    closeApps();
}
fn tMenu() {   // display settings from the bar's own menu, found by its keyboard letter order is fragile, so by text
    let emptySpot = |b: &Bar| { let mut right = b.rc.left; for i in &b.items { if i.kind == Pin_ || i.kind == Window_ { right = max(right, i.rc.right); } } POINT { x: right + 120, y: mid(&b.rc).y } };
    for m in 0..nMons() {
        let b = look()[m as usize].clone(); let p = emptySpot(&b);
        click(p.x, p.y, true);
        let (up, menu) = openMenu();
        if !up { check("the bar's menu opens", false, ""); continue; }
        let h = menuOf(menu);
        let (n, at) = (unsafe { GetMenuItemCount(Some(h)) }, entry(h, "Windows display settings"));
        let mut r = RECT::default();
        check("the bar's menu opens", at >= 0 && itemRect(h, at, &mut r), ws!("{} entries", n));
        if at < 0 { keys(&[VK_ESCAPE]); continue; }
        let mut was = false;
        eachWindow(|x| { if visible(x) && !cloaked(x) && cls(x) == "ApplicationFrameWindow" { was = true; } true });
        if was { info("display settings", "skipped, a store app is already open"); keys(&[VK_ESCAPE]); sleep(300); continue; }
        clickRect(&r, false);
        let mut s = HWND::default();
        until(6000, || { let f = fg(); s = if on(f) && cls(f) == "ApplicationFrameWindow" { f } else { HWND::default() }; on(s) });
        sleep(1200);
        check("display settings open on that monitor", on(s) && monOf(s) == m, where_(if on(s) { s } else { fg() }));
        if on(s) { close(s); }
        sleep(1200);
    }
    let b = look()[0].clone(); let p = emptySpot(&b);
    click(p.x, p.y, true);
    let (_, menu) = openMenu();
    let h = menuOf(menu);
    let mut at = if !h.0.is_null() { entry(h, "Use another design") } else { -1 };
    let mut r = RECT::default();
    if at >= 0 && itemRect(h, at, &mut r) {
        clickRect(&r, false); sleep(700);
        let looks = unsafe { GetSubMenu(h, at) };
        at = entry(looks, "Neon");
        if at >= 0 && itemRect(looks, at, &mut r) { clickRect(&r, false); }
    }
    check("another design from the menu", until(2500, || read("design.txt").find("back=#FF0B1026", 0) != NPOS), "");
    if on(findWindow("#32768")) { keys(&[VK_ESCAPE]); }
    design("");
}
fn tDesigns() {
    let sideOf = |t: &S| { let e = t.find("edge=", 0); if e == NPOS { 0 } else { t[e + 5] as i32 - '0' as i32 } };
    // Where a maximized window ends against where the bar begins, on the side the bar is on.
    let meets = |t: &S, x: &RECT, r: &RECT, more: &mut S| {
        let side = sideOf(t);
        let (a, b) = match side { 0 => (x.bottom, r.top), 1 => (x.top, r.bottom), 2 => (x.left, r.right), _ => (x.right, r.left) };
        *more = ws!("{} against {}", a, b);
        (a - b).abs() <= 30
    };
    let there = |t: &S, r: &RECT, q: &RECT| {
        let side = sideOf(t);
        let gap = match side { 0 => q.bottom - r.bottom, 1 => r.top - q.top, 2 => r.left - q.left, _ => q.right - r.right };
        gap >= 0 && gap < 40 && (if side < 2 { r.right - r.left > r.bottom - r.top } else { r.bottom - r.top > r.right - r.left })
    };
    let mut more = S::new();
    let d = [
        ("top bar", "edge=1\nheight=30\nicon=16\nbutton=32\nlabels=0\ncentre=clock\nright=tray status bell\n"),
        ("floating dock", "left=\ncentre=start line apps line tray status clock\nright=\nfit=1\naway=8\nheight=64\nicon=40\nbutton=52\ncorner=20\nborder=1\nlabels=0\ngroup=1\nopacity=80\nblur=1\nhoverStyle=1\n"),
        ("bar at the left", "edge=2\nlabels=0\nright=load tray status clock bell desktop\n"),
        ("floating bar at the right", "edge=3\naway=8\ninset=8\ncorner=14\nheight=64\nicon=32\nlabels=0\n"),
        ("thick see-through bar", "height=72\nicon=32\nopacity=50\nblur=1\nright=music load tray status clock bell desktop\nloadStyle=2\n"),
    ];
    for (name, text) in d {
        let text = w(text);
        design("");
        for m in 0..mons.get().len() { open("solo", ws!("Old{}", m), m as i32, 200, 200, "max"); }
        design(&text);
        let v = look();
        sleep(1500);
        for m in 0..mons.get().len() {
            let r = v[m].rc; let x = rectOf(mine(ws!("Old{}", m)));
            let ok = meets(&text, &x, &r, &mut more);
            check("a window that was maximized already makes room", ok, &more);
        }
        closeApps();
        for m in 0..mons.get().len() {
            let (r, q) = (v[m].rc, mons.get()[m].rc);
            out(&format!("{}  {} on monitor {}: {},{} to {},{}\n", "info", name, m + 1, r.left, r.top, r.right, r.bottom));
            check("the bar is where the design puts it", there(&text, &r, &q), "");
            let h = open("left", "Full", m as i32, 200, 200, "max");
            let x = rectOf(h);
            let ok = meets(&text, &x, &r, &mut more);
            check("a maximized window stops at it", ok, &more);
            closeApps();
            clickItem(m as i32, Pin_, "left.exe", false);
            check!("its buttons work", until(5000, || on(mine("Left")) && monOf(mine("Left")) == m as i32), where_(mine("Left")));
            closeApps();
        }
    }
    design("autoHide=1\n");
    for m in 0..nMons() {
        let q = mons.get()[m as usize].rc;
        glide(q.left + 900, q.top + 700);
        check("a bar that hides itself goes", until(4000, || look()[m as usize].away), "");
        let h = open("left", "Full", m, 200, 200, "max"); let x = rectOf(h);
        check("and maximized windows get its space", on(h) && x.bottom >= q.bottom - 2, ws!("{} of {}", x.bottom, q.bottom));
        glide(q.left + 900, q.bottom - 1);
        check("the mouse at the edge brings it", until(3000, || !look()[m as usize].away), "");
        glide(q.left + 900, q.top + 700);
        closeApps();
    }
    design("");
    sleep(1000);
    for m in mons.copy() {
        let i = monitorInfo(m.h);
        check("afterwards the space for windows is as before", unsafe { EqualRect(&i.rcWork, &m.work) }.as_bool(), ws!("{} was {}", i.rcWork.bottom, m.work.bottom));
    }
}
fn monitorInfo(h: HMONITOR) -> MONITORINFO { let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; unsafe { GetMonitorInfoW(h, &mut i); } i }
fn tDesigner() {
    for m in 0..nMons() {
        design("");
        let q = mons.get()[m as usize].rc;
        glide(q.left + 900, q.top + 700);
        let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() }; let mut pi = PROCESS_INFORMATION::default();
        let mut c = (w("\"") + exe.get() + "\" --design").z();
        unsafe { CreateProcessW(&exe.get().h(), Some(PWSTR(c.as_mut_ptr())), None, None, false, PROCESS_CREATION_FLAGS(0), None, None, &si, &mut pi); }
        let mut h = HWND::default();
        until(6000, || shown(&mut h, "RustyBar.Designer"));
        sleep(1500);
        check("the designer opens", on(h) && monOf(h) == m, where_(h));
        if !on(h) { continue; }
        unsafe { SetForegroundWindow(h); }
        let u = unsafe { GetDpiForWindow(h) } as f64 / 96.0;
        let mut cr = RECT::default(); unsafe { GetClientRect(h, &mut cr); }
        let mut o = POINT { x: 0, y: 0 }; unsafe { ClientToScreen(h, &mut o); }
        let (W, H) = (cr.right as f64 / u, cr.bottom as f64 / u);
        let at = |x: f64, y: f64| POINT { x: (o.x as f64 + x * u) as i32, y: (o.y as f64 + y * u) as i32 };
        let press = |x: f64, y: f64| { let p = at(x, y); click(p.x, p.y, false); sleep(250); };
        let (mut a, mut b, mut f) = (0i64, 0i64, 0i64);
        unsafe {
            QueryPerformanceFrequency(&mut f); QueryPerformanceCounter(&mut a);
            for _ in 0..20 { SendMessageW(h, WM_TIMER, Some(WPARAM(1)), Some(LPARAM(0))); }
            QueryPerformanceCounter(&mut b);
        }
        let ms = ((b - a) * 1000 / f / 20) as i32;
        check("it draws quickly enough", ms < 50, ws!("{} ms a picture at {} x {}", ms, cr.right, cr.bottom));
        // Where things are; see frame() in designer.cpp
        let top = 98.0; let lower = max(max(270.0, H * 0.45), min(16.0 * 24.0 + 12.0, H - top - 44.0 - 190.0)); let areaBottom = H - lower - 44.0; let pages = areaBottom + 44.0;
        let row = min(34.0, (H - pages - 6.0) / 16.0); let px0 = 14.0 + 168.0 + 4.0;
        let page = |n: i32| press(60.0, pages + 6.0 + (n + 1) as f64 * row + row / 2.0);   // the search box is above them
        page(1);
        let seg = px0 + min(420.0, W - px0 - 20.0);
        press(seg - 60.0, pages + 10.0 + 21.0);   // Start and apps: in the middle
        press(W - 60.0, 70.0);                    // Use on my bars
        sleep(1200);
        let t = read("design.txt");
        check("Start and apps move to the middle of the real bars", t.find("centre=start apps", 0) != NPOS, "");
        let mut s = Item::default();
        if item(m, Start_, &mut s, "", 0) { check("Start is no longer at the left end", s.rc.left > q.left + (q.right - q.left) / 5, ws!("{}", s.rc.left - q.left)); }
        page(2);
        press(px0 + 100.0, pages + 10.0 + 23.0);   // nothing there, only focus
        page(0);
        keys(&[VK_CONTROL, VK_Z]); sleep(400);
        keys(&[VK_CONTROL, VK_S]); sleep(1200);
        check("undo and save bring them back", read("design.txt").find("centre=start", 0) == NPOS, "");
        close(h);
        let there = || unsafe { IsWindow(Some(h)) }.as_bool();
        check("it closes without a question when all is saved", until(3000, || !there()), "");
        if there() { unsafe { TerminateProcess(pi.hProcess, 0); } sleep(500); }
        unsafe { CloseHandle(pi.hThread); CloseHandle(pi.hProcess); }
    }
}
// The same things many times over: nothing may pile up in a program that runs all day.
#[derive(Default)] struct Used { gdi: u32, user: u32, handles: u32, cpu: f64 }
fn used() -> Used {
    unsafe {
        let mut pid = 0; GetWindowThreadProcessId(barsMain(), Some(&mut pid));
        let mut u = Used::default();
        let p = match OpenProcess(PROCESS_QUERY_INFORMATION, false, pid) { Ok(p) => p, Err(e) => { info("process", ws!("{}, error {}", pid, e.code().0 as u32 & 0xFFFF)); return u; } };
        u.gdi = GetGuiResources(p, GR_GDIOBJECTS); u.user = GetGuiResources(p, GR_USEROBJECTS); GetProcessHandleCount(p, &mut u.handles);
        let (mut a, mut b, mut k, mut n) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        if GetProcessTimes(p, &mut a, &mut b, &mut k, &mut n).is_ok() { u.cpu = (((k.dwHighDateTime as u64 + n.dwHighDateTime as u64) << 32) + k.dwLowDateTime as u64 + n.dwLowDateTime as u64) as f64 / 1e7; }
        CloseHandle(p);
        u
    }
}
fn tSoak() {
    let round = |i: i32| {
        for m in 0..nMons() {
            open("left", "Soak", m, 200 + i % 5 * 30, 200, "realbadge");
            let mut it = Item::default();
            if item(m, Window_, &mut it, "left.exe", 0) { let p = mid(&it.rc); glide(p.x, p.y); until(1500, || popup("RustyBar.Preview")); glide(p.x, mons.get()[m as usize].rc.top + 60); }
            clickItem(m, Tray_, "", false); sleep(150); clickItem(m, Tray_, "", false); sleep(100);
            if mons.get()[m as usize].h != mainMonitor() { clickItem(m, Clock_, "", false); sleep(300); clickItem(m, Clock_, "", false); sleep(100); }
            closeApps();
        }
        design(if i % 2 != 0 { "" } else { "height=60\ncorner=12\nlabels=0\n" });
    };
    for i in 0..4 { round(i); }   // whatever is made once and kept is there now
    sleep(1500);
    let mut a = used();
    for i in 0..16 { round(i); }
    sleep(1500);
    let mut b = used();
    if a.handles == 0 || b.handles == 0 { check("RustyBar still runs and can be measured", false, ws!("{}", unsafe { GetLastError() }.0)); return; }
    let text = |x: u32, y: u32| ws!("{} to {}", x, y);
    check("drawing objects do not pile up", b.gdi <= a.gdi + 8, text(a.gdi, b.gdi));
    check("windows and menus do not pile up", b.user <= a.user + 8, text(a.user, b.user));
    check("handles do not pile up", b.handles <= a.handles + 24, text(a.handles, b.handles));
    sleep(1000); a = used(); sleep(20000); b = used();
    check("at rest it takes next to nothing", (b.cpu - a.cpu) / 20.0 < 0.02, ws!("{:.6}% of one processor", (b.cpu - a.cpu) / 20.0 * 100.0));
}
fn tCrash() {
    unsafe { TerminateProcess(bars.get().hProcess, 1); }
    check("after a crash Windows' own taskbar comes back", until(6000, || { let a = explorerBar(false); on(a) && visible(a) }), "");
    sleep(1500);
    startBars();
    check("and RustyBar starts again", on(barsMain()) && !visible(explorerBar(false)), "");
    check("a normal exit ends it", endBars(), "");
    sleep(800);
    let (a, b) = (explorerBar(false), explorerBar(true));
    check("and Windows' taskbars are back", on(a) && visible(a) && (!on(b) || visible(b)), "");
    startBars();
}
fn tGame() {   // the real full-screen program that is already running; only the Windows key and the bar
    let g = gameWindow();
    if !on(g) { info("game", "not running"); return; }
    showGame(true);
    sleep(6500);   // as in tWindows
    let m = monOf(g); let mut good = 0; let mut got = S::new();
    let name = gameExe.get().text();
    open("left", "One", m, 200, 200, "");
    for _ in 0..6 {
        let mut i = Item::default();
        if item(m, Window_, &mut i, &name, 0) { clickRect(&i.rc, false); }
        if !until(3000, || fg() == g) { got += "game not in front; "; clickItem(m, Window_, &name, false); sleep(1000); }
        sleep(800);
        keys(&[VK_LWIN]); until(2500, || launcherOpen()); sleep(400);
        clickItem(m, Window_, "left.exe", false);
        let ok = until(3500, || front("One") && !launcherOpen());
        good += ok as i32; if !ok { got += where_(fg()) + "; "; }
        closeStart();
    }
    check("over the real game, the Windows key and a click show an app", good == 6, ws!("{} of 6 ", good) + got);
    closeApps();
}

fn main() { std::process::exit(wmain(std::env::args_os().map(|a| WString(a.encode_wide().collect())).collect())); }
fn wmain(v: Vec<S>) -> i32 {
    let c = v.len();
    if c < 4 { out("pctest <RustyBar.exe> <testapp.exe> <work folder> [bars launch windows start numbers full tray desktop home comeback menu designs designer soak crash right game=fm.exe]   (game= alone runs only its own part)\n"); return 1; }
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        exe.set(v[1].clone()); app.set(v[2].clone()); home.set(v[3].clone());
        if on(barsMain()) { out("RustyBar is already running; exit it first\n"); return 1; }
        SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED);
        unsafe extern "system" fn add(h: HMONITOR, _: HDC, _: *mut RECT, _: LPARAM) -> BOOL { let i = monitorInfo(h); mons.get().push(Mon { h, rc: i.rcMonitor, work: i.rcWork, dpi: 96 }); true.into() }
        EnumDisplayMonitors(None, None, Some(add), LPARAM(0));
        mons.get().sort_by(|a, b| a.rc.left.cmp(&b.rc.left));
        if mons.get().len() < 2 { out("needs two monitors\n"); return 1; }
        CreateDirectoryW(&home.get().h(), None); CreateDirectoryW(&folder().h(), None);
        for n in ["left", "jumpy", "solo"] { CopyFileW(&app.get().h(), &(folder() + n + ".exe").h(), false); }
        DeleteFileW(&(home.get().clone() + "\\log.txt").h()); DeleteFileW(&(home.get().clone() + "\\design.txt").h());
        let r0 = mons.get()[0].rc;
        let mut s = w("labels=1\nseen=1\n");
        let (x, y) = (r0.left + 300, r0.top + 300);
        // Pins are stored per monitor; without a block the program would take over the pins of Windows.
        for m in mons.copy() {
            let mut mi = MONITORINFOEXW::default(); mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32; GetMonitorInfoW(m.h, &mut mi as *mut _ as *mut MONITORINFO);
            let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
            EnumDisplayDevicesW(PCWSTR(mi.szDevice.as_ptr()), 0, &mut d, EDD_GET_DEVICE_INTERFACE_NAME);
            s += w("monitor=") + S::upTo0(&d.DeviceID) + "\n";
            s += w("pin=Left\t") + folder() + ws!("left.exe\tLeft {} {} aware\t\t", x, y) + folder() + "\n";
            s += w("pin=Jumpy\t") + folder() + ws!("jumpy.exe\tJumpy {} {} aware jump=700\t\t", x, y) + folder() + "\n";
        }
        write("settings.txt", s);
        for i in 4..c { if v[i].isAt(0, 5, "game=") { gameExe.set(v[i].substr(5)); } }
        startBars();
        if c > 5 { showGame(false); }
        for m in 0..mons.get().len() { let d = look()[m].dpi as u32; mons.get()[m].dpi = d; }
        for m in mons.get().iter_mut() { m.work = monitorInfo(m.h).rcWork; }
        if !on(barsMain()) { out("RustyBar did not start\n"); cleanUp(); return 1; }
        let parts: [(&str, fn()); 15] = [("bars", tBars), ("launch", tLaunch), ("windows", tWindows), ("start", tStart), ("numbers", tNumbers), ("full", tFull),
            ("tray", tTray), ("desktop", tDesktop), ("home", tHome), ("comeback", tComeback), ("menu", tMenu), ("designs", tDesigns), ("designer", tDesigner), ("soak", tSoak), ("crash", tCrash)];
        for (name, f) in parts {
            let mut want = c < 5;
            for i in 4..c { want |= lstrcmpW(&v[i].h(), &w(name).h()) == 0; }
            if !want { continue; }
            out(&format!("---- {}\n", name));
            f();
        }
        for i in 4..c { if v[i] == "right" { out("---- right\n"); tRight(); } }   // only when asked for
        if !gameExe.get().empty() { out("---- game\n"); tGame(); }
        cleanUp();
        out(&format!("{} passed, {} failed\n", passed.v(), failed.v()));
        (failed.v() != 0) as i32
    }
}
