//! Port of src/apps.cpp
//! Which windows exist, which program each belongs to, its icon, and moving it.
use crate::common::*;
use std::ffi::c_void;
use windows::core::BOOL;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_AppUserModel_RelaunchCommand};
use windows::Win32::Storage::FileSystem::{DeleteFileW, GetFileAttributesW, FILE_FLAGS_AND_ATTRIBUTES, INVALID_FILE_ATTRIBUTES};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::{GetTickCount, GetTickCount64};
use windows::Win32::System::Threading::{GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::System::Variant::VT_LPWSTR;
use windows::Win32::UI::HiDpi::{GetAwarenessFromDpiAwarenessContext, GetDpiForMonitor, GetWindowDpiAwarenessContext, DPI_AWARENESS_PER_MONITOR_AWARE, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VK_LBUTTON};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::{
    IShellItem2, IShellItemImageFactory, IShellLinkW, SHCreateItemFromParsingName, SHGetFileInfoW, ShellLink, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON,
    SIGDN_NORMALDISPLAY, SIIGBF_ICONONLY,
};

pub static g_windows: List<Win> = List::new(); // in first-seen order

pub fn isCloaked(h: HWND) -> bool {
    let mut c = 0u32;
    unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut u32 as *mut c_void, 4).is_ok() && c != 0 }
}

// The rules Windows uses for giving a window a taskbar button.
pub fn isAppWindow(h: HWND, needTitle: bool) -> bool { unsafe { IsWindowVisible(h).as_bool() && !isCloaked(h) && wouldBeAppWindow(h, needTitle) } }
/// The same for a window that cannot be seen yet
pub fn wouldBeAppWindow(h: HWND, needTitle: bool) -> bool {
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if ex & WS_EX_APPWINDOW.0 == 0 {
            if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 { return false; }
            let owner = GetWindow(h, GW_OWNER).unwrap_or_default();
            if !owner.0.is_null() && IsWindowVisible(owner).as_bool() { return false; }
            if !owner.0.is_null() && !IsIconic(h).as_bool() && !needTitle { return false; }
        }
        if needTitle && GetWindowTextLengthW(h) == 0 { return false; }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == GetCurrentProcessId() { return false; }
    }
    let c = className(h);
    c != "Progman" && c != "WorkerW" && c != "Shell_TrayWnd" && c != "Shell_SecondaryTrayWnd" &&
        c != "Windows.UI.Core.CoreWindow"
}

fn propString(ps: &IPropertyStore, k: &PROPERTYKEY) -> WString {
    unsafe {
        if let Ok(v) = ps.GetValue(k) { // clears itself
            let i = &v.Anonymous.Anonymous;
            if i.vt == VT_LPWSTR { return WString::fromPtr(i.Anonymous.pwszVal.0); }
        }
    }
    WString::new()
}

fn windowProps(h: HWND) -> Option<IPropertyStore> { unsafe { SHGetPropertyStoreForWindow(h).ok() } }

/// GetApplicationUserModelId, looked up because Wine, where the tests run, does not have it
unsafe fn packagedId(p: HANDLE, len: &mut u32, buf: *mut u16) -> bool {
    type Call = unsafe extern "system" fn(HANDLE, *mut u32, *mut u16) -> u32;
    static call: std::sync::OnceLock<Option<Call>> = std::sync::OnceLock::new(); // the thread that waits for Start asks as well
    let found = call.get_or_init(|| unsafe {
        let k = windows::Win32::System::LibraryLoader::GetModuleHandleW(windows::core::w!("kernel32.dll")).ok()?;
        windows::Win32::System::LibraryLoader::GetProcAddress(k, windows::core::s!("GetApplicationUserModelId")).map(|f| std::mem::transmute::<_, Call>(f))
    });
    found.is_some_and(|f| f(p, len, buf) == 0)
}
pub fn appOf(h: HWND) -> App {
    let mut a = App::default();
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
        if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 1024];
            let mut n = 1024u32;
            if QueryFullProcessImageNameW(p, PROCESS_NAME_FORMAT(0), PWSTR(buf.as_mut_ptr()), &mut n).is_ok() { a.target = WString(buf[..n as usize].to_vec()); }
            let mut len = 1024u32;
            if packagedId(p, &mut len, buf.as_mut_ptr()) { a.aumid = WString::upTo0(&buf); }
            let _ = CloseHandle(p);
        }
    }
    if let Some(ps) = windowProps(h) {
        let id = propString(&ps, &PKEY_AppUserModel_ID);
        if !id.empty() { a.aumid = id; }
        // Web apps and browser profiles say how they want to be started again.
        let cmd = propString(&ps, &PKEY_AppUserModel_RelaunchCommand);
        if !cmd.empty() && a.aumid.findc('!', 0) == NPOS {
            let quoted = cmd[0] == b'"' as u16;
            let end = if quoted { cmd.findc('"', 1) } else { cmd.findc(' ', 0) };
            let exe = if quoted { cmd.substrn(1, if end == NPOS { end } else { end - 1 }) } else { cmd.substrn(0, end) };
            if unsafe { GetFileAttributesW(&exe.h()) } != INVALID_FILE_ATTRIBUTES {
                let mut rest = if end == NPOS { cmd.size() } else { end + 1 };
                while rest < cmd.size() && cmd[rest] == b' ' as u16 { rest += 1; }
                a.args = cmd.substr(rest);
                if lower(&exe) != lower(&a.target) { a.target = exe; }
            }
        }
    }
    #[cfg(RUSTYBAR_TEST)] if baseName(&a.target) == "webapp.exe" { a.aumid = w("Chrome._crx_test"); }
    a.dir = dirName(&a.target);
    a.name = baseName(&a.target);
    let dot = a.name.rfindc('.');
    if dot != NPOS { a.name.resize(dot); }
    a
}

