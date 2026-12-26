//! A bar without a mouse: Windows key + T brings the keyboard to its apps and Windows key + B to the icons at its end, as with Windows'
//! own taskbar. Only then does a bar come to the front, and with Escape the window from before is back. small.rs has the windows beside it.
use super::*;
use windows::Win32::UI::Accessibility::{ROLE_SYSTEM_PUSHBUTTON, ROLE_SYSTEM_SEPARATOR, ROLE_SYSTEM_STATICTEXT};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VIRTUAL_KEY, VK_DOWN, VK_END, VK_ESCAPE, VK_F6, VK_HOME, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP};

static g_before: G<HWND> = G::new(HWND(std::ptr::null_mut())); // the window that was in front

fn reach(i: &Item) -> bool { i.kind != Kind::Space && i.kind != Kind::Line && i.kind != Kind::None }
/// Tab goes from one of these to the next
fn sort(i: &Item) -> i32 { match i.kind { Kind::Pin | Kind::Window => 1, Kind::Tray | Kind::Icon => 2, _ => 0 } }
/// Whether some bar has the keyboard
pub fn barsHaveKeys() -> bool { anyBar(|b| b.key >= 0) }

fn mark(bar: &BarRef, n: i32) {
    bar.get().key = n;
    wake();
    accessMoved(bar.wnd(), n);
    barsHoverTick(); // its name
}
/// The keyboard comes to that bar. False when Windows does not allow it.
fn take(bar: &BarRef, n: i32) -> bool {
    let h = bar.wnd();
    unsafe {
        let front = GetForegroundWindow();
        if front == h { mark(bar, n); return true; }
        if barOf(front).is_none() { g_before.set(front); }
        bar.get().key = n; // at once: a bar that hides itself comes out for it, also in front of a full screen
        barsFullscreen();
        barsAutoHide();
        let _ = SetForegroundWindow(h);
        let Some(bar) = barOf(h) else { return false }; // it can be another one by now
        if GetForegroundWindow() != h { logf!("windows did not let the bar come to the front"); keysEnd(); return false; }
        mark(&bar, n);
        true
    }
}
/// It has gone elsewhere
pub(super) fn keysEnd() {
    let inSmall = smallHas();
    smallLeave();
    if inSmall { previewClose(); trayPopupClose(); panelClose(); }
    for b in bars() { b.get().key = -1; }
    wake();
    barsTipTick();
    barsFullscreen();
}
/// Back to the window from before
fn leave() {
    let to = g_before.v();
    unsafe {
        let fits = !to.0.is_null() && IsWindow(Some(to)).as_bool() && IsWindowVisible(to).as_bool() && !IsIconic(to).as_bool();
        let last = g_windows.all().into_iter().filter(|w| !IsIconic(w.hwnd).as_bool()).max_by_key(|w| w.used).map(|w| w.hwnd); // it has closed: the one used last
        let to = if fits { to } else { last.unwrap_or_else(|| GetShellWindow()) };
        if !to.0.is_null() { let _ = SetForegroundWindow(to); }
    }
    if barsHaveKeys() { keysEnd(); }
}
/// WM_ACTIVATE for a bar: other is the window that comes or goes, if it is ours
pub(super) fn keysActive(h: HWND, active: bool, other: HWND) {
    if active || g_menuOpen.v() { return; } // our menu gives it back
    if barOf(other).is_some() { if let Some(b) = barOf(h) { b.get().key = -1; } wake(); return; }
    keysEnd();
}
/// The buttons were laid out anew: the keyboard stays on the same one. held is its key from before.
pub(super) fn keysKeep(b: &mut BarView, held: &WString) {
    if b.items.is_empty() { b.key = -1; return; }
    let same = b.items.iter().position(|i| keyOf(i) == *held);
    let near_ = || { let from = min(b.key as usize, b.items.len() - 1); (from..b.items.len()).chain((0..from).rev()).find(|&i| reach(&b.items[i])) };
    b.key = same.or_else(near_).map_or(-1, |i| i as i32);
}

/// Windows key + T (apps) or B: there, or on to the next app
pub fn barsKeys(apps: bool, mon: HMONITOR) {
    let mut at = None;
    for bar in bars() { let fits = { let b = bar.get(); b.d.none == 0 && (b.mon == mon || at.is_none()) }; if fits { at = Some(bar); } }
    let Some(bar) = at else { return };
    refreshWindows();
    layout(&bar);
    previewClose();
    if smallHas() { trayPopupClose(); panelClose(); }
    let b = bar.get();
    let all: Vec<usize> = (0..b.items.len()).filter(|&i| reach(&b.items[i])).collect();
    let first = |kinds: &[Kind]| kinds.iter().find_map(|k| all.iter().copied().find(|&i| b.items[i].kind == *k));
    let to = if apps {
        let mine: Vec<usize> = all.iter().copied().filter(|&i| sort(&b.items[i]) == 1).collect();
        match mine.iter().position(|&i| i as i32 == b.key) {
            Some(k) => Some(mine[(k + 1) % mine.len()]),
            None => mine.first().or(all.first()).copied(),
        }
    } else { first(&[Kind::Tray, Kind::Icon, Kind::Quick, Kind::Clock, Kind::Bell, Kind::Desktop]).or(all.last().copied()) };
    drop(b);
    if let Some(n) = to { take(&bar, n as i32); }
}

