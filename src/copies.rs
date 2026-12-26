//! A copy of all settings in one file: what goes into it, and what may come out of one. It can be from somebody else, so every
//! value goes through the code that reads our own files, and nothing in it can make RustyBar open a file or an address by itself.
use crate::common::*;
use windows::Win32::Storage::FileSystem::{CreateDirectoryW, DeleteFileW};

// After its first line, which has the length of all of them, a copy is a row of parts: "#part <bytes> <name>", the part, an empty line.
const kPart: &str = "#part ";
const kFiles: [&str; 6] = ["settings.txt", "design.txt", "rules.txt", "monitors.txt", "icons.txt", "language.txt"];
const kDesignsIn: &str = "designs\\";
const kIconsIn: &str = "icons\\";
const kIcon: &str = ".mbpic"; // a chosen icon in our own format; others stay out
// Up to 0.15 a copy had only the first two of these, each after a line with its name.
const kFirstHead: &str = "rustybar settings 1";
const kFirstPart: &str = "==== ";
const kFirstFiles: [&str; 2] = ["design.txt", "rules.txt"];

type Parts = Vec<(String, Vec<u8>)>;

// ---- making one -------------------------------------------------------------------
pub struct Copy { pub text: Vec<u8>, pub pictures: Vec<WString>, pub whole: bool } // whole: no chosen icon and no saved design had to stay out
/// None: a file with settings cannot be read now
pub fn copyMake() -> Option<Copy> {
    let read = |name: &'static str| match keptRead(name) { Kept::Busy => None, Kept::Text(t) => Some(t), _ => Some(WString::new()) };
    let mut cfg = Config::parse(&read("settings.txt")?);
    cfg.seen = 0; // when somebody looked at their notifications is nobody's business
    let designs = Designs::parse(&read("design.txt")?);
    let (saved, mut whole) = savedDesignsAll();
    let mut parts: Parts = vec![
        ("settings.txt".into(), narrow(&cfg.text())),
        ("design.txt".into(), narrow(&designs.text())),
        ("rules.txt".into(), narrow(&rulesText(&rulesOf(&read("rules.txt")?)))),
        ("monitors.txt".into(), narrow(&choicesText(&choicesOf(&read("monitors.txt")?)))),
        ("language.txt".into(), languageText(&match readBytes(&keptPath("language.txt"), true) { Ok(b) => wide(&b), _ => WString::new() }).into()),
    ];
    let ours = keptPath(kIconsIn);
    let mut rows = choicesOf(&read("icons.txt")?);
    rows.retain_mut(|r| {
        let name = if r.value.starts(&ours) { r.value.substr(ours.size()).text() } else { String::new() };
        let bytes = if iconName(&name) { readBytes(&r.value, true).ok() } else { None };
        let Some(bytes) = bytes else { whole = false; return false };
        r.value = w(kIconsIn) + &name; // without the folder, which names the person
        if !parts.iter().any(|p| *p.0 == *r.value.text()) { parts.push((r.value.text(), bytes)); }
        true
    });
    parts.push(("icons.txt".into(), narrow(&choicesText(&rows))));
    let mut pictures = vec![];
    for d in std::iter::once(&designs.all).chain(designs.own.values()).chain(saved.iter().map(|n| &n.d)) { for p in picturesOf(d) { if !pictures.contains(&p) { pictures.push(p); } } }
    for n in &saved { parts.push((format!("{}{}{}", kDesignsIn, n.name, kDesigns), narrow(&designText(&n.d)))); }
    Some(Copy { text: joined(&parts), pictures, whole })
}
pub fn joined(parts: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut all = vec![];
    for (name, bytes) in parts {
        all.extend_from_slice(format!("{}{} {}\r\n", kPart, bytes.len(), name).as_bytes());
        all.extend_from_slice(bytes);
        all.extend_from_slice(b"\r\n");
    }
    let mut t = format!("{}{}\r\n", kCopyHead, all.len()).into_bytes();
    t.append(&mut all);
    t
}

