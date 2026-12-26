//! Port of src/util.cpp
use crate::common::*;
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::OnceLock;
use windows::Win32::Globalization::{MultiByteToWideChar, WideCharToMultiByte, CP_UTF8, MULTI_BYTE_TO_WIDE_CHAR_FLAGS};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Environment::GetEnvironmentVariableW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::Sleep;
use windows::Win32::UI::Shell::{SHGetFolderPathW, CSIDL_APPDATA};

pub fn dataDir() -> WString {
    static D: OnceLock<WString> = OnceLock::new();
    D.get_or_init(|| unsafe {
        let mut buf = [0u16; MAX_PATH as usize];
        let _ = SHGetFolderPathW(None, CSIDL_APPDATA as i32, None, 0, &mut buf);
        let mut d = WString::upTo0(&buf) + "\\" + APP_NAME;
        // Tests run with a folder of their own, so they never touch the real settings.
        let n = GetEnvironmentVariableW(windows::core::w!("RUSTYBAR_HOME"), Some(&mut buf));
        if n != 0 && n < MAX_PATH { d = WString::upTo0(&buf); } else { oldFolderCopy(&d); }
        let _ = CreateDirectoryW(&d.h(), None);
        d
    }).clone()
}

// ---- files -----------------------------------------------------------------------
/// A file of ours to read. A virus scanner or a backup can have it for a moment; what is there must not be taken for missing then.
pub fn openToRead(file: &WString) -> Option<HANDLE> {
    for n in 0..20 {
        unsafe {
            if let Ok(f) = CreateFileW(&file.h(), GENERIC_READ.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) { return Some(f); }
            if GetLastError() != ERROR_SHARING_VIOLATION { break; }
            if n < 19 { Sleep(25); }
        }
    }
    None
}
pub fn fileIsThere(file: &WString) -> bool { unsafe { GetFileAttributesW(&file.h()) != INVALID_FILE_ATTRIBUTES } }
pub fn readText(file: impl Ws) -> WString {
    unsafe {
        let Some(f) = openToRead(&file.ws()) else { return WString::new(); };
        let (size, mut got) = (GetFileSize(f, None), 0u32);
        let mut raw = vec![0u8; if size < 1024 * 1024 { size as usize } else { 0 }];
        if !raw.is_empty() { let _ = ReadFile(f, Some(&mut raw), Some(&mut got), None); }
        let _ = CloseHandle(f);
        let mut t = WString(vec![0; got as usize + 1]);
        let n = MultiByteToWideChar(CP_UTF8, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), &raw[..got as usize], Some(&mut t.0));
        t.resize(n as usize);
        t
    }
}
pub fn writeText(file: impl Ws, text: impl Ws) -> bool { // to the side first, so a crash cannot leave half a file
    let (file, t) = (file.ws(), text.ws());
    unsafe {
        let mut u8_ = vec![0u8; t.size() * 3 + 1];
        let n = WideCharToMultiByte(CP_UTF8, 0, &t, Some(&mut u8_), None, None);
        let tmp = &file + ".new";
        let Ok(f) = CreateFileW(&tmp.h(), GENERIC_WRITE.0, FILE_SHARE_NONE, None, CREATE_ALWAYS, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return false; };
        let mut w = 0u32;
        let ok = WriteFile(f, Some(&u8_[..n as usize]), Some(&mut w), None).is_ok();
        let _ = CloseHandle(f);
        ok && w as i32 == n && MoveFileExW(&tmp.h(), &file.h(), MOVEFILE_REPLACE_EXISTING).is_ok()
    }
}

// The log holds program names and positions only, never window titles.
pub fn logLine(msg: &str) { // logf writes through this: use the macro logf!
    static F: AtomicIsize = AtomicIsize::new(-1); // INVALID_HANDLE_VALUE; atomic because threads log too
    unsafe {
        let mut f = HANDLE(F.load(Relaxed) as *mut _);
        if f == INVALID_HANDLE_VALUE {
            let p = (dataDir() + "\\log.txt").h();
            let mut a = WIN32_FILE_ATTRIBUTE_DATA::default();
            if GetFileAttributesExW(&p, GetFileExInfoStandard, &mut a as *mut _ as *mut _).is_ok() && a.nFileSizeLow > 512 * 1024 {
                let _ = DeleteFileW(&p);
            }
            f = match CreateFileW(&p, FILE_APPEND_DATA.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_ALWAYS, FILE_FLAGS_AND_ATTRIBUTES(0), None) { Ok(f) => f, Err(_) => return };
            F.store(f.0 as isize, Relaxed);
        }
        let t = GetLocalTime();
        let mut line = w(format!("{:02}-{:02} {:02}:{:02}:{:02}.{:03} ", t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds));
        line.0.extend(msg.encode_utf16().take(1023)); // the size of the buffer in C++; with the time it always fits into the 1099 of the line
        line += "\r\n";
        let mut u8_ = [0u8; 4400];
        let n = WideCharToMultiByte(CP_UTF8, 0, &line, Some(&mut u8_), None, None);
        let mut w = 0u32;
        if n > 0 { let _ = WriteFile(f, Some(&u8_[..n as usize]), Some(&mut w), None); }
    }
}

pub fn lower(s: impl Ws) -> WString {
    let mut s = s.ws();
    if !s.empty() { unsafe { CharLowerBuffW(&mut s.0); } }
    s
}
pub fn baseName(path: impl Ws) -> WString {
    let p = path.ws();
    let i = p.find_last_of("\\/");
    if i == NPOS { p } else { p.substr(i + 1) }
}
pub fn dirName(path: impl Ws) -> WString {
    let p = path.ws();
    let i = p.find_last_of("\\/");
    if i == NPOS { WString::new() } else { p.substrn(0, i) }
}
pub fn className(h: HWND) -> WString {
    let mut c = [0u16; 256];
    unsafe { GetClassNameW(h, &mut c); }
    WString::upTo0(&c)
}
pub fn sameRect(a: &RECT, b: &RECT) -> bool { unsafe { EqualRect(a, b).as_bool() } }
