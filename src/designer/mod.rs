//! designer.cpp in three files: a.rs has lines 1 to 1136, b.rs 1137 to 1912, c.rs the rest. stops.rs is for the keyboard and screen readers, help.rs for the "?" beside every
//! setting, demo.rs has the pictures it shows. Here is the state of the file that more than one uses.
//! The rest of the state is private to the file whose lines have it.
pub(crate) mod a;
pub(crate) mod b;
pub(crate) mod c;
pub mod demo;
pub(crate) mod help;
pub(crate) mod stops;
pub use a::*;
pub use b::*;
pub use c::*;
pub use help::*;
pub use stops::*;
use crate::ui_h::*;

// ---- ui.h
pub static g_wnd: G<HWND> = G::new(HWND(std::ptr::null_mut()));
pub static g_in: G<Input> = G::new(Input::new());
/// Gdiplus::Graphics* g_g: null while nothing is drawn. Use gg() for it.
pub static g_g: G<*const Graphics> = G::new(std::ptr::null());
pub fn gg() -> Option<&'static Graphics> { unsafe { g_g.v().as_ref() } }
pub static g_look: G<Look> = G::new(Look::new());
pub static g_plain: G<bool> = G::new(false); // high contrast is on
pub static g_clip: G<RECT> = G::new(rc(0, 0, 0, 0)); // the part of the window that is visible for this page
pub static g_active: G<WString> = G::new(WString::new()); // the control being dragged
pub static g_focus: G<WString> = G::new(WString::new()); // the text box being typed in
pub static g_again: G<bool> = G::new(false); // draw once more, because this picture is out of date already
pub static g_dpi: G<u32> = G::new(96);
pub static g_dt: G<f32> = G::new(0.0); // seconds since the last picture
pub static g_now: G<f64> = G::new(0.0); // seconds
pub static g_later: G<Option<Box<dyn FnOnce()>>> = G::new(None); // for dialogs: they open after the picture, never inside it
pub static g_monitors: G<Vec<Monitor>> = G::new(Vec::new());
pub static g_target: G<WString> = G::new(WString::new()); // the monitor whose design is shown, or empty for all of them
pub static g_d: L<Design> = L::new(Design::default); // that design; change it and the rest follows, undo included
pub static g_edit: L<Designs> = L::new(Designs::default); // being edited
pub static g_saved: L<Designs> = L::new(Designs::default); // what the bars have
pub static g_section: G<Section> = G::new(Section::Designer);

