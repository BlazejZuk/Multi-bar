//! Quick tests of our files: `cargo test`. Whatever a person has set up comes back as it was from every one of them, also when another
//! program holds a file, when it is damaged, and by way of a copy of all settings. They keep to a settings folder of their own.
#![allow(non_snake_case)]
use rb::common::*;
use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

const FILES: [&str; 5] = ["settings.txt", "design.txt", "rules.txt", "monitors.txt", "icons.txt"];
struct Folder { path: PathBuf, _alone: MutexGuard<'static, ()> } // the program has global values, so one test at a time
impl Folder {
    fn file(&self, name: &str) -> PathBuf { self.path.join(name) }
    fn text(&self, name: &str) -> String { fs::read_to_string(self.file(name)).unwrap_or_default() }
    /// Opened as a virus scanner or a backup does it: nobody else can read it
    fn hold(&self, name: &str) -> fs::File { fs::OpenOptions::new().read(true).share_mode(0).open(self.file(name)).unwrap() }
}
/// An empty settings folder instead of that of the person who runs the tests
fn empty() -> Folder {
    static ALONE: Mutex<()> = Mutex::new(());
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    let alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
    let path = DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join("RustyBar file tests");
        std::env::set_var("RUSTYBAR_HOME", &dir);
        dir
    }).clone();
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(path.join("pictures")).unwrap();
    for f in FILES { keptRead(f); } // what was wrong with the files of the last test is forgotten
    Folder { path, _alone: alone }
}

// What people may type into an own text, and what means something in one of our files
const TEXTS: [&str; 14] = ["monitor: {cpu}", "Main monitor: {cpu}", "==== ", "==== design.txt", "rustybar design 1", "multi-bar design 1", "rustybar settings 2 5", "#part 3 rules.txt", "#picture 5 :x",
    "a=b=c", "CPU: ", "  {time}  ", "Zażółć gęślą jaźń \u{1F980}", ";|\"'\\%1{}"];
fn app(name: &str, target: &str) -> App { App { name: w(name), target: w(target), args: w("-a \"b c\""), aumid: w(""), dir: w("C:\\t") } }
fn sameText(a: &Designs, b: &Designs) { assert_eq!(a.text().to_string(), b.text().to_string()); }
fn picture(title: &str, colour: u32) -> WString { keepPicture(&w(title), 4, 4, &[Frame { px: vec![colour; 16], delay: 100 }]) }
fn sample(text: &str) -> Designs {
    let mut d = Designs::default();
    d.all.own1 = w(text);
    d.all.wheel = 1;
    d.all.nightDesign = w("Neon grid");
    let mut own = d.all.clone();
    own.own2 = w(text);
    own.height = 77;
    d.own.insert(w("\\\\?\\DISPLAY#A#1&0#{e6f07b5f}"), own.clone());
    d.own.insert(w("\\\\?\\DISPLAY#B#2&0#{e6f07b5f}"), own);
    d
}

#[test]
fn everyTextOfADesignComesBack() {
    let _f = empty();
    for t in TEXTS {
        let d = sample(t);
        let back = Designs::parse(&d.text());
        assert_eq!(back.own.len(), 2, "{:?}", t);
        assert_eq!((back.all.own1.to_string(), back.all.wheel, back.all.nightDesign.to_string()), (t.to_string(), 1, "Neon grid".to_string()));
        for (id, o) in &d.own { assert!(same(o, &back.own[id]), "{:?}", t); }
        assert!(d.save() && { let mut again = Designs::default(); again.load() && again.text() == d.text() }, "{:?}", t);
        let mut old = Design::default(); // the same in a file of MultiBar
        assert!(readDesign(&w(&d.text().to_string().replacen("rustybar design 1", "multi-bar design 1", 1)), &mut old), "{:?}", t);
        assert_eq!(old.own1.to_string(), t);
    }
}

#[test]
fn aLineEndInATextIsABlank() {
    let mut d = Design { own1: w("one\r\nheight=99"), ..Design::default() };
    let t = designText(&d);
    assert!(readDesign(&t, &mut d));
    assert_eq!((d.own1.to_string(), d.height), ("one  height=99".to_string(), Design::default().height));
}

