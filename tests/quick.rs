//! Quick tests of what can be tried without a taskbar: `cargo test`. They run on Windows, GitHub runs them for every change.
//! They keep to a settings folder of their own, one after the other (RUST_TEST_THREADS in .cargo/config.toml), because the program
//! has global values. The bars themselves are tried by the scripts in test/.
#![allow(non_snake_case)]
use rb::common::*;
use std::sync::OnceLock;
use windows::Win32::Foundation::SYSTEMTIME;

/// Settings go to an empty folder instead of those of the person who runs the tests. Call it first in each test that reads or writes any.
fn ownFolder() -> &'static std::path::Path {
    static DIR: OnceLock<std::path::PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join("RustyBar quick tests");
        let _ = std::fs::remove_dir_all(&dir); // of the last time
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("RUSTYBAR_HOME", &dir);
        dir
    })
}

fn day(y: u16, m: u16, d: u16) -> SYSTEMTIME {
    addDays(&SYSTEMTIME { wYear: y, wMonth: m, wDay: d, ..Default::default() }, 0) // addDays finds the day of the week
}

#[test]
fn settingsStayInTheOwnFolder() {
    let dir = ownFolder();
    assert_eq!(dataDir().to_string(), dir.to_str().unwrap());
    let file = dataDir() + "\\text.txt";
    let text = "one line\r\nZażółć gęślą jaźń \u{1F980}\r\n";
    assert!(writeText(&file, text));
    assert_eq!(readText(&file), text);
}

#[test]
fn everyReadyDesignComesBackFromItsText() {
    assert!(readyDesigns().len() > 10);
    for one in readyDesigns() {
        let mut back = Design::default();
        assert!(readDesign(&designText(&one.d), &mut back), "{}", one.name);
        assert!(same(&one.d, &back), "{} is another design after reading it:\n{}\n{}", one.name, designText(&one.d), designText(&back));
    }
}

#[test]
fn everyNumberOfADesignIsKeptWithinItsLimits() {
    for f in designFields() {
        let Some(n) = f.num else { continue };
        if f.type_ == FieldType::Colour { continue; }
        for (typed, kept) in [(i32::MIN, f.lo), (f.lo, f.lo), (f.hi, f.hi), (i32::MAX, f.hi)] {
            let mut d = Design::default();
            assert!(readDesign(&w(&format!("rustybar design 1\r\n{}={}\r\n", f.key, typed)), &mut d));
            assert_eq!(d.num(n), kept, "{}={}", f.key, typed);
        }
    }
}

#[test]
fn otherTextIsNoDesign() {
    let mut d = Design::default();
    for t in ["", "height=40", "design 1", "\u{0}\u{1}\u{2}"] { assert!(!readDesign(&w(t), &mut d), "{:?}", t); }
    assert!(same(&d, &Design::default()));
}

#[test]
fn noPartOfABarIsThereTwice() {
    let mut d = Design::default();
    assert!(readDesign(&w("rustybar design 1\r\nleft=start apps start\r\ncentre=apps clock\r\nright=clock nonsense tray\r\n"), &mut d));
    assert_eq!((d.left.to_string(), d.centre.to_string(), d.right.to_string()), ("start apps".into(), "clock".into(), "tray".into()));
}

#[test]
fn weeksAreCountedAsInEurope() {
    for (d, week) in [(day(2026, 1, 1), 1), (day(2026, 12, 28), 53), (day(2027, 1, 3), 53), (day(2027, 1, 4), 1), (day(2024, 12, 30), 1), (day(2021, 1, 1), 53)] {
        assert_eq!(weekOf(&d), week, "{}-{}-{}", d.wYear, d.wMonth, d.wDay);
    }
}

#[test]
fn daysAreCountedOverLeapYears() {
    let d = addDays(&day(2028, 2, 28), 2);
    assert_eq!((d.wYear, d.wMonth, d.wDay), (2028, 3, 1));
    assert_eq!(daysBetween(&day(2028, 1, 1), &day(2029, 1, 1)), 366);
    assert_eq!(daysBetween(&day(2027, 1, 1), &day(2026, 12, 31)), -1);
}

