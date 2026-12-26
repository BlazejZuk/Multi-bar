//! Port of src/settings.cpp
// The sections of the window beside the designer: Home, Monitors, Apps, Behaviour and General.
use crate::ui_h::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Shell::ShellExecuteW;

// The colours of the window, as they are now
fn lk() -> Look { g_look.v() }

// Loading icons can take longer than all the rest, so the page appears first and they come in after it, a few per picture.
fn iconOf(a: &App, r: &RECT) -> BitmapPtr {
    static had: G<BTreeSet<WString>> = G::new(BTreeSet::new());
    static last: G<f64> = G::new(-100.0);
    static spent: G<f64> = G::new(0.0);
    let key = &a.target + "|" + &a.aumid;
    if had.get().contains(&key) { return appIcon(a, 96); }
    if g_now.v() != last.v() { spent.set(if g_now.v() - last.v() > 0.5 { 1.0 } else { 0.0 }); last.set(g_now.v()); }
    if spent.v() > 0.008 { stir(r); return None; }
    let from = seconds();
    let i = appIcon(a, 96);
    spent.set(spent.v() + (seconds() - from));
    had.get().insert(key);
    i
}
fn run(what: &WString) {
    let what = what.clone();
    g_later.set(Some(Box::new(move || unsafe { ShellExecuteW(None, PCWSTR::null(), &what.h(), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL); })));
}
fn startBars() {
    run(&exePath());
}
fn barsRun() -> bool { // asked twice a second at most, since looking for a window is not free
    static asked: G<f64> = G::new(-10.0);
    static on: G<bool> = G::new(false);
    if g_now.v() - asked.v() > 0.5 { asked.set(g_now.v()); on.set(!barsWindow().0.is_null()); }
    on.v()
}

// The monitors as they stand on the desk, each with its bar. Returns the height; a click picks one.
fn deskPicture(r: &RECT, y: i32, high: i32) -> i32 {
    if g_monitors.get().is_empty() { return 0; }
    let monitors = g_monitors.get().clone();
    let mut all = monitors[0].rc;
    for m in &monitors { all = union(&all, &m.rc); }
    let k = min((r.right - r.left - px(40)) as f64 / (all.right - all.left) as f64, (high - px(48)) as f64 / (all.bottom - all.top) as f64);
    let wide = ((all.right - all.left) as f64 * k) as i32;
    let left = (r.left + r.right - wide) / 2;
    box_(&rect(r.left, y, r.right - r.left, high), 10.0, lk().card);
    let mut stacked = false; // then the names go into the pictures
    for m in &monitors { for o in &monitors { stacked |= o.rc.top >= m.rc.bottom; } }
    let _all = together();
    label("Monitor", "");
    for m in &monitors {
        let q = rc(left + ((m.rc.left - all.left) as f64 * k) as i32 + px(3), y + px(14) + ((m.rc.top - all.top) as f64 * k) as i32 + px(3),
                   left + ((m.rc.right - all.left) as f64 * k) as i32 - px(3), y + px(14) + ((m.rc.bottom - all.top) as f64 * k) as i32 - px(3));
        let d = g_saved.get().of(&m.id).clone(); // what the bars have, not what somebody tries out in the designer
        let on = g_section.v() == Section::Monitors && *g_target.get() == m.id;
        if d.none != 0 { box_(&q, 0.0, lk().field); say("No bar", &q, lk().dim, 1, 12.0, false, false); }
        else { drawCard(&d, &q); }
        outline(&q, 0.0, if on { lk().accent } else if inside(&q) { lk().dim } else { lk().line }, if on { 3.0 } else { 1.0 });
        let name = if g_edit.get().own.contains_key(&m.id) { tr1("%1, own design", &m.label) } else { m.label.clone() };
        if stacked {
            let nw = min(widthOf(&name, 12.0, on) + px(16), q.right - q.left - px(8));
            let (mid, at) = ((q.left + q.right) / 2, (q.top + q.bottom) / 2);
            box_(&rc(mid - nw / 2, at - px(11), mid + nw / 2, at + px(11)), 11.0, Color::argb(190, 20, 22, 28));
            say(&name, &rc(mid - nw / 2 + px(6), at - px(11), mid + nw / 2 - px(6), at + px(11)), Color::rgb(255, 255, 255), 1, 12.0, on, false);
        } else { say(&name, &rc(q.left, q.bottom + px(4), q.right, q.bottom + px(26)), if on { lk().text } else { lk().dim }, 1, 12.0, on, false); }
        stop(&q, Role::Tile, if d.none != 0 { &name + ", " + tr("No bar") } else { name }, "", on);
        if clicked(&q) { if g_section.v() != Section::Monitors { openSection(Section::Monitors); } if !alone() { pickMonitor(&m.id); } }
    }
    high + px(8)
}