// ---- opening one --------------------------------------------------------------------
/// None: that is no copy, or a part of it is missing
pub fn partsIn(text: &[u8]) -> Option<Parts> {
    if !text.starts_with(kCopyHead.as_bytes()) { return firstParts(&wide(text)); }
    let line = |from: usize| -> Option<(&str, usize)> { let n = text[from..].windows(2).position(|x| x == b"\r\n")?; Some((std::str::from_utf8(&text[from..from + n]).ok()?, from + n + 2)) };
    let mut v: Parts = vec![];
    let mut a = line(0)?.1;
    while a < text.len() {
        let (head, from) = line(a)?;
        let (n, name) = head.strip_prefix(kPart)?.split_once(' ')?;
        let to = from.checked_add(n.parse().ok()?)?;
        if text.get(to..to.checked_add(2)?)? != b"\r\n" { return None; }
        v.push((name.to_string(), text[from..to].to_vec()));
        a = to + 2;
    }
    Some(v)
}
fn firstParts(t: &WString) -> Option<Parts> {
    if !t.starts(kFirstHead) && !t.starts(kOldAllHead) { return None; }
    let mut v: Parts = vec![];
    for f in kFirstFiles {
        let a = lineOf(t, &format!("{}{}\r\n", kFirstPart, f), 0);
        if a == NPOS { continue; }
        let a = a + kFirstPart.len() + f.len() + 2;
        v.push((f.into(), narrow(&t.substrn(a, lineOf(t, kFirstPart, a).saturating_sub(a)))));
    }
    if v.is_empty() { None } else { Some(v) }
}