#[test]
fn polishHasThreeForms() {
    ownFolder();
    assert!(languageChoose(1));
    assert_eq!(trCount(1, "%1 window|%1 windows"), "1 window");
    assert_eq!(trCount(5, "%1 window|%1 windows"), "5 windows");
    assert!(languageChoose(2));
    let forms = [1, 2, 5, 12, 22, 25].map(|n| trCount(n, "%1 window|%1 windows").to_string());
    assert!(languageChoose(1));
    assert_eq!(forms, ["1 okno", "2 okna", "5 okien", "12 okien", "22 okna", "25 okien"]);
}

#[test]
fn namesOfFiles() {
    assert_eq!(baseName("C:\\Some folder\\app.exe"), "app.exe");
    assert_eq!(dirName("C:\\Some folder\\app.exe"), "C:\\Some folder");
    assert_eq!(baseName("app.exe"), "app.exe");
    assert_eq!(lower("ŻÓŁW.EXE"), "żółw.exe");
}

#[test]
fn contrastIsMeasuredAsForTheWeb() {
    let (black, white) = (Color::rgb(0, 0, 0), Color::rgb(255, 255, 255));
    assert!((contrastOf(black, white) - 21.0).abs() < 0.01);
    assert!((contrastOf(white, white) - 1.0).abs() < 0.01);
    // colours as in the contrast themes of Windows 11: text stays readable on a chosen button
    for (back, text, mark) in [((0, 0, 0), (255, 255, 255), (138, 238, 251)), ((45, 50, 54), (255, 255, 255), (140, 226, 142)), ((255, 250, 239), (61, 61, 61), (144, 57, 9)), ((32, 32, 32), (255, 255, 255), (214, 180, 253))] {
        let c = |t: (i32, i32, i32)| Color::rgb(t.0, t.1, t.2);
        let k = Contrast { back: c(back), text: c(text), dim: c(text), mark: c(mark), onMark: c(back) };
        assert!(contrastOf(k.tint(), k.text) >= 7.0);
    }
}

#[test]
fn highContrastKeepsThePlaceAndLeavesNothingBehindTheText() {
    ownFolder();
    for n in readyDesigns() {
        let mut d = n.d.clone();
        plainDesign(&mut d);
        assert_eq!((d.edge, d.height, d.icon, d.autoHide, d.left.clone()), (n.d.edge, n.d.height, n.d.icon, n.d.autoHide, n.d.left.clone()));
        assert_eq!((d.opacity, d.show, d.follow, d.back, d.text), (100, 0, 0, 0, 0));
        assert!(d.image.empty() && d.border >= 1);
    }
}

#[test]
fn aQuestionAboutATrayIconStaysAsLongAsItsMessage() { // Explorer says no to a shorter one, and the icon was missing on the bars
    let mut sent: Vec<u8> = (0..1484u32).map(|i| i as u8).collect();
    sent[4..8].copy_from_slice(&0u32.to_ne_bytes()); // NIM_ADD
    sent[20..24].copy_from_slice(&0xB7u32.to_ne_bytes()); // with a notification (0x10)
    let asked = rb::tray::asChange(&sent);
    assert_eq!(asked.len(), sent.len());
    assert_eq!(asked[4..8], 1u32.to_ne_bytes()); // NIM_MODIFY
    assert_eq!(asked[20..24], 0xA7u32.to_ne_bytes());
    assert_eq!((&asked[..4], &asked[8..20], &asked[24..]), (&sent[..4], &sent[8..20], &sent[24..]));
}