#[test]
fn longListsOfAppsStayWhole() {
    let list = |n: usize| (0..n).map(|i| format!("program number {}.exe", i)).collect::<Vec<_>>().join("; ");
    let mut back = Design::default();
    let d = Design { hidden: w(&list(300)), ..Design::default() };
    assert!(d.hidden.size() > 1000 && readDesign(&designText(&d), &mut back));
    assert_eq!(back.hidden, d.hidden);
    assert!(readDesign(&designText(&Design { hidden: w(&list(3000)), ..Design::default() }), &mut back)); // nobody has that many, but then none is cut in the middle
    assert!(back.hidden.size() > 19000 && back.hidden.ends(".exe"));
}

#[test]
fn pinsRulesAndChoicesComeBack() {
    let _f = empty();
    let mut c = Config::new();
    c.seen = 134000000000000000;
    for m in ["one", "two"] { c.pins.push(Pins { monitor: w(m), apps: vec![app("Zażółć = \u{1F980}", "C:\\t\\left.exe"), App { aumid: w("Mail_abc!App"), ..App::default() }], placed: vec![Placed { app: app("Loose", "C:\\t\\loose.exe"), at: 1 }] }); }
    assert!(c.save());
    let mut back = Config::new();
    assert!(back.load() && !back.firstRun);
    assert_eq!((back.seen, back.pins.len(), back.pins[1].apps.len()), (c.seen, 2, 2));
    assert_eq!(back.text(), c.text());
    assert_eq!((back.pins[1].placed.len(), back.pins[1].placed[0].at), (1, 1));
    c.pins[0].apps[0].name = w("a\tb\r\nc"); // would be another column and another line
    assert_eq!(Config::parse(&c.text()).pins[0].apps[0].name, "a b  c");

    let r = Rules { bar: 1, start: 3, desktop: 2, other: 5, size: 2, insist: 1 };
    assert_eq!(rulesOf(&rulesText(&r)), r);
    assert_eq!(rulesOf(&w("bar=99\nstart=-5\nnonsense\n")), Rules { bar: 1, ..Rules::default() });

    let rows = [ChoiceRow { app: app("Left", "C:\\t\\left.exe"), value: w("main|place=2|strict=1") }, ChoiceRow { app: app("", "D:\\x.exe"), value: w("last") }];
    let back = choicesOf(&choicesText(&rows));
    assert_eq!(back.len(), 2);
    assert_eq!((back[0].value.to_string(), back[0].app.args.to_string(), back[1].app.target.to_string()), ("main|place=2|strict=1".into(), "-a \"b c\"".into(), "D:\\x.exe".into()));
}

#[test]
fn appsThatAreNotPinnedKeepTheirPlace() {
    let of = |n: &str| app(n, &format!("C:\\t\\{}.exe", n));
    let mut b = Pins::default();
    let is = |b: &Pins| b.row().iter().map(|(a, pinned)| if *pinned { a.name.to_string() } else { format!("({})", a.name) }).collect::<Vec<_>>().join(" ");
    b.setRow(vec![(of("x"), false), (of("a"), true), (of("y"), false), (of("z"), false), (of("b"), true)]);
    assert_eq!((is(&b), b.apps.len()), ("(x) a (y) (z) b".into(), 2));
    b.pin(&of("y"), usize::MAX);
    assert_eq!(is(&b), "(x) a y (z) b", "pinned where it stands");
    b.pin(&of("c"), usize::MAX);
    b.pin(&of("d"), 0);
    assert_eq!(is(&b), "(x) d a y (z) b c");
    b.pin(&of("z"), 0);
    assert_eq!(is(&b), "(x) z d a y b c", "dropped before the first pin");
    b.unpin(&of("a"));
    assert_eq!(is(&b), "(x) z d y b c");
    let mut c = Config::new();
    c.pins.push(b);
    assert_eq!(is(&Config::parse(&c.text()).pins[0]), "(x) z d y b c");
    for n in ["z", "d", "y", "b", "c"] { c.pins[0].unpin(&of(n)); }
    assert_eq!(is(&Config::parse(&c.text()).pins[0]), "(x)");
}