fn isWebApp(a: &App) -> bool { a.aumid.find("_crx_", 0) != NPOS || a.args.find("--app-id=", 0) != NPOS }
pub fn isStoreApp(a: &App) -> bool { a.aumid.findc('!', 0) != NPOS }

/// Under which names Windows knows the picture of a browser's web app, the ones of its pins first; None for any other app. Its window can
/// come with the logo of the browser, and its program is the browser itself, so neither of them says what it is.
pub fn webAppIds(a: &App, pins: &[Pins]) -> Option<Vec<WString>> {
    let web = isWebApp(a);
    let mut ids: Vec<WString> = vec![];
    let mut pinned = pins.iter().flat_map(|m| m.apps.iter()).filter(|p| (web || isWebApp(p)) && sameApp(p, a)).peekable();
    let web = web || pinned.peek().is_some();
    for p in pinned {
        if !p.aumid.empty() && !ids.contains(&p.aumid) { ids.push(p.aumid.clone()); }
    }
    if a.aumid.find("_crx_", 0) != NPOS && !ids.contains(&a.aumid) { ids.push(a.aumid.clone()); }
    web.then_some(ids)
}
pub fn sameApp(pin: &App, run: &App) -> bool {
    if !pin.aumid.empty() && lower(&pin.aumid) == lower(&run.aumid) { return true; }
    if isWebApp(pin) || isWebApp(run) { return isWebApp(pin) && isWebApp(run) && pin.args == run.args && !pin.args.empty(); }
    if isStoreApp(pin) && isStoreApp(run) { return false; }
    let (a, b) = (lower(&pin.target), lower(&run.target));
    if a.empty() || b.empty() || baseName(&b) == "applicationframehost.exe" { return false; }
    if a == b { return true; }
    // Discord, Slack and similar start through a program one folder above the real one.
    if baseName(&a) == "update.exe" || (baseName(&a) == baseName(&b) && dirName(&a) == dirName(dirName(&b))) {
        let d = dirName(&a) + "\\";
        return b.starts(&d);
    }
    false
}

pub fn resolveShortcut(lnk: &WString) -> App {
    let mut a = App::default();
    a.name = baseName(lnk);
    if a.name.size() > 4 { let n = a.name.size() - 4; a.name.resize(n); }
    unsafe {
        let sl: IShellLinkW = match CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) { Ok(s) => s, Err(_) => return a };
        if let Ok(pf) = sl.cast::<IPersistFile>() {
            if pf.Load(&lnk.h(), STGM_READ).is_ok() {
                let mut b = [0u16; 2048];
                // Through the table, because GetPath says S_FALSE when there is no path
                if (sl.vtable().GetPath)(sl.as_raw(), PWSTR(b.as_mut_ptr()), 2048, std::ptr::null_mut(), 0) == S_OK { a.target = WString::upTo0(&b); }
                b[0] = 0;
                if sl.GetArguments(&mut b).is_ok() { a.args = WString::upTo0(&b); }
                b[0] = 0;
                if sl.GetWorkingDirectory(&mut b).is_ok() {
                    let mut x = [0u16; 2048];
                    ExpandEnvironmentStringsW(PCWSTR(b.as_ptr()), Some(&mut x));
                    a.dir = WString::upTo0(&x);
                }
                if let Ok(ps) = sl.cast::<IPropertyStore>() { a.aumid = propString(&ps, &PKEY_AppUserModel_ID); }
            }
        }
    }
    // The File Explorer pin points at a shell folder rather than a program.
    if a.target.empty() && (a.aumid.empty() || lower(&a.aumid) == "microsoft.windows.explorer") {
        a.target = windowsDir() + "\\explorer.exe";
        a.args.clear();
    }
    a
}

// ---- icons ---------------------------------------------------------------
// GDI+ wants colours already multiplied by their opacity. Where one is larger than that, drawing
// overflows and leaves pixels in wrong colours at the edges.
fn multiplied(px: &mut [u32]) {
    let (mut edges, mut over) = (0usize, 0usize);
    for &c in px.iter() {
        let (a, top) = (c >> 24, max(max(c >> 16 & 255, c >> 8 & 255), c & 255));
        edges += (a > 0 && a < 255) as usize;
        over += (a < 255 && top > a + 12) as usize;
    }
    let plain = over * 5 > edges; // it was never done
    for c in px.iter_mut() {
        let a = *c >> 24;
        let mut out = a << 24;
        for s in [16, 8, 0] { let v = *c >> s & 255; out |= (if plain { (v * a + 127) / 255 } else { min(v, a) }) << s; }
        *c = out;
    }
}
fn infoOf(w: i32, h: i32) -> BITMAPINFO {
    let mut bi = BITMAPINFO::default();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
    bi
}
/// The pixels into a new bitmap; false when it cannot be written to
fn filled(out: &Bitmap, px: &[u32], w: i32, h: i32) -> bool {
    let mut d = BitmapData::default();
    let r = Rect::new(0, 0, w, h);
    if out.LockBits(&r, ImageLockModeWrite, PixelFormat32bppPARGB, &mut d) != Ok_ { return false; }
    for y in 0..h as isize { unsafe { std::ptr::copy_nonoverlapping(px.as_ptr().offset(y * w as isize) as *const u8, (d.Scan0 as *mut u8).offset(y * d.Stride as isize), w as usize * 4); } }
    out.UnlockBits(&mut d);
    true
}
fn fromHBitmap(hb: HBITMAP) -> BitmapPtr {
    let mut bm = BITMAP::default();
    if unsafe { GetObjectW(hb.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut c_void)) } == 0 || bm.bmWidth < 8 { return None; }
    let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
    let mut bi = infoOf(w, h);
    let mut px = vec![0u32; (w * h) as usize];
    unsafe {
        let dc = GetDC(None);
        GetDIBits(dc, hb, 0, h as u32, Some(px.as_mut_ptr() as *mut c_void), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
    }
    if px.iter().all(|&c| c == 0) { return None; } // nothing in it
    let alpha = px.iter().any(|&c| c >> 24 != 0);
    if !alpha { for c in px.iter_mut() { *c |= 0xFF000000; } }
    multiplied(&mut px);
    let out = Arc::new(Bitmap::new(w, h, PixelFormat32bppPARGB));
    if !filled(&out, &px, w, h) { return None; }
    Some(out)
}

