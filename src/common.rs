//! common.h: what all parts share. `use crate::common::*;` is #include "common.h" (and design.h, pictures.h, paint.h, panel.h).
//! Every function of the C++ headers is reachable here under its own name, from the module that has it.
pub use crate::base::*;
pub use crate::gdip::{self, *};
pub use crate::{logf, num, rule, txt, ws};
pub use std::collections::{BTreeMap, BTreeSet, VecDeque};
pub use std::rc::Rc;
pub use std::sync::Arc;
pub use windows::core::{Interface, GUID, HSTRING, PCWSTR, PWSTR};
pub use windows::Win32::Foundation::*;
pub use windows::Win32::Graphics::Gdi::*;
pub use windows::Win32::UI::WindowsAndMessaging::*;

pub use crate::{access::*, apps::*, bar::*, boxes::*, calendar::*, canvas::*, clicks::*, config::*, copies::*, custom::*, design::*, designer::*, drop::*, effects::*, files::*, follow::*, frames::*,
    jumplist::*, lang::*, launch::*, app::*, media::*, mixer::*, motion::*, notes::*, notify::*, oldname::*, own::*, panel::*, pictures::*, places::*, popup::*, preview::*, render::*, rules::*,
    shell::*, show::*, small::*, sound::*, status::*, tray::*, util::*};
pub use crate::design_h::*;

pub const APP_NAME: &str = "RustyBar";
pub const APP_TITLE: &str = "RustyBar"; // shown to people; APP_NAME is for files and the registry
pub const APP_VERSION: &str = "0.20";

/// std::shared_ptr<Gdiplus::Bitmap>
pub type BitmapPtr = Option<Arc<Bitmap>>;

/// RECT{l, t, r, b}
#[inline] pub const fn rc(left: i32, top: i32, right: i32, bottom: i32) -> RECT { RECT { left, top, right, bottom } }
#[inline] pub const fn pt(x: i32, y: i32) -> POINT { POINT { x, y } }
#[inline] pub const fn sz(cx: i32, cy: i32) -> SIZE { SIZE { cx, cy } }
/// MulDiv: the real one, which gives -1 for a result that does not fit and has its own ways with the smallest int
#[inline] pub fn mulDiv(a: i32, b: i32, c: i32) -> i32 {
    #[link(name = "kernel32")] extern "system" { fn MulDiv(a: i32, b: i32, c: i32) -> i32; }
    unsafe { MulDiv(a, b, c) }
}
/// PtInRect, IntersectRect... as values
#[inline] pub fn ptIn(r: &RECT, p: POINT) -> bool { p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom }
#[inline] pub fn isEmpty(r: &RECT) -> bool { r.left >= r.right || r.top >= r.bottom }
/// IntersectRect: None when it returns FALSE
#[inline] pub fn intersect(a: &RECT, b: &RECT) -> Option<RECT> { let r = rc(a.left.max(b.left), a.top.max(b.top), a.right.min(b.right), a.bottom.min(b.bottom)); if isEmpty(a) || isEmpty(b) || isEmpty(&r) { None } else { Some(r) } }
/// UnionRect
#[inline] pub fn union(a: &RECT, b: &RECT) -> RECT { if isEmpty(a) { return if isEmpty(b) { RECT::default() } else { *b }; } if isEmpty(b) { return *a; } rc(a.left.min(b.left), a.top.min(b.top), a.right.max(b.right), a.bottom.max(b.bottom)) }

// What identifies an application: a program file and/or its Windows app ID.
#[derive(Clone, Default, Debug)]
pub struct App { pub name: WString, pub target: WString, pub args: WString, pub aumid: WString, pub dir: WString }

#[derive(Clone, Default)]
pub struct Win {
    pub hwnd: HWND,
    pub mon: HMONITOR,
    pub title: WString,
    pub app: App,
    pub icon: BitmapPtr,
    pub iconIs: usize,      // the icon of the window that it was made from, 0 for one from elsewhere
    pub iconOld: bool,      // the window may have another one by now
    pub iconAt: u64,        // when it was last looked at
    pub flash: bool,
    pub used: u64,          // when it was last in front
    pub moved: u64,         // when RustyBar or the mouse moved it last
    pub badge: BitmapPtr,   // small icon the app puts on its button, such as an unread count
    pub progress: i32,      // 0 to 65534
    pub progressState: i32, // TBPF_ flags; 0 is none
}