#[test]
fn filesOfOldVersionsAreRead() {
    let f = empty();
    // settings.txt before 0.8 had what is in design.txt now
    fs::write(f.file("settings.txt"), "labels=0\r\ngroup=1\r\nsearch=1\r\nseen=7\r\nmonitor=one\r\npin=Left\tC:\\t\\left.exe\t\t\tC:\\t\r\n").unwrap();
    assert!(g_cfg.get().load());
    let mut d = Designs::default();
    assert!(d.load());
    assert_eq!((d.all.labels, d.all.group, hasPart(&d.all, Kind::Search), g_cfg.get().pins[0].apps.len()), (0, 1, true, 1));
    *g_cfg.get() = Config::new();
    fs::write(f.file("design.txt"), "\u{FEFF}multi-bar design 1\nheight=60\nnightDesign=Multi-bar\nmonitor: one\nmulti-bar design 1\nheight=70\n").unwrap(); // saved in an editor
    assert!(d.load());
    assert_eq!((d.all.height, d.all.nightDesign.to_string(), d.own[&w("one")].height), (60, "RustyBar".to_string(), 70));
}

#[test]
fn showDesktopIsForItsOwnMonitorUnlessSomebodySaidNo() {
    let _f = empty();
    let of = |t: &str| { let d = Designs::parse(&w(t)); (d.all.desktopOne, d.own.get(&w("one")).map(|o| o.desktopOne)) };
    let (head, own) = ("rustybar design 1\n", "monitor: one\nrustybar design 1\nheight=70\n");
    assert_eq!(Designs::default().all.desktopOne, 1);
    assert_eq!(of(&format!("{}{}", head, own)), (1, Some(1)), "never touched: the new standard");
    assert_eq!(of(&format!("{}desktopOne=1\n{}", head, own)), (1, Some(0)), "before 0.19: on for all bars, and switched off for one");
    assert_eq!(of(&format!("{}desktopOne=1\n{}desktopOne=1\n", head, own)), (1, Some(1)));
    assert_eq!(of(&format!("{}{}desktopOne=1\n", head, own)), (1, Some(1)));
    assert_eq!(of(&format!("{}desktopOne=0\n{}", head, own)), (0, Some(1)));
    for (all, one) in [(0, 0), (0, 1), (1, 0), (1, 1)] { // what this version writes comes back
        let mut d = Designs::default();
        d.all.desktopOne = all;
        d.own.insert(w("one"), Design { desktopOne: one, height: 70, ..Design::default() });
        assert_eq!(of(&d.text().to_string()), (all, Some(one)));
    }
}

#[test]
fn nothingIsSavedOverAFileThatWasNotRead() {
    let f = empty();
    let mut c = Config::new();
    c.pins.push(Pins { monitor: w("one"), apps: vec![app("Left", "C:\\t\\left.exe")], ..Pins::default() });
    let d = sample("mine");
    let left = app("Left", "C:\\t\\left.exe");
    g_rules.set(Rules { bar: 1, ..Rules::default() });
    assert!(c.save() && d.save() && rulesSave() && setHome(&left, &w("main")));
    fs::write(f.file("icons.txt"), "Left\tC:\\t\\left.exe\t\t\tC:\\t\tC:\\t\\left.exe\r\n").unwrap();
    let before = FILES.map(|n| f.text(n));
    let held = FILES.map(|n| f.hold(n));
    let (mut c2, mut d2) = (Config::new(), Designs::default());
    assert!(!c2.load() && !c2.firstRun && !d2.load() && keptAnyBusy());
    g_rules.set(Rules { bar: 1, size: 2, ..Rules::default() });
    rulesLoad();
    appChoicesLoad();
    assert_eq!(g_rules.v().size, 2); // what was known stays
    assert!(!keptFree() && !setHome(&left, &w("last")));
    drop(held);
    // free again, but these still have the defaults: they may not be saved before they are read
    c2.pins.push(Pins { monitor: w("new"), ..Pins::default() });
    assert!(keptFree() && !c2.save() && !d2.save() && !rulesSave());
    assert_eq!(FILES.map(|n| f.text(n)), before);
    assert!(c2.load() && d2.load());
    rulesLoad();
    appChoicesLoad();
    assert!(!keptAnyBusy());
    assert_eq!((c2.text(), g_rules.v().bar, ruleOf(&left).monitor.to_string()), (c.text(), 1, "main".to_string()));
    sameText(&d, &d2);
    assert!(c2.save() && d2.save() && rulesSave() && setHome(&left, &w("last")));
}

#[test]
fn aShortHoldIsWaitedFor() {
    let f = empty();
    let d = sample("mine");
    assert!(d.save());
    let held = f.hold("design.txt");
    let t = std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(150)); drop(held); });
    let mut back = Designs::default();
    assert!(back.load());
    sameText(&d, &back);
    t.join().unwrap();
}