// Draw on black and on white; the difference between the two is the transparency.
// This handles every icon format, old mask-only ones included.
pub fn iconToBitmap(ic: HICON) -> BitmapPtr { let (w, h, px) = iconPixels(ic)?; bitmapOf(&px, w, h) }
fn bitmapOf(px: &[u32], w: i32, h: i32) -> BitmapPtr {
    let b = Arc::new(Bitmap::new(w, h, PixelFormat32bppPARGB));
    if filled(&b, px, w, h) { Some(b) } else { None }
}
/// its size and its pixels, premultiplied
pub fn iconPixels(ic: HICON) -> Option<(i32, i32, Vec<u32>)> {
    unsafe {
        let mut ii = ICONINFO::default();
        if ic.0.is_null() || GetIconInfo(ic, &mut ii).is_err() { return None; }
        let coloured = !ii.hbmColor.0.is_null();
        let mut bm = BITMAP::default();
        GetObjectW(if coloured { ii.hbmColor } else { ii.hbmMask }.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut c_void));
        let (w, h) = (bm.bmWidth, if coloured { bm.bmHeight } else { bm.bmHeight / 2 });
        if coloured { let _ = DeleteObject(ii.hbmColor.into()); }
        let _ = DeleteObject(ii.hbmMask.into());
        if w <= 0 || h <= 0 || w > 512 { return None; }
        let bi = infoOf(w, h);
        let mut bits: *mut c_void = std::ptr::null_mut();
        let dc = CreateCompatibleDC(None);
        let mut out = None;
        if let Ok(dib) = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0) {
            let old = SelectObject(dc, dib.into());
            let n = (w * h) as usize;
            let mut black = vec![0u32; n];
            let bits = bits as *mut u32;
            std::ptr::write_bytes(bits as *mut u8, 0, n * 4);
            let _ = DrawIconEx(dc, 0, 0, ic, w, h, 0, None, DI_NORMAL);
            let _ = GdiFlush();
            std::ptr::copy_nonoverlapping(bits, black.as_mut_ptr(), n);
            std::ptr::write_bytes(bits as *mut u8, 0xFF, n * 4);
            let _ = DrawIconEx(dc, 0, 0, ic, w, h, 0, None, DI_NORMAL);
            let _ = GdiFlush();
            for i in 0..n {
                let diff = max(0, (*bits.add(i) >> 8 & 255) as i32 - (black[i] >> 8 & 255) as i32);
                black[i] = (black[i] & 0xFFFFFF) | ((255 - diff) as u32) << 24;
            }
            // Nothing to see: an empty icon, or one that its program has already destroyed.
            if black.iter().any(|&c| c >> 24 > 8) {
                multiplied(&mut black);
                out = Some((w, h, black));
            }
            SelectObject(dc, old);
            let _ = DeleteObject(dib.into());
        }
        let _ = DeleteDC(dc);
        out
    }
}

