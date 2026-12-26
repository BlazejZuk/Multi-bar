//! Port of src/config.cpp
use crate::common::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ};
use windows::Win32::UI::Shell::FOLDERID_RoamingAppData;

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
        let dir = knownFolder(&FOLDERID_RoamingAppData) + "\\Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar\\";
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
            let mut a = App::default();
            a.name = w("File Explorer");
            a.target = windowsDir() + "\\explorer.exe";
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

impl Pins {
    /// The pins (true) and the apps placed between them, in the order of the bar
    pub fn row(&self) -> Vec<(&App, bool)> {
        let n = self.apps.len();
        let mut out = Vec::with_capacity(n + self.placed.len());
        for k in 0..=n {
            out.extend(self.placed.iter().filter(|p| min(p.at, n) == k).map(|p| (&p.app, false)));
            out.extend(self.apps.get(k).map(|a| (a, true)));
        }
        out
    }
    pub fn setRow(&mut self, row: Vec<(App, bool)>) {
        self.apps.clear();
        self.placed.clear();
        for (app, pinned) in row { if pinned { self.apps.push(app); } else { self.placed.push(Placed { app, at: self.apps.len() }); } }
    }
    fn rowOwned(&self) -> Vec<(App, bool)> { self.row().into_iter().map(|(a, pinned)| (a.clone(), pinned)).collect() }
    /// at: before which pin; usize::MAX: where it has been placed, or else behind the others
    pub fn pin(&mut self, a: &App, at: usize) {
        let mut row = self.rowOwned();
        let was = row.iter().position(|(p, pinned)| !pinned && sameApp(p, a));
        row.retain(|(p, pinned)| *pinned || !sameApp(p, a));
        let before = (0..row.len()).filter(|&i| row[i].1).nth(at);
        let n = before.or(was.filter(|_| at == usize::MAX)).unwrap_or(row.len());
        row.insert(min(n, row.len()), (a.clone(), true));
        self.setRow(row);
    }
    pub fn unpin(&mut self, a: &App) {
        let mut row = self.rowOwned();
        row.retain(|(p, pinned)| !pinned || !(sameApp(p, a) || sameApp(a, p)));
        self.setRow(row);
    }
    pub fn keepOnly(&mut self, mut ok: impl FnMut(&App, bool) -> bool) {
        let mut row = self.rowOwned();
        row.retain(|(a, pinned)| ok(a, *pinned));
        self.setRow(row);
    }
}

impl Config {
    pub fn barFor(&mut self, monitor: &WString) -> &mut Pins {
        self.pinsFor(monitor); // makes them for a new monitor
        self.pins.iter_mut().find(|p| p.monitor == *monitor).unwrap()
    }
    pub fn pinsFor(&mut self, monitor: &WString) -> &mut Vec<App> {
        if let Some(i) = self.pins.iter().position(|p| p.monitor == *monitor) { return &mut self.pins[i].apps; }
        // The returned reference stays valid only until the next new monitor.
        let apps = importWindowsPins();
        self.pins.push(Pins { monitor: monitor.clone(), apps, placed: vec![] });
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
            else if line.isAt(0, 8, "monitor=") { c.pins.push(Pins { monitor: line.substr(8), ..Pins::default() }); }
            else if line.isAt(0, 4, "pin=") || line.isAt(0, 7, "placed=") { // up to 0.19 there is no "placed="
                let pinned = line.isAt(0, 4, "pin=");
                let mut p = split(&line.substr(if pinned { 4 } else { 7 }), '\t');
                p.resize(5, WString::new());
                let mut p = p.into_iter();
                let mut next = || p.next().unwrap_or_default();
                let a = App { name: next(), target: next(), args: next(), aumid: next(), dir: next() };
                if let Some(m) = c.pins.last_mut() { if pinned { m.apps.push(a); } else { m.placed.push(Placed { app: a, at: m.apps.len() }); } }
            }
        }
        c
    }
    pub fn text(&self) -> WString {
        let mut t = w("seen=") + self.seen.to_string() + "\r\n";
        for m in &self.pins {
            t += w("monitor=") + oneLine(&m.monitor) + "\r\n";
            for (a, pinned) in m.row() { t += w(if pinned { "pin=" } else { "placed=" }) + oneLine(&a.name) + "\t" + oneLine(&a.target) + "\t" + oneLine(&a.args) + "\t" + oneLine(&a.aumid) + "\t" + oneLine(&a.dir) + "\r\n"; }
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
        let v = w("\"") + exePath() + "\"";
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, kRunKey, &w(APP_NAME).h(), REG_SZ.0, Some(v.z().as_ptr() as *const _), ((v.size() + 1) * 2) as u32);
    }
}