#[test]
fn aDamagedFileGivesWayToTheOneBefore() {
    let f = empty();
    let (first, second) = (sample("first"), sample("second"));
    assert!(first.save() && second.save());
    assert_eq!(f.text("design.txt.old"), first.text().to_string());
    for damaged in [vec![0u8; 500], b"something else".to_vec(), vec![]] {
        fs::write(f.file("design.txt"), &damaged).unwrap();
        let mut back = Designs::default();
        assert!(back.load() && keptAnyBroken());
        sameText(&first, &back);
        assert_eq!(fs::read(f.file("design.txt")).unwrap(), damaged); // reading changes nothing
        assert!(second.save() && !keptAnyBroken());
        if !damaged.is_empty() { assert_eq!(fs::read(f.file("design.txt.damaged")).unwrap(), damaged); }
        assert_eq!(f.text("design.txt.old"), first.text().to_string());
    }
    // no older one either: the defaults, and what is left of the file is kept
    fs::remove_file(f.file("design.txt.old")).unwrap();
    fs::write(f.file("design.txt"), "rubbish").unwrap();
    let mut back = Designs::default();
    assert!(back.load() && back.own.is_empty() && back.all.own1.empty());
    assert!(second.save());
    assert_eq!(f.text("design.txt.damaged"), "rubbish");
    // one that was deleted on purpose does not come back
    fs::remove_file(f.file("design.txt")).unwrap();
    assert_eq!(keptRead("design.txt"), Kept::Missing);
}

#[test]
fn aLargeFileIsReadAndATooLargeOneIsKept() {
    let f = empty();
    let d = sample("mine");
    let mut t = d.text().to_string();
    t.push_str(&"# a line that somebody wrote\r\n".repeat(80000)); // over 2 MB
    fs::write(f.file("design.txt"), &t).unwrap();
    let mut back = Designs::default();
    assert!(back.load());
    sameText(&d, &back);
    fs::write(f.file("design.txt"), vec![b'x'; 17 << 20]).unwrap();
    assert_eq!(keptRead("design.txt"), Kept::Damaged);
    assert!(d.save());
    assert_eq!(fs::metadata(f.file("design.txt.damaged")).unwrap().len(), 17 << 20);
}

// ---- copies of all settings ---------------------------------------------------------------
fn setUp(f: &Folder, text: &str) -> (Designs, WString) {
    let (red, blue) = (picture("Red", 0xFFFF0000), picture("Blue", 0xFF0000FF));
    let mut d = sample(text);
    d.all.image = red.clone();
    d.all.nightDesign = w("Mine");
    assert!(d.save());
    assert!(saveDesign(&w("Mine"), &Design { own3: w(text), image: blue.clone(), ..Design::default() }));
    let mut c = Config::new();
    c.seen = 5;
    c.pins.push(Pins { monitor: w("one"), apps: vec![app("Left", "C:\\t\\left.exe")], ..Pins::default() });
    assert!(c.save());
    g_rules.set(Rules { other: 5, ..Rules::default() });
    assert!(rulesSave() && setHome(&app("Left", "C:\\t\\left.exe"), &w("main|place=2")));
    fs::create_dir_all(f.file("icons")).unwrap();
    let icon = f.file("icons").join("0123abcd.mbpic");
    fs::copy(f.file("pictures").join(format!("{}.mbpic", &red.to_string()[1..])), &icon).unwrap();
    fs::write(f.file("icons.txt"), format!("Left\tC:\\t\\left.exe\t\t\tC:\\t\t{}\r\n", icon.display())).unwrap();
    fs::write(f.file("language.txt"), "pl").unwrap();
    (d, blue)
}
fn everything(f: &Folder) -> Vec<(String, Vec<u8>)> {
    let mut v = vec![];
    for dir in ["", "designs", "icons", "pictures"] {
        for e in fs::read_dir(f.path.join(dir)).into_iter().flatten().flatten() {
            let name = e.path().strip_prefix(&f.path).unwrap().display().to_string();
            if e.path().is_file() && !name.contains("log.txt") && !name.ends_with(".old") { v.push((name, fs::read(e.path()).unwrap())); }
        }
    }
    v.sort();
    v
}
fn useIt(plan: Plan) -> Files {
    let was = filesNow(plan.files.iter().map(|f| f.0.clone())).unwrap();
    assert!(filesPut(&plan.files.into_iter().map(|(n, b)| (n, Some(b))).collect()));
    if let Some(d) = plan.design { assert!(d.save()); }
    was
}
fn package(f: &Folder, text: &[u8]) -> Option<Package> {
    fs::write(f.file("a copy"), text).unwrap();
    let p = openPackage(&w(f.file("a copy").to_str().unwrap()));
    fs::remove_file(f.file("a copy")).unwrap();
    p
}