fn pressed(bar: &BarRef, n: i32, another: bool) {
    let (it, at, id, mon) = { let b = bar.get(); (b.items[n as usize].clone(), middle(&buttonOnScreen(&b, n as usize)), b.id.clone(), b.mon) };
    if it.kind == Kind::Icon {
        trayMouseAt(it.hwnd, it.id, WM_LBUTTONDOWN, at);
        trayMouseAt(it.hwnd, it.id, WM_LBUTTONUP, at);
        return;
    }
    if another && (it.kind == Kind::Pin || it.kind == Kind::Window) {
        let app = findWin(it.hwnd).map_or(it.app.clone(), |w| w.app.clone());
        let a = startable(&id, &app);
        launchApp(&a, mon, None, None);
        return;
    }
    previewClose();
    clickItem(bar, &it);
    if barOf(bar.wnd()).is_some_and(|b| b.get().key >= 0) { smallEnter(); }
    refreshWindows();
    barsRepaint();
}
fn middle(r: &RECT) -> POINT { pt((r.left + r.right) / 2, (r.top + r.bottom) / 2) }
/// The menu key, or Shift + F10
pub(super) fn keysMenu(bar: &BarRef) {
    if smallHas() { smallMenu(); return; }
    let (it, at) = {
        let b = bar.get();
        if b.key < 0 || b.key >= b.items.len() as i32 { return; }
        (b.items[b.key as usize].clone(), middle(&buttonOnScreen(&b, b.key as usize)))
    };
    if it.kind == Kind::Icon {
        trayMouseAt(it.hwnd, it.id, WM_RBUTTONDOWN, at);
        trayMouseAt(it.hwnd, it.id, WM_RBUTTONUP, at);
        return;
    }
    menuFor(bar, it, at);
    if barsHaveKeys() && barOf(unsafe { GetForegroundWindow() }).is_none() { keysEnd(); } // a click elsewhere closed the menu
}
/// A key while a bar is in front. True: it is done with
pub(super) fn keysDown(bar: &BarRef, key: VIRTUAL_KEY) -> bool {
    let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
    let h = bar.wnd();
    { let mut b = bar.get(); if b.key >= b.items.len() as i32 { b.key = -1; } }
    if smallHas() {
        if key == VK_ESCAPE { previewClose(); trayPopupClose(); panelClose(); } else { smallKey(key, shift); }
        if !smallHas() { if let Some(bar) = barOf(h) { let n = bar.get().key; if n >= 0 { mark(&bar, n); } } } // back at the button
        return true;
    }
    let (at, items, edge, previews) = { let b = bar.get(); (b.key, b.items.clone(), b.d.edge, b.d.preview != 0) };
    let all: Vec<i32> = (0..items.len()).filter(|&i| reach(&items[i])).map(|i| i as i32).collect();
    if all.is_empty() { if key == VK_ESCAPE { leave(); } return true; }
    let k = all.iter().position(|&i| i == at).unwrap_or(0);
    let n = all.len();
    let kind = items[all[k] as usize].kind;
    let inwards = [VK_UP, VK_DOWN, VK_RIGHT, VK_LEFT][(edge & 3) as usize]; // from the edge of the screen: into the pictures of the windows
    match key {
        VK_ESCAPE => leave(),
        VK_RETURN | VK_SPACE => pressed(bar, all[k], shift),
        _ if key == inwards && kind == Kind::Window && previews => {
            let v = hoverOf(&bar.get(), &items[all[k] as usize]);
            previewOpen(&v);
            smallEnter();
        }
        VK_RIGHT | VK_DOWN => mark(bar, all[(k + 1) % n]),
        VK_LEFT | VK_UP => mark(bar, all[(k + n - 1) % n]),
        VK_HOME => mark(bar, all[0]),
        VK_END => mark(bar, all[n - 1]),
        VK_TAB => { // the next part of the bar, at its beginning
            let starts: Vec<usize> = (0..n).filter(|&i| i == 0 || sort(&items[all[i] as usize]) != sort(&items[all[i - 1] as usize])).collect();
            let here = starts.iter().rposition(|&i| i <= k).unwrap_or(0);
            let to = if shift { (here + starts.len() - 1) % starts.len() } else { (here + 1) % starts.len() };
            mark(bar, all[starts[to]]);
        }
        VK_F6 => { // the bar of the next monitor
            let all_: Vec<BarRef> = bars().into_iter().filter(|o| o.get().d.none == 0).collect();
            let Some(at) = all_.iter().position(|o| o == bar) else { return true };
            let to = &all_[(at + if shift { all_.len() - 1 } else { 1 }) % all_.len()];
            if to == bar { return true; }
            let i = { let o = to.get(); o.items.iter().position(|i| sort(i) == sort(&items[all[k] as usize])).or(o.items.iter().position(reach)) };
            if let Some(i) = i { take(to, i as i32); }
        }
        _ => return false,
    }
    true
}

