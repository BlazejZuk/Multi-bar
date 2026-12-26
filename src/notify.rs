//! Port of src/notify.cpp
//! New notifications for the bell, and the badges of Microsoft Store apps. Windows only tells
//! packaged apps about these, but it keeps them in a small database in the user's own folder.
//! We open that read-only every two seconds and only count. What they say is read when somebody opens our own
//! list of them (notes.rs).
use crate::common::*;
use std::ffi::{c_char, c_void};
use std::ptr::null_mut;
use std::sync::{Mutex, MutexGuard, OnceLock};
use windows::core::PCSTR;
use windows::Win32::Globalization::{MultiByteToWideChar, WideCharToMultiByte, CP_UTF8, MULTI_BYTE_TO_WIDE_CHAR_FLAGS};
use windows::Win32::Storage::FileSystem::{CreateFileW, GetFileAttributesExW, GetFileExInfoStandard, ReadFile, FILE_FLAGS_AND_ATTRIBUTES,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, WIN32_FILE_ATTRIBUTE_DATA};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};
use windows::Win32::UI::Shell::{SHGetFolderPathW, CSIDL_LOCAL_APPDATA};

struct Shared {
    now: NotifyState,                   // g_now
    badges: BTreeMap<WString, WString>, // g_badges: app ID in lower case, badge
    seen: u64,                          // g_seen: FILETIME of the last look at the notification centre
}
static g_lock: Mutex<Shared> = Mutex::new(Shared { now: NotifyState { known: false, fresh: 0 }, badges: BTreeMap::new(), seen: 0 });
fn lock() -> MutexGuard<'static, Shared> { g_lock.lock().unwrap_or_else(|e| e.into_inner()) }
static g_wake: G<HANDLE> = G::new(HANDLE(null_mut()));

pub fn notifyState() -> NotifyState { lock().now }
pub fn storeBadge(a: &App) -> WString {
    if a.aumid.empty() { return WString::new(); }
    let g = lock();
    g.badges.get(&lower(&a.aumid)).cloned().unwrap_or_default()
}

// Windows has SQLite built in, as winsqlite3.dll.
struct Sqlite {
    open: unsafe extern "system" fn(*const c_char, *mut *mut c_void, i32, *const c_char) -> i32,
    close: unsafe extern "system" fn(*mut c_void) -> i32,
    prepare: unsafe extern "system" fn(*mut c_void, *const c_char, i32, *mut *mut c_void, *mut *const c_char) -> i32,
    step: unsafe extern "system" fn(*mut c_void) -> i32,
    finalize: unsafe extern "system" fn(*mut c_void) -> i32,
    timeout: unsafe extern "system" fn(*mut c_void, i32) -> i32,
    bindInt: unsafe extern "system" fn(*mut c_void, i32, i64) -> i32,
    columnInt: unsafe extern "system" fn(*mut c_void, i32) -> i64,
    columnBlob: unsafe extern "system" fn(*mut c_void, i32) -> *const c_void,
    columnBytes: unsafe extern "system" fn(*mut c_void, i32) -> i32,
}
impl Sqlite {
    fn load() -> Option<Sqlite> { // None: not all of it is there
        unsafe {
            let d = LoadLibraryExW(windows::core::w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            macro_rules! get { ($n:literal) => { std::mem::transmute(GetProcAddress(d, windows::core::s!($n))?) } }
            Some(Sqlite {
                open: get!("sqlite3_open_v2"),
                close: get!("sqlite3_close"),
                prepare: get!("sqlite3_prepare_v2"),
                step: get!("sqlite3_step"),
                finalize: get!("sqlite3_finalize"),
                timeout: get!("sqlite3_busy_timeout"),
                bindInt: get!("sqlite3_bind_int64"),
                columnInt: get!("sqlite3_column_int64"),
                columnBlob: get!("sqlite3_column_blob"),
                columnBytes: get!("sqlite3_column_bytes"),
            })
        }
    }
    unsafe fn text(&self, st: *mut c_void, c: i32) -> Vec<u8> {
        let p = (self.columnBlob)(st, c);
        if p.is_null() { Vec::new() } else { std::slice::from_raw_parts(p as *const u8, (self.columnBytes)(st, c) as usize).to_vec() }
    }
}

fn wide(s: &[u8]) -> WString {
    let mut t = WString(vec![0; s.len()]);
    if !s.is_empty() { let n = unsafe { MultiByteToWideChar(CP_UTF8, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), s, Some(&mut t.0)) }; t.resize(n as usize); }
    t
}

