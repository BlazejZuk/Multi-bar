//! Port of test/jumplists.cpp
//! Checks jump list reading.
//!   jumplists self          known file names, and a file in the real layout written and read back
//!   jumplists real          reads this PC's own lists; prints counts only, never names
#![allow(non_snake_case, non_upper_case_globals)]
use rb::common::*;
use std::ffi::c_void;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::StructuredStorage::{CreateStreamOnHGlobal, GetHGlobalFromStream};
use windows::Win32::System::Com::{CoCreateInstance, CoInitialize, IPersistStream, IStream, CLSCTX_INPROC_SERVER, STATFLAG_NONAME, STATSTG};
use windows::Win32::System::Memory::GlobalLock;
use windows::Win32::UI::Shell::{IShellLinkW, SHGetFolderPathW, ShellLink, CSIDL_RECENT};

fn writeSample(file: &WString) -> bool {
    unsafe {
        let Ok(s) = CreateStreamOnHGlobal(HGLOBAL::default(), true) else { return false };
        fn put(s: &IStream, p: *const c_void, n: u32) { unsafe { let _ = s.Write(p, n, None); } }
        let dw = |d: u32| put(&s, &d as *const u32 as *const c_void, 4);
        let link = |path: &str, args: &str, text: &str| {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            let _ = l.SetPath(&w(path).h()); let _ = l.SetArguments(&w(args).h()); let _ = l.SetDescription(&w(text).h());
            let p: IPersistStream = l.cast().unwrap();
            put(&s, &ShellLink as *const GUID as *const c_void, 16); let _ = p.Save(&s, true);
        };
        dw(2); dw(2); dw(0);
        dw(0); let n = 4u16; put(&s, &n as *const u16 as *const c_void, 2); put(&s, w("Tabs").as_ptr() as *const c_void, 8); dw(1); link("C:\\windows\\notepad.exe", "one", "First"); dw(0xBABFFBAB);
        dw(2); dw(2); link("C:\\windows\\notepad.exe", "--new", "New & window"); link("C:\\windows\\notepad.exe", "--x", "Other"); dw(0xBABFFBAB);
        let h = GetHGlobalFromStream(&s).unwrap_or_default();
        let mut st = STATSTG::default(); let _ = s.Stat(&mut st, STATFLAG_NONAME);
        let f = CreateFileW(&file.h(), GENERIC_WRITE.0, FILE_SHARE_NONE, None, CREATE_ALWAYS, FILE_FLAGS_AND_ATTRIBUTES(0), None).unwrap_or(INVALID_HANDLE_VALUE);
        let mut n = 0u32;
        let _ = WriteFile(f, Some(std::slice::from_raw_parts(GlobalLock(h) as *const u8, st.cbSize as u32 as usize)), Some(&mut n), None);
        let _ = CloseHandle(f);
        true
    }
}
fn main() {
    unsafe { let _ = CoInitialize(None); }
    let v: Vec<WString> = std::env::args().map(w).collect();
    let mode = if v.len() > 1 { v[1].clone() } else { w("self") };
    let mut dir = [0u16; MAX_PATH as usize];
    unsafe { let _ = SHGetFolderPathW(None, CSIDL_RECENT as i32, None, 0, &mut dir); }
    let dir = WString::upTo0(&dir);
    let d = &dir + "\\CustomDestinations";
    if mode == "write" { // for the app test: a list for the program given as v[2]
        unsafe { let _ = CreateDirectoryW(&dir.h(), None); let _ = CreateDirectoryW(&d.h(), None); }
        std::process::exit(!writeSample(&(&d + "\\" + jumpListFileId(&v[2]) + ".customDestinations-ms")) as i32);
    }
    let sample = w("sample.tmp");
    if mode == "self" {
        let id = jumpListFileId(&w("Chrome")) == "5d696d521de238c3";
        writeSample(&sample);
        let mut j: Vec<JumpItem> = vec![];
        let ok = readCustomJumpList(&sample, &w("x"), &mut j) && j.len() == 5 && j[0].title == "Tabs" && j[1].run.args == "one" &&
            j[2].title == "Tasks" && j[3].title == "New & window" && j[4].run.args == "--x";
        // A damaged file must be refused, never crash.
        let mut bad = 0;
        for _ in (0..400).step_by(7) {
            unsafe {
                let f = CreateFileW(&sample.h(), GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_NONE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).unwrap_or(INVALID_HANDLE_VALUE);
                SetFilePointer(f, GetFileSize(f, None).wrapping_sub(7) as i32, None, FILE_BEGIN); let _ = SetEndOfFile(f); let _ = CloseHandle(f);
            }
            let mut k: Vec<JumpItem> = vec![]; bad += readCustomJumpList(&sample, &w("x"), &mut k) as i32;
        }
        unsafe { let _ = DeleteFileW(&sample.h()); }
        println!("file name {}, content {} ({} lines), damaged files accepted {}", if id { "ok" } else { "WRONG" }, if ok { "ok" } else { "WRONG" }, j.len(), bad);
        std::process::exit(!(id && ok && bad == 0) as i32);
    }
    let mut fd = WIN32_FIND_DATAW::default();
    let (mut files, mut good, mut entries, mut untitled) = (0, 0, 0, 0);
    unsafe {
        if let Ok(f) = FindFirstFileW(&(&d + "\\*.customDestinations-ms").h(), &mut fd) {
            loop {
                let mut j: Vec<JumpItem> = vec![]; files += 1;
                let name = WString::upTo0(&fd.cFileName);
                let ok = readCustomJumpList(&(&d + "\\" + &name), &w("none"), &mut j);
                good += ok as i32;
                for x in &j { if x.kind == JumpKind::Entry { entries += 1; untitled += (x.title == baseName(&x.run.target)) as i32; } }
                println!("{} {} bytes {}, {} lines", name, fd.nFileSizeLow, if ok { "read" } else { "NOT READ" }, j.len());
                if FindNextFileW(f, &mut fd).is_err() { break; }
            }
        }
    }
    println!("{} files, {} read, {} entries, {} without a title of their own", files, good, entries, untitled);
    if v.len() > 2 { jumpListWait(); }
    for p in v.iter().skip(2) { // program paths: does the app get a list?
        let mut a = App::default(); a.target = p.clone(); let j = jumpList(&a);
        let n = j.iter().filter(|x| x.kind == JumpKind::Entry).count();
        println!("{}: {} entries", baseName(p), n);
    }
}