#[test]
fn everySettingIsExplained() {
    use rb::designer::demo::says;
    use rb::explain::*;
    let known: Vec<String> = designFields().iter().map(|f| f.key.to_string()).chain(ruleFields().iter().map(|f| format!("rule:{}", f.key))).collect();
    for k in &known { assert!(explained(k).is_some(), "{k} has no entry in explain.rs"); }
    for f in ruleFields() { assert_eq!(ruleKey(f), format!("rule:{}", f.key)); }
    ownFolder();
    languageChoose(2);
    let polish = |t: &str| t.is_empty() || tr(t) != t;
    for (i, e) in allExplained().iter().enumerate() {
        assert!(e.key.starts_with("row:") || known.iter().any(|k| k == e.key), "{} is no setting", e.key);
        assert!(!allExplained()[..i].iter().any(|o| o.key == e.key), "{} is there twice", e.key);
        assert!(!e.short.is_empty() && e.short.chars().count() <= 200, "{}: the short text has to fit under the mouse", e.key);
        assert!(polish(e.short) && polish(e.long), "{} has no Polish text", e.key);
        let variants = variantsOf(e).split('|').count() as i32;
        match e.demo {
            Demo::None => {}
            Demo::Play(s) => for v in 0..variants { assert!(!says(s, v).is_empty() && polish(says(s, v)), "{}: nothing is said about picture {v}", e.key); },
            Demo::Bars(values, _) => assert!(!values.is_empty(), "{}", e.key),
        }
    }
    languageChoose(1);
}
/// Needs two monitors and says nothing with one. The window is never seen: it stays hidden, or cloaked as those of store apps are before they show.
#[test]
fn aWindowThatIsNotShownYetMovesUnseen() {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
    use windows::Win32::UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if m == WM_DPICHANGED { // as apps do: the size that Windows suggests
            let r = *(lp.0 as *const RECT);
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        if m == WM_APP { // as Windows does it for a store app that was maximized: first its place, then the size
            let _ = SetWindowPos(h, None, wp.0 as i32, lp.0 as i32, 900, 700, SWP_NOZORDER | SWP_NOACTIVATE);
            std::thread::sleep(std::time::Duration::from_millis(5));
            let _ = ShowWindow(h, SW_MAXIMIZE);
        }
        if m == WM_DESTROY { PostQuitMessage(0); }
        DefWindowProcW(h, m, wp, lp)
    }
    unsafe extern "system" fn one(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> windows::core::BOOL { (*(l.0 as *mut Vec<HMONITOR>)).push(m); true.into() }
    // A program of its own, as far as Windows can tell: a window in another thread
    fn open(x: i32, y: i32, cloaked: bool, maximized: bool) -> (HWND, std::thread::JoinHandle<()>) {
        let (tell, told) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let h = CreateWindowExW(Default::default(), windows::core::w!("RustyBar.Test.Unseen"), windows::core::w!("unseen"), WS_OVERLAPPEDWINDOW, x, y, 800, 600, None, None, None, None).unwrap();
            if cloaked {
                let on = windows::core::BOOL(1);
                DwmSetWindowAttribute(h, DWMWA_CLOAK, &on as *const _ as *const _, 4).unwrap();
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                if maximized { let _ = ShowWindow(h, SW_MAXIMIZE); }
            }
            tell.send(h.0 as isize).unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
        });
        (HWND(told.recv().unwrap() as *mut _), thread)
    }
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut all: Vec<HMONITOR> = Vec::new();
        let _ = EnumDisplayMonitors(None, None, Some(one), LPARAM(&mut all as *mut _ as isize));
        if all.len() < 2 { return; }
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: windows::core::w!("RustyBar.Test.Unseen"), ..Default::default() });
        for (cloaked, maximized) in [(false, false), (true, false), (true, true)] { for (from, to) in [(all[0], all[1]), (all[1], all[0])] {
            let work = |m: HMONITOR| { let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; assert!(GetMonitorInfoW(m, &mut mi).as_bool()); mi.rcWork };
            let (a, b) = (work(from), work(to));
            let (h, thread) = open(a.left + 200, a.top + 150, cloaked, maximized);
            assert_eq!((monitorOf(h), isCloaked(h), IsZoomed(h).as_bool()), (from, cloaked, maximized));
            assert!(!isAppWindow(h, false));
            assert!(moveUnseen(h, to));
            std::thread::sleep(std::time::Duration::from_millis(120)); // nothing waits for it
            let mut r = RECT::default();
            GetWindowRect(h, &mut r).unwrap();
            assert_eq!((monitorOf(h), IsZoomed(h).as_bool()), (to, maximized));
            assert_eq!((IsWindowVisible(h).as_bool(), isCloaked(h)), (cloaked, cloaked));
            if maximized {
                assert!(r.left <= b.left && r.top <= b.top && r.right >= b.right && r.bottom >= b.bottom, "it does not fill the monitor");
                let mut wp = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                GetWindowPlacement(h, &mut wp).unwrap();
                r = wp.rcNormalPosition;
                assert_eq!(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), to);
            }
            let wide = 800 * dpiOf(to) as i32 / dpiOf(from) as i32;
            assert!((r.right - r.left - wide).abs() <= 2, "{} wide instead of {wide}", r.right - r.left);
            assert!(!moveUnseen(h, to), "it is there already");
            PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap();
            thread.join().unwrap();
        } }
        // Asked in the middle of being maximized, it is still maximized afterwards
        for (from, to) in [(all[0], all[1]), (all[1], all[0])] {
            let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            assert!(GetMonitorInfoW(from, &mut mi).as_bool());
            let (h, thread) = open(mi.rcWork.left + 200, mi.rcWork.top + 150, true, false);
            PostMessageW(Some(h), WM_APP, WPARAM((mi.rcWork.left + 260) as usize), LPARAM((mi.rcWork.top + 190) as isize)).unwrap();
            let mut r = RECT::default();
            while r.left != mi.rcWork.left + 260 { GetWindowRect(h, &mut r).unwrap(); assert!(!IsZoomed(h).as_bool(), "the test was too slow"); }
            assert!(moveUnseen(h, to));
            std::thread::sleep(std::time::Duration::from_millis(120));
            GetWindowRect(h, &mut r).unwrap();
            assert!(GetMonitorInfoW(to, &mut mi).as_bool());
            assert!(IsZoomed(h).as_bool() && monitorOf(h) == to && r.right - r.left >= mi.rcWork.right - mi.rcWork.left, "it is no longer maximized");
            PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap();
            thread.join().unwrap();
        }
    }
}