// ---- rules.cpp
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Rules { pub bar: i32, pub start: i32, pub desktop: i32, pub other: i32, pub size: i32, pub insist: i32 } // 0 is always how it was before there were rules
/// `int Rules::*`: rule!(bar), then rules.num(f) and *rules.numMut(f)
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub struct RuleNum(pub usize);
#[macro_export] macro_rules! rule { ($f:ident) => { $crate::common::RuleNum(std::mem::offset_of!($crate::common::Rules, $f)) } }
impl Rules {
    pub fn num(&self, f: RuleNum) -> i32 { unsafe { *((self as *const _ as *const u8).add(f.0) as *const i32) } }
    pub fn numMut(&mut self, f: RuleNum) -> &mut i32 { unsafe { &mut *((self as *mut _ as *mut u8).add(f.0) as *mut i32) } }
}
#[derive(Clone, Copy)] pub struct RuleField { pub key: &'static str, pub num: RuleNum, pub label: &'static str, pub about: &'static str, pub choices: &'static str } // choices: "First|Second"
#[derive(Clone, Default, Debug)]
pub struct AppRule {
    pub monitor: WString, // empty: no rule; a stableId; or "main", "mouse", "last"
    pub place: i32,       // one of appPlaces()
    pub strict: bool,     // also when it is opened from the bar of another monitor
}

// ---- launch.cpp
pub const WM_STARTED: u32 = WM_APP + 7;

// ---- jumplist.cpp
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)] pub enum JumpKind { #[default] Entry, Header, Separator }
#[derive(Clone, Default, Debug)]
pub struct JumpItem { pub kind: JumpKind, pub title: WString, pub run: App, pub document: bool } // document: run.target is a file to open, not a program

// ---- shell.cpp
#[derive(Clone, Copy, Default)] pub struct WinTaskbar { pub hwnd: HWND, pub mon: HMONITOR, pub rc: RECT, pub primary: bool }
pub const HOTKEY_EXIT: i32 = 1;
pub const HOTKEY_WIN: i32 = 2;
pub const HOTKEY_WIN_SHIFT: i32 = 3;
pub const HOTKEY_OWN: i32 = 10; // own: and the next ones, for Ctrl + Alt + Shift + 1, 2, 3

// ---- tray.cpp
#[derive(Clone, Default)]
pub struct TrayIcon {
    pub hwnd: HWND, pub id: u32, pub callback: u32, pub version: u32, pub guid: GUID,
    pub tip: WString, pub exe: WString, pub icon: BitmapPtr,
    pub hidden: bool, pub promoted: bool, pub screen: RECT,
}

// ---- status.cpp
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)] pub enum Net { #[default] Unknown, Offline, Wired, Wireless }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct QuickStatus {
    pub net: Net,
    pub known: bool, pub internet: bool, pub muted: bool, pub charging: bool,
    pub bars: i32,                      // Wi-Fi strength, 0 to 5
    pub volume: i32, pub battery: i32,  // percent; -1 when there is no speaker or battery
}
impl Default for QuickStatus { fn default() -> Self { Self { net: Net::Unknown, known: false, internet: false, muted: false, charging: false, bars: 0, volume: -1, battery: -1 } } }
#[derive(Clone, Copy, Default)] pub struct QuickGlyph { pub main: u16, pub faint: u16 } // faint is drawn behind, 0 for none
pub const WM_STATUS_CHANGED: u32 = WM_APP + 3;

// ---- mixer.cpp
#[derive(Clone, Default, PartialEq)] pub struct SoundApp { pub exe: WString, pub volume: i32, pub muted: bool, pub active: bool }
#[derive(Clone, Default, PartialEq)] pub struct SoundOut { pub id: WString, pub name: WString, pub on: bool }
#[derive(Clone)] pub struct SoundState { pub volume: i32, pub muted: bool, pub apps: Vec<SoundApp>, pub outs: Vec<SoundOut> } // in percent
impl Default for SoundState { fn default() -> Self { Self { volume: -1, muted: false, apps: vec![], outs: vec![] } } }
#[derive(Clone, Copy, PartialEq, Eq)] pub enum SoundWhat { Volume, Mute, AppVolume, AppMute, Output }
#[derive(Clone)] pub struct SoundOrder { pub what: SoundWhat, pub target: WString, pub value: i32 }
pub const WM_SOUND_CHANGED: u32 = WM_APP + 5;

// ---- notify.cpp
#[derive(Clone, Copy, Default)] pub struct NotifyState { pub known: bool, pub fresh: i32 } // fresh: arrived since the last look
#[derive(Clone, Default)] pub struct Note { pub app: App, pub from: WString, pub title: WString, pub text: WString, pub at: u64 } // from: its name if the app is unknown; at: a FILETIME
#[derive(Clone, Default)] pub struct LoadState { pub cpu: i32, pub memory: i32, pub past: VecDeque<i32> } // in percent; past: the processor, newest last