// ---- what people chose per app: one line each in a file that the bars and the designer share ----
#[derive(Clone, Default)] pub struct ChoiceRow { pub app: App, pub value: WString }
pub fn choicesOf(t: &WString) -> Vec<ChoiceRow> {
    let mut rows = vec![];
    let mut a = 0;
    while a < t.size() {
        let b = min(t.findc('\n', a), t.size());
        let mut f = vec![WString::new()];
        for i in a..b { if t[i] == b'\t' as u16 { f.push(WString::new()); } else if t[i] != b'\r' as u16 { f.last_mut().unwrap().push(t[i]); } }
        if f.len() == 6 {
            let mut f = f.into_iter();
            let mut next = || f.next().unwrap();
            let app = App { name: next(), target: next(), args: next(), aumid: next(), dir: next() };
            rows.push(ChoiceRow { app, value: next() });
        }
        a = b + 1;
    }
    rows
}
pub fn choicesText(rows: &[ChoiceRow]) -> WString {
    let mut t = WString::new();
    for r in rows {
        for (x, end) in [(&r.app.name, "\t"), (&r.app.target, "\t"), (&r.app.args, "\t"), (&r.app.aumid, "\t"), (&r.app.dir, "\t"), (&r.value, "\r\n")] { t += oneLine(x); t += end; }
    }
    t
}
struct AppChoices { file: &'static str, rows: Vec<ChoiceRow>, read: bool }
impl AppChoices {
    const fn new(file: &'static str) -> Self { AppChoices { file, rows: Vec::new(), read: false } }
    fn load(&mut self) -> bool { // false: the file is there but cannot be read, and what is here stays
        self.read = true;
        match keptRead(self.file) { Kept::Busy => return false, Kept::Text(t) => self.rows = choicesOf(&t), _ => self.rows.clear() }
        true
    }
    fn of(&mut self, a: &App) -> WString { // empty: nothing chosen
        if !self.read { self.load(); }
        for r in &self.rows { if sameApp(&r.app, a) || sameApp(a, &r.app) { return r.value.clone(); } }
        WString::new()
    }
    fn set(&mut self, a: &App, value: &WString) -> bool {
        if !self.load() { return false; }
        self.rows.retain(|r| !(sameApp(&r.app, a) || sameApp(a, &r.app)));
        if !value.empty() { self.rows.push(ChoiceRow { app: a.clone(), value: value.clone() }); }
        let t = choicesText(&self.rows);
        if self.file == "last.txt" { return writeText(keptPath(self.file), t); } // written often, and nobody chose it
        let ok = keptWrite(self.file, &t);
        if !ok { self.load(); } // what counts is what will be there the next time
        ok
    }
}
static g_ownIcons: G<AppChoices> = G::new(AppChoices::new("icons.txt")); // copies of the pictures are in the folder icons
static g_homes: G<AppChoices> = G::new(AppChoices::new("monitors.txt"));
static g_last: G<AppChoices> = G::new(AppChoices::new("last.txt"));
static g_ownPictures: G<BTreeMap<WString, BitmapPtr>> = G::new(BTreeMap::new());

pub fn appChoicesLoad() {
    g_ownIcons.get().load();
    g_homes.get().load();
    g_ownPictures.get().clear();
}
pub fn appsWithChoices() -> Vec<App> {
    let mut v = vec![];
    for c in [&g_ownIcons, &g_homes] {
        let mut c = c.get();
        if !c.read { c.load(); }
        for r in &c.rows { v.push(r.app.clone()); }
    }
    v
}
pub fn homeOf(a: &App) -> WString { g_homes.get().of(a) }
pub fn setHome(a: &App, monitor: &WString) -> bool { g_homes.get().set(a, monitor) }
pub fn lastMonitorOf(a: &App) -> WString { g_last.get().of(a) }
pub fn setLastMonitor(mut a: App, id: &WString) {
    if !isWebApp(&a) { a.args.clear(); } // what was opened is nobody's business
    a.name.clear();
    let mut last = g_last.get();
    if last.of(&a) == *id { return; }
    if last.rows.len() > 200 { last.rows.remove(0); }
    last.set(&a, id);
}
pub fn anyHome(monitor: impl Ws) -> bool {
    let monitor = monitor.ws();
    let mut homes = g_homes.get();
    if !homes.read { homes.load(); }
    homes.rows.iter().any(|r| r.value.starts(&monitor))
}
pub fn hasOwnIcon(a: &App) -> bool { !g_ownIcons.get().of(a).empty() }
// The pictures come from outside, so the helper process of pictures.rs reads them, and what it makes of them is all that is ever
// opened here. Until 0.15 the file itself was read, from a copy or from the program: those are brought in once, when they are first needed.
pub fn iconsDir() -> WString { dataDir() + "\\icons\\" }
fn isOurs(file: &WString) -> bool { let d = iconsDir(); lower(file.substrn(0, d.size())) == lower(&d) && file.find_first_of("\\/:", d.size()) == NPOS } // directly in the folder
fn ownIcon(a: &App, px: i32) -> BitmapPtr {
    let file = g_ownIcons.get().of(a);
    if file.empty() { return None; }
    let key = ws!("{}", px) + &file;
    if let Some(b) = g_ownPictures.get().get(&key) { return b.clone(); }
    let kept = isOurs(&file) && file.ends(".mbpic");
    let b = if kept { keptIcon(&file, px).and_then(|p| bitmapOf(&p, px, px)) } else { None };
    if !kept {
        static asked: G<BTreeSet<WString>> = G::new(BTreeSet::new());
        if asked.get().insert(file.clone()) { bringIcon(NewIcon { app: None, from: file, file: WString::new(), then: None }); }
    }
    g_ownPictures.get().insert(key, b.clone());
    b
}
struct NewIcon {
    app: Option<App>, // None: for all that have it already
    from: WString, file: WString, // where it comes from, and what was made of it: empty if nothing
    then: Option<Box<dyn FnOnce(bool)>>,
}
static g_newIcons: Parcels<NewIcon> = Parcels::new();
unsafe extern "system" fn iconProc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg != WM_APP { return DefWindowProcW(h, msg, wp, lp); }
    if let Some(n) = g_newIcons.take(wp) { iconCame(n); }
    LRESULT(0)
}
fn bringIcon(n: NewIcon) { // in the background, because the helper takes a moment
    static wnd: G<HWND> = G::new(HWND(std::ptr::null_mut()));
    unsafe {
        if wnd.v().0.is_null() {
            let inst = HINSTANCE(GetModuleHandleW(None).unwrap_or_default().0);
            let class = windows::core::w!("RustyBar.Icons");
            let wc = WNDCLASSW { lpfnWndProc: Some(iconProc), hInstance: inst, lpszClassName: class, ..Default::default() };
            RegisterClassW(&wc);
            wnd.set(CreateWindowExW(WINDOW_EX_STYLE(0), class, windows::core::w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(inst), None).unwrap_or_default());
        }
    }
    let both = Sent((wnd.v(), n));
    std::thread::spawn(move || {
        let (to, mut n) = both.take();
        n.file = importIcon(&n.from);
        let _ = g_newIcons.post(to, WM_APP, n);
    });
}
fn iconCame(n: NewIcon) {
    let mut good = !n.file.empty();
    match &n.app {
        Some(a) => good = good && useIcon(a, &n.file),
        None if good => {
            appChoicesLoad(); // somebody can have chosen another one meanwhile
            let those: Vec<App> = g_ownIcons.get().rows.iter().filter(|r| r.value == n.from).map(|r| r.app.clone()).collect();
            for a in &those { useIcon(a, &n.file); }
            g_ownPictures.get().clear();
            if g_mainWnd.v().0.is_null() { iconsChanged(); } else { barsIconsChanged(); }
        }
        None => { // it stays in the list, but the app shows its own. Or another of our processes was faster
            appChoicesLoad();
            if g_ownIcons.get().rows.iter().any(|r| r.value == n.from) { logf!("icons: one that was chosen earlier cannot be read"); }
        }
    }
    if let Some(then) = n.then { then(good); }
}
/// file: one of importIcon, or empty for the app's own icon again
fn useIcon(a: &App, file: &WString) -> bool {
    appChoicesLoad();
    let old = g_ownIcons.get().of(a);
    let good = g_ownIcons.get().set(a, file);
    // Only our own files, and one that the same picture gave to another app has to stay
    if good && isOurs(&old) && !g_ownIcons.get().rows.iter().any(|r| r.value == old) { unsafe { let _ = DeleteFileW(&old.h()); } }
    good
}
pub fn plainIcon(a: &App) -> bool { useIcon(a, &WString::new()) }
/// Takes a picture, an icon or a program from anywhere. then: hears whether there was a picture in it
pub fn setOwnIcon(a: &App, from: &WString, then: Box<dyn FnOnce(bool)>) { bringIcon(NewIcon { app: Some(a.clone()), from: from.clone(), file: WString::new(), then: Some(then) }); }

/// What a function of the shell gave: the text, and its memory is freed. None: it failed or gave nothing
unsafe fn given(r: windows::core::Result<PWSTR>) -> Option<WString> {
    let t = r.ok()?;
    if t.0.is_null() { return None; }
    let s = WString::fromPtr(t.0);
    CoTaskMemFree(Some(t.0 as *const c_void));
    Some(s)
}

static g_names: G<BTreeMap<WString, WString>> = G::new(BTreeMap::new()); // the cache of appName
pub fn appName(a: &App) -> WString {
    // A name somebody chose for the pin is best. Programs such as Steam show their windows from a helper further down in the folder.
    let mut near_: Option<App> = None; // a copy, because the shell is asked below
    let target = lower(&a.target);
    for m in &g_cfg.get().pins {
        for p in &m.apps {
            if p.name.empty() { continue; }
            if sameApp(p, a) { return p.name.clone(); }
            let dir = lower(dirName(&p.target)) + "\\";
            if near_.is_none() && dir.size() > 8 && p.aumid.empty() && p.args.empty() && dir.find("\\windows\\", 0) == NPOS && target.starts(&dir) { near_ = Some(p.clone()); }
        }
    }
    let key = &a.target + "|" + &a.aumid;
    if let Some(n) = g_names.get().get(&key) { return n.clone(); }
    if g_names.get().len() > 500 { g_names.get().clear(); }
    let mut out = WString::new();
    const about: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_values(0x0CEF7D53, 0xFA64, 0x11D1, [0xA2, 0x03, 0x00, 0x00, 0xF8, 0x1F, 0xED, 0xEE]), pid: 3 }; // what the program file says it is
    for k in 0..2 {
        if !out.empty() { break; }
        if (if k != 0 { &a.target } else { &a.aumid }).empty() { continue; }
        unsafe {
            let path = if k != 0 { a.target.clone() } else { w("shell:AppsFolder\\") + &a.aumid };
            let item: IShellItem2 = match SHCreateItemFromParsingName(&path.h(), None) { Ok(i) => i, Err(_) => continue };
            if let Some(t) = given(if k != 0 { item.GetString(&about) } else { item.GetDisplayName(SIGDN_NORMALDISPLAY) }) { out = t; }
            if k != 0 && (out.size() < 4 || lower(&out) == lower(&a.name) || lower(&out).find(".exe", 0) != NPOS) { // "fm" says less than the name of the product
                const product: PROPERTYKEY = PROPERTYKEY { fmtid: about.fmtid, pid: 7 };
                if let Some(t) = given(item.GetString(&product)) { if t.size() > 3 { out = t; } }
            }
        }
    }
    if out.empty() || out.size() > 60 { out = a.name.clone(); }
    if let Some(n) = &near_ { if baseName(&target) != baseName(lower(&n.target)) && lower(&out).find("helper", 0) != NPOS { out = n.name.clone(); } }
    g_names.get().insert(key, out.clone());
    out
}
static g_icons: G<BTreeMap<WString, (BitmapPtr, u64)>> = G::new(BTreeMap::new()); // the cache of appIcon, and when it was asked
/// Windows does not always know an icon at once, so one that was not there is asked for again.
fn iconKept(key: &WString) -> Option<BitmapPtr> {
    let all = g_icons.get();
    let (b, at) = all.get(key)?;
    (b.is_some() || unsafe { GetTickCount64() }.wrapping_sub(*at) < 20000).then(|| b.clone())
}
fn shellIcon(path: &WString, px: i32) -> BitmapPtr {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&path.h(), None).ok()?;
        let hb = f.GetImage(sz(px, px), SIIGBF_ICONONLY).ok().filter(|hb| !hb.0.is_null())?;
        let out = fromHBitmap(hb);
        let _ = DeleteObject(hb.into());
        out
    }
}
/// The picture of a web app itself, never that of its browser. None for other apps, and when Windows has none.
pub fn webAppIcon(a: &App, px: i32) -> BitmapPtr {
    let ids = webAppIds(a, &g_cfg.get().pins)?;
    if let Some(own) = ownIcon(a, px) { return Some(own); }
    ids.iter().find_map(|id| {
        let key = w("|") + id + "|" + ws!("{}", px);
        if let Some(b) = iconKept(&key) { return b; }
        #[cfg(not(RUSTYBAR_TEST))] let b = shellIcon(&(w("shell:AppsFolder\\") + id), px);
        #[cfg(RUSTYBAR_TEST)] let b = bitmapOf(&vec![0xFFFF0033; (px * px) as usize], px, px); // Wine knows no installed apps
        g_icons.get().insert(key, (b.clone(), unsafe { GetTickCount64() }));
        b
    })
}
pub fn isBrowsersApp(a: &App) -> bool { webAppIds(a, &g_cfg.get().pins).is_some() }
pub fn appIcon(a: &App, px: i32) -> BitmapPtr {
    if let Some(own) = ownIcon(a, px) { return Some(own); }
    if let Some(b) = webAppIcon(a, px) { return Some(b); }
    let key = &a.target + "|" + &a.aumid + "|" + ws!("{}", px);
    if let Some(b) = iconKept(&key) { return b; }
    let mut out: BitmapPtr = None;
    // Installed apps are looked up by app ID first, which gives the right icon
    // for store apps, web apps and apps started through an updater.
    for p in [if a.aumid.empty() { WString::new() } else { w("shell:AppsFolder\\") + &a.aumid }, a.target.clone()] {
        if p.empty() || out.is_some() { continue; }
        out = shellIcon(&p, px);
    }
    if out.is_none() && !a.target.empty() {
        unsafe {
            let mut fi = SHFILEINFOW::default();
            if SHGetFileInfoW(&a.target.h(), FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut fi), std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON) != 0 && !fi.hIcon.0.is_null() {
                out = iconToBitmap(fi.hIcon);
                let _ = DestroyIcon(fi.hIcon);
            }
        }
    }
    g_icons.get().insert(key, (out.clone(), unsafe { GetTickCount64() }));
    out
}

