//! Port of src/main.cpp
use crate::common::*;
use windows::core::w as wz;
use windows::Win32::Globalization::lstrcmpW;
use windows::Win32::System::Environment::{GetCommandLineW, GetEnvironmentVariableW};
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Power::RegisterPowerSettingNotification;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount, GetTickCount64};
use windows::Win32::System::Threading::{CreateMutexW, ExitProcess, GetCurrentProcess, GetCurrentThread, GetProcessTimes, GetThreadTimes};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Controls::{InitCommonControlsEx, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, RegisterHotKey, LASTINPUTINFO, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT};
use windows::Win32::UI::Shell::CommandLineToArgvW;

pub static g_mainWnd: AllThreads<HWND> = AllThreads::none();
static g_msgTaskbarCreated: G<u32> = G::new(0);
static g_msgShellHook: G<u32> = G::new(0);
static g_msgReport: G<u32> = G::new(0);
static g_msgDesign: G<u32> = G::new(0);
const T_REFRESH: usize = 1;
const T_TICK: usize = 2;
const T_SYNC: usize = 3;
const T_REBUILD: usize = 4;
const T_FAST: usize = 5;
const T_EDGE: usize = 6;

const kScreen: GUID = GUID::from_values(0x6fe69556, 0x704a, 0x47a0, [0x8f, 0x24, 0xc2, 0x8d, 0x93, 0x6f, 0xda, 0x47]); // GUID_CONSOLE_DISPLAY_STATE: 0 is off

pub fn requestExit() { unsafe { let _ = PostMessageW(Some(g_mainWnd.v()), WM_CLOSE, WPARAM(0), LPARAM(0)); } }

fn isNotificationCentre(h: HWND) -> bool {
    if className(h) != "Windows.UI.Core.CoreWindow" { return false; }
    let e = lower(baseName(appOf(h).target));
    e == "shellexperiencehost.exe" || e == "shellhost.exe"
}

// At once after a quiet moment, but only ten times a second for a program that changes its title all the time
static g_refreshAsked: G<bool> = G::new(false);
static g_refreshed: G<u64> = G::new(0);
fn refreshSoon() {
    if g_refreshAsked.v() { return; }
    g_refreshAsked.set(true);
    unsafe {
        let passed = GetTickCount64().wrapping_sub(g_refreshed.v());
        SetTimer(Some(g_mainWnd.v()), T_REFRESH, if passed < 100 { (130 - passed) as u32 } else { 30 }, None);
    }
}
unsafe extern "system" fn onEvent(_: HWINEVENTHOOK, ev: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
    if obj != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 || h.0.is_null() { return; }
    if ev != EVENT_OBJECT_DESTROY && GetAncestor(h, GA_ROOT) != h { return; }
    if ev == EVENT_OBJECT_DESTROY { launchGone(h); }
    if ev == EVENT_OBJECT_SHOW || ev == EVENT_OBJECT_UNCLOAKED { launchUnseen(h); launchOnShown(h); }
    if ev == EVENT_OBJECT_UNCLOAKED { launchStartShown(h); }
    if ev == EVENT_OBJECT_SHOW && className(h).isAt(0, 6, "Shell_") { barsTick(); } // Windows taskbar came back
    if ev == EVENT_SYSTEM_FOREGROUND { launchOnForeground(h); launchUnseen(h); setFlash(h, false); barsFullscreen(); if isNotificationCentre(h) { notifySeen(); } panelTick(); }
    if ev == EVENT_SYSTEM_MOVESIZEEND { launchForget(h); changeWin(h, |w| w.moved = GetTickCount64()); }
    // Most of these are menus, tooltips and parts of windows, which have no button.
    if ev == EVENT_OBJECT_NAMECHANGE || ev == EVENT_OBJECT_DESTROY || ev == EVENT_OBJECT_HIDE || ev == EVENT_OBJECT_CLOAKED { if findWin(h).is_none() { return; } }
    else if (ev == EVENT_OBJECT_SHOW || ev == EVENT_OBJECT_UNCLOAKED) && findWin(h).is_none() && !isAppWindow(h, false) && !isAppWindow(h, true) { return; }
    if ev == EVENT_OBJECT_NAMECHANGE { forgetIcon(h); }
    refreshSoon();
}

// While nobody touches the PC, the regular looks around can wait: what matters comes with an event anyway.
static g_calm: G<bool> = G::new(false);
fn pace(h: HWND) {
    unsafe {
        let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        let now = GetLastInputInfo(&mut i).as_bool() && GetTickCount().wrapping_sub(i.dwTime) > 5000 && !launchBusy() && !barsShowSeconds();
        if now == g_calm.v() { return; }
        g_calm.set(now);
        SetTimer(Some(h), T_TICK, if g_calm.v() { 1000 } else { 500 }, None);
        SetTimer(Some(h), T_FAST, if g_calm.v() { 500 } else { 150 }, None);
        if barsHide() { SetTimer(Some(h), T_EDGE, if g_calm.v() { 100 } else { 15 }, None); }
    }
}
pub fn rebuildSoon(ms: u32) { unsafe { SetTimer(Some(g_mainWnd.v()), T_REBUILD, ms, None); } }
pub fn paceCheck() { if g_calm.v() { pace(g_mainWnd.v()); } }

