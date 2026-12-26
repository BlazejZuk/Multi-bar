//! Our own files. Every one is read and written here, so that nothing a person has set up is lost: a file that is there but cannot
//! be read is never taken for a missing one, nothing is saved over it, and the version before the last change stays beside each file.
use crate::common::*;
use std::sync::Mutex;
use windows::Win32::Globalization::{MultiByteToWideChar, WideCharToMultiByte, CP_UTF8, MULTI_BYTE_TO_WIDE_CHAR_FLAGS};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::Sleep;

const kMostFile: i64 = 16 << 20; // none of them comes near this
const kPatience: i32 = 20; // times 25 ms: a virus scanner or a backup lets go of a file in a moment

// ---- any file ---------------------------------------------------------------------
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum No { Missing, Busy, Large } // Busy: it is there, but cannot be read now
fn why(e: &windows::core::Error) -> No { if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() || e.code() == ERROR_PATH_NOT_FOUND.to_hresult() { No::Missing } else { No::Busy } }

fn readOnce(file: &WString) -> Result<Vec<u8>, No> {
    unsafe {
        let f = match CreateFileW(&file.h(), GENERIC_READ.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) { Ok(f) => f, Err(e) => return Err(why(&e)) };
        let (mut size, mut got) = (0i64, 0u32);
        let known = GetFileSizeEx(f, &mut size).is_ok();
        let mut raw = vec![0u8; if known && size <= kMostFile { size as usize } else { 0 }];
        let read = known && (raw.is_empty() || (ReadFile(f, Some(&mut raw), Some(&mut got), None).is_ok() && got as usize == raw.len()));
        let _ = CloseHandle(f);
        if known && size > kMostFile { Err(No::Large) } else if read { Ok(raw) } else { Err(No::Busy) }
    }
}
pub fn readBytes(file: &WString, wait: bool) -> Result<Vec<u8>, No> {
    let mut n = 0;
    loop {
        let r = readOnce(file);
        n += 1;
        if r != Err(No::Busy) || !wait || n >= kPatience { return r; }
        unsafe { Sleep(25); }
    }
}
fn patient<T>(mut go: impl FnMut() -> windows::core::Result<T>) -> Option<T> {
    for n in 1..=kPatience {
        match go() { Ok(v) => return Some(v), Err(e) => if why(&e) == No::Missing { break; } }
        if n < kPatience { unsafe { Sleep(25); } }
    }
    None
}
/// To the side first and then swapped in, so a crash cannot leave half a file. sure: also not when the power goes
pub fn writeBytes(file: &WString, bytes: &[u8], sure: bool) -> bool {
    unsafe {
        let side = file + ".new";
        let Some(f) = patient(|| CreateFileW(&side.h(), GENERIC_WRITE.0, FILE_SHARE_NONE, None, CREATE_ALWAYS, FILE_FLAGS_AND_ATTRIBUTES(0), None)) else { return false };
        let mut did = 0u32;
        let mut ok = bytes.is_empty() || (WriteFile(f, Some(bytes), Some(&mut did), None).is_ok() && did as usize == bytes.len());
        if ok && sure { ok = FlushFileBuffers(f).is_ok(); }
        let _ = CloseHandle(f);
        let how = if sure { MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH } else { MOVEFILE_REPLACE_EXISTING };
        ok = ok && patient(|| MoveFileExW(&side.h(), &file.h(), how)).is_some();
        if !ok { let _ = DeleteFileW(&side.h()); }
        ok
    }
}
pub fn fileIsThere(file: &WString) -> bool { unsafe { GetFileAttributesW(&file.h()) != INVALID_FILE_ATTRIBUTES || why(&windows::core::Error::from_thread()) != No::Missing } }

// ---- text -------------------------------------------------------------------------
pub fn narrow(t: &WString) -> Vec<u8> {
    let mut s = vec![0u8; t.size() * 3 + 1];
    let n = unsafe { WideCharToMultiByte(CP_UTF8, 0, t, Some(&mut s), None, None) };
    s.truncate(n as usize);
    s
}
pub fn wide(s: &[u8]) -> WString {
    let s = s.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(s); // some editors begin a file with this mark
    let mut t = WString(vec![0u16; s.len() + 1]);
    let n = unsafe { MultiByteToWideChar(CP_UTF8, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), s, Some(&mut t.0)) };
    t.resize(n as usize);
    t
}
/// Without what ends a line or a column in our files
pub fn oneLine(t: &WString) -> WString { WString(t.iter().map(|&c| if c < 32 { 32 } else { c }).collect()) }
/// For files that may get lost, such as the preview. Empty when there is none
pub fn readText(file: impl Ws) -> WString { readBytes(&file.ws(), true).map_or_else(|_| WString::new(), |b| wide(&b)) }
pub fn writeText(file: impl Ws, text: impl Ws) -> bool { writeBytes(&file.ws(), &narrow(&text.ws()), false) }

