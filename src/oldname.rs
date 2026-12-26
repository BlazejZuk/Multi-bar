//! RustyBar was called MultiBar up to 0.14. This takes over from it: closes it if it runs, and brings its
//! settings, designs, pictures and place in the Windows startup list along. Its own folder stays as it was.
use crate::common::*;
use windows::core::w as wz;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Environment::GetEnvironmentVariableW;
use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_BINARY, RRF_RT_REG_BINARY, RRF_RT_REG_SZ};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId, OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};

const kOldName: &str = "MultiBar";
pub const kOldExe: &str = "multibar.exe";
pub const kOldDesigns: &str = ".multibar";
pub const kOldHead: &str = "multi-bar design 1";
pub const kOldAllHead: &str = "multi-bar settings 1";
pub const kOldStandard: &str = "Multi-bar"; // the design that is called RustyBar now

/// false: it still runs. Two programs that replace the taskbar would only get in each other's way.
pub fn oldVersionClose() -> bool {
    unsafe {
        // Its watchdog brings the Windows taskbar back unless somebody holds this, and a MultiBar started
        // later sees that there are bars already. The handle stays open until the program ends.
        let _ = CreateMutexW(None, false, wz!("MultiBar.Running"));
        let Ok(old) = FindWindowW(wz!("MultiBar.Main"), PCWSTR::null()) else { return true };
        let mut pid = 0;
        GetWindowThreadProcessId(old, Some(&mut pid));
        let p = OpenProcess(PROCESS_SYNCHRONIZE, false, pid);
        let _ = PostMessageW(Some(old), WM_CLOSE, WPARAM(0), LPARAM(0));
        let Ok(p) = p else { return false };
        let gone = WaitForSingleObject(p, 8000) == WAIT_OBJECT_0; // it shows the Windows taskbars last, after its window has gone
        let _ = CloseHandle(p);
        gone
    }
}

/// Called before anything reads or makes our folder. All or nothing: the copy gets its name when it is complete.
pub fn oldFolderCopy(ours: &WString) {
    unsafe {
        let _ = RemoveDirectoryW(&ours.h()); // only when it is empty
        let old = dirName(ours) + "\\" + kOldName;
        if GetFileAttributesW(&ours.h()) != INVALID_FILE_ATTRIBUTES || GetFileAttributesW(&(&old + "\\settings.txt").h()) == INVALID_FILE_ATTRIBUTES { return; }
        let side = ours + ws!(".{}", GetCurrentProcessId());
        if copyFolder(&old, &side, &old, ours) && MoveFileExW(&side.h(), &ours.h(), MOVE_FILE_FLAGS(0)).is_ok() { return; }
        removeFolder(&side);
    }
}
fn files(dir: &WString) -> Vec<(WString, bool)> {
    let mut v = vec![];
    let mut fd = WIN32_FIND_DATAW::default();
    unsafe {
        let Ok(f) = FindFirstFileW(&(dir + "\\*").h(), &mut fd) else { return v };
        loop {
            let n = WString::upTo0(&fd.cFileName);
            let link = fd.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0;
            if n != "." && n != ".." && !link { v.push((n, fd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0)); }
            if FindNextFileW(f, &mut fd).is_err() { break; }
        }
        let _ = FindClose(f);
    }
    v
}
fn copyFolder(from: &WString, to: &WString, old: &WString, ours: &WString) -> bool {
    if unsafe { CreateDirectoryW(&to.h(), None) }.is_err() { return false; }
    for (n, folder) in files(from) {
        let a = from + "\\" + &n;
        if folder { if !copyFolder(&a, &(to + "\\" + &n), old, ours) { return false; } continue; }
        if n == "log.txt" || n.ends(".new") { continue; }
        let mut b = to + "\\" + &n;
        if n.ends(kOldDesigns) { b = to + "\\" + n.substrn(0, n.size() - w(kOldDesigns).size()) + kDesigns; }
        if unsafe { CopyFileW(&a.h(), &b.h(), true) }.is_err() { return false; }
        // Icons that people chose for apps are named with their whole path.
        if n.ends(".txt") {
            let mut t = readText(&b);
            let (was, is) = (old + "\\", ours + "\\");
            let (mut at, mut changed) = (0, false);
            loop {
                at = t.find(&was, at);
                if at == NPOS { break; }
                t.replace(at, was.size(), &is);
                at += is.size();
                changed = true;
            }
            if changed && !writeText(&b, t) { return false; }
        }
    }
    true
}
fn removeFolder(dir: &WString) {
    for (n, folder) in files(dir) {
        let a = dir + "\\" + &n;
        if folder { removeFolder(&a); } else { unsafe { let _ = DeleteFileW(&a.h()); } }
    }
    unsafe { let _ = RemoveDirectoryW(&dir.h()); }
}

/// Start with Windows, also when it was switched off in Task Manager, which has a list of its own
pub fn oldStartupTakeOver() {
    const kRun: PCWSTR = wz!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const kApproved: PCWSTR = wz!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
    unsafe {
        if GetEnvironmentVariableW(wz!("RUSTYBAR_HOME"), None) != 0 { return; } // a test
        let old = w(kOldName).h();
        if RegGetValueW(HKEY_CURRENT_USER, kRun, &old, RRF_RT_REG_SZ, None, None, None) != ERROR_SUCCESS { return; }
        let mut state = [0u8; 64];
        let mut n = state.len() as u32;
        if RegGetValueW(HKEY_CURRENT_USER, kApproved, &old, RRF_RT_REG_BINARY, None, Some(state.as_mut_ptr() as *mut _), Some(&mut n)) == ERROR_SUCCESS {
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, kApproved, &w(APP_NAME).h(), REG_BINARY.0, Some(state.as_ptr() as *const _), n);
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, kApproved, &old);
        }
        setStartsWithWindows(true);
        if startsWithWindows() { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, kRun, &old); }
        logf!("start with Windows taken over from {}", kOldName);
    }
}

/// Names of ready-made designs in a design that MultiBar wrote
pub fn oldDesignNames(d: &mut Design) {
    if d.nightDesign == kOldStandard { d.nightDesign = w(kStandard); }
    if d.appDesigns.find(kOldStandard, 0) == NPOS { return; }
    let mut t = WString::new();
    for (exe, look) in appLooks(&d.appDesigns) {
        if !t.empty() { t += ";"; }
        t += exe + "=" + if look == kOldStandard { w(kStandard) } else { look };
    }
    d.appDesigns = t;
}