#[test]
fn aCopyBringsEverythingBack() {
    for t in TEXTS {
        let f = empty();
        setUp(&f, t);
        let before = everything(&f);
        let copy = copyMake().unwrap();
        assert!(copy.whole && copy.pictures.len() == 2, "{:?}", t);
        assert!(!String::from_utf8_lossy(&copy.text).contains(f.path.to_str().unwrap())); // that has the name of the person
        let file = std::env::temp_dir().join("RustyBar test.rustybarset");
        let path = w(file.to_str().unwrap());
        assert!(savePackage(&path, &copy.text, &copy.pictures));
        // another PC, with settings of its own
        for e in fs::read_dir(&f.path).unwrap().flatten() { if e.path().is_dir() { fs::remove_dir_all(e.path()).unwrap(); } else { let _ = fs::remove_file(e.path()); } }
        fs::create_dir_all(f.file("pictures")).unwrap();
        fs::write(f.file("settings.txt"), "seen=5\r\n").unwrap();
        fs::write(f.file("rules.txt"), "bar=1\r\n").unwrap();
        let other = everything(&f);
        let p = openPackage(&path).unwrap();
        assert!(p.whole);
        let plan = copyPlan(&p).unwrap();
        assert!(plan.whole && plan.opens, "{:?}", t); // it has a pin that is new here
        assert_eq!(everything(&f).iter().filter(|e| !e.0.starts_with("pictures")).collect::<Vec<_>>(), other.iter().collect::<Vec<_>>()); // nothing has changed yet
        let was = useIt(plan);
        let after = everything(&f);
        for (a, b) in before.iter().zip(&after) { assert!(a == b, "{:?}: {} {}", t, a.0, b.0); }
        assert_eq!(before.len(), after.len());
        // the same copy again asks nothing, because all of it is here
        assert!(!copyPlan(&openPackage(&path).unwrap()).unwrap().opens);
        // undo
        assert!(filesPut(&was));
        assert_eq!((f.text("rules.txt"), f.text("settings.txt"), f.file("designs").join("Mine.rustybar").exists(), f.file("icons.txt").exists()), ("bar=1\r\n".into(), "seen=5\r\n".into(), false, false));
        fs::remove_file(file).unwrap();
    }
}

#[test]
fn aCopySaysWhatItLeavesOut() {
    let f = empty();
    setUp(&f, "x");
    fs::write(f.file("icons.txt"), "Left\tC:\\t\\left.exe\t\t\tC:\\t\tC:\\t\\left.exe\r\n").unwrap();
    assert!(!copyMake().unwrap().whole);
    let _held = f.hold("monitors.txt");
    assert!(copyMake().is_none()); // better none than one that lacks something
}