// ---- media.cpp
#[derive(Clone, Default, PartialEq)] pub struct MediaState { pub id: WString, pub playing: bool, pub previous: bool, pub next: bool, pub toggle: bool }

// ---- drop.cpp
#[derive(Clone, Default)] pub struct Dragged { pub files: Vec<WString>, pub app: App, pub isApp: bool }
/// What bar.cpp answers while something is dragged over a bar. over returns DROPEFFECT_
pub trait DropSite {
    fn over(&self, bar: HWND, screen: POINT, d: &Dragged) -> u32;
    fn leave(&self, bar: HWND);
    fn drop(&self, bar: HWND, screen: POINT, d: &Dragged);
}

// ---- config.cpp
#[derive(Clone, Default)] pub struct Pins { pub monitor: WString, pub apps: Vec<App>, pub placed: Vec<Placed> }
/// An app that is not pinned, but that somebody put between the pins: it stands before pin number `at`
#[derive(Clone)] pub struct Placed { pub app: App, pub at: usize }
#[derive(Clone)]
pub struct Config {
    pub labels: bool, pub group: bool, pub centre: bool, pub autoHide: bool,
    pub search: bool, pub taskView: bool, pub widgets: bool, pub bell: bool,
    pub seen: u64, // when the notification centre was last open
    pub firstRun: bool,
    pub pins: Vec<Pins>,
}
impl Config { pub const fn new() -> Self { Config { labels: true, group: false, centre: false, autoHide: false, search: false, taskView: false, widgets: false, bell: true, seen: 0, firstRun: false, pins: Vec::new() } } }
impl Default for Config { fn default() -> Self { Self::new() } }

// ---- bar.cpp
#[derive(Clone)]
pub struct Hover { pub window: HWND, pub windows: Vec<HWND>, pub mon: HMONITOR, pub dpi: u32, pub button: RECT, pub edge: i32, pub delay: i32, pub size: i32 } // delay: in ms, -1 for only when clicked
impl Default for Hover { fn default() -> Self { Self { window: HWND::default(), windows: vec![], mon: HMONITOR::default(), dpi: 96, button: RECT::default(), edge: 0, delay: 300, size: 1 } } }
// The colours of pop-ups and previews, which follow the design for all monitors.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Theme {
    pub bg: Color, pub bg2: Color, pub hover: Color, pub active: Color, pub text: Color, pub dim: Color, pub accent: Color, pub flash: Color, pub border: Color, pub line: Color, pub badge: Color, // line: around and in our small windows
    pub textRef: COLORREF,
    pub light: bool,
}
impl Theme { pub const fn new() -> Self { const B: Color = Color(0xFF000000); Theme { bg: B, bg2: B, hover: B, active: B, text: B, dim: B, accent: B, flash: B, border: B, line: B, badge: B, textRef: COLORREF(0), light: false } } }
impl Default for Theme { fn default() -> Self { Self::new() } }

// ---- panel.h: panels that open beside a button of the bar. panel.cpp has the window; each kind fills it.
pub struct PanelKind {
    pub name: &'static str,
    pub open: Option<fn(HWND)>, // the window exists; it shows with the first panelPlace
    pub close: Option<fn()>,
    pub build: Option<fn() -> SIZE>, // lays everything out
    pub paint: Option<fn(&Graphics, &RECT)>,
    pub down: Option<fn(POINT)>, pub move_: Option<fn(POINT)>, pub up: Option<fn(POINT)>,
    pub wheel: Option<fn(POINT, i32)>,
    pub parts: fn() -> Vec<Told>, // for the keyboard and screen readers: what can be pressed, with a place that takes the click
    pub key: fn(i32, windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) -> bool, // a key that means something of its own on that part
}

