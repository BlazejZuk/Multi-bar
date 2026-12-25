//! Port of src/own.cpp
//! The parts people fill themselves: a text in which words in braces are replaced by live values,
//! such as "Week {week}|{time Tokyo}". A | starts a second line.
use crate::common::*;
use windows::core::w as wz; // a const wchar_t*; w() is the WString one
use windows::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx, DATE_SHORTDATE, ENUM_DATE_FORMATS_FLAGS, TIME_FORMAT_FLAGS, TIME_NOSECONDS};
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetFileAttributesW, FILE_ATTRIBUTE_DIRECTORY, INVALID_FILE_ATTRIBUTES};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::{RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ};
use windows::Win32::System::SystemInformation::{GetTickCount64, GetWindowsDirectoryW};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime, TzSpecificLocalTimeToSystemTime, TIME_ZONE_INFORMATION};
use windows::Win32::System::WindowsProgramming::DRIVE_FIXED;
use windows::Win32::UI::Shell::PathIsURLW;

extern "C" { // of the C library
    fn wcstod(t: *const u16, end: *mut *mut u16) -> f64;
    fn iswalpha(c: u16) -> i32;
    fn __stdio_common_vswscanf(options: u64, t: *const u16, size: usize, format: *const u16, locale: *const std::ffi::c_void, args: *mut std::ffi::c_void) -> i32; // what swscanf calls
}

pub fn ownPart(n: i32) -> &'static OwnPart {
    static p: [OwnPart; 3] = [OwnPart { text: txt!(own1), picture: txt!(ownPicture1), open: txt!(ownOpen1) }, OwnPart { text: txt!(own2), picture: txt!(ownPicture2), open: txt!(ownOpen2) },
                              OwnPart { text: txt!(own3), picture: txt!(ownPicture3), open: txt!(ownOpen3) }];
    &p[n as usize]
}
pub fn ownIndex(k: Kind) -> i32 { match k { Kind::Own1 => 0, Kind::Own2 => 1, Kind::Own3 => 2, _ => -1 } } // or -1
pub fn ownUses(d: &Design, what: &str) -> bool {
    for k in [Kind::Own1, Kind::Own2, Kind::Own3] {
        if d.txt(ownPart(ownIndex(k)).text).find(what, 0) != NPOS && hasPart(d, k) { return true; }
    }
    false
}

