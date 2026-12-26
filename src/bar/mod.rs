//! bar.cpp in two files: a.rs has lines 1 to 847, b.rs the rest. Here is what both use: the Bar and the state of the file.
pub(crate) mod a;
pub(crate) mod b;
pub(crate) mod keys;
pub use a::*;
pub use b::*;
pub use keys::*;
use crate::common::*;
use std::ops::{Deref, DerefMut};

// How the space for a bar is kept free of maximized windows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Space {
    InPlace, // the bar sits exactly where Windows keeps space for its own taskbar
    AppBar,  // Windows has no taskbar on this monitor: ask for space as any docked program would
    Ours,    // the bar is somewhere else or has another size: we say what windows may use
}
/// struct Bar : BarView. It derefs to its BarView, so b.d and b.items work; pass &mut b.v where a BarView is asked for and other fields of b are in use.
pub(crate) struct Bar {
    pub v: BarView,
    pub wnd: HWND,
    pub mon: HMONITOR,
    pub device: WString, pub id: WString,
    pub monRc: RECT, pub strip: RECT, pub rc: RECT, // strip: as long as the bar may get; rc: the bar
    pub primary: bool, pub lowered: bool, pub peeking: bool, pub away: bool, // away: hidden until the mouse comes
    pub space_: Space,
    pub leftAt: u64, pub cameAt: u64, // since when the mouse is away from a bar that hides itself, or at its edge
    pub blocked: bool,                // a window is where it wants to be
    pub clear: bool,                  // no window is maximized there; see full()
    pub gives: i32,                   // how often its space was set, so as not to argue with Windows forever
    pub gaveAt: u64,
    pub downPt: POINT,
    pub cut: SIZE, // the size its rounded shape was made for
    pub dragging: bool, pub tracking: bool,
    // The picture
    pub canvas: BarCanvas,
    pub fxPause: f64, // until what answers to the mouse needs another picture
    pub scene: Scene,
    pub stale: bool, pub resting: bool, // stale: something may have changed since the last picture; resting: nothing moved in it
    pub drawn: f64, pub showed: f64,    // when the last picture was made, and the last one of what moves behind the buttons
    pub out: f32, pub outTo: f32,       // 0 to 1, how far it has come out of the screen edge
    pub placed: RECT,                   // the window
    pub strength: u8,                   // how strongly it was drawn last
}
impl Default for Bar {
    fn default() -> Self {
        Bar { v: BarView::default(), wnd: HWND::default(), mon: HMONITOR::default(), device: WString::new(), id: WString::new(), monRc: RECT::default(), strip: RECT::default(), rc: RECT::default(),
            primary: false, lowered: false, peeking: false, away: false, space_: Space::InPlace, leftAt: 0, cameAt: 0, blocked: false, clear: true, gives: 0, gaveAt: 0, downPt: POINT::default(), cut: SIZE::default(),
            dragging: false, tracking: false, canvas: BarCanvas::default(), fxPause: 1e9, scene: Scene::default(), stale: true, resting: true, drawn: 0.0, showed: 0.0, out: 1.0, outTo: 1.0, placed: RECT::default(), strength: 0 }
    }
}
impl Deref for Bar { type Target = BarView; fn deref(&self) -> &BarView { &self.v } }
impl DerefMut for Bar { fn deref_mut(&mut self) -> &mut BarView { &mut self.v } }

/// How the functions here hand a bar on. A call to Windows can let a message in, and that can use the same bar or rebuild all of them. So a function
/// that calls Windows, or anything else that might, takes a BarRef and lends the bar only for a line or a block: `let edge = bar.get().d.edge;`.
/// One that gets &Bar or &mut Bar only works things out. A bar that was taken off the screen stays whole for as long as somebody has its BarRef.
#[derive(Clone)]
pub(crate) struct BarRef(Rc<OneBar>);
struct OneBar { wnd: HWND, bar: G<Bar> }
impl BarRef {
    pub fn new(b: Bar) -> Self { BarRef(Rc::new(OneBar { wnd: b.wnd, bar: G::new(b) })) }
    pub fn wnd(&self) -> HWND { self.0.wnd } // without lending it: every message looks for its bar
    #[track_caller] pub fn get(&self) -> Lent<'_, Bar> { self.0.bar.get() }
}
impl PartialEq for BarRef { fn eq(&self, o: &Self) -> bool { Rc::ptr_eq(&self.0, &o.0) } }
static g_bars: G<Vec<BarRef>> = G::new(Vec::new());
pub(super) fn bars() -> Vec<BarRef> { g_bars.copy() }
pub(super) fn barsCount() -> usize { g_bars.get().len() }
/// None past the end. Loops that call Windows ask for each bar anew, because the list can be another one by then.
pub(super) fn barNo(i: usize) -> Option<BarRef> { g_bars.get().get(i).cloned() }
pub(super) fn barAdd(b: BarRef) { g_bars.get().push(b); }
pub(super) fn barsTake() -> Vec<BarRef> { g_bars.take() }
/// Whether one of them is like that
pub(super) fn anyBar(is: impl Fn(&Bar) -> bool) -> bool { bars().iter().any(|b| is(&b.get())) }
pub(super) static g_pace: G<f64> = G::new(0.0046);      // see barsPace
pub(super) static g_covered: G<bool> = G::new(false);   // something fills a whole monitor
pub(super) static g_needAppbar: G<Vec<WString>> = G::new(Vec::new()); // monitors where Windows reserves no space for us
pub(super) static g_given: G<BTreeMap<WString, RECT>> = G::new(BTreeMap::new()); // monitors whose space for windows we have set
pub(super) static g_inst: G<HINSTANCE> = G::new(HINSTANCE(std::ptr::null_mut()));
pub(super) static g_lastActive: G<HWND> = G::new(HWND(std::ptr::null_mut()));
pub(super) static g_lastOn: G<BTreeMap<isize, HWND>> = G::new(BTreeMap::new()); // by HMONITOR.0 as isize: the window in use on each monitor, or used last there
pub(super) static g_peekIdle: G<u64> = G::new(0);
pub(super) static g_menuOpen: G<bool> = G::new(false);
pub(super) static g_menuMon: G<HMONITOR> = G::new(HMONITOR(std::ptr::null_mut()));
pub(super) const WM_APPBAR: u32 = WM_APP + 1;
pub(super) static g_fullOn: G<BTreeMap<WString, bool>> = G::new(BTreeMap::new()); // monitors where a window is maximized
pub(super) static g_asked: G<bool> = G::new(false); // the next picture is on its way
pub(super) static g_soon: G<bool> = G::new(false);  // without a pause
pub(super) static g_dark: G<bool> = G::new(false);  // nobody can see the bars
pub(super) static g_took: G<Took> = G::new(Took::new()); // whole pictures
pub(super) static g_handed: G<Took> = G::new(Took::new()); // the part of it that Windows takes to put them on the screen