// Something on a drive of this PC. Windows signs in to another computer as soon as it looks for an icon there, and other
// ways to write a path lead there too.
pub fn onDrive(path: &WString) -> bool {
    let is = |i: usize, set: &str| path.get(i).is_some_and(|&c| w(set).contains(&c));
    path.first().is_some_and(|&c| (c | 32) >= b'a' as u16 && (c | 32) <= b'z' as u16) && is(1, ":") && is(2, "\\/") && !is(3, "\\/")
}
fn twice(t: &WString) -> bool { t.windows(2).any(|x| x.iter().all(|&c| c == b'\\' as u16 || c == b'/' as u16)) }
fn iconName(n: &str) -> bool { n.len() > kIcon.len() && n.len() < 100 && n.ends_with(kIcon) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_') && !n.starts_with('.') }

/// What using a copy will do, before anything is changed
#[derive(Default)]
pub struct Plan {
    pub design: Option<Designs>, // not among the files: the settings window saves it itself
    pub files: Parts,
    pub opens: bool, // it has buttons that open something which this PC does not have on its bars yet
    pub whole: bool, // nothing had to be left out
}
pub fn copyPlan(p: &Package) -> Option<Plan> {
    let parts = partsIn(&p.text)?;
    let now = |name: &'static str| match keptRead(name) { Kept::Text(t) => t, _ => WString::new() };
    let cfg = Config::parse(&now("settings.txt"));
    let mut had: Vec<App> = cfg.pins.iter().flat_map(|m| m.apps.iter().cloned()).collect();
    for f in ["monitors.txt", "icons.txt"] { had.extend(choicesOf(&now(f)).into_iter().map(|r| r.app)); }
    let known = |a: &App| had.iter().any(|o| o.target == a.target && o.args == a.args && o.aumid == a.aumid && o.dir == a.dir);
    let good = |a: &App| known(a) || ((a.target.empty() || onDrive(&a.target)) && (a.dir.empty() || onDrive(&a.dir)) && !twice(&a.aumid));
    let mine = Designs::parse(&now("design.txt"));
    let mut opened: BTreeSet<WString> = BTreeSet::new();
    let opens = |d: &Design| (0..3).map(|i| d.txt(ownPart(i).open).clone()).filter(|t| !t.empty()).collect::<Vec<_>>();
    for d in std::iter::once(&mine.all).chain(mine.own.values()).chain(savedDesigns().iter().map(|n| &n.d)) { opened.extend(opens(d)); }

    let mut plan = Plan { whole: p.whole, ..Plan::default() };
    // Only pictures that are kept here, never the path of a file
    let clean = |d: &mut Design, plan: &mut Plan| {
        for f in pictureFields() { if !d.txt(f).empty() && !pictureIsHere(d.txt(f)) { d.txtMut(f).clear(); plan.whole = false; } }
        plan.opens |= opens(d).iter().any(|t| !opened.contains(t));
    };
    for (name, bytes) in &parts {
        let text = || wide(bytes);
        let put = |plan: &mut Plan, t: &WString| plan.files.push((name.clone(), narrow(t)));
        match name.as_str() {
            "design.txt" => {
                let t = p.named(&text());
                if !isDesign(&t) { return None; }
                let mut d = Designs::parse(&t);
                clean(&mut d.all, &mut plan);
                for o in d.own.values_mut() { clean(o, &mut plan); }
                plan.design = Some(d);
            }
            "settings.txt" => {
                let mut c = Config::parse(&text());
                for m in &mut c.pins { m.keepOnly(|a, pinned| { let ok = good(a); plan.whole &= ok; plan.opens |= ok && pinned && !known(a); ok }); }
                for m in &cfg.pins { if !c.pins.iter().any(|o| o.monitor == m.monitor) { c.pins.push(m.clone()); } } // a monitor the copy knows nothing about
                c.seen = cfg.seen;
                put(&mut plan, &c.text());
            }
            "rules.txt" => put(&mut plan, &rulesText(&rulesOf(&text()))),
            "monitors.txt" => {
                let mut rows = choicesOf(&text());
                rows.retain(|r| { let ok = good(&r.app); plan.whole &= ok; ok });
                put(&mut plan, &choicesText(&rows));
            }
            "icons.txt" => {
                let mut rows = choicesOf(&text());
                rows.retain_mut(|r| {
                    let v = r.value.text();
                    let ok = good(&r.app) && v.strip_prefix(kIconsIn).is_some_and(iconName) && parts.iter().any(|p| p.0 == v && isPicture(&p.1));
                    r.value = keptPath(&v);
                    plan.whole &= ok;
                    ok
                });
                put(&mut plan, &choicesText(&rows));
            }
            "language.txt" => put(&mut plan, &w(languageText(&text()))),
            n => {
                if let Some(n) = n.strip_prefix(kDesignsIn).and_then(|n| n.strip_suffix(kDesigns)) {
                    let mut d = Design::default();
                    if designFile(&w(n)) != w(n) || n.is_empty() || !readDesign(&p.named(&text()), &mut d) { plan.whole = false; continue; }
                    clean(&mut d, &mut plan);
                    put(&mut plan, &designText(&d));
                } else if n.strip_prefix(kIconsIn).is_some_and(iconName) && isPicture(bytes) { plan.files.push((name.clone(), bytes.clone())); }
            }
        }
    }
    Some(plan)
}

// ---- files as they were, for undo ----------------------------------------------------------
pub type Files = Vec<(String, Option<Vec<u8>>)>; // None: there was none
/// None: one of them cannot be read now
pub fn filesNow(names: impl Iterator<Item = String>) -> Option<Files> {
    names.map(|n| match readBytes(&keptPath(&n), true) { Ok(b) => Some((n, Some(b))), Err(No::Missing) => Some((n, None)), Err(_) => None }).collect()
}
pub fn filesPut(files: &Files) -> bool {
    let mut all = true;
    for (name, bytes) in files {
        let path = keptPath(name);
        all &= match (bytes, kFiles.iter().find(|f| **f == *name)) {
            (None, _) => unsafe { !fileIsThere(&path) || DeleteFileW(&path.h()).is_ok() },
            (Some(b), Some(f)) => keptWrite(f, &wide(b)),
            (Some(b), None) => { unsafe { let _ = CreateDirectoryW(&dirName(&path).h(), None); } writeBytes(&path, b, true) }
        };
    }
    all
}