fn ticks(t: &SYSTEMTIME) -> u64 {
    let mut f = FILETIME::default();
    let _ = unsafe { SystemTimeToFileTime(t, &mut f) };
    (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64
}
fn fromTicks(n: u64) -> SYSTEMTIME {
    let f = FILETIME { dwLowDateTime: n as u32, dwHighDateTime: (n >> 32) as u32 };
    let mut t = SYSTEMTIME::default();
    let _ = unsafe { FileTimeToSystemTime(&f, &mut t) };
    t
}
const kHour: u64 = 36000000000;
const kDay: u64 = 24 * kHour;
fn dayAt(y: u16, m: u16, d: u16) -> SYSTEMTIME { SYSTEMTIME { wYear: y, wMonth: m, wDay: d, ..Default::default() } } // SYSTEMTIME{y, m, 0, d, 0, 0, 0, 0}
fn timeAs(t: &SYSTEMTIME, f: &WString) -> WString {
    let mut b = [0u16; 100];
    let z = f.z();
    unsafe { GetTimeFormatEx(PCWSTR::null(), if f.empty() { TIME_NOSECONDS } else { TIME_FORMAT_FLAGS(0) }, Some(t), if f.empty() { PCWSTR::null() } else { PCWSTR(z.as_ptr()) }, Some(&mut b)); }
    WString::upTo0(&b)
}
fn dateAs(t: &SYSTEMTIME, f: &WString) -> WString {
    let mut b = [0u16; 100];
    let z = f.z();
    let locale = if f.empty() { None } else { dateLocale().map(|l| w(l).z()) };
    unsafe {
        GetDateFormatEx(locale.as_ref().map_or(PCWSTR::null(), |l| PCWSTR(l.as_ptr())), if f.empty() { DATE_SHORTDATE } else { ENUM_DATE_FORMATS_FLAGS(0) }, Some(t),
                        if f.empty() { PCWSTR::null() } else { PCWSTR(z.as_ptr()) }, Some(&mut b), PCWSTR::null());
    }
    WString::upTo0(&b)
}
pub fn addDays(t: &SYSTEMTIME, days: i32) -> SYSTEMTIME { fromTicks(ticks(t).wrapping_add((days as i64 * kDay as i64) as u64)) }
pub fn daysBetween(a: &SYSTEMTIME, b: &SYSTEMTIME) -> i32 { ((ticks(b) as i64).wrapping_sub(ticks(a) as i64) / kDay as i64) as i32 }
pub fn weekOf(t: &SYSTEMTIME) -> i32 { // as calendars in Europe count: week 1 has the year's first Thursday
    let day = dayAt(t.wYear, t.wMonth, t.wDay);
    let n = ticks(&day);
    let thursday = fromTicks(n.wrapping_add(((3 - (t.wDayOfWeek as i32 + 6) % 7) as i64 * kDay as i64) as u64));
    let first = dayAt(thursday.wYear, 1, 1);
    (ticks(&thursday).wrapping_sub(ticks(&first)) / kDay / 7) as i32 + 1
}

// The rules of a time zone, found by a city or by Windows' own name for it.
static known: &[(&str, &str)] = &[ // the bigger ones that Windows does not list
    ("new york", "Eastern"), ("washington", "Eastern"), ("boston", "Eastern"), ("miami", "Eastern"), ("toronto", "Eastern"), ("montreal", "Eastern"),
    ("chicago", "Central"), ("houston", "Central"), ("dallas", "Central"), ("denver", "Mountain"), ("phoenix", "US Mountain"),
    ("los angeles", "Pacific"), ("san francisco", "Pacific"), ("seattle", "Pacific"), ("las vegas", "Pacific"), ("vancouver", "Pacific"),
    ("honolulu", "Hawaiian"), ("mexico city", "Central|(Mexico)"), ("sao paulo", "E. South America"), ("rio de janeiro", "E. South America"), ("buenos aires", "Argentina"),
    ("london", "GMT"), ("dublin", "GMT"), ("lisbon", "GMT"), ("edinburgh", "GMT"), ("paris", "Romance"), ("madrid", "Romance"), ("brussels", "Romance"),
    ("copenhagen", "Romance"), ("berlin", "W. Europe"), ("amsterdam", "W. Europe"), ("rome", "W. Europe"), ("vienna", "W. Europe"), ("zurich", "W. Europe"),
    ("stockholm", "W. Europe"), ("oslo", "W. Europe"), ("warsaw", "Central European"), ("prague", "Central Europe"), ("budapest", "Central Europe"),
    ("athens", "GTB"), ("bucharest", "GTB"), ("helsinki", "FLE"), ("kyiv", "FLE"), ("istanbul", "Turkey"), ("moscow", "Russian"), ("cairo", "Egypt"),
    ("lagos", "W. Central Africa"), ("nairobi", "E. Africa"), ("johannesburg", "South Africa"), ("cape town", "South Africa"), ("dubai", "Arabian"), ("riyadh", "Arab"),
    ("karachi", "Pakistan"), ("delhi", "India"), ("new delhi", "India"), ("mumbai", "India"), ("dhaka", "Bangladesh"), ("bangkok", "SE Asia"), ("hanoi", "SE Asia"),
    ("jakarta", "SE Asia"), ("singapore", "Singapore"), ("kuala lumpur", "Singapore"), ("manila", "Singapore"), ("hong kong", "China"), ("beijing", "China"),
    ("shanghai", "China"), ("taipei", "Taipei"), ("seoul", "Korea"), ("tokyo", "Tokyo"), ("osaka", "Tokyo"), ("perth", "W. Australia"), ("adelaide", "Cen. Australia"),
    ("brisbane", "E. Australia"), ("sydney", "AUS Eastern"), ("melbourne", "AUS Eastern"), ("auckland", "New Zealand"), ("wellington", "New Zealand")];
const kZones: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Time Zones\\";
fn readZone(key: &WString) -> Option<TIME_ZONE_INFORMATION> {
    #[repr(C)] #[derive(Default)] struct Stored { bias: i32, standard: i32, daylight: i32, toStandard: SYSTEMTIME, toDaylight: SYSTEMTIME } // as Windows stores it
    let mut r = Stored::default();
    let size = std::mem::size_of::<Stored>() as u32;
    let mut n = size;
    if unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &(w(kZones) + key).h(), wz!("TZI"), RRF_RT_REG_BINARY, None, Some(&mut r as *mut _ as *mut _), Some(&mut n)) } != ERROR_SUCCESS || n != size { return None; }
    Some(TIME_ZONE_INFORMATION { Bias: r.bias, StandardBias: r.standard, DaylightBias: r.daylight, StandardDate: r.toStandard, DaylightDate: r.toDaylight, ..Default::default() })
}
fn zoneOf(name: &WString) -> Option<TIME_ZONE_INFORMATION> {
    static cache: G<BTreeMap<WString, Option<TIME_ZONE_INFORMATION>>> = G::new(BTreeMap::new()); // of misses too: this runs with every drawing
    let want = lower(name);
    if let Some(z) = cache.get().get(&want) { return *z; }
    if cache.get().len() > 500 { cache.get().clear(); }
    let mut f = None;
    for k in known {
        if want != k.0 { continue; }
        f = readZone(&match k.1.split_once('|') { None => ws!("{} Standard Time", k.1), Some((a, b)) => ws!("{} Standard Time {}", a, b) });
    }
    unsafe {
        let mut list = HKEY::default();
        if f.is_none() && RegOpenKeyExW(HKEY_LOCAL_MACHINE, &w(kZones).h(), None, KEY_READ, &mut list) == ERROR_SUCCESS {
            let (mut key, mut shown) = ([0u16; 256], [0u16; 300]);
            let (mut i, mut n) = (0u32, 256u32);
            while f.is_none() && RegEnumKeyExW(list, i, Some(PWSTR(key.as_mut_ptr())), &mut n, None, None, None, None) == ERROR_SUCCESS {
                i += 1;
                n = 256;
                let name = WString::upTo0(&key);
                if lower(&name) == want { f = readZone(&name); continue; }
                let mut size = std::mem::size_of_val(&shown) as u32; // "(UTC+01:00) Sarajevo, Skopje, Warsaw, Zagreb"
                if RegGetValueW(list, PCWSTR(key.as_ptr()), wz!("Display"), RRF_RT_REG_SZ, None, Some(shown.as_mut_ptr() as *mut _), Some(&mut size)) != ERROR_SUCCESS { continue; }
                let s = lower(WString::upTo0(&shown));
                let mut at = s.find(") ", 0);
                at = if at == NPOS { 0 } else { at + 2 };
                while at < s.size() && f.is_none() {
                    let e = min(s.find(", ", at), s.size());
                    if s.isAt(at, e - at, &want) { f = readZone(&name); }
                    at = e + 2;
                }
            }
            let _ = RegCloseKey(list);
        }
    }
    cache.get().insert(want, f);
    f
}
// "Tokyo HH:mm" or "utc+9 HH:mm": moves the time to that place and leaves the format in `rest`.
fn elsewhere(rest: &mut WString, t: &mut SYSTEMTIME) -> bool {
    let (mut utc, mut there) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    if rest.empty() { return true; }
    unsafe {
        if TzSpecificLocalTimeToSystemTime(None, t, &mut utc).is_err() { return false; }
        if lower(rest.substrn(0, 3)) == "utc" {
            let z = rest.z();
            let mut end = std::ptr::null_mut();
            let hours = wcstod(z.as_ptr().add(3), &mut end);
            if hours < -14.0 || hours > 14.0 { return false; }
            // "utc nan" passes, and is what the processor makes of it in C++
            *t = fromTicks(ticks(&utc).wrapping_add(if hours.is_nan() { i64::MIN } else { (hours * kHour as f64) as i64 } as u64));
            while *end == b' ' as u16 { end = end.add(1); }
            *rest = WString::fromPtr(end);
            return true;
        }
        let mut e = rest.size();
        while e != 0 { // the longest name that fits
            if let Some(z) = zoneOf(&rest.substrn(0, e)) {
                if SystemTimeToTzSpecificLocalTime(Some(&z), &utc, &mut there).is_ok() {
                    *t = there;
                    *rest = if e < rest.size() { rest.substr(e + 1) } else { WString::new() };
                    break;
                }
            }
            match rest[..e].iter().rposition(|&c| c == b' ' as u16) { Some(at) => e = at, None => break } // rfind(L' ', e - 1)
        }
    }
    true
}

