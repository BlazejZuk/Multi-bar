//! Port of src/config.cpp
use crate::common::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ};
use windows::Win32::System::SystemInformation::GetWindowsDirectoryW;
use windows::Win32::UI::Shell::{SHGetFolderPathW, CSIDL_APPDATA};

extern "C" { fn wcstoull(t: *const u16, end: *mut *mut u16, base: i32) -> u64; } // the C runtime's own: its spaces, digits and limits

pub static g_cfg: G<Config> = G::new(Config::new());
const kRunKey: PCWSTR = windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

fn split(s: &WString, sep: char) -> Vec<WString> {
    let mut out = vec![];
    let mut a = 0;
    loop {
        let b = s.findc(sep, a);
        out.push(s.substrn(a, if b == NPOS { b } else { b - a }));
        if b == NPOS { return out; }
        a = b + 1;
    }
}

// The pins the user already has on the Windows taskbar, as a starting point.
fn importWindowsPins() -> Vec<App> {
    let mut out = vec![];
    unsafe {
        let mut buf = [0u16; MAX_PATH as usize];
        let _ = SHGetFolderPathW(None, CSIDL_APPDATA as i32, None, 0, &mut buf);
        let dir = WString::upTo0(&buf) + "\\Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar\\";
        let mut fd = WIN32_FIND_DATAW::default();
        if let Ok(f) = FindFirstFileW(&(&dir + "*.lnk").h(), &mut fd) {
            loop {
                let a = resolveShortcut(&(&dir + WString::upTo0(&fd.cFileName)));
                if !a.target.empty() || !a.aumid.empty() { out.push(a); }
                if FindNextFileW(f, &mut fd).is_err() { break; }
            }
            let _ = FindClose(f);
        }
        if out.is_empty() {
            let mut win = [0u16; MAX_PATH as usize];
            GetWindowsDirectoryW(Some(&mut win));
            let mut a = App::default();
            a.name = w("File Explorer");
            a.target = WString::upTo0(&win) + "\\explorer.exe";
            out.push(a);
        }
    }
    out
}

// Up to 0.7 these were kept here. Now design.txt has them, and they are only read once.
fn options(c: &mut Config) -> [(&'static str, &mut bool); 8] {
    [("labels", &mut c.labels), ("group", &mut c.group), ("centre", &mut c.centre), ("autohide", &mut c.autoHide),
     ("search", &mut c.search), ("taskview", &mut c.taskView), ("widgets", &mut c.widgets), ("bell", &mut c.bell)]
}

impl Config {
    pub fn pinsFor(&mut self, monitor: &WString) -> &mut Vec<App> {
        if let Some(i) = self.pins.iter().position(|p| p.monitor == *monitor) { return &mut self.pins[i].apps; }
        // The returned reference stays valid only until the next new monitor.
        let apps = importWindowsPins();
        self.pins.push(Pins { monitor: monitor.clone(), apps });
        self.save();
        let last = self.pins.len() - 1;
        &mut self.pins[last].apps
    }

    pub fn load(&mut self) -> bool { // false: the file is there but cannot be read, and what is here stays
        match keptRead("settings.txt") {
            Kept::Busy => return false,
            Kept::Missing => self.firstRun = true,
            Kept::Damaged => {}
            Kept::Text(t) => *self = Config { firstRun: self.firstRun, ..Config::parse(&t) },
        }
        true
    }
    pub fn save(&self) -> bool { keptWrite("settings.txt", &self.text()) }

    pub fn parse(txt: &WString) -> Config {
        let mut c = Config::new();
        for mut line in split(txt, '\n') {
            if !line.empty() && line.back() == '\r' as u16 { line.pop_back(); }
            let mut option = false;
            for o in options(&mut c) {
                let key = w(o.0) + "=";
                if line.isAt(0, key.size(), &key) { *o.1 = line.get(key.size()) == Some(&('1' as u16)); option = true; }
            }
            if option { continue; }
            if line.isAt(0, 5, "seen=") { c.seen = unsafe { wcstoull(line.z().as_ptr().add(5), std::ptr::null_mut(), 10) }; }
            else if line.isAt(0, 8, "monitor=") { c.pins.push(Pins { monitor: line.substr(8), apps: vec![] }); }
            else if line.isAt(0, 4, "pin=") {
                let mut p = split(&line.substr(4), '\t');
                p.resize(5, WString::new());
                let mut p = p.into_iter();
                let mut next = || p.next().unwrap_or_default();
                let a = App { name: next(), target: next(), args: next(), aumid: next(), dir: next() };
                if let Some(m) = c.pins.last_mut() { m.apps.push(a); }
            }
        }
        c
    }
    pub fn text(&self) -> WString {
        let mut t = w("seen=") + self.seen.to_string() + "\r\n";
        for m in &self.pins {
            t += w("monitor=") + oneLine(&m.monitor) + "\r\n";
            for a in &m.apps { t += w("pin=") + oneLine(&a.name) + "\t" + oneLine(&a.target) + "\t" + oneLine(&a.args) + "\t" + oneLine(&a.aumid) + "\t" + oneLine(&a.dir) + "\r\n"; }
        }
        t
    }
}

pub fn startsWithWindows() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, kRunKey, &w(APP_NAME).h(), RRF_RT_REG_SZ, None, None, None) == ERROR_SUCCESS }
}
pub fn setStartsWithWindows(on: bool) {
    unsafe {
        if !on { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, kRunKey, &w(APP_NAME).h()); return; }
        let mut exe = [0u16; MAX_PATH as usize];
        GetModuleFileNameW(None, &mut exe);
        let v = w("\"") + WString::upTo0(&exe) + "\"";
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, kRunKey, &w(APP_NAME).h(), REG_SZ.0, Some(v.z().as_ptr() as *const _), ((v.size() + 1) * 2) as u32);
    }
}