fn looksRows(r: &RECT, y: i32, from: i32, rows: i32) -> i32 { // designs to click on, for the monitor that is chosen
    let ready = readyDesigns();
    let gap = px(8);
    let wide = r.right - r.left;
    let cols = if wide > px(840) { 4 } else { 3 };
    let w = (wide - gap * (cols - 1)) / cols;
    let _all = together();
    for i in 0..cols * rows {
        let k = &ready[(from + i) as usize % ready.len()];
        let q = rect(r.left + i % cols * (w + gap), y + i / cols * (px(96) + gap), w, px(96));
        if away(&q) { continue; }
        let has = g_saved.get().of(&g_target.get()).clone(); // of("") is the shared one. Looked up each time, since useNow below can replace all of them
        let on = same(&dressed(&k.d, &has), &has);
        box_(&q, 8.0, if inside(&q) { lk().cardHot } else { lk().card });
        drawCard(&k.d, &rect(q.left + px(4), q.top + px(4), w - px(8), px(62)));
        outline(&q, 8.0, if on { lk().accent } else if inside(&q) { lk().dim } else { lk().line }, if on { 2.0 } else { 1.0 });
        say(&k.name, &rc(q.left + px(12), q.top + px(68), q.right - px(8), q.bottom - px(3)), lk().text, 0, 12.0, true, false);
        label(&k.about, "");
        stop(&q, Role::Tile, &k.name, "", on);
        if !clicked(&q) { continue; }
        let now = dressed(&k.d, &g_d.get());
        useNow(&now);
        let mut told = tr1("Your bars use \u{201C}%1\u{201D}. Ctrl + Z takes it back.", tr(&k.name));
        for m in g_monitors.get().iter() { if m.id == *g_target.get() { told = tr2("%1: \u{201C}%2\u{201D}. Ctrl + Z takes it back.", &m.label, tr(&k.name)); } }
        note(told);
    }
    rows * (px(96) + gap)
}
fn ownDesigns() -> Lent<'static, Vec<NamedDesign>> { g_own.get() } // the list of the designer, so that all pages have the same

fn startsToggle(c: &RECT) {
    if g_starts.v() < 0 { g_starts.set(startsWithWindows() as i32); }
    if toggle(c, g_starts.v() != 0) { setStartsWithWindows(g_starts.v() == 0); g_starts.set(-1); g_again.set(true); }
}

pub fn homePage(r: &RECT, y: i32) -> i32 {
    let mut y = y;
    let (top, gap, wide) = (y, px(8), r.right - r.left);
    let on = barsRun();
    say(APP_TITLE, &rect(r.left + px(2), y, px(300), px(34)), lk().text, 0, 22.0, true, false);
    let state = if !on { w("The bars are not running.") } else if g_monitors.get().len() == 1 { w("Your bar is running.") } else { tr1("Running on %1 monitors.", ws!("{}", g_monitors.get().len())) };
    words(&rect(r.left, y, wide, px(54)), APP_TITLE, &state);
    say(&state, &rect(r.left + px(2), y + px(32), wide, px(22)), lk().dim, 0, 13.0, false, false);
    if !on && button("Start the bars", &rect(r.right - px(140), y + px(8), px(140), px(34)), true, true) { startBars(); }
    y += px(64);
    y += deskPicture(r, y, px(230));

    // Until somebody has made the bar their own, or closes it
    static seen: L<WString> = L::new(|| dataDir() + "\\welcome.txt");
    static welcome: L<bool> = L::new(|| readText(&*seen.get()).empty() && same(&g_edit.get().all, &Design::default()));
    if *welcome.get() {
        let q = rect(r.left, y, wide, px(132));
        box_(&q, 10.0, lk().card);
        outline(&q, 10.0, lk().accent, 1.0);
        say("First steps", &rc(q.left + px(16), q.top + px(8), q.right, q.top + px(34)), lk().text, 0, 14.0, true, false);
        let x = rc(q.right - px(36), q.top + px(8), q.right - px(10), q.top + px(34));
        if inside(&x) { box_(&x, 5.0, lk().cardHot); }
        say("\u{D7}", &x, lk().dim, 1, 15.0, false, false);
        let steps = [("1  Choose a design", "Many to start from, and most of them move", Some("Designs")), ("2  Add a picture of yours", "Or draw on the bar, or use an animation", Some("Own pictures")),
                     ("3  Say where apps open", "For all apps, or one by one", None)];
        let sw = (wide - px(32) - 2 * gap) / 3;
        for (i, &(what, about, go)) in steps.iter().enumerate() {
            let s = rect(q.left + px(16) + i as i32 * (sw + gap), q.top + px(42), sw, px(74));
            box_(&s, 8.0, if inside(&s) { lk().cardHot } else { lk().field });
            say(what, &rc(s.left + px(12), s.top + px(12), s.right - px(8), s.top + px(38)), lk().text, 0, 13.0, true, false);
            say(about, &rc(s.left + px(12), s.top + px(38), s.right - px(8), s.top + px(60)), lk().dim, 0, 11.0, false, false);
            label(what, about);
            if clicked(&s) { if let Some(go) = go { openDesignerPage(go); } else { openSection(Section::Apps); } }
        }
        label("First steps", "");
        called("Close");
        if clicked(&x) { welcome.set(false); writeText(&*seen.get(), "seen"); g_again.set(true); }
        y += px(132) + gap;
    }

    let ways = [
        ("Change the look", "Designs, colours, pictures, movement", Section::Designer), ("Where apps open", "Rules for all apps and for single ones", Section::Apps),
        ("Clicks and previews", "What the mouse does on the bar", Section::Behaviour), ("Each monitor", "A design of its own, place, size, hiding", Section::Monitors)];
    let cols = if wide > px(840) { 4 } else { 2 };
    let (each, h) = ((wide - gap * (cols - 1)) / cols, px(62));
    let mut n = 0;
    let all = together();
    for (name, about, s) in ways {
        let q = rect(r.left + n % cols * (each + gap), y + n / cols * (h + gap), each, h);
        box_(&q, 8.0, if inside(&q) { lk().cardHot } else { lk().card });
        outline(&q, 8.0, if inside(&q) { lk().accent } else { lk().line }, 1.0);
        say(name, &rc(q.left + px(14), q.top + px(9), q.right - px(8), q.top + px(32)), lk().text, 0, 14.0, true, false);
        say(about, &rc(q.left + px(14), q.top + px(32), q.right - px(8), q.top + px(53)), lk().dim, 0, 11.0, false, false);
        label(name, about);
        if clicked(&q) { openSection(s); }
        n += 1;
    }
    label("", "");
    drop(all);
    y += (n + cols - 1) / cols * (h + gap);

    // A few looks to try, others every day
    y += heading(r, y, "Try another look", "");
    if button("All designs", &rect(r.right - px(120), y - px(34), px(120), px(30)), false, true) { openDesignerPage("Designs"); }
    let now = unsafe { GetLocalTime() };
    y += looksRows(r, y, now.wDay as i32 * 4, 1);

    y += heading(r, y, "Changed most often", if g_target.get().empty() { "" } else { "These count for one monitor now. Choose \u{201C}All monitors\u{201D} at the top to change every bar." });
    let (half, rowH) = (if wide > px(760) { (wide - gap) / 2 } else { wide }, px(46));
    let a = rect(r.left, y, half, rowH);
    let b = if half == wide { rect(r.left, y + rowH + gap, half, rowH) } else { rect(r.left + half + gap, y, half, rowH) };
    helps("row:centred");
    let mut c = card(&a, "Start and apps in the middle", "", None);
    c.left = a.left;
    if toggle(&c, appsCentred(&g_d.get())) { centreApps(&mut g_d.get()); }
    helps("row:starts");
    c = card(&b, "Start with Windows", "", None);
    c.left = b.left;
    startsToggle(&c);
    y = b.bottom + gap;
    y += fieldList(r, y, &fieldsOfNums(&[num!(labels), num!(group), num!(autoHide), num!(desktopOne), num!(allMonitors), num!(preview), num!(motion)]), 0);
    y - top
}