#[test]
fn aCopyFromAStrangerOpensNothingByItself() {
    let f = empty();
    setUp(&f, "x");
    for bad in ["C:\\t\\outside.png", "\\\\server\\share\\x.png", "//server/share/x.png", ":..\\..\\x", ":not here"] {
        let design = format!("rustybar design 1\r\nimage={0}\r\nownPicture1={0}\r\nmonitor: one\r\nrustybar design 1\r\nstartImage={0}\r\n", bad);
        let icons = "Left\tC:\\t\\left.exe\t\t\t\ticons\\..\\x.mbpic\r\nLeft\tC:\\t\\left.exe\t\t\t\t\\\\server\\x.mbpic\r\n";
        let parts: Vec<(String, Vec<u8>)> = [("design.txt", design.as_str()), ("designs\\Theirs.rustybar", design.split("monitor").next().unwrap()), ("designs\\..\\rules.txt", "x"), ("designs\\..\\y.rustybar", "rustybar design 1"),
            ("..\\z.txt", "x"), ("log.txt", "x"), ("icons.txt", icons), ("icons\\..\\x.mbpic", "MBPIC"), ("language.txt", "xx")].map(|(n, t)| (n.to_string(), t.as_bytes().to_vec())).to_vec();
        let first = format!("rustybar settings 1\r\n==== design.txt\r\n{}\r\n==== rules.txt\r\nbar=1\r\n", design);
        for text in [joined(&parts), first.into_bytes()] {
            let plan = copyPlan(&package(&f, &text).unwrap()).unwrap();
            assert!(!plan.whole);
            let d = plan.design.unwrap();
            assert!(d.all.image.empty() && d.all.ownPicture1.empty() && d.own[&w("one")].startImage.empty(), "{}", bad);
            for (n, b) in &plan.files {
                assert!(["designs\\Theirs.rustybar", "icons.txt", "language.txt", "rules.txt"].contains(&n.as_str()), "{}", n);
                assert!(!String::from_utf8_lossy(b).contains("server") && !String::from_utf8_lossy(b).contains("outside"));
            }
        }
    }
    let pin = |t: &str| format!("monitor=one\r\npin=X\t{}\t\t\t\r\n", t);
    for (target, stays) in [("C:\\t\\new.exe", true), ("\\\\server\\x.exe", false), ("//server/x.exe", false), ("\\\\?\\UNC\\server\\x.exe", false), ("file://server/x.exe", false), ("::{208D2C60}\\\\server\\x", false), ("C:\\\\server\\x", false), ("shell:x", false)] {
        let plan = copyPlan(&package(&f, &joined(&[("settings.txt".into(), pin(target).into_bytes())])).unwrap()).unwrap();
        assert_eq!((String::from_utf8_lossy(&plan.files[0].1).contains("pin=X"), plan.opens, plan.whole), (stays, stays, stays), "{}", target);
    }
    let opens = joined(&[("design.txt".into(), b"rustybar design 1\r\nown1=Click\r\nownOpen1=C:\\t\\left.exe\r\n".to_vec())]);
    assert!(copyPlan(&package(&f, &opens).unwrap()).unwrap().opens);
}

#[test]
fn oldCopiesAreRead() {
    let f = empty();
    let long = "x".repeat(900); // more than the 64 KB that were read of a copy once
    for head in ["rustybar", "multi-bar"] {
        let mut t = format!("{0} settings 1\r\n==== design.txt\r\n{0} design 1\r\nown1===== \r\nown2=monitor: x\r\nheight=60\r\n", head);
        for i in 0..100 { t += &format!("monitor: m{}\r\n{} design 1\r\nown1={}\r\n", i, head, long); }
        t += "\r\n==== rules.txt\r\nbar=1\r\nother=3\r\n";
        assert!(t.len() > 65536);
        let plan = copyPlan(&package(&f, t.as_bytes()).unwrap()).unwrap();
        let d = plan.design.unwrap();
        assert_eq!((d.all.own1.to_string(), d.all.height, d.own.len(), d.own[&w("m99")].own1.size()), ("==== ".to_string(), 60, 100, 900));
        assert_eq!(plan.files, vec![("rules.txt".to_string(), b"bar=1\r\nother=3\r\n".to_vec())]); // pins and the rest stay as they are
        assert!(plan.whole && !plan.opens);
    }
}

#[test]
fn brokenCopiesAreRefusedOrHarmless() {
    let f = empty();
    let (_, blue) = setUp(&f, "x");
    let copy = copyMake().unwrap();
    let path = w(f.file("all").to_str().unwrap());
    assert!(savePackage(&path, &copy.text, &copy.pictures));
    let all = fs::read(f.file("all")).unwrap();
    fs::remove_file(f.file("all")).unwrap();
    for n in [0, 5, 25, copy.text.len() / 2, copy.text.len() - 1] { assert!(package(&f, &all[..n]).is_none_or(|p| copyPlan(&p).is_none()), "{}", n); }
    deletePicture(&blue);
    let p = package(&f, &all[..all.len() - 5]).unwrap(); // only its last picture is cut
    assert!(!p.whole && copyPlan(&p).is_some_and(|p| !p.whole && p.design.is_some()));
    assert!(partsIn(b"rustybar settings 2 99999999999999999999\r\n#part 18446744073709551615 a\r\nxx\r\n").is_none());
    let mut dice = 1u32;
    let mut roll = || { dice = dice.wrapping_mul(214013).wrapping_add(2531011); (dice >> 16) as usize };
    for _ in 0..400 {
        let mut bad = all.clone();
        for _ in 0..3 { let n = (roll() << 8 | roll()) % bad.len(); bad[n] = roll() as u8; }
        if let Some(p) = package(&f, &bad) { copyPlan(&p); }
    }
}