// ---- pictures.h
#[derive(Clone, Copy, Default)] pub struct Band { pub at: u32, pub size: u32, pub packed: bool, pub film: bool }
pub struct Picture {
    pub w: i32, pub h: i32,
    pub delays: Vec<i32>, // ms, one for each frame
    pub length: f64,      // of the animation, in seconds
    pub file: HANDLE,     // INVALID_HANDLE_VALUE when there is none; closed by Drop in pictures.rs
    pub bands: Vec<Band>,
}
unsafe impl Send for Picture {}
unsafe impl Sync for Picture {}
impl Default for Picture { fn default() -> Self { Self { w: 0, h: 0, delays: vec![], length: 0.0, file: INVALID_HANDLE_VALUE, bands: vec![] } } }
#[derive(Clone, Default)] pub struct Frame { pub px: Vec<u32>, pub delay: i32 }
#[derive(Clone, Default)] pub struct KeptPicture { pub name: WString, pub size: i64, pub when: u64 }
// How a picture lies on a bar
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lay {
    pub fit: i32, pub at: i32, // fit: see Design::imageFit; at: percent, which part shows or where it is
    pub real: i32,             // the length of the bar this stands for, when it is longer than what is drawn; 0: the same
    pub middle: bool,          // then the middle of it shows too, not only its ends
    pub drift: f32,            // a repeated one slides along: pixels in a second of its time
    pub blur: i32, pub dark: i32, // pixels; percent
    pub tint: u32,             // 0xFFrrggbb: all in this colour
}
impl Default for Lay { fn default() -> Self { Self { fit: 0, at: 50, real: 0, middle: false, drift: 0.0, blur: 0, dark: 0, tint: 0 } } }
// Draws one frame, scaled, w by h pixels. Kept between calls while it stays affordable. Its methods are in pictures.rs.
#[derive(Clone)]
pub struct PictureLayer {
    pub most: usize, // bytes of scaled frames it may keep; past that they are made anew each time
    pub(crate) pic_: Option<Arc<Picture>>, pub(crate) key_: WString,
    pub(crate) w_: i32, pub(crate) h_: i32, pub(crate) shown_: i32,
    pub(crate) out_: Vec<u32>,
    pub(crate) drift_: f32, pub(crate) off_: i32, pub(crate) every_: i32, pub(crate) cutFrom_: i32, pub(crate) cutMiddle_: bool,
    pub(crate) cut_: Vec<u32>,         // the parts of a longer bar, side by side
    pub(crate) frames_: Vec<Vec<u32>>, // scaled, before they are laid out
}
impl PictureLayer { pub const fn new() -> Self { PictureLayer { most: 24 << 20, pic_: None, key_: WString::new(), w_: 0, h_: 0, shown_: -1, out_: Vec::new(), drift_: 0.0, off_: 0, every_: 1, cutFrom_: 0, cutMiddle_: false, cut_: Vec::new(), frames_: Vec::new() } } }
impl Default for PictureLayer { fn default() -> Self { Self::new() } }

// ---- paint.h: drawing by hand, tools that work on a small stack of frames. Knows nothing about windows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Tool { Pen, Soft, Neon, Spray, Eraser, Line, Box, Round, Fill, Stamp, Text }
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Life { Wave, Pulse, Bounce, Twinkle, Colours } // what a drawing can do by itself
#[derive(Clone, Copy)]
pub struct Ink {
    pub tool: Tool,
    pub colour: u32,   // without its opacity
    pub rainbow: bool, // the colour changes along the bar
    pub mirror: bool,  // the same on the other half of the bar
    pub filled: bool,  // Box and Round
    pub size: f32,     // in pixels
    pub opacity: i32,  // percent
}
impl Ink { pub const fn new() -> Self { Ink { tool: Tool::Pen, colour: 0xFFFFFF, rainbow: false, mirror: false, filled: false, size: 6.0, opacity: 100 } } }
impl Default for Ink { fn default() -> Self { Self::new() } }
#[derive(Clone, Copy, Default, PartialEq, Debug)] pub struct Point2 { pub x: f32, pub y: f32 }
// Its methods are in paint.rs.
#[derive(Clone)]
pub struct Paper {
    pub w: i32, pub h: i32, pub at: i32, // at: the frame on top
    pub frames: Vec<Frame>,
    pub stamp: Vec<u32>, // what the stamp prints
    pub stampW: i32, pub stampH: i32,
    pub(crate) dice_: u32, // for the spray
    pub(crate) ink_: Ink, pub(crate) busy_: bool,
    pub(crate) from_: Point2, pub(crate) last_: Point2,
    pub(crate) was_: Vec<u32>, // the frame before this stroke
    pub(crate) mask_: Vec<u8>, // how much of each pixel the stroke covers
    pub(crate) touched_: RECT,
    pub(crate) printed_: Vec<Point2>, // where this stroke has put stamps or text
    pub every: bool, // a stroke goes onto all pictures, not only the one on top
}
impl Paper { pub const fn new() -> Self { Paper { w: 0, h: 0, at: 0, frames: Vec::new(), stamp: Vec::new(), stampW: 0, stampH: 0, dice_: 1, ink_: Ink::new(), busy_: false, from_: Point2 { x: 0.0, y: 0.0 }, last_: Point2 { x: 0.0, y: 0.0 }, was_: Vec::new(), mask_: Vec::new(), touched_: rc(0, 0, 0, 0), printed_: Vec::new(), every: true } } }
impl Default for Paper { fn default() -> Self { Self::new() } }