pub fn monitorsPage(r: &RECT, y: i32) -> i32 {
    let mut y = y;
    let top = y;
    y += deskPicture(r, y, px(250));
    let mut who = w("All monitors");
    for m in g_monitors.get().iter() { if m.id == *g_target.get() { who = m.label.clone(); } }
    let own = !g_target.get().empty() && g_edit.get().own.contains_key(&g_target.get());
    y += heading(r, y, who, if alone() { "Only one monitor is connected. What you chose for others is kept until they are back." } else if g_target.get().empty() { "What you choose here counts for every monitor. Click one above to give it a design and settings of its own." }
                            else if own { "It has a design of its own. \u{201C}Use the shared one again\u{201D} at the top takes that back." } else { "It follows \u{201C}All monitors\u{201D} until you change something here." });
    let every = "Use it on every monitor";
    if own && !alone() && button(every, &rect(r.right - widthOf(every, 13.0, false) - px(26), y - px(50), widthOf(every, 13.0, false) + px(26), px(32)), false, true) {
        let mut n = g_edit.get().clone();
        n.all = g_d.get().clone();
        keepWhole(&mut n.all, &g_edit.get().all);
        n.all.hidden = g_d.get().hidden.clone();
        n.all.none = 0;
        n.own.clear();
        g_target.get().clear();
        replaceDesigns(&n);
        note("Every bar uses these settings now. Ctrl + Z takes it back.");
        return y - top;
    }
    // Its design, by picture or by name
    static from: G<i32> = G::new(0);
    y += heading(r, y, if g_target.get().empty() { "Design of all bars" } else { "Design of this monitor" }, "");
    let (more, all) = ("Show others", "Open the designer");
    let (aw, mw) = (widthOf(all, 13.0, false) + px(26), widthOf(more, 13.0, false) + px(26));
    if button(all, &rect(r.right - aw, y - px(34), aw, px(30)), false, true) { openDesignerPage("Designs"); }
    if button(more, &rect(r.right - aw - px(8) - mw, y - px(34), mw, px(30)), false, true) { from.set(from.v() + if r.right - r.left > px(840) { 4 } else { 3 }); g_again.set(true); }
    y += looksRows(r, y, from.v(), 1);
    let mut names = vec![w(if g_target.get().empty() { "Choose by name" } else if own { "The same as all monitors" } else { "The same as all monitors (now)" })];
    let mut looks = vec![Design::default()];
    let mut at = 0;
    for (v, mine) in [(readyDesigns(), false), (&ownDesigns()[..], true)] {
        for k in v {
            looks.push(if mine { k.d.clone() } else { dressed(&k.d, &g_d.get()) }); // one's own designs are complete
            names.push(k.name.clone());
            if at == 0 && (own || g_target.get().empty()) && same(&looks[looks.len() - 1], g_saved.get().of(&g_target.get())) { at = names.len() as i32 - 1; }
        }
    }
    if own && at == 0 { at = names.len() as i32; names.push(w("One you made for it")); }
    chooser(&card(&rect(r.left, y, r.right - r.left, px(46)), "By name", "", None), &names, at, Box::new(move |i| {
        if i != 0 && i < looks.len() as i32 { useNow(&looks[i as usize]); }
        else if i == 0 && !g_target.get().empty() { g_edit.get().own.remove(&g_target.get()); g_d.set(g_edit.get().all.clone()); }
    }));
    y += px(54);

    y += heading(r, y, "Size and place", "");
    y += fieldList(r, y, &fieldsOf("Size and place"), 0);
    y += heading(r, y, "Its windows", "");
    y += fieldList(r, y, &fieldsOfNums(&[num!(allMonitors), num!(comeback), num!(bring)]), 0);
    y - top
}