fn windowIcon(h: HWND, a: &App, now: &BitmapPtr, is: &mut usize) -> BitmapPtr { // now: made from is, and kept if the window still has that one
    let was = *is;
    *is = 0;
    if let Some(own) = ownIcon(a, 256) { return Some(own); }
    if let Some(b) = webAppIcon(a, 64) { return Some(b); }
    if !isStoreApp(a) {
        // Web apps of a browser sometimes name an icon with nothing in it, so each is tried until one shows something.
        for from in 0..4 {
            let mut r = 0usize;
            unsafe {
                match from {
                    0 | 1 => if SendMessageTimeoutW(h, WM_GETICON, WPARAM(if from == 0 { ICON_BIG } else { ICON_SMALL2 } as usize), LPARAM(0), SMTO_ABORTIFHUNG | SMTO_BLOCK, 60, Some(&mut r)).0 == 0 { r = 0; },
                    2 => r = GetClassLongPtrW(h, GCLP_HICON),
                    _ => r = GetClassLongPtrW(h, GCLP_HICONSM),
                }
            }
            if r == 0 { continue; }
            if r == was && now.is_some() { *is = r; return now.clone(); }
            if let Some(b) = iconToBitmap(HICON(r as *mut c_void)) { *is = r; return Some(b); }
            static told: G<BTreeSet<(usize, i32)>> = G::new(BTreeSet::new());
            if told.get().len() < 100 && told.get().insert((h.0 as usize, from)) { logf!("{} names an icon with nothing in it ({}), so another one is used", baseName(&a.target), from); }
        }
    }
    appIcon(a, 32).or_else(|| now.clone()) // better the one it had than none
}