#[test]
fn aWebAppIsNotItsBrowser() {
    let app = |target: &str, args: &str, id: &str| App { target: w(target), args: w(args), aumid: w(id), ..App::default() };
    let ids = |a: &App, pins: Vec<App>| webAppIds(a, &[Pins { apps: pins, ..Pins::default() }]).map(|v| v.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(" "));
    let (proxy, chrome, args) = ("C:\\Chrome\\chrome_proxy.exe", "C:\\Chrome\\chrome.exe", "--profile-directory=Default --app-id=abc");
    let music = app(proxy, args, "Chrome._crx_abc");
    assert_eq!(ids(&music, vec![]), Some("Chrome._crx_abc".into()));
    assert_eq!(ids(&music, vec![app(chrome, "", ""), music.clone()]), Some("Chrome._crx_abc".into()));
    assert_eq!(ids(&app(chrome, "", "Chrome._crx_abc"), vec![music.clone()]), Some("Chrome._crx_abc".into()), "a window that has only its ID yet");
    assert_eq!(ids(&app(proxy, args, "Chrome.Other"), vec![music.clone()]), Some("Chrome._crx_abc".into()), "found by how it starts");
    assert_eq!(ids(&app(proxy, args, "Chrome"), vec![]), Some("".into()), "the ID of the browser has the picture of the browser");
    assert_eq!(ids(&app(chrome, "", "Chrome"), vec![music, app(chrome, "", "Chrome")]), None, "the browser itself");
    assert_eq!(ids(&app("C:\\t\\left.exe", "", ""), vec![app("C:\\t\\left.exe", "", "")]), None);
}