// ---- apps ------------------------------------------------------------------------------------------
static g_known: G<Vec<App>> = G::new(Vec::new()); // pinned, open, with a choice of their own, or added here
fn addKnown(a: &App) {
    let exe = lower(baseName(&a.target));
    if exe == "rustybar.exe" || exe == kOldExe || (a.name.empty() && exe.empty()) { return; }
    for k in g_known.get().iter() { if sameApp(k, a) || sameApp(a, k) { return; } }
    let mut k = a.clone();
    if lower(&a.name) + ".exe" == exe { k.name = appName(a); }
    if a.name.empty() { k.name = exe.substrn(0, exe.rfindc('.')); }
    g_known.get().push(k);
}
fn findApps(r: &RECT) {
    static asked: G<f64> = G::new(-100.0);
    if asked.v() < 0.0 && asked.v() > -200.0 { asked.set(-200.0); stir(r); return; } // the first picture of the page does not wait for this
    if g_now.v() - asked.v() < 4.0 { return; }
    asked.set(g_now.v());
    if g_known.get().is_empty() {
        let pinned: Vec<App> = g_cfg.get().pins.iter().flat_map(|m| m.apps.iter().cloned()).collect();
        for p in &pinned { addKnown(p); }
        for p in &appsWithChoices() { addKnown(p); }
    }
    refreshWindows();
    let open: Vec<App> = g_windows.all().iter().map(|w| w.app.clone()).collect();
    for a in &open { addKnown(a); }
}
fn addButton(r: &RECT) {
    if !button("Add an app\u{2026}", r, false, true) { return; }
    g_later.set(Some(Box::new(|| {
        let mut p = WString::new();
        if !pickFile(g_wnd.v(), false, "Programs and shortcuts\0*.exe;*.lnk\0All files\0*.*\0", "", &mut p) { return; }
        let mut a = App::default();
        if lower(&p).size() > 4 && lower(&p).substr(p.size() - 4) == ".lnk" { a = resolveShortcut(&p); }
        else { a.target = p.clone(); a.dir = dirName(&p); a.name = baseName(&p).substrn(0, baseName(&p).rfindc('.')); }
        let before = g_known.get().len();
        addKnown(&a);
        note(if before == g_known.get().len() { "That app is in the list already." } else { "Added at the end of the list." });
    })));
}
pub fn iconsPage(r: &RECT, y: i32) -> i32 {
    let mut y = y;
    let (top, gap) = (y, px(8));
    findApps(r);
    y += fieldsPage(r, y, 0) + px(6);
    y += heading(r, y, "Icons of your apps", "Any picture or program icon instead of the app's own.");
    addButton(&rect(r.right - px(130), y - px(48), px(130), px(32)));
    let cols = max(1, (r.right - r.left + gap) / px(250));
    let (each, h) = ((r.right - r.left - gap * (cols - 1)) / cols, px(46));
    let mut n = 0;
    for at in 0..g_known.get().len() {
        let q = rect(r.left + n % cols * (each + gap), y + n / cols * (h + gap), each, h);
        n += 1;
        if away(&q) { continue; }
        let a = g_known.get()[at].clone();
        let own = hasOwnIcon(&a);
        let back = rc(q.right - px(38), q.top + px(9), q.right - px(10), q.bottom - px(9));
        box_(&q, 8.0, if inside(&q) { lk().cardHot } else { lk().card });
        if own { box_(&rect(q.left + px(5), q.top + h / 2 - px(3), px(6), px(6)), 3.0, lk().accent); }
        if let Some(i) = if drawn(&q) { iconOf(&a, &q) } else { None } { if let Some(g) = gg() { g.DrawImage(&i, q.left + px(15), q.top + px(9), px(28), px(28)); } }
        sayAsIs(&a.name, &rc(q.left + px(53), q.top, if own { back.left - px(4) } else { q.right - px(10) }, q.bottom), lk().text, 0, 13.0, false, false);
        label("Icons of your apps", "");
        stop(&q, Role::Button, tr1("%1: choose another icon", &a.name), "", false);
        if own { called(tr1("%1: its own icon again", &a.name)); }
        if own && button("\u{D7}", &back, false, true) { plainIcon(&a); iconsChanged(); }
        else if clicked(&q) && !(own && inside(&back)) {
            g_later.set(Some(Box::new(move || {
                let mut p = WString::new();
                if !pickFile(g_wnd.v(), false, kIcons, "", &mut p) { return; }
                note("Reading the picture\u{2026}");
                setOwnIcon(&a, &p, Box::new(|good| {
                    if good { note("Here it is."); iconsChanged(); } else { note("There is no picture in that file that RustyBar can use."); }
                    redraw();
                }));
            })));
        }
    }
    y + (n + cols - 1) / cols * (h + gap) - top
}
fn ruleRow(f: &RuleField, q: &RECT) {
    if alone() { resting(q, || ruleRowNow(f, q)); } else { ruleRowNow(f, q); }
}
fn ruleRowNow(f: &RuleField, q: &RECT) {
    helps(crate::explain::ruleKey(f));
    let c = card(q, f.label, f.about, None);
    let num = f.num;
    chooser(&c, &split(f.choices), g_rules.get().num(num), Box::new(move |i| {
        *g_rules.get().numMut(num) = i;
        if rulesSave() { tellBars(); } else { rulesLoad(); notSaved("The rules could not be saved."); }
    }));
}
pub fn rulesFound(r: &RECT, y: i32) -> i32 {
    let mut y = y;
    let top = y;
    for f in ruleFields() {
        if finds(w(f.label) + " " + f.about + " " + f.choices + " " + tr(f.label) + " " + tr(f.about) + " " + tr(f.choices) + " monitor apps open rule") { ruleRow(f, &rect(r.left, y, r.right - r.left, px(54))); y += px(62); }
    }
    y - top
}
// The list of programs without a button is a text in the design, "one.exe; two.exe"
fn isHidden(exe: &WString) -> bool { (w("; ") + lower(&g_d.get().hidden) + ";").find(w("; ") + exe + ";", 0) != NPOS }
fn hide(exe: &WString, on: bool) {
    let hidden = &mut g_d.get().hidden;
    let mut all = w("; ") + &*hidden + ";";
    let at = lower(&all).find(w("; ") + exe + ";", 0);
    if on && at == NPOS { let more = w(if hidden.empty() { "" } else { "; " }) + exe; *hidden += more; }
    if !on && at != NPOS {
        all.erase(at, exe.size() + 2);
        *hidden = if all.size() > 3 { all.substrn(2, all.size() - 3) } else { WString::new() };
    }
}
fn setAppLooks(v: Vec<(WString, WString)>) {
    let mut t = WString::new();
    for a in &v { let more = w(if t.empty() { "" } else { ";" }) + &a.0 + "=" + &a.1; t += more; }
    let was = g_d.get().clone();
    g_d.set(g_edit.get().all.clone()); // these count for the whole PC
    g_d.get().appDesigns = t;
    if g_target.get().empty() { return; }
    g_edit.get().all = g_d.get().clone();
    g_d.set(was);
}
// A look for a bar while a certain app is in use on its monitor
fn appLookRows(r: &RECT, y: i32) -> i32 {
    let mut y = y;
    let top = y;
    y += heading(r, y, "A design for single apps", "The bar of a monitor looks like this while that app is in use there. Its height and place stay.");
    let mut names: Vec<WString> = Vec::new();
    for v in [readyDesigns(), &ownDesigns()[..]] { for d in v { if d.name.findc(';', 0) == NPOS { names.push(d.name.clone()); } } }
    let have = if g_target.get().empty() { appLooks(&g_d.get().appDesigns) } else { appLooks(&g_edit.get().all.appDesigns) };
    let title = |exe: &WString| -> WString { for k in g_known.get().iter() { if lower(baseName(&k.target)) == *exe { return k.name.clone(); } } exe.clone() };
    for i in 0..have.len() {
        let q = rect(r.left, y, r.right - r.left, px(46));
        let x = rc(q.right - px(38), q.top + px(9), q.right - px(10), q.bottom - px(9));
        y += px(54);
        let mut all = names.clone();
        let at = all.iter().position(|n| *n == have[i].1).unwrap_or(all.len());
        if at == all.len() { all.push(tr1("%1 (deleted)", &have[i].1)); }
        let mut c = card(&q, title(&have[i].0), "", None);
        c.right = x.left - px(8);
        let (h, ns) = (have.clone(), names.clone());
        chooser(&c, &all, at as i32, Box::new(move |n| { let mut v = h.clone(); if n < ns.len() as i32 { v[i].1 = ns[n as usize].clone(); setAppLooks(v); } }));
        called(tr1("%1: remove", title(&have[i].0)));
        if button("\u{D7}", &x, false, true) { let mut v = have.clone(); v.remove(i); setAppLooks(v); break; }
    }
    let (mut apps, mut exes) = (vec![w("Choose an app\u{2026}")], vec![WString::new()]);
    for k in g_known.get().iter() {
        let exe = lower(baseName(&k.target));
        let mut had = exe.empty() || exe == "applicationframehost.exe" || exes.contains(&exe);
        for h in &have { had |= h.0 == exe; }
        if !had { apps.push(k.name.clone()); exes.push(exe); }
    }
    if have.len() < 12 && !names.is_empty() {
        let c = card(&rect(r.left, y, r.right - r.left, px(46)), if have.is_empty() { "Add one" } else { "Add another" }, "", None);
        chooser(&c, &apps, 0, Box::new(move |i| { if i <= 0 { return; } let mut v = have.clone(); v.push((exes[i as usize].clone(), names[min(4, names.len() - 1)].clone())); setAppLooks(v); }));
    }
    y += px(54);
    y - top
}