// ---- window list ---------------------------------------------------------
pub fn findWin(h: HWND) -> Option<Rc<Win>> { g_windows.find(|w| w.hwnd == h) } // as it is now; what happens to it later does not show
pub fn changeWin(h: HWND, how: impl FnOnce(&mut Win)) { g_windows.change(|w| w.hwnd == h, how); }
pub fn setFlash(h: HWND, on: bool) { changeWin(h, |w| w.flash = on); }
pub fn forgetIcon(h: HWND) { changeWin(h, |w| w.iconOld = true); }

fn placement() -> WINDOWPLACEMENT { WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() } }
fn info(m: HMONITOR) -> Option<MONITORINFO> {
    let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if unsafe { GetMonitorInfoW(m, &mut i) }.as_bool() { Some(i) } else { None }
}

pub fn monitorOf(h: HWND) -> HMONITOR {
    let mut wp = placement();
    let mut r = RECT::default();
    unsafe {
        // Minimized windows are far off at the top left, and stay there for a moment when they come back.
        let away = IsIconic(h).as_bool() || (GetWindowRect(h, &mut r).is_ok() && r.left <= -30000 && r.top <= -30000);
        if !away || GetWindowPlacement(h, &mut wp).is_err() { return MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST); }
        MonitorFromRect(&wp.rcNormalPosition, MONITOR_DEFAULTTONEAREST)
    }
}

// Some windows change monitors by themselves. The log shows which, to find out why: all that were
// not dragged by the mouse or moved by us, with the time since the last key, click or mouse movement.
fn logJump(w: &Win, to: HMONITOR) {
    if info(w.mon).is_none() || info(to).is_none() { return; } // a monitor came or went
    unsafe {
        if GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000 != 0 || (w.moved != 0 && GetTickCount64().wrapping_sub(w.moved) < 4000) { return; }
        let mut in_ = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        let _ = GetLastInputInfo(&mut in_);
        logf!("{} went to the {}{}, last input {} ms ago", baseName(&w.app.target), monitorLabel(to, true),
            if IsIconic(w.hwnd).as_bool() { " while minimized" } else { "" }, GetTickCount().wrapping_sub(in_.dwTime));
    }
}

fn samePicture(a: &BitmapPtr, b: &BitmapPtr) -> bool {
    match (a, b) { (Some(a), Some(b)) => Arc::ptr_eq(a, b), (None, None) => true, _ => false }
}