// ---- what a person has set up: files in our folder, by their name -------------------------
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Kept { Missing, Busy, Damaged, Text(WString) } // Damaged: and there is no older version either
const kBefore: &str = ".old"; // the version before the last change
const kBroken: &str = ".damaged"; // set aside, in case somebody can still use a part of it

struct Known { busy: Vec<&'static str>, broken: Vec<&'static str> }
static g_known: Mutex<Known> = Mutex::new(Known { busy: Vec::new(), broken: Vec::new() });
fn known() -> std::sync::MutexGuard<'static, Known> { g_known.lock().unwrap_or_else(|e| e.into_inner()) }
fn mark(v: &mut Vec<&'static str>, name: &'static str, on: bool) -> bool { // true when that is new
    let had = v.contains(&name);
    if on && !had { v.push(name); } else if !on { v.retain(|n| *n != name); }
    on != had
}

/// Whether that can be such a file. One that lost its contents when the power went is full of zeros.
fn sound(name: &str, t: &WString) -> bool {
    if t.contains(&0) { return false; }
    match name {
        "design.txt" => isDesign(t),
        "settings.txt" => t.findc('=', 0) != NPOS,
        "icons.txt" | "monitors.txt" => t.empty() || t.findc('\t', 0) != NPOS,
        _ => true,
    }
}
pub fn keptPath(name: &str) -> WString { dataDir() + "\\" + name }
pub fn keptRead(name: &'static str) -> Kept {
    let path = keptPath(name);
    let was = known().busy.contains(&name); // it had its time to become free
    let r = readBytes(&path, !was);
    if mark(&mut known().busy, name, r == Err(No::Busy)) { logf!("{} {}", name, if was { "can be read again" } else { "is there, but cannot be read. Nothing is saved over it" }); }
    let t = match r { Err(No::Missing) => return Kept::Missing, Err(No::Busy) => return Kept::Busy, Err(No::Large) => None, Ok(b) => Some(wide(&b)) };
    let good = t.as_ref().is_some_and(|t| sound(name, t));
    let new = mark(&mut known().broken, name, !good);
    if let (true, Some(t)) = (good, t) { return Kept::Text(t); }
    let old = readBytes(&(path + kBefore), true).ok().map(|b| wide(&b)).filter(|t| sound(name, t));
    if new { logf!("{} is damaged, {}", name, if old.is_some() { "the version before it is used" } else { "and there is no older version" }); }
    old.map_or(Kept::Damaged, Kept::Text)
}
/// false: it could not be saved, or what is there now was never read
pub fn keptWrite(name: &'static str, text: &WString) -> bool {
    let (path, bytes) = (keptPath(name), narrow(text));
    let no = |why: &str| { logf!("{} not saved: {}", name, why); false };
    if known().busy.contains(&name) { return no("it could not be read before"); }
    let aside = match readBytes(&path, true) {
        Err(No::Missing) => None,
        Err(No::Busy) => return no("another program has it"),
        Err(No::Large) => Some(kBroken),
        Ok(b) if b == bytes => return true,
        Ok(b) if sound(name, &wide(&b)) => Some(kBefore),
        Ok(b) => if b.is_empty() { None } else { Some(kBroken) },
    };
    if let Some(end) = aside { unsafe { let _ = CopyFileW(&path.h(), &(&path + end).h(), false); } } // a copy: the file itself is never missing
    if !writeBytes(&path, &bytes, true) { return no("it cannot be written"); }
    mark(&mut known().broken, name, false);
    true
}
pub fn keptBusy(name: &str) -> bool { known().busy.iter().any(|n| *n == name) }
pub fn keptAnyBusy() -> bool { !known().busy.is_empty() }
pub fn keptAnyBroken() -> bool { !known().broken.is_empty() }
/// true when one that could not be read can be read now; its owner should load it again
pub fn keptFree() -> bool {
    let busy = known().busy.clone();
    busy.iter().any(|n| readBytes(&keptPath(n), false) != Err(No::Busy))
}