fn setAppRule(a: &App, n: &AppRule) { if !setRule(a, n) { notSaved("The rules could not be saved."); } iconsChanged(); }
pub fn appsPage(r: &RECT, y: i32) -> i32 {
    let mut y = y;
    let (top, gap, h) = (y, px(8), px(54));
    findApps(r);
    y += heading(r, y, "Where apps open", if alone() { "These rules rest while only one monitor is connected. They stay as you set them." } else { "For every app that has no rule of its own below." });
    for f in ruleFields() { ruleRow(f, &rect(r.left, y, r.right - r.left, h)); y += h + gap; }
    y += px(6);

    y += heading(r, y, "Rules for single apps", "Your pinned and open apps. A rule counts however the app is started, except by a click on another monitor's bar.");
    addButton(&rect(r.right - px(130), y - px(50), px(130), px(32)));
    let (mut names, mut ids) = (vec![w("No rule"), w("Main monitor"), w("Where the mouse is"), w("Where it was last")], vec![w(""), w("main"), w("mouse"), w("last")]);
    for m in g_monitors.get().iter() { names.push(m.label.clone()); ids.push(m.id.clone()); }
    let places = split(appPlaces());
    for one in 0..g_known.get().len() {
        let q = rect(r.left, y, r.right - r.left, h);
        y += h + px(6);
        if away(&q) { continue; }
        let a = g_known.get()[one].clone();
        let now = ruleOf(&a);
        let mut at = 0;
        for (i, id) in ids.iter().enumerate() { if *id == now.monitor { at = i as i32; } }
        let mut all = names.clone();
        if at == 0 && !now.monitor.empty() { at = all.len() as i32; all.push(w("A monitor that is off now")); }
        box_(&q, 8.0, if inside(&q) { lk().cardHot } else { lk().card });
        if at != 0 || now.place != 0 { box_(&rect(q.left + px(5), q.top + h / 2 - px(3), px(6), px(6)), 3.0, lk().accent); }
        if let Some(i) = if drawn(&q) { iconOf(&a, &q) } else { None } { if let Some(g) = gg() { g.DrawImage(&i, q.left + px(15), q.top + px(13), px(28), px(28)); } }
        let v = rc(q.right - px(142), q.top, q.right - px(12), q.bottom);
        let s = rc(v.left - px(196), q.top, v.left - px(16), q.bottom);
        let p = rc(s.left - px(168), q.top + px(12), s.left - px(12), q.bottom - px(12));
        let m = rc(p.left - px(208), p.top, p.left - px(8), p.bottom);
        sayAsIs(&a.name, &rc(q.left + px(53), q.top, m.left - px(8), q.bottom), lk().text, 0, 13.0, false, false);
        label(&a.name, "");
        called(tr1("%1: monitor", &a.name));
        let (app, was, to) = (a.clone(), now.clone(), ids.clone());
        let pick: Box<dyn Fn(i32)> = Box::new(move |i| { let mut n = was.clone(); if i < to.len() as i32 { n.monitor = to[i as usize].clone(); setAppRule(&app, &n); } });
        if alone() { resting(&m, || chooser(&m, &all, at, pick)); } else { chooser(&m, &all, at, pick); }
        let (app, was) = (a.clone(), now.clone());
        called(tr1("%1: size", &a.name));
        chooser(&p, &places, now.place, Box::new(move |i| { let mut n = was.clone(); n.place = i; setAppRule(&app, &n); }));
        let exe = lower(baseName(&a.target));
        if !exe.empty() {
            say("On the bars", &v, lk().dim, 0, 12.0, false, false);
            called(tr1("%1: on the bars", &a.name));
            if toggle(&v, !isHidden(&exe)) { hide(&exe, !isHidden(&exe)); }
        }
        if at == 0 { continue; }
        let also = || { say("Also from other bars", &s, lk().dim, 0, 12.0, false, false); called(tr1("%1: also from other bars", &a.name)); toggle(&s, now.strict) };
        if alone() { resting(&rc(s.left - px(6), p.top, s.right + px(2), p.bottom), || { also(); }); }
        else if also() { let mut n = now.clone(); n.strict = !n.strict; setAppRule(&a, &n); }
    }
    y += px(6);
    y += appLookRows(r, y);
    y - top
}