pub fn refreshWindows() -> bool {
    unsafe extern "system" fn each(h: HWND, p: LPARAM) -> BOOL {
        if isAppWindow(h, true) { (*(p.0 as *mut Vec<HWND>)).push(h); }
        true.into()
    }
    let mut live: Vec<HWND> = vec![];
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut live as *mut _ as isize)); }
    let mut changed = g_windows.keep(|w| live.contains(&w.hwnd));
    live.reverse(); // oldest first
    for &h in &live {
        if findWin(h).is_none() {
            let n = Win { hwnd: h, app: appOf(h), ..Default::default() };
            g_windows.push(n);
            changed = true;
        }
        let mut t = [0u16; 256];
        unsafe { GetWindowTextW(h, &mut t); }
        let t = WString::upTo0(&t);
        let m = monitorOf(h);
        let Some(w) = findWin(h) else { continue };
        if w.title != t { changeWin(h, |w| w.title = t); changed = true; }
        if w.mon != m {
            if !w.mon.0.is_null() { logJump(&w, m); }
            changeWin(h, |w| w.mon = m);
            changed = true;
        }
        // Asking a window for its icon means waiting for its answer, so not every time its title changes.
        if (w.icon.is_none() || (w.iconOld && unsafe { GetTickCount64() }.wrapping_sub(w.iconAt) > 1500)) && !unsafe { IsHungAppWindow(h) }.as_bool() {
            let was = w.icon.clone();
            let now = unsafe { GetTickCount64() };
            changeWin(h, |w| { w.iconOld = false; w.iconAt = now; });
            // The window and the shell are asked, and that takes a while: the list can be another one afterwards.
            let (app, mut is) = (w.app.clone(), w.iconIs);
            let icon = windowIcon(h, &app, &was, &mut is);
            changed |= !samePicture(&icon, &was);
            changeWin(h, |w| { w.icon = icon; w.iconIs = is; });
        }
    }
    changed
}

