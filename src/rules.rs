//! Port of src/rules.cpp
//! On which monitor windows open, and how large: one set of rules for all apps, and rules for single apps.
use crate::common::*;
use windows::core::BOOL;

extern "C" { fn _wtoi(t: *const u16) -> i32; } // the C runtime's own: its spaces, digits and limits

pub static g_rules: G<Rules> = G::new(Rules { bar: 0, start: 0, desktop: 0, other: 0, size: 0, insist: 0 });

pub fn ruleFields() -> &'static [RuleField] {
    static v: [RuleField; 6] = [
        RuleField { key: "bar", num: rule!(bar), label: "Opened from a bar", about: "A click on a pinned app, or Open new window.", choices: "On the monitor of that bar|Where the app likes" },
        RuleField { key: "start", num: rule!(start), label: "Opened from Start or search", about: "Also from the Windows key.", choices: "On the monitor where Start was open|On the monitor with the mouse|On the main monitor|Where the app likes" },
        RuleField { key: "desktop", num: rule!(desktop), label: "Opened from the desktop", about: "Icons, and files that open in a new window.", choices: "On the monitor of the icon|On the main monitor|Where the app likes" },
        RuleField { key: "other", num: rule!(other), label: "Everything else", about: "Links, windows that other programs open, and apps that start with Windows.",
            choices: "Where the app likes|On the monitor with the mouse|On the monitor of the window in use|On the main monitor|With the other windows of that app|Where the app was last" },
        RuleField { key: "size", num: rule!(size), label: "A window that is brought to its monitor", about: "", choices: "Keeps its size and place|Goes to the middle|Fills the monitor" },
        RuleField { key: "insist", num: rule!(insist), label: "Apps that jump back", about: "Some apps move back to where they were while they start. RustyBar can bring them here again.", choices: "For a moment|For 10 seconds|Leave them" },
    ];
    &v
}
fn countOf(choices: &str) -> i32 { 1 + choices.bytes().filter(|&c| c == b'|').count() as i32 }
pub fn rulesLoad() { match keptRead("rules.txt") { Kept::Busy => {} Kept::Text(t) => g_rules.set(rulesOf(&t)), _ => g_rules.set(Rules::default()) } }
pub fn rulesSave() -> bool { keptWrite("rules.txt", &rulesText(&g_rules.v())) }
pub fn rulesOf(t: &WString) -> Rules {
    let mut r = Rules::default();
    let z = t.z();
    let mut a = 0;
    while a < t.size() {
        let (b, e) = (min(t.findc('\n', a), t.size()), t.findc('=', a));
        if e < b {
            for f in ruleFields() {
                if t.isAt(a, e - a, f.key) { *r.numMut(f.num) = max(0, min(unsafe { _wtoi(z.as_ptr().add(e + 1)) }, countOf(f.choices) - 1)); }
            }
        }
        a = b + 1;
    }
    r
}
pub fn rulesText(r: &Rules) -> WString {
    let mut t = WString::new();
    for f in ruleFields() { if r.num(f.num) != 0 { t += ws!("{}={}\r\n", f.key, r.num(f.num)); } }
    t
}

pub fn appPlaces() -> &'static str { "As the app likes|In the middle|Fills the monitor|Left half|Right half|Upper half|Lower half" }
// In the file: the monitor, and after it |place=2 and |strict=1 when they are set
pub fn ruleOf(a: &App) -> AppRule {
    let mut r = AppRule::default();
    let v = homeOf(a);
    let mut bar = v.findc('|', 0);
    r.monitor = v.substrn(0, bar);
    while bar != NPOS {
        if v.isAt(bar + 1, 6, "place=") { r.place = max(0, min(unsafe { _wtoi(v.z().as_ptr().add(bar + 7)) }, countOf(appPlaces()) - 1)); }
        if v.isAt(bar + 1, 8, "strict=1") { r.strict = true; }
        bar = v.findc('|', bar + 1);
    }
    r
}
pub fn setRule(a: &App, r: &AppRule) -> bool {
    let mut v = r.monitor.clone();
    if r.place != 0 { v += ws!("|place={}", r.place); }
    if r.strict && !r.monitor.empty() { v += "|strict=1"; }
    setHome(a, &v)
}

/// The stableId of a monitor, or None when it is gone
fn idOf(m: HMONITOR) -> Option<WString> {
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if !unsafe { GetMonitorInfoW(m, &mut mi as *mut _ as *mut MONITORINFO) }.as_bool() { return None; }
    Some(stableId(&WString::upTo0(&mi.szDevice)))
}
pub fn monitorNamed(id: &WString) -> HMONITOR { // null when it is not there
    struct Q<'a> { id: &'a WString, found: HMONITOR }
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, p: LPARAM) -> BOOL {
        let q = &mut *(p.0 as *mut Q);
        if idOf(m).is_some_and(|i| i == *q.id) { q.found = m; }
        q.found.0.is_null().into()
    }
    let mut q = Q { id, found: HMONITOR::default() };
    if !id.empty() { unsafe { let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut q as *mut _ as isize)); } }
    q.found
}

pub fn rulesTick() {
    if g_rules.get().other != 5 && !anyHome("last") { return; }
    let mut v: Vec<Rc<Win>> = g_windows.all().into_iter().filter(|w| !w.mon.0.is_null() && !w.app.target.empty()).collect();
    v.sort_by(|a, b| b.used.cmp(&a.used));
    for i in 0..v.len() { // of every app, the window that was used last
        if v[..i].iter().any(|o| sameApp(&o.app, &v[i].app)) { continue; }
        if let Some(id) = idOf(v[i].mon) { setLastMonitor(v[i].app.clone(), &id); }
    }
}