// ---- only for the three files
pub(super) static g_done: L<Designs> = L::new(Designs::default); // at the last undo step
pub(super) static g_inst: G<HINSTANCE> = G::new(HINSTANCE(std::ptr::null_mut()));
pub(super) static g_clientW: G<i32> = G::new(0);
pub(super) static g_clientH: G<i32> = G::new(0);
pub(super) static g_typed: G<WString> = G::new(WString::new()); // what is in that text box
pub(super) static g_caret: G<usize> = G::new(0);
pub(super) static g_moving: G<bool> = G::new(false); // something on the page is still moving: this part of it
pub(super) static g_movingRc: G<RECT> = G::new(rc(0, 0, 0, 0));
// The picture of the window is kept, and only what changed is drawn again.
pub(super) static g_dc: G<HDC> = G::new(HDC(std::ptr::null_mut()));
pub(super) static g_bits: G<*mut u32> = G::new(std::ptr::null_mut());
pub(super) static g_paint: G<RECT> = G::new(rc(0, 0, 0, 0)); // the part that is being drawn
pub(super) static g_spots: G<Vec<RECT>> = G::new(Vec::new()); // everything that looked where the mouse is
pub(super) static g_quiet: G<bool> = G::new(false); // but not now
pub(super) static g_scrollAt: G<f32> = G::new(0.0);
pub(super) struct Step { pub d: Designs, pub files: Option<Files> } // files: other settings that go back with it
pub(super) static g_undo: G<Vec<Step>> = G::new(Vec::new());
pub(super) static g_redo: G<Vec<Step>> = G::new(Vec::new());
pub(super) static g_unread: G<bool> = G::new(false); // the designs could not be read yet: what is shown are the defaults, and nothing of them may be saved
pub static g_live: G<bool> = G::new(false); // the preview is on: the bars show g_edit, though g_saved is what is saved
pub(super) static g_before: G<bool> = G::new(false); // the picture shows what the bars have now, to compare
pub static g_own: G<Vec<NamedDesign>> = G::new(Vec::new()); // saved ones
pub(super) static g_note: G<WString> = G::new(WString::new()); // a short message at the bottom
pub(super) static g_noteUntil: G<u64> = G::new(0);
// ---- the pretend desktop
#[derive(Clone, Default)] pub(super) struct FakeApp { pub app: App, pub icon: BitmapPtr }
#[derive(Clone, Default)]
pub(super) struct FakeWindow {
    pub id: HWND,
    pub app: i32,
    pub title: WString,
    pub x: f64, pub y: f64, pub w: f64, pub h: f64, // parts of the desktop
    pub min: bool, pub max: bool, pub flash: bool, pub other: bool, // other: on another monitor
    pub badge: i32, pub progress: i32,
}
pub(super) static g_apps: G<Vec<FakeApp>> = G::new(Vec::new());
pub(super) static g_wins: List<FakeWindow> = List::new(); // back to front
pub(super) static g_front: G<HWND> = G::new(HWND(std::ptr::null_mut()));
pub(super) static g_bar: L<BarView> = L::new(BarView::default);
pub(super) static g_showed: G<f64> = G::new(0.0); // when the moving background was last drawn
pub(super) static g_barMoves: G<bool> = G::new(false); // the preview wants another picture soon
pub(super) static g_area: G<RECT> = G::new(rc(0, 0, 0, 0)); // where the preview is
pub(super) static g_changed: G<RECT> = G::new(rc(0, 0, 0, 0)); // which part of it is new
pub(super) static g_only: G<bool> = G::new(false); // nothing but the preview is being drawn
pub(super) static g_crowd: G<i32> = G::new(1); // none, few, many
pub(super) static g_wall: G<i32> = G::new(0); // own, light, dark
pub(super) static g_zoom: G<i32> = G::new(0); // actual, whole screen
pub(super) static g_extras: G<bool> = G::new(true);
pub(super) static g_full: G<bool> = G::new(false);
pub(super) static g_startOpen: G<bool> = G::new(false);
pub(super) static g_playing: G<bool> = G::new(true);
// A part of the bar that is being dragged, from the preview or from the Layout page
#[derive(Clone, Copy)]
pub(super) struct Held {
    pub kind: Kind,
    pub fromZone: i32, pub fromAt: i32, // -1: it was not on the bar
    pub zone: i32, pub at: i32,         // where it would land now; -1 nowhere, -2 off the bar
    pub grab: POINT,
    pub size: SIZE,
}
pub(super) static g_held: G<Held> = G::new(Held { kind: Kind::None, fromZone: -1, fromAt: 0, zone: -1, at: 0, grab: pt(0, 0), size: sz(0, 0) });
pub(super) static g_page: G<i32> = G::new(0);
pub(super) static g_scroll: G<i32> = G::new(0);
pub(super) static g_pageHigh: G<i32> = G::new(0);
pub(super) static g_find: G<WString> = G::new(WString::new()); // what to look for among all settings; empty shows the chosen page
// ---- pop-ups, pages and moving pictures (b.rs)
#[derive(Clone, Copy, PartialEq, Eq)] pub(super) enum Pop { None, List, Colour, Help }
pub(super) static g_pop: G<Pop> = G::new(Pop::None);
pub(super) static g_popRc: G<RECT> = G::new(rc(0, 0, 0, 0));
pub(super) static g_popNew: G<bool> = G::new(false);
pub(super) static g_inPop: G<bool> = G::new(false); // what is drawn now belongs to it
pub(super) const kPages: [&str; 15] = ["Designs", "Layout", "Size and place", "Background", "App buttons", "App boxes", "Effects", "Animation", "Clock", "Start button", "Tray and extras", "Own pictures", "Own parts", "Text and colours", "Mouse and clicks"];
pub(super) const kAppsPage: i32 = 4;
pub(super) const kBoxPage: i32 = 5;
pub(super) const kShowPage: i32 = 7;
pub(super) const kPicturePage: i32 = 11;
pub(super) const kOwnPage: i32 = 12;
pub(super) const kPageCount: i32 = kPages.len() as i32;
// Pictures on the page that move by themselves. They are put into the window directly, without drawing the page.
#[derive(Clone)]
pub(super) struct Alive {
    pub r: RECT, pub clip: RECT,
    pub draw: Rc<dyn Fn(bool) -> bool>, // due: it is time for another picture of what always moves; true when it changed
    pub keen: Option<Rc<dyn Fn() -> bool>>, // it follows the mouse now, so it gets every picture
    pub pop: bool, // it is in the open pop-up
}
pub(super) static g_alive: G<Vec<Alive>> = G::new(Vec::new());
pub(super) static g_aliveAt: G<f64> = G::new(0.0); // when they were last drawn
pub(super) const kAlivePause: f64 = 1.0 / 31.0;
// ---- the window (c.rs)
pub(super) const kSections: [(Section, &str); 6] = [(Section::Home, "Home"), (Section::Monitors, "Monitors"), (Section::Apps, "Apps"), (Section::Behaviour, "Behaviour"), (Section::Designer, "Designer"), (Section::General, "General")];
pub static g_starts: G<i32> = G::new(-1); // whether it starts with Windows, for every page that shows it; -1: look again