// ---- moving --------------------------------------------------------------
pub fn dpiOf(m: HMONITOR) -> u32 {
    let (mut x, mut y) = (96u32, 96u32);
    unsafe { let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y); }
    x
}
// Keep the same relative place: centred stays centred, right-aligned stays right-aligned.
pub fn placeOn(r: &RECT, from: &RECT, to: &RECT, dpiFrom: u32, dpiTo: u32, resize: bool) -> RECT {
    let (w, h, bw, bh) = (r.right - r.left, r.bottom - r.top, to.right - to.left, to.bottom - to.top);
    let nw = if resize { min(mulDiv(w, dpiTo as i32, dpiFrom as i32), bw) } else { w };
    let nh = if resize { min(mulDiv(h, dpiTo as i32, dpiFrom as i32), bh) } else { h };
    let place = |pos: i32, start: i32, span: i32, size: i32, start2: i32, span2: i32, size2: i32| {
        let mut f = if span > size { (pos - start) as f64 / (span - size) as f64 } else { 0.0 };
        f = min(1.0, max(0.0, f));
        start2 + (f * max(0, span2 - size2) as f64) as i32
    };
    let x = place(r.left, from.left, from.right - from.left, w, to.left, bw, nw);
    let y = place(r.top, from.top, from.bottom - from.top, h, to.top, bh, nh);
    rc(x, y, x + nw, y + nh)
}
pub fn monitorLabel(m: HMONITOR, forLog: bool) -> WString {
    let in_ = |t: &str| if forLog { w(t) } else { tr(t) };
    #[derive(Clone, Copy)] struct Mon { h: HMONITOR, r: RECT }
    unsafe extern "system" fn each(h: HMONITOR, _: HDC, r: *mut RECT, p: LPARAM) -> BOOL { (*(p.0 as *mut Vec<Mon>)).push(Mon { h, r: *r }); true.into() }
    let mut v: Vec<Mon> = vec![];
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut v as *mut _ as isize));
        if !GetMonitorInfoW(m, &mut mi as *mut _ as *mut MONITORINFO).as_bool() { return in_("monitor"); }
    }
    let main = if v.len() > 1 && mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0 { w(" (") + in_("main") + ")" } else { WString::new() };
    let d = WString::upTo0(&mi.szDevice);
    // Rows from top to bottom, and in every row from left to right
    v.sort_by_key(|x| x.r.top + x.r.bottom);
    let mut rows: Vec<Vec<Mon>> = vec![];
    for x in &v {
        let o = rows.last().map(|row| row[0].r);
        if let Some(o) = o {
            let same = min(o.bottom, x.r.bottom) - max(o.top, x.r.top);
            if same * 2 > min(o.bottom - o.top, x.r.bottom - x.r.top) { rows.last_mut().unwrap().push(*x); continue; }
        }
        rows.push(vec![*x]);
    }
    const high: [&str; 3] = ["upper", "middle", "lower"];
    const across: [&str; 3] = ["left", "middle", "right"];
    const four: [&str; 4] = ["far left", "left", "right", "far right"];
    let count = rows.len();
    for i in 0..count {
        if count > 3 { break; }
        let w = &mut rows[i];
        w.sort_by_key(|x| x.r.left);
        let name = if count == 1 { WString::new() } else { in_(high[if count == 2 { i * 2 } else { i }]) };
        for k in 0..w.len() {
            if w.len() > 4 { break; }
            if w[k].h != m { continue; }
            let part = if w.len() == 1 { "" } else if w.len() == 4 { four[k] } else { across[if w.len() == 2 { k * 2 } else { k }] };
            if name.empty() && part.is_empty() { break; } // there is only this one
            let gap = if !part.is_empty() && !name.empty() { " " } else { "" };
            return name + gap + (if part.is_empty() { WString::new() } else { in_(part) }) + " " + in_("monitor") + main;
        }
    }
    in_("monitor") + " " + (if d.size() > 11 { d.substr(11) } else { d }) + main // \\.\DISPLAY2
}
/// Windows stretches it on a monitor with another scaling than the one it was made for
fn isStretched(h: HWND) -> bool { unsafe { GetAwarenessFromDpiAwarenessContext(GetWindowDpiAwarenessContext(h)) != DPI_AWARENESS_PER_MONITOR_AWARE } }
/// Place and size of a window. Windows gets both wrong for one that it stretches when they come at once: it could get smaller each time.
pub fn putWindow(h: HWND, r: &RECT, more: SET_WINDOW_POS_FLAGS) -> bool {
    let f = SWP_NOZORDER | SWP_NOACTIVATE | more;
    let (w, high) = (r.right - r.left, r.bottom - r.top);
    unsafe {
        if !isStretched(h) { return SetWindowPos(h, None, r.left, r.top, w, high, f).is_ok(); }
        SetWindowPos(h, None, r.left, r.top, 0, 0, f | SWP_NOSIZE).is_ok() && SetWindowPos(h, None, 0, 0, w, high, f | SWP_NOMOVE).is_ok()
    }
}
/// Puts it at n, on a monitor that may have another scaling. Twice: crossing to such a screen makes the app resize itself.
/// One that Windows stretches keeps its size by itself, unless there is no room for it.
fn putAcross(h: HWND, n: &RECT, work: &RECT, otherScaling: bool, more: SET_WINDOW_POS_FLAGS) -> bool {
    let fits = (n.right - n.left) < work.right - work.left && (n.bottom - n.top) < work.bottom - work.top;
    if otherScaling && fits && isStretched(h) { return unsafe { SetWindowPos(h, None, n.left, n.top, 0, 0, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE | more).is_ok() }; }
    putWindow(h, n, more);
    putWindow(h, n, more)
}
/// Moves a window that is not on screen yet. It must not become visible by that, and its program is still busy starting,
/// so nothing here waits for it. False: it is there already, or this has to wait until it is shown.
pub fn moveUnseen(h: HWND, to: HMONITOR) -> bool {
    unsafe {
        if IsHungAppWindow(h).as_bool() { return false; }
        // A store app gets its place first and is maximized right after. Moved between the two, it would be neither. Its answer comes when it is done with both.
        let cloaked = IsWindowVisible(h).as_bool();
        if cloaked && SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG | SMTO_BLOCK, 40, None).0 == 0 { return false; }
        let from = monitorOf(h);
        if from == to || IsIconic(h).as_bool() { return false; }
        let (Some(a), Some(b)) = (info(from), info(to)) else { return false };
        if IsZoomed(h).as_bool() { return cloaked && moveMaximized(h, &a, &b, dpiOf(from), dpiOf(to)); } // the call for it would show a hidden one
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() || r.bottom - r.top < 80 * dpiOf(from) as i32 / 96 { return false; } // it has no size of its own yet
        let n = placeOn(&r, &a.rcWork, &b.rcWork, dpiOf(from), dpiOf(to), GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0);
        putAcross(h, &n, &b.rcWork, dpiOf(from) != dpiOf(to), SWP_ASYNCWINDOWPOS)
    }
}
/// It stays maximized all the way, and gets a place on that monitor for when it no longer is
fn moveMaximized(h: HWND, a: &MONITORINFO, b: &MONITORINFO, dpiFrom: u32, dpiTo: u32) -> bool {
    let mut wp = placement();
    let inset = |m: &MONITORINFO| (m.rcWork.left - m.rcMonitor.left, m.rcWork.top - m.rcMonitor.top); // that place is counted from the work area
    unsafe {
        if GetWindowPlacement(h, &mut wp).is_err() { return false; }
        let (r, (x, y)) = (wp.rcNormalPosition, inset(a));
        let sizable = GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0;
        let n = placeOn(&rc(r.left + x, r.top + y, r.right + x, r.bottom + y), &a.rcWork, &b.rcWork, dpiFrom, dpiTo, sizable);
        let (x, y) = inset(b);
        wp.rcNormalPosition = rc(n.left - x, n.top - y, n.right - x, n.bottom - y);
        wp.showCmd = SW_SHOWMAXIMIZED.0 as u32;
        wp.flags = WPF_ASYNCWINDOWPLACEMENT;
        let w = b.rcWork;
        // First over there: a place on a monitor with other scaling than the one it is on would be scaled once more.
        SetWindowPos(h, None, w.left, w.top, w.right - w.left, w.bottom - w.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS).is_ok() && SetWindowPlacement(h, &wp).is_ok()
    }
}
pub fn moveToMonitor(h: HWND, to: HMONITOR) -> bool {
    let from = monitorOf(h);
    if from == to { return true; }
    unsafe {
        if IsHungAppWindow(h).as_bool() { return false; }
        changeWin(h, |w| w.moved = GetTickCount64());
        let (Some(a), Some(b)) = (info(from), info(to)) else { return false };
        let mut wp = placement();
        let _ = GetWindowPlacement(h, &mut wp);
        let (maximized, minimized) = (wp.showCmd == SW_SHOWMAXIMIZED.0 as u32, wp.showCmd == SW_SHOWMINIMIZED.0 as u32);
        let maxed = maximized || (minimized && wp.flags.0 & WPF_RESTORETOMAXIMIZED.0 != 0);
        if maximized || minimized { let _ = ShowWindow(h, SW_SHOWNOACTIVATE); }
        if maxed && IsZoomed(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); }
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);

        let n = placeOn(&r, &a.rcWork, &b.rcWork, dpiOf(from), dpiOf(to), GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0);
        let ok = putAcross(h, &n, &b.rcWork, dpiOf(from) != dpiOf(to), SET_WINDOW_POS_FLAGS(0));
        let mut got = RECT::default();
        let _ = GetWindowRect(h, &mut got);
        let sizes = ws!("{}x{} at {} to {}x{} at {}, wanted {}x{}{}", r.right - r.left, r.bottom - r.top, dpiOf(from), got.right - got.left, got.bottom - got.top, dpiOf(to), n.right - n.left, n.bottom - n.top, if isStretched(h) { ", stretched" } else { "" });
        if maxed { let _ = ShowWindow(h, SW_MAXIMIZE); }
        let done = ok && MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) == to;
        let error = if ok { 0 } else { GetLastError().0 };
        logf!("move {} to other monitor: {} (error {}), {}", baseName(&appOf(h).target), if done { "ok" } else { "FAILED" }, error, sizes);
        done
    }
}