unsafe fn tick() {
    static turn: G<i32> = G::new(0);
    static look: G<i32> = G::new(0);
    // going through all windows is most of the work here
    let all = !g_calm.v() || { look.set(look.v().wrapping_add(1)); look.v() % 3 == 0 };
    if all { barsTick(); }
    turn.set(turn.v().wrapping_add(1));
    if turn.v() % 4 == 0 { if keptAnyBusy() && keptFree() { barsSettingsAgain(); } barsPreviewCheck(); barsSync(); }
    if turn.v() % 60 == 0 { keptTidy(); } // it asks Explorer; a change of the monitors has a message of its own
    static minute: G<u16> = G::new(99);
    let t = GetLocalTime();
    let tray = trayTick();
    let now = if barsShowSeconds() { t.wSecond } else { t.wMinute };
    let mut load = barsShowLoad() && loadTick();
    static player: G<WString> = G::new(WString::new());
    if barsHave(Kind::Music) {
        mediaWanted();
        let m = mediaNow();
        let p = m.id + (if m.playing { "+" } else { "-" }) + (if m.previous { "<" } else { "" }) + (if m.next { ">" } else { "" });
        load |= p != *player.get();
        player.set(p);
    }
    let changed = all && refreshWindows();
    if all { barsWindows(); rulesTick(); }
    placesTick(); // a monitor can go or return while nobody is there
    if changed || tray || load || now != minute.v() { minute.set(now); barsRepaint(); }
}

unsafe extern "system" fn mainProc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == g_msgTaskbarCreated.v() && msg != 0 { // Explorer restarted
        if trayAnnouncing() { return LRESULT(0); }
        logf!("explorer restarted");
        SetTimer(Some(h), T_REBUILD, 1000, None);
        return LRESULT(0);
    }
    if msg == g_msgDesign.v() && msg != 0 { barsSettingsAgain(); return LRESULT(0); }
    if msg == g_msgReport.v() && msg != 0 { barsReport(); return LRESULT(0); }
    if msg == g_msgShellHook.v() && msg != 0 {
        let w = HWND(lp.0 as *mut _);
        if wp.0 == 0x8006 /* HSHELL_FLASH */ && w != GetForegroundWindow() && !activating(w) { setFlash(w, true); barsRepaint(); }
        return LRESULT(0);
    }
    match msg {
        WM_TIMER => {
            let wp = wp.0;
            if wp == T_REFRESH { let _ = KillTimer(Some(h), wp); g_refreshAsked.set(false); g_refreshed.set(GetTickCount64()); refreshWindows(); barsWindows(); barsRepaint(); }
            else if wp == T_TICK { tick(); }
            else if wp == T_FAST {
                static front: G<HWND> = G::new(HWND(std::ptr::null_mut())); // not every change of the window in front comes with an event
                let fg = GetForegroundWindow();
                if fg != front.v() { front.set(fg); refreshSoon(); }
                launchDesktopTick(); barsCovered(false); launchTick(); activateTick(); desktopTick(); panelTick(); trayKeepFront(); previewTick(); barsTipTick();
                static watch: G<bool> = G::new(false); // the edge of the screen should answer at once, but only bars that hide need that
                if watch.v() != barsHide() { watch.set(!watch.v()); if watch.v() { SetTimer(Some(h), T_EDGE, 15, None); } else { let _ = KillTimer(Some(h), T_EDGE); } }
                pace(h);
            }
            else if wp == T_EDGE { barsAutoHide(); pace(h); }
            else if wp == T_SYNC { let _ = KillTimer(Some(h), wp); barsSync(); }
            else if wp == T_REBUILD { let _ = KillTimer(Some(h), wp); barsRebuild(); }
            return LRESULT(0);
        }
        WM_DISPLAYCHANGE => { logf!("displays changed: {}", GetSystemMetrics(SM_CMONITORS)); stableIdsForget(); SetTimer(Some(h), T_REBUILD, 1000, None); return LRESULT(0); }
        WM_SETTINGCHANGE => {
            if lp.0 != 0 && lstrcmpW(PCWSTR(lp.0 as *const u16), wz!("ImmersiveColorSet")) == 0 { SetTimer(Some(h), T_REBUILD, 500, None); }
            if wp.0 == SPI_SETHIGHCONTRAST.0 as usize { SetTimer(Some(h), T_REBUILD, 500, None); }
            return LRESULT(0);
        }
        WM_SYSCOLORCHANGE => { SetTimer(Some(h), T_REBUILD, 500, None); return LRESULT(0); } // high contrast can come with other colours
        WM_STATUS_CHANGED => { barsRepaint(); return LRESULT(0); }
        WM_FRAME => { framesStart(); barsFrame(); softFrame(); return LRESULT(0); }
        WM_STARTED => { launchStarted(wp); return LRESULT(0); }
        WM_POWERBROADCAST => {
            if wp.0 == PBT_POWERSETTINGCHANGE as usize {
                #[repr(C)] #[derive(Clone, Copy)] struct Setting { which: GUID, size: u32, state: u32 } // POWERBROADCAST_SETTING with what it says about the screen
                if let Some(s) = pointedAt::<Setting>(lp) { if s.which == kScreen && s.size as usize >= size_of::<u32>() { barsRest(s.state == 0); } }
            }
            return LRESULT(1);
        }
        WM_HOTKEY => {
            let k = wp.0;
            if k == HOTKEY_WIN as usize { onWinKey(); }
            else if k == HOTKEY_WIN_SHIFT as usize { onWinNumber(true); }
            else if k >= HOTKEY_OWN as usize && k < HOTKEY_OWN as usize + 3 { barsOwnKey(k as i32 - HOTKEY_OWN); }
            else { requestExit(); }
            return LRESULT(0);
        }
        WM_ENDSESSION => { if wp.0 != 0 { showWindowsTaskbars(); } return LRESULT(0); }
        WM_CLOSE => { let _ = DestroyWindow(h); return LRESULT(0); }
        WM_DESTROY => { PostQuitMessage(0); return LRESULT(0); }
        _ => {}
    }
    DefWindowProcW(h, msg, wp, lp)
}