/// swscanf(rest, L"%d-%d-%d") == 3
fn threeNumbers(rest: &WString) -> Option<(i32, i32, i32)> {
    let mut v = [0i32; 3];
    let p = v.as_mut_ptr();
    let mut args = unsafe { [p, p.add(1), p.add(2)] }; // what a va_list points to on x64
    let n = unsafe { __stdio_common_vswscanf(0, rest.z().as_ptr(), usize::MAX, wz!("%d-%d-%d").0, std::ptr::null(), args.as_mut_ptr() as *mut _) };
    if n == 3 { Some((v[0], v[1], v[2])) } else { None }
}
fn value(name: WString, mut rest: WString, s: &Scene, widest: bool, out: &mut WString) -> bool {
    let percent = |n: i32| if n < 0 { w("\u{2013}") } else { ws!("{}%", if widest { 100 } else { n }) };
    let name = lower(name);
    if name == "cpu" { *out = percent(s.load.cpu); }
    else if name == "memory" { *out = percent(s.load.memory); }
    else if name == "battery" { *out = percent(s.quick.battery); }
    else if name == "volume" { *out = percent(if s.quick.muted { 0 } else { s.quick.volume }); }
    else if name == "week" { *out = ws!("{}", weekOf(&s.now)); }
    else if name == "date" || name == "time" {
        let mut t = s.now;
        if !elsewhere(&mut rest, &mut t) { return false; }
        *out = if name == "date" { dateAs(&t, &rest) } else { timeAs(&t, &rest) };
    } else if name == "days" { // until or since that day
        let Some((y, m, d)) = threeNumbers(&rest) else { return false };
        if y < 1700 || y > 9000 || m < 1 || m > 12 || d < 1 || d > 31 { return false; }
        let (a, b) = (dayAt(s.now.wYear, s.now.wMonth, s.now.wDay), dayAt(y as u16, m as u16, d as u16));
        let (from, to) = (ticks(&a), ticks(&b));
        if to == 0 { return false; }
        *out = ws!("{}", (if to > from { to - from } else { from - to }) / kDay);
    } else if name == "free" { // room on a drive
        let mut root = [b'C' as u16, b':' as u16, b'\\' as u16, 0];
        unsafe {
            if !rest.empty() && iswalpha(rest[0]) != 0 { root[0] = rest[0]; }
            let mut n = 0u64;
            if GetDriveTypeW(PCWSTR(root.as_ptr())) != DRIVE_FIXED || GetDiskFreeSpaceExW(PCWSTR(root.as_ptr()), Some(&mut n), None, None).is_err() { return false; }
            *out = ws!("{} GB", n >> 30);
        }
    } else if name == "uptime" {
        let m = unsafe { GetTickCount64() } / 60000;
        *out = (if m >= 1440 { ws!("{} d ", m / 1440) } else { WString::new() }) + ws!("{} h", m / 60 % 24) + (if m < 1440 { ws!(" {} min", m % 60) } else { WString::new() });
    } else { return false; }
    true
}
pub fn ownText(pattern: &WString, s: &Scene, widest: bool) -> WString {
    let mut out = WString::new();
    let mut i = 0;
    while i < pattern.size() {
        let e = if pattern[i] == b'{' as u16 { pattern.findc('}', i) } else { NPOS };
        if e != NPOS {
            let (in_, mut v) = (pattern.substrn(i + 1, e - i - 1), WString::new());
            let gap = in_.findc(' ', 0);
            if value(in_.substrn(0, gap), if gap == NPOS { WString::new() } else { in_.substr(gap + 1) }, s, widest, &mut v) { out += v; i = e + 1; continue; }
        }
        out.push(if pattern[i] == b'|' as u16 && out.findc('\n', 0) == NPOS { b'\n' as u16 } else { pattern[i] });
        i += 1;
    }
    out
}