fn nightRows(r: &RECT, y: i32) -> i32 {
    let mut y = y;
    let top = y;
    y += heading(r, y, "A look that changes by itself", "The place of the bar, what clicks do and your own parts stay as they are.");
    let mut names = vec![w("Off")];
    for d in readyDesigns() { names.push(d.name.clone()); }
    for d in ownDesigns().iter() { names.push(d.name.clone()); }
    let mut at = 0;
    for i in 1..names.len() { if names[i] == g_d.get().nightDesign { at = i as i32; } }
    if at == 0 && !g_d.get().nightDesign.empty() { at = names.len() as i32; names.push(tr1("%1 (deleted)", &g_d.get().nightDesign)); }
    // Two fields, asked the way people think of it: when, and then from which
    let d = g_d.copy();
    let gap = px(8);
    helps("row:daily");
    let c = card(&rect(r.left, y, r.right - r.left, px(46)), "Another design", "", None);
    chooser(&c, &split("Never|Every day|A random one each time the PC starts"), if d.daily == 0 { 0 } else { 1 + d.dailyStart }, Box::new(|i| {
        let mut d = g_d.get();
        if i == 0 { d.daily = 0; return; }
        if d.daily == 0 { d.daily = 1; }
        d.dailyStart = i - 1;
    }));
    y += px(46) + gap;
    if d.daily != 0 {
        helps("row:from");
        let c = card(&rect(r.left, y, r.right - r.left, px(46)), "Taken from", "", None);
        let now = "Another one now";
        if d.dailyStart != 0 {
            let q = rc(c.left - px(8) - widthOf(now, 13.0, false) - px(26), c.top, c.left - px(8), c.bottom);
            if button(now, &q, false, barsRun()) {
                let name = randomPick(d.daily);
                if name.empty() { note("You have no designs of your own yet."); } else { tellBars(); note(tr1("Your bars have \u{201C}%1\u{201D} now.", tr(&name))); }
            }
        }
        chooser(&c, &split("Ready-made ones|My own ones|All of them"), d.daily - 1, Box::new(|i| g_d.get().daily = i + 1));
        y += px(46) + gap;
    }
    helps("nightDesign");
    let c = card(&rect(r.left, y, r.right - r.left, px(46)), "Design at night", "", None);
    let list = names.clone();
    chooser(&c, &list, at, Box::new(move |i| { g_d.get().nightDesign = if i != 0 { names[i as usize].clone() } else { WString::new() }; }));
    y += px(54);
    y += fieldList(r, y, &fieldsOfNums(&[num!(nightFrom), num!(nightTo)]), 0);
    y - top
}
pub fn behaviourPage(r: &RECT, y: i32) -> i32 {
    let mut y = y;
    let top = y;
    y += heading(r, y, "Clicks and the mouse wheel", "");
    y += fieldList(r, y, &fieldsOfNums(&[num!(click), num!(groupClick), num!(middle), num!(wheel), num!(twice), num!(emptyMiddle), num!(volumeStep), num!(desktopOne), num!(lock)]), 0);
    if g_target.get().empty() { y += heading(r, y, "Keys", ""); y += fieldList(r, y, &fieldsOfNums(&[num!(startOn), num!(key1), num!(key2), num!(key3)]), 0); }
    if g_target.get().empty() { y += nightRows(r, y); }
    y += heading(r, y, "Previews and names", "");
    y += fieldList(r, y, &fieldsOfNums(&[num!(preview), num!(previewSize), num!(previewDelay), num!(tips)]), 0);
    y += heading(r, y, "Hiding", "");
    y += fieldList(r, y, &fieldsOfNums(&[num!(autoHide), num!(hideWhen), num!(showDelay), num!(hideDelay), num!(reserve), num!(faint), num!(solid)]), 0);
    y += heading(r, y, "Buttons and windows", "");
    y += fieldList(r, y, &fieldsOfNums(&[num!(group), num!(several), num!(labels), num!(labelText), num!(labelsFor), num!(pins), num!(badges), num!(progress), num!(sort), num!(allMonitors), num!(bring), num!(comeback)]), 0);
    y += heading(r, y, "Clock and status icons", "");
    y += fieldList(r, y, &fieldsOfNums(&[num!(calendar), num!(panel)]), 0);
    y - top
}