fn processorMs(k: &FILETIME, u: &FILETIME) -> f64 {
    (((k.dwHighDateTime as u64) << 32 | k.dwLowDateTime as u64) + ((u.dwHighDateTime as u64) << 32 | u.dwLowDateTime as u64)) as f64 / 10000.0
}

pub fn wWinMain(inst: HINSTANCE, _: PWSTR) -> i32 { // main.rs calls it
    unsafe {
        let mut argc = 0i32;
        let argv = CommandLineToArgvW(GetCommandLineW(), &mut argc);
        let arg = |i: i32| if argc > i { WString::fromPtr((*argv.add(i as usize)).0) } else { WString::new() };
        let cmd = arg(1);
        let watched = if cmd == "--again" { wcstoll(&arg(2), 10).0.clamp(0, u32::MAX as i64) as u32 } else { 0 }; // by the copy that starts the bars again after a crash
        if (cmd == "--picture" || cmd == "--icon") && argc > 3 { ExitProcess(runPictureHelper(HANDLE(wcstoll(&arg(2), 10).0 as usize as *mut _), HANDLE(wcstoll(&arg(3), 10).0 as usize as *mut _), cmd == "--icon") as u32); }
        errorsTell();
        if cmd == "--watch" && argc > 2 { return runWatchdog(wcstoll(&arg(2), 10).0.min(u32::MAX as i64) as u32); }
        if cmd == "--restore" { showWindowsTaskbars(); return 0; }
        if cmd == "--design" || cmd == "--settings" { languageLoad(); return runDesigner(inst, &arg(2), cmd == "--settings"); }

        // The handle stays open until the program ends: the watchdog looks for this mutex.
        let mutex = CreateMutexW(None, false, wz!("RustyBar.Running"));
        if mutex.is_err() || GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(m) = mutex { let _ = CloseHandle(m); } // or the watchdog would take this window for bars that are up
            if cmd == "--again" { return 0; } // somebody was faster
            languageLoad();
            return runDesigner(inst, &WString::new(), true); // started again while the bars are up: most likely to change something
        }
        let alone = oldVersionClose(); // first: what it saves last comes along with its folder
        languageLoad();
        if !alone {
            logf!("MultiBar does not end");
            MessageBoxW(None, &tr("MultiBar, the old version, is still running. Close it first, then start RustyBar again.").h(), wz!("RustyBar"), MB_OK | MB_ICONINFORMATION);
            return 0;
        }
        let _ = OleInitialize(None); // plain COM would not allow dropping things on a bar
        gdip::startup();
        let ic = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_BAR_CLASSES };
        let _ = InitCommonControlsEx(&ic);

        g_cfg.get().load();
        rulesLoad();
        g_designs.get().load();
        if g_cfg.get().firstRun && cmd != "--quiet" && cmd != "--again" {
            let r = MessageBoxW(None,
                &tr("RustyBar will hide the Windows taskbar and show its own bar on every monitor.\n\n\
                It does not change any Windows settings. To get the normal taskbar back at any time:\n\
                \x20 \u{2022}  right-click an empty part of the bar and choose Exit, or\n\
                \x20 \u{2022}  press Ctrl + Alt + Shift + Q.\n\nStart RustyBar?").h(), wz!("RustyBar"), MB_OKCANCEL | MB_ICONINFORMATION);
            if r != IDOK { return 0; }
        }
        logf!("---- {} {} started", APP_NAME, APP_VERSION);

        let class = wz!("RustyBar.Main");
        let wc = WNDCLASSW { lpfnWndProc: Some(mainProc), hInstance: inst, lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        // A hidden normal window, since message-only windows miss broadcasts.
        g_mainWnd.set(CreateWindowExW(WS_EX_TOOLWINDOW, class, wz!("RustyBar"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None).unwrap_or_default());
        let main = g_mainWnd.v();
        g_msgTaskbarCreated.set(RegisterWindowMessageW(wz!("TaskbarCreated")));
        g_msgShellHook.set(RegisterWindowMessageW(wz!("SHELLHOOK")));
        g_msgDesign.set(RegisterWindowMessageW(wz!("RustyBar.DesignChanged")));
        g_msgReport.set(RegisterWindowMessageW(wz!("RustyBar.Report")));
        // Takes over the choices made before 0.8 and the design of MultiBar
        let old = match keptRead("design.txt") { Kept::Missing => true, Kept::Text(t) => t.find(kOldHead, 0) != NPOS, _ => false };
        if !g_cfg.get().firstRun && !keptAnyBusy() && old { g_designs.get().save(); }
        let _ = RegisterShellHookWindow(main);
        if RegisterHotKey(Some(main), HOTKEY_EXIT, MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, b'Q' as u32).is_err() { logf!("exit hotkey is taken"); }

        oldStartupTakeOver();
        // A new version often sits in a new folder. Windows should start the one that is in use.
        if startsWithWindows() && GetEnvironmentVariableW(wz!("RUSTYBAR_HOME"), None) == 0 { setStartsWithWindows(true); }

        startWatchdog(watched);
        framesTell(main);
        let _ = RegisterPowerSettingNotification(HANDLE(main.0), &kScreen, DEVICE_NOTIFY_WINDOW_HANDLE);
        barsInit(inst);
        g_designs.get().loadShown(); // the designer can be open already, with its preview on
        barsSync();
        trayInit(inst);
        trayAskForBadges();
        jumpListPrepare();
        statusStart();
        notifyStart();
        mediaStart();
        watchWinKey();
        let mut hooks: Vec<HWINEVENTHOOK> = Vec::new();
        let mut hook = |a: u32, b: u32| hooks.push(SetWinEventHook(a, b, None, Some(onEvent), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS));
        hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND);
        hook(EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND);
        hook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND);
        hook(EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE);
        hook(EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE);
        hook(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED);
        SetTimer(Some(main), T_TICK, 500, None);
        SetTimer(Some(main), T_FAST, 150, None);
        oldPicturesBring();

        let trace = GetEnvironmentVariableW(wz!("RUSTYBAR_HOME"), None) > 0; // the tests want to know what holds us up
        let mut took: BTreeMap<u32, Took> = BTreeMap::new(); // by message; timers of the main window by their number
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            let start = if trace { seconds() } else { 0.0 };
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
            if trace { took.entry(if m.message == WM_TIMER && m.hwnd == g_mainWnd.v() { m.wParam.0 as u32 } else { m.message }).or_insert_with(Took::new).add(seconds() - start); }
            if trace && seconds() - start > 0.01 { logf!("slow: message {:04x} ({}) took {:.0} ms", m.message, (m.wParam.0 & 0xFFFF) as i32, (seconds() - start) * 1000.0); }
        }
        for k in hooks { let _ = UnhookWinEvent(k); }
        if trace { // where the time went
            let mut v: Vec<(u32, Took)> = took.into_iter().collect();
            v.sort_by(|a, b| b.1.sum.total_cmp(&a.1.sum));
            for (msg, t) in v.iter().take(8) { logf!("time: message {:04x}, {} times, {:.0} ms, {:.3} each", msg, t.n, t.sum * 1000.0, t.each()); }
            let (mut a, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetProcessTimes(GetCurrentProcess(), &mut a, &mut e, &mut k, &mut u).is_ok() {
                let all = processorMs(&k, &u);
                if GetThreadTimes(GetCurrentThread(), &mut a, &mut e, &mut k, &mut u).is_ok() { logf!("time: {:.0} ms of processor time, {:.0} of it on the main thread", all, processorMs(&k, &u)); }
            }
        }
        barsDestroy();
        trayDestroy();
        showWindowsTaskbars();
        logf!("exited");
        ExitProcess(0)
    }
}