// A program with or without arguments, a file, a folder, or an address.
pub fn ownOpen(what: &WString, mon: HMONITOR) {
    let (a, b) = (what.find_first_not_of(" \t", 0), what.find_last_not_of(" \t"));
    if a == NPOS { return; }
    let mut t = what.substrn(a, b - a + 1);
    let mut full = vec![0u16; 2000];
    if t.size() < 1000 && unsafe { ExpandEnvironmentStringsW(&t.h(), Some(&mut full)) } != 0 { t = WString::upTo0(&full); }
    let mut run = App::default();
    let exists = |f: &WString| unsafe { GetFileAttributesW(&f.h()) } != INVALID_FILE_ATTRIBUTES;
    if t.first() == Some(&(b'"' as u16)) {
        let e = t.findc('"', 1);
        run.target = t.substrn(1, if e == NPOS { e } else { e - 1 });
        if e != NPOS && e + 1 < t.size() { let p = t.find_first_not_of(" ", e + 1); run.args = t.substr(if p == NPOS { t.size() } else { p }); }
    } else if exists(&t) || unsafe { PathIsURLW(&t.h()) }.as_bool() { run.target = t; }
    else {
        let gap = lower(&t).find(".exe ", 0);
        run.target = t.substrn(0, if gap == NPOS { gap } else { gap + 4 });
        if gap != NPOS { run.args = t.substr(gap + 5); }
        else if t.find("://", 0) == NPOS && t.isAt(0, 4, "www.") { run.target = w("https://") + &t; }
    }
    run.name = w("own part");
    let at = unsafe { GetFileAttributesW(&run.target.h()) };
    if at != INVALID_FILE_ATTRIBUTES && at & FILE_ATTRIBUTE_DIRECTORY.0 != 0 { // the window belongs to Explorer
        let mut dir = [0u16; MAX_PATH as usize];
        unsafe { GetWindowsDirectoryW(Some(&mut dir)); }
        let mut explorer = App::default();
        explorer.name = run.name.clone();
        explorer.target = WString::upTo0(&dir) + "\\explorer.exe";
        launchApp(&run, mon, Some(&explorer), None);
    } else { launchApp(&run, mon, None, None); }
}