// <badge value="3"/> or <badge value="newMessage"/>. A name becomes a plain dot.
pub fn badgeText(xml: &str) -> WString { badgeOf(xml.as_bytes()) }
// The same of the bytes as they are in the database, which need not be UTF-8.
fn badgeOf(xml: &[u8]) -> WString {
    let xml: Vec<u8> = xml.iter().copied().filter(|&c| c != 0).collect(); // some apps store it as UTF-16
    let Some(p) = xml.windows(6).position(|x| x == b"value=") else { return WString::new() };
    if p + 7 >= xml.len() { return WString::new(); }
    let Some(n) = xml[p + 7..].iter().position(|&c| c == xml[p + 6]) else { return WString::new() };
    let v = &xml[p + 7..p + 7 + n];
    if v.is_empty() || v == b"0" || v == b"none" { return WString::new(); }
    if v.iter().any(|c| !c.is_ascii_digit()) { return w("\u{2022}"); }
    if v.len() > 2 { w("99+") } else { wide(v) }
}

fn nowTime() -> u64 {
    let f = unsafe { GetSystemTimeAsFileTime() };
    (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64
}

fn databaseFile() -> WString {
    let mut dir = [0u16; MAX_PATH as usize];
    if unsafe { SHGetFolderPathW(None, CSIDL_LOCAL_APPDATA as i32, None, 0, &mut dir) }.is_err() { return WString::new(); }
    WString::upTo0(&dir) + "\\Microsoft\\Windows\\Notifications\\wpndatabase.db"
}
// Size and time of the database and of the file that holds its latest changes.
// Windows writes those times down late. exact: the beginning of the third file could be read, where
// SQLite counts every change (its "wal-index", shared by all who have the database open).
fn databaseState(exact: &mut bool) -> WString {
    let (mut s, file) = (WString::new(), databaseFile());
    unsafe {
        for part in ["", "-wal"] {
            let mut a = WIN32_FILE_ATTRIBUTE_DATA::default();
            let _ = GetFileAttributesExW(&(&file + part).h(), GetFileExInfoStandard, &mut a as *mut _ as *mut c_void);
            for n in [a.nFileSizeLow, a.ftLastWriteTime.dwHighDateTime, a.ftLastWriteTime.dwLowDateTime] { s += ws!("{} ", n); }
        }
        let (mut head, mut got) = ([0u8; 48], 0u32); // DWORD head[12]
        let h = CreateFileW(&(&file + "-shm").h(), GENERIC_READ.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None);
        *exact = match h { Ok(h) => ReadFile(h, Some(&mut head), Some(&mut got), None).is_ok() && got == 48, Err(_) => false };
        if let Ok(h) = h { let _ = CloseHandle(h); }
        if *exact { for n in head.chunks_exact(4) { s += ws!("{} ", u32::from_le_bytes([n[0], n[1], n[2], n[3]])); } }
    }
    s
}

/// Reads from the database; false: it could not be opened
unsafe fn withDatabase(f: impl FnOnce(&Sqlite, *mut c_void) -> bool) -> bool {
    static q_: OnceLock<Option<Sqlite>> = OnceLock::new();
    let file = databaseFile();
    let Some(q) = q_.get_or_init(Sqlite::load) else { return false };
    if file.empty() { return false; }
    let mut u8_ = vec![0u8; file.size() * 3 + 1];
    WideCharToMultiByte(CP_UTF8, 0, &file.z(), Some(&mut u8_), PCSTR::null(), None);
    let mut db = null_mut();
    let mut done = (q.open)(u8_.as_ptr() as *const c_char, &mut db, 1 /* read only */, std::ptr::null()) == 0;
    if done {
        (q.timeout)(db, 200);
        done = f(q, db);
    }
    (q.close)(db);
    done
}

/// The texts of a notification: <toast><visual><binding><text>Title</text><text>More</text>...
pub fn toastTexts(xml: &[u8]) -> Vec<WString> {
    let x = if xml.len() > 1 && (xml[1] == 0 || xml[..2] == [0xFF, 0xFE]) { WString(xml.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect()) } else { wide(xml) };
    let mut v = Vec::new();
    let mut at = 0;
    loop {
        let a = x.find("<text", at);
        if a == NPOS { break; }
        let end = x.findc('>', a);
        if end == NPOS { break; }
        at = end + 1;
        let tag = x.substrn(a, end - a);
        if tag.get(5).is_some_and(|&c| c != b' ' as u16 && c != b'/' as u16 && c > 32) || tag.last() == Some(&(b'/' as u16)) { continue; }
        let close = x.find("</text", at);
        if close == NPOS { break; }
        if tag.find("placement", 0) == NPOS { // otherwise a line about where it is from
            let t = unescaped(&x.substrn(at, close - at));
            if !t.empty() { v.push(t); }
        }
        at = close;
    }
    v
}
fn unescaped(t: &WString) -> WString { // on one line, without &amp; and the like
    let s = String::from_utf16_lossy(t);
    let s = s.trim().strip_prefix("<![CDATA[").and_then(|s| s.strip_suffix("]]>")).map(str::to_string).unwrap_or_else(|| {
        let (mut out, mut rest) = (String::new(), &s[..]);
        while let Some(p) = rest.find('&') {
            out += &rest[..p];
            rest = &rest[p + 1..];
            let Some(e) = rest.find(';').filter(|&e| e < 10) else { out.push('&'); continue };
            let number = |n: &str| if let Some(h) = n.strip_prefix(['x', 'X']) { u32::from_str_radix(h, 16).ok() } else { n.parse().ok() };
            let c = match &rest[..e] { "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''), n => n.strip_prefix('#').and_then(number).and_then(char::from_u32) };
            match c { Some(c) => { out.push(c); rest = &rest[e + 1..]; } None => out.push('&') }
        }
        out + rest
    });
    w(&s.split_whitespace().collect::<Vec<_>>().join(" "))
}
/// The notifications that wait, newest first. None: they cannot be read
pub fn readNotes() -> Option<Vec<Note>> {
    let mut v = Vec::new();
    let ok = unsafe { withDatabase(|q, db| {
        let mut st = null_mut();
        let ok = (q.prepare)(db, c"SELECT h.PrimaryId, n.Payload, n.ArrivalTime FROM Notification n JOIN NotificationHandler h ON n.HandlerId=h.RecordId \
                                   WHERE n.Type='toast' AND (n.ExpiryTime=0 OR n.ExpiryTime>?1) ORDER BY n.ArrivalTime DESC LIMIT 50".as_ptr(), -1, &mut st, null_mut()) == 0;
        if ok {
            (q.bindInt)(st, 1, nowTime() as i64);
            while (q.step)(st) == 100 {
                let mut n = Note { from: wide(&q.text(st, 0)), at: (q.columnInt)(st, 2) as u64, ..Default::default() };
                n.app.aumid = n.from.clone();
                let mut t = toastTexts(&q.text(st, 1)).into_iter();
                n.title = t.next().unwrap_or_default();
                n.text = t.fold(WString::new(), |a, b| if a.empty() { b } else { a + " " + b });
                v.push(n);
            }
        }
        (q.finalize)(st);
        ok
    }) };
    ok.then_some(v)
}

pub fn readNotifications(since: u64, state: &mut NotifyState, badges: &mut Vec<(WString, WString)>) -> bool {
    state.known = unsafe { withDatabase(|q, db| {
        let mut st = null_mut();
        let mut done = (q.prepare)(db, c"SELECT COUNT(*) FROM Notification WHERE Type='toast' AND ArrivalTime>?1 AND (ExpiryTime=0 OR ExpiryTime>?2)".as_ptr(),
                                   -1, &mut st, null_mut()) == 0;
        if done {
            (q.bindInt)(st, 1, since as i64);
            (q.bindInt)(st, 2, nowTime() as i64);
            done = (q.step)(st) == 100;
            if done { state.fresh = (q.columnInt)(st, 0) as i32; }
        }
        (q.finalize)(st);
        st = null_mut();
        if done && (q.prepare)(db, c"SELECT h.PrimaryId, n.Payload FROM Notification n JOIN NotificationHandler h ON n.HandlerId=h.RecordId \
                                     WHERE n.Type='badge' AND (n.ExpiryTime=0 OR n.ExpiryTime>?1) ORDER BY n.ArrivalTime".as_ptr(), -1, &mut st, null_mut()) == 0 {
            (q.bindInt)(st, 1, nowTime() as i64);
            while (q.step)(st) == 100 { badges.push((lower(wide(&q.text(st, 0))), badgeOf(&q.text(st, 1)))); }
        }
        (q.finalize)(st);
        done
    }) };
    state.known
}

pub fn notifyStart() {
    lock().seen = if g_cfg.get().seen != 0 { g_cfg.get().seen } else { nowTime() };
    unsafe { g_wake.set(CreateEventW(None, false, false, PCWSTR::null()).unwrap_or_default()); }
    std::thread::spawn(|| unsafe {
        let mut told = false;
        let mut last = WString::new();
        let mut skipped = 0;
        loop {
            let since = lock().seen;
            // Reading takes some work, so it is left out while the file is as it was, though not for long.
            let mut exact = false;
            let state = databaseState(&mut exact) + ws!("{}", since);
            if state == last { skipped += 1; if skipped < if exact { 30 } else { 5 } { WaitForSingleObject(g_wake.v(), 2000); continue; } }
            skipped = 0;
            let mut s = NotifyState::default();
            let mut list = Vec::new();
            let ok = readNotifications(since, &mut s, &mut list);
            if !told { logf!("notifications: {}", if ok { "readable" } else { "not readable, the bell shows no count" }); }
            told = true;
            last = if ok { state } else { WString::new() };
            let mut badges = BTreeMap::new();
            for b in list {
                if b.1.empty() { badges.remove(&b.0); }
                else { badges.insert(b.0, b.1); }
            }
            let changed;
            {
                let mut g = lock();
                if since != g.seen { continue; } // looked at meanwhile: count again
                if !ok && g.now.known { s = g.now; badges = g.badges.clone(); } // busy for a moment
                changed = s.fresh != g.now.fresh || s.known != g.now.known || badges != g.badges;
                g.now = s;
                g.badges = badges;
            }
            if changed { let _ = PostMessageW(Some(g_mainWnd.v()), WM_STATUS_CHANGED, WPARAM(0), LPARAM(0)); }
            WaitForSingleObject(g_wake.v(), 2000);
        }
    });
}
pub fn notifySeen() { // the notification centre was opened
    let t = nowTime();
    let had;
    {
        let mut g = lock();
        g.seen = t;
        had = g.now.fresh > 0;
        g.now.fresh = 0;
    }
    g_cfg.get().seen = t;
    if had { g_cfg.get().save(); barsRepaint(); }
    unsafe { let _ = SetEvent(g_wake.v()); }
}