// ---- general -----------------------------------------------------------------------------------------
fn restore(p: &Package) {
    catchUp();
    let Some(plan) = copyPlan(p) else { note("That file is not a copy of RustyBar settings."); return };
    if plan.opens && !ask("This copy has buttons that open programs or addresses. Use it only if it is your own.") { return; }
    let was = filesNow(plan.files.iter().map(|f| f.0.clone()));
    let new: Files = plan.files.into_iter().map(|(n, b)| (n, Some(b))).collect();
    let design = plan.design.unwrap_or_else(|| g_saved.get().clone());
    let done = !keptAnyBusy() && was.is_some() && filesPut(&new) && loadDesigns(&design, was.clone());
    if !done { if let Some(was) = &was { filesPut(was); } } // all of it or nothing
    settingsReplaced();
    if !done { notSaved("The copy could not be used. Your settings are as they were."); }
    else { note(if plan.whole { "Your bars use these settings now." } else { "Your bars use these settings now. Some pictures or apps in the copy could not be used." }); }
}
const kKinds: &str = "RustyBar settings\0*.rustybarset;*.multibarset\0All files\0*.*\0";
fn ask(t: &str) -> bool { unsafe { MessageBoxW(Some(g_wnd.v()), &tr(t).h(), &w(APP_TITLE).h(), MB_OKCANCEL | MB_ICONQUESTION) == IDOK } }
fn defaultsRow(q: &RECT) {
    let mut c = card(q, "Default settings", "The design, the behaviour and where apps open, as they were at first. Saved designs, pictures, pins and rules for single apps stay.", None);
    let t = "Load default settings\u{2026}";
    c.left = c.right - widthOf(t, 13.0, false) - px(32);
    if !button(t, &c, false, true) { return; }
    g_later.set(Some(Box::new(|| {
        if !ask("Load the default settings for every bar? This changes the design, the behaviour and where apps open.\n\nCtrl + Z brings them back until you close this window.") { return; }
        catchUp();
        let was = filesNow(std::iter::once("rules.txt".to_string()));
        g_rules.set(Rules::default());
        let done = was.is_some() && rulesSave() && loadDesigns(&Designs::default(), was.clone());
        if !done { if let Some(was) = &was { filesPut(was); } rulesLoad(); notSaved("The settings could not be saved."); return; }
        tellBars();
        note("Your bars use the default settings now.");
    })));
}
// Among what somebody looks for with "Find a setting"
pub fn defaultsHigh() -> i32 { if finds(w("Default settings load reset standard ") + tr("Default settings") + " " + tr("Load default settings\u{2026}")) { px(62) } else { 0 } }
pub fn defaultsFound(r: &RECT, y: i32) -> i32 { let h = defaultsHigh(); if h > 0 { defaultsRow(&rect(r.left, y, r.right - r.left, px(54))); } h }
pub fn generalPage(r: &RECT, y: i32) -> i32 {
    let mut y = y;
    let (top, h, gap) = (y, px(54), px(8));
    let row = |y: &mut i32, t: &str, about: &str| -> RECT { let q = rect(r.left, *y, r.right - r.left, h); *y += h + gap; card(&q, t, about, None) };
    let end = |mut c: RECT, t: &str| -> RECT { c.left = c.right - widthOf(t, 13.0, false) - px(32); c };
    let on = barsRun();
    y += heading(r, y, "RustyBar", "");
    helps("row:starts");
    startsToggle(&row(&mut y, "Start with Windows", "The bars are there as soon as you sign in."));
    let mut c = row(&mut y, if on { "The bars are running" } else { "The bars are not running" }, if on { "Stopping them brings the Windows taskbar back." } else { "The Windows taskbar is in use." });
    if if on { button("Stop the bars", &end(c, "Stop the bars"), false, true) } else { button("Start the bars", &end(c, "Start the bars"), true, true) } {
        if on { let _ = unsafe { PostMessageW(Some(barsWindow()), WM_CLOSE, WPARAM(0), LPARAM(0)) }; } else { startBars(); }
    }

    chooser(&row(&mut y, "Language (Język)", "Of the bars, their menus and this window."), &split("As Windows|English|Polski"), languageChosen(), Box::new(|i| changeLanguage(i)));

    y += heading(r, y, "Your settings", "");
    c = row(&mut y, "Keep a copy", "Everything you have set up, in one file: designs, pictures, behaviour, rules, pins and chosen icons.");
    if button("Save a copy\u{2026}", &end(c, "Save a copy\u{2026}"), false, true) {
        g_later.set(Some(Box::new(|| {
            let mut p = tr("My settings.rustybarset");
            if !pickFile(g_wnd.v(), true, kKinds, "rustybarset", &mut p) { return; }
            let Some(all) = copyMake() else { note("Another program is using your settings. Try again in a moment."); return };
            note(if !savePackage(&p, &all.text, &all.pictures) { "The file could not be saved." } else if all.whole { "Saved." } else { "Saved, but without some of the icons or designs of your own." });
        })));
    }
    c = row(&mut y, "Use a copy", "Replaces what is set now. Ctrl + Z takes all of it back until you close this window.");
    if button("Open a copy\u{2026}", &end(c, "Open a copy\u{2026}"), false, true) {
        g_later.set(Some(Box::new(|| {
            let mut p = WString::new();
            if !pickFile(g_wnd.v(), false, kKinds, "rustybarset", &mut p) { return; }
            bringPackage(&p, Box::new(|p| match p { Some(p) => restore(&p), None => note("That file is not a copy of RustyBar settings.") }));
        })));
    }
    defaultsRow(&rect(r.left, y, r.right - r.left, h));
    y += h + gap;
    c = row(&mut y, "Folder with the settings", "Also has the log, with program names but no window titles.");
    if button("Open", &end(c, "Open"), false, true) { run(&dataDir()); }

    y += heading(r, y, "Keys", "");
    let keys = [("Windows key", "Start, on the monitor of the window in use"), ("Windows key + 1 to 9", "The first nine apps on that bar; with Shift a new window"),
                ("Windows key + T", "The apps on the bar: arrow keys, Enter, Shift + F10 for the menu, Esc to leave"), ("Windows key + B", "The same from the icons at the end of the bar"), ("F6", "From there to the bar of the next monitor"),
                ("Ctrl + Alt + Shift + Q", "Ends RustyBar and brings the Windows taskbar back"), ("Ctrl + Alt + Shift + 1 to 3", "What you choose on the page Behaviour"), ("Tab, arrow keys, Enter", "Everything in this window; Ctrl + Tab for the next section"), ("Ctrl + F", "Finds a setting in this window"), ("F1", "Explains the setting that you point at or have reached with Tab"), ("Ctrl + Z, Ctrl + Y", "Undo and redo in this window")];
    for (key, about) in keys {
        let q = rect(r.left, y, r.right - r.left, px(36));
        box_(&q, 8.0, lk().card);
        words(&q, key, about);
        say(key, &rc(q.left + px(14), q.top, q.left + px(220), q.bottom), lk().text, 0, 13.0, true, false);
        say(about, &rc(q.left + px(224), q.top, q.right, q.bottom), lk().dim, 0, 13.0, false, false);
        y += px(40);
    }
    words(&rect(r.left, y, px(300), px(24)), ws!("{} {}", APP_TITLE, APP_VERSION), "");
    say(ws!("{} {}", APP_TITLE, APP_VERSION), &rect(r.left + px(2), y + px(4), px(300), px(24)), lk().dim, 0, 12.0, false, false);
    y + px(32) - top
}