// ---- for screen readers ----------------------------------------------------------------
fn lineOf(t: &WString) -> WString { WString(t.iter().flat_map(|&c| if c == 10 { vec![b',' as u16, b' ' as u16] } else { vec![c] }).collect()) }
/// What a button is called, whether or not the bar shows names
pub(super) fn nameOf(bar: &BarRef, it: &Item) -> WString {
    match it.kind {
        Kind::Start => tr("Start"),
        Kind::Search => tr("Search"),
        Kind::TaskView => tr("Task view"),
        Kind::Widgets => tr("Widgets"),
        Kind::Bell => {
            let n = notifyState().fresh;
            if n != 0 { trCount(n, "%1 new notification|%1 new notifications") } else { tr("Notifications") }
        }
        Kind::Pin => it.app.name.clone(),
        Kind::Window => match findWin(it.hwnd) {
            None => WString::new(),
            Some(w) if it.all.len() > 1 => w.app.name.clone() + ", " + trCount(it.all.len() as i32, "%1 window|%1 windows"),
            Some(w) => if w.title.empty() { w.app.name.clone() } else { w.title.clone() },
        },
        Kind::Tray => tr("Show hidden tray icons"),
        Kind::Icon => trayName(it.hwnd, it.id),
        Kind::Quick => quickText(&quickStatus()),
        Kind::Clock => longDate(),
        Kind::Desktop => tr("Show desktop"),
        Kind::Music => tr(if it.id == 0 { "Previous" } else if it.id == 1 { if mediaNow().playing { "Pause" } else { "Play" } } else { "Next" }),
        Kind::Own1 | Kind::Own2 | Kind::Own3 => {
            let open = bar.get().d.txt(ownPart(ownIndex(it.kind)).open).clone();
            if open.empty() { WString::new() }
            else { tr1("Open %1", if open.find("://", 0) == NPOS && open[0] != '"' as u16 { baseName(&open) } else { open.clone() }) }
        }
        Kind::Load => { let l = loadNow(); tr2("Processor %1%, memory %2%", ws!("{}", l.cpu), ws!("{}", l.memory)) }
        _ => WString::new(),
    }
}
fn part(h: HWND, i: i32) -> Option<Told> {
    let bar = barOf(h)?;
    let it = &bar.get().items.get(i as usize)?.clone();
    let name = lineOf(&nameOf(&bar, it)); // before the bar is lent: it asks Windows for some
    let b = bar.get();
    if i as usize >= b.items.len() { return None; }
    let mut t = Told { rc: buttonOnScreen(&b, i as usize), role: ROLE_SYSTEM_PUSHBUTTON, state: ABLE, name, does: "Press", ..Told::default() };
    if !reach(it) { t.role = ROLE_SYSTEM_SEPARATOR; t.state = 0; t.does = ""; return Some(t); }
    let own = ownIndex(it.kind);
    if own >= 0 {
        let p = ownPart(own);
        let says = lineOf(&ownText(b.d.txt(p.text), &b.scene, false));
        if !says.empty() { t.about = std::mem::replace(&mut t.name, says); }
        if t.name.empty() { t.name = tr1("Own part %1", ws!("{}", own + 1)); }
        if b.d.txt(p.open).empty() { t.role = ROLE_SYSTEM_STATICTEXT; t.does = ""; }
    }
    if it.kind == Kind::Clock { let says = lineOf(&clockText(&b.d, &b.scene.now)); if !says.empty() { t.about = std::mem::replace(&mut t.name, says); } }
    if it.kind == Kind::Pin { t.about = tr("Not open"); }
    if let Some(k) = b.acts.get(i as usize).filter(|_| it.kind == Kind::Window || it.kind == Kind::Pin).map(|a| &a.look) {
        let mut more = |s: WString| { if !t.about.empty() { t.about += ", "; } t.about += s; };
        if it.kind == Kind::Window && k.active { more(tr("In use")); }
        if it.kind == Kind::Window && k.minimized { more(tr("Minimized")); }
        if k.flash { more(tr("Wants attention")); }
        if !k.count.empty() { more(tr1("%1 new", &k.count)); }
        if k.progressState != 0 { more(ws!("{}%", k.progress)); }
    }
    Some(t)
}
/// The bar, if it still has that button
fn has(h: HWND, i: i32) -> Option<BarRef> { barOf(h).filter(|b| (i as usize) < b.get().items.len()) }
pub(super) static kBarTeller: Teller = Teller {
    name: |h| barOf(h).map_or(WString::new(), |b| { let mon = b.get().mon; tr("Taskbar") + ": " + monitorLabel(mon, false) }),
    count: |h| barOf(h).map_or(0, |b| b.get().items.len() as i32),
    part,
    on: |h| barOf(h).map_or(-1, |b| if smallHas() { -1 } else { b.get().key }),
    press: |h, i| {
        if let Some(b) = has(h, i) { take(&b, i); }
        if let Some(b) = has(h, i) { pressed(&b, i, false); }
    },
    take: |h, i| if let Some(b) = has(h, i) { take(&b, i); },
};
