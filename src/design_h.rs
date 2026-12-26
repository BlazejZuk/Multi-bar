//! design.h: what a bar looks like. One Design describes everything a person can change; the real bars
//! and the designer's preview are drawn from it by the same code in render.rs.
use crate::common::*;

#[derive(Clone, PartialEq, Debug)]
pub struct Design {
    // Which parts sit where, left to right. Names are in partName().
    pub left: WString, pub centre: WString, pub right: WString,
    // Place and size, in units of 1/96 inch
    pub edge: i32, // 0 bottom, 1 top, 2 left, 3 right
    pub height: i32, pub length: i32, pub fit: i32, // length: percent of the monitor; fit: only as long as needed
    pub away: i32, pub inset: i32, // distance from the edge, padding at both ends
    pub reserve: i32, pub autoHide: i32, pub hideDelay: i32,
    pub hideWhen: i32, pub showDelay: i32, // hideWhen: 0 always, 1 while a window reaches it, 2 while one is maximized
    pub none: i32, // this monitor has no bar; its windows are on the main one
    // Background
    pub mode: i32, // 0 as Windows, 1 dark, 2 light
    pub back: i32, pub opacity: i32, pub blur: i32,
    pub solid: i32, pub faint: i32, // solid: opaque while a window is maximized; faint: strength while the mouse is elsewhere
    pub gradient: i32, pub back2: i32, // 0 none, 1 left to right, 2 top to bottom
    pub image: WString,
    pub imageFit: i32, pub imageOpacity: i32, // 0 fill, 1 tile, 2 as high as the bar and repeated, 3 the same once, 4 stretched
    pub imageAt: i32, pub imageSpeed: i32, // which part of it shows, or where it is, in percent; of an animation
    pub imageBlur: i32, pub imageDark: i32, pub imageTint: i32, // px; percent; 0 its own colours, 1 grey, 2 in the accent colour
    pub imageDrift: i32, // a repeated one slides along: pixels in a second
    pub buttonPicture: WString, // behind the buttons of apps
    pub buttonPictureOn: i32, pub buttonPictureFit: i32, // 0 the window in use, 1 open apps, 2 all; 0 filled, 1 stretched
    pub drawing: WString, // what somebody drew on the bar: a second picture, over everything that moves
    pub drawingFit: i32, pub drawingAt: i32, pub drawingOpacity: i32, // 0 as high as the bar, 1 stretched
    pub corner: i32, pub border: i32, pub borderColour: i32, pub hairline: i32,
    // Colours; 0 is automatic
    pub text: i32, pub accent: i32, pub hover: i32, pub active: i32, pub flash: i32, pub badge: i32,
    // App buttons
    pub icon: i32, pub button: i32, pub gap: i32, pub margin: i32, pub buttonCorner: i32,
    pub labels: i32, pub labelWidth: i32, pub group: i32, pub allMonitors: i32, pub pins: i32,
    pub iconStyle: i32, pub iconColour: i32, pub dimMinimized: i32, // 0 as they are, 1 grey, 2 one colour, 3 grey until the mouse comes
    pub sort: i32, // open windows without a pin: 0 as they were opened, 1 newest first, 2 by the name of the app
    pub hidden: WString, // programs that never get a button, "one.exe; two.exe"
    pub hoverStyle: i32, pub grow: i32, pub smooth: i32, // 0 highlight, 1 grow, 2 lift, 3 nothing, 4 grow with the neighbours, 5 a light at the mouse
    pub labelText: i32, // 0 the title of the window, 1 the name of the app
    pub labelsFor: i32, // titles: 0 on every button, 1 only for the window in use
    pub badges: i32, pub progress: i32, pub several: i32, // badges: 0 number, 1 dot, 2 none; several: more windows show 0 a second mark, 1 one each, 2 a number, 3 nothing
    pub activeFill: i32, pub plates: i32, // plates: every button has a background
    // A box around the button of an app, see boxes.cpp
    pub appBox: i32, pub boxFor: i32, pub boxShape: i32, // 0 none, 1 filled, 2 outline, 3 both, 4 glass, 5 raised, 6 neon, 7 corners; for: 0 all, 1 open apps, 2 the one in use
    pub boxFill: i32, pub boxLine: i32, pub boxSpace: i32, // percent, and pixels
    pub boxFrom: i32, pub boxColour: i32, pub boxLineColour: i32, pub boxUsed: i32, pub boxShadow: i32, // from: 0 a chosen colour, 1 the colour of the app's icon
    // The mark at an open app
    pub mark: i32, pub markSide: i32, pub markSize: i32, pub markLong: i32, pub markColour: i32, // 0 line, 1 dot, 2 full width, 3 frame, 4 none
    // Movement
    pub motion: i32, // 0 as Windows, 1 quick, 2 calm, 3 springy, 4 off
    pub arrive: i32, // new buttons: 0 grow, 1 rise, 2 fade, 3 pop up, 4 are just there
    pub starting: i32, pub attention: i32, pub press: i32, // starting: 0 bounce, 1 pulse, 2 light, 3 nothing; attention: 0 colour, 1 pulse, 2 hop, 3 shake; press: 0 dip, 1 ripple, 2 nothing
    pub glide: i32, pub startMove: i32, pub roll: i32, // the mark, the Start button, the digits of the clock
    // What moves behind the buttons: see show.cpp
    pub show: i32, pub show1: i32, pub show2: i32, pub showPower: i32, pub showSpeed: i32, pub rest: i32, pub restFull: i32, pub touch: i32, pub everyTick: i32, // rest: stands still on battery; restFull: and while something fills any screen; touch: the mouse changes it
    pub rim: i32, pub rimColour: i32, // light along the edge: 0 none, 1 runs round, 2 breathes, 3 rainbow
    pub follow: i32, pub followColour: i32, pub followHue: i32, pub followSize: i32, pub followPower: i32, pub followStay: i32, // what answers to the mouse on the bar: see follow.cpp; followHue: 0 one colour, 1 changes along the bar, 2 as the mouse moves
    pub clickShow: i32, pub clickHue: i32, pub click1: i32, pub click2: i32, pub clickSize: i32, pub clickSpeed: i32, pub clickButtons: i32, pub clickHop: i32, // what a click on empty space starts: see clicks.cpp; clickHue: 0 the accent colour, 1 two of your own, 2 all of them
    // Clock
    pub time: i32, pub hours: i32, pub seconds: i32, // hours: 0 as Windows, 1 24, 2 12
    pub date: i32, pub dateStyle: i32, pub oneLine: i32, pub dateFirst: i32,
    pub dateFormat: WString,
    pub clockSize: i32, pub clockBold: i32, pub clockAlign: i32, pub clockColour: i32, // 0 right, 1 centre, 2 left
    // Start button
    pub startStyle: i32, pub startSize: i32, pub startColour: i32, // 0 four squares, 1 circle, 2 dots, 3 lines, 4 text, 5 picture
    pub startText: WString, pub startImage: WString,
    // Tray and status
    pub trayIcon: i32, pub trayButton: i32, pub glyph: i32,
    pub network: i32, pub sound: i32, pub battery: i32, pub percent: i32, pub bellCount: i32,
    pub calendar: i32, // the clock opens: 0 what fits, 1 Windows' notifications, 2 our calendar
    pub panel: i32, // the status icons open: 0 what fits, 1 Windows' quick settings, 2 our panel
    pub loadStyle: i32, pub loadColour: i32, // 0 numbers, 1 bars, 2 graph
    // The parts people fill themselves; see own.cpp
    pub own1: WString, pub ownPicture1: WString, pub ownOpen1: WString, pub own2: WString, pub ownPicture2: WString, pub ownOpen2: WString, pub own3: WString, pub ownPicture3: WString, pub ownOpen3: WString,
    pub ownSize: i32, pub ownBold: i32, pub ownColour: i32, pub ownPlates: i32,
    // Mouse
    pub preview: i32, pub previewDelay: i32, pub tips: i32,
    pub click: i32, pub middle: i32, // click: on the window in use, 0 minimizes; middle: 0 another window, 1 close, 2 nothing, 3 minimize, 4 to the next monitor
    pub groupClick: i32, pub lock: i32, // groupClick: several windows, 0 shows all, 1 the next one, 2 the one used last; lock: buttons cannot be dragged
    pub key1: i32, pub key2: i32, pub key3: i32, // what Ctrl + Alt + Shift + 1, 2 and 3 do, see kEmpty; for the whole PC
    pub volumeStep: i32, pub desktopOne: i32, // desktopOne: "show desktop" clears only the monitor of its bar; with one monitor Windows does it
    pub previewSize: i32, pub emptyMiddle: i32, pub startOn: i32, // startOn: the Windows key, 0 at the window in use, 1 at the mouse, 2 main monitor; counts for the whole PC
    pub bring: i32, // a window that shows what was opened from this desktop comes here
    pub comeback: i32, // windows go back when this monitor was off and returns
    pub wheel: i32, pub twice: i32, // wheel: 0 nothing, 1 volume, 2 next window, 3 shows and minimizes the one under the mouse; twice: on empty space, see kEmpty in design.cpp
    // Text
    pub textEdge: i32, // a soft edge that keeps it readable: 0 over pictures and what moves, 1 always, 2 never
    pub font: WString,
    pub fontSize: i32, pub bold: i32,
    // Another look for some hours of the day; counts for the whole PC
    pub nightDesign: WString, // the name of a ready-made design or one of your own; empty: never
    pub nightFrom: i32, pub nightTo: i32,
    pub appDesigns: WString, // "fm.exe=Neon grid;code.exe=...": the look of a bar while that app is the one in use on its monitor
    pub daily: i32, // another design by itself: 1 of the ready-made ones, 2 of your own, 3 of both
    pub dailyStart: i32, // when: 0 every day, 1 each time the PC starts
}
impl Default for Design { fn default() -> Self { Design {
    left: w("start apps"),
    centre: WString::new(),
    right: w("tray status clock bell desktop"),
    edge: 0,
    height: 48,
    length: 100,
    fit: 0,
    away: 0,
    inset: 0,
    reserve: 1,
    autoHide: 0,
    hideDelay: 500,
    hideWhen: 0,
    showDelay: 0,
    none: 0,
    mode: 0,
    back: 0,
    opacity: 100,
    blur: 0,
    solid: 0,
    faint: 100,
    gradient: 0,
    back2: 0,
    image: WString::new(),
    imageFit: 0,
    imageOpacity: 100,
    imageAt: 50,
    imageSpeed: 100,
    imageBlur: 0,
    imageDark: 0,
    imageTint: 0,
    imageDrift: 0,
    buttonPicture: WString::new(),
    buttonPictureOn: 0,
    buttonPictureFit: 0,
    drawing: WString::new(),
    drawingFit: 0,
    drawingAt: 50,
    drawingOpacity: 100,
    corner: 0,
    border: 0,
    borderColour: 0,
    hairline: 1,
    text: 0,
    accent: 0,
    hover: 0,
    active: 0,
    flash: 0,
    badge: 0,
    icon: 24,
    button: 44,
    gap: 4,
    margin: 4,
    buttonCorner: 5,
    labels: 1,
    labelWidth: 160,
    group: 0,
    allMonitors: 0,
    pins: 1,
    iconStyle: 0,
    iconColour: 0,
    dimMinimized: 0,
    sort: 0,
    hidden: WString::new(),
    hoverStyle: 0,
    grow: 25,
    smooth: 1,
    labelText: 0,
    labelsFor: 0,
    badges: 0,
    progress: 1,
    several: 0,
    activeFill: 1,
    plates: 0,
    appBox: 0,
    boxFor: 0,
    boxShape: 0,
    boxFill: 14,
    boxLine: 1,
    boxSpace: 1,
    boxFrom: 0,
    boxColour: 0,
    boxLineColour: 0,
    boxUsed: 0,
    boxShadow: 0,
    mark: 0,
    markSide: 0,
    markSize: 3,
    markLong: 16,
    markColour: 0,
    motion: 1,
    arrive: 0,
    starting: 0,
    attention: 1,
    press: 0,
    glide: 1,
    startMove: 1,
    roll: 1,
    show: 0,
    show1: 0,
    show2: 0,
    showPower: 70,
    showSpeed: 100,
    rest: 1,
    restFull: 0,
    touch: 1,
    everyTick: 0,
    rim: 0,
    rimColour: 0,
    follow: 0,
    followColour: 0,
    followHue: 1,
    followSize: 100,
    followPower: 85,
    followStay: 100,
    clickShow: 1,
    clickHue: 0,
    click1: 0,
    click2: 0,
    clickSize: 100,
    clickSpeed: 100,
    clickButtons: 0,
    clickHop: 1,
    time: 1,
    hours: 0,
    seconds: 0,
    date: 1,
    dateStyle: 0,
    oneLine: 0,
    dateFirst: 0,
    dateFormat: w("ddd d MMM"),
    clockSize: 12,
    clockBold: 0,
    clockAlign: 0,
    clockColour: 0,
    startStyle: 0,
    startSize: 20,
    startColour: 0,
    startText: w("Start"),
    startImage: WString::new(),
    trayIcon: 16,
    trayButton: 28,
    glyph: 16,
    network: 1,
    sound: 1,
    battery: 1,
    percent: 0,
    bellCount: 1,
    calendar: 0,
    panel: 0,
    loadStyle: 0,
    loadColour: 0,
    own1: WString::new(),
    ownPicture1: WString::new(),
    ownOpen1: WString::new(),
    own2: WString::new(),
    ownPicture2: WString::new(),
    ownOpen2: WString::new(),
    own3: WString::new(),
    ownPicture3: WString::new(),
    ownOpen3: WString::new(),
    ownSize: 12,
    ownBold: 0,
    ownColour: 0,
    ownPlates: 0,
    preview: 1,
    previewDelay: 300,
    tips: 1,
    click: 0,
    middle: 0,
    groupClick: 0,
    lock: 0,
    key1: 0,
    key2: 0,
    key3: 0,
    volumeStep: 0,
    desktopOne: 1,
    previewSize: 1,
    emptyMiddle: 0,
    startOn: 0,
    bring: 1,
    comeback: 1,
    wheel: 0,
    twice: 0,
    textEdge: 0,
    font: w("Segoe UI"),
    fontSize: 12,
    bold: 0,
    nightDesign: WString::new(),
    nightFrom: 20,
    nightTo: 7,
    appDesigns: WString::new(),
    daily: 0,
    dailyStart: 0,
} } }
/// `int Design::*`: num!(height), then d.num(f) reads and *d.numMut(f) = 1 writes. Two are equal when they name the same field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub struct Num(pub usize);
/// `std::wstring Design::*`: txt!(font), then d.txt(f) and *d.txtMut(f)
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub struct Txt(pub usize);
#[macro_export] macro_rules! num { ($f:ident) => { { const _: fn(&$crate::common::Design) -> &i32 = |d| &d.$f; $crate::common::Num(std::mem::offset_of!($crate::common::Design, $f)) } } }
#[macro_export] macro_rules! txt { ($f:ident) => { { const _: fn(&$crate::common::Design) -> &$crate::common::WString = |d| &d.$f; $crate::common::Txt(std::mem::offset_of!($crate::common::Design, $f)) } } }
impl Design {
    pub fn num(&self, f: Num) -> i32 { unsafe { *((self as *const _ as *const u8).add(f.0) as *const i32) } }
    pub fn numMut(&mut self, f: Num) -> &mut i32 { unsafe { &mut *((self as *mut _ as *mut u8).add(f.0) as *mut i32) } }
    pub fn txt(&self, f: Txt) -> &WString { unsafe { &*((self as *const _ as *const u8).add(f.0) as *const WString) } }
    pub fn txtMut(&mut self, f: Txt) -> &mut WString { unsafe { &mut *((self as *mut _ as *mut u8).add(f.0) as *mut WString) } }
}

// Every setting once: how it is stored, and how the designer shows it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum FieldType { Number, Toggle, Choice, Colour, Text, Picture, FontName, Parts, Open }
#[derive(Clone, Copy)]
pub struct Field {
    pub type_: FieldType,
    pub key: &'static str,
    pub num: Option<Num>,
    pub str: Option<Txt>,
    pub lo: i32, pub hi: i32,
    pub page: &'static str,
    pub label: &'static str,
    pub choices: &'static str,             // "First|Second", or the unit of a number; "" where C++ has null
    pub when: Option<fn(&Design) -> bool>, // shown only if this holds
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub enum Kind { #[default] None, Start, Search, TaskView, Widgets, Apps, Pin, Window, Tray, Quick, Clock, Bell, Desktop, Icon, Space, Line, Music, Load, Own1, Own2, Own3 }
#[derive(Clone, Copy)] pub struct Part { pub kind: Kind, pub name: &'static str, pub label: &'static str }
#[derive(Clone, Default)] pub struct NamedDesign { pub name: WString, pub about: WString, pub d: Design }
#[derive(Clone)] pub struct BoxStyle { pub name: &'static str, pub d: Design }
#[derive(Clone, Default)] pub struct Designs { pub all: Design, pub own: BTreeMap<WString, Design> } // own: monitors with a design of their own. Methods in design.rs

// ---- render.cpp
#[derive(Clone, Default)]
pub struct Item {
    pub kind: Kind,
    pub rc: RECT,
    pub app: App,            // Pin
    pub hwnd: HWND,          // Window (the one used last, if the button stands for several), Icon
    pub all: Vec<HWND>,      // Window: every window behind the button
    pub id: u32,             // Icon
    pub wide: bool,          // Window: there is room for its title. TRUE at first in C++: use Item::new()
    pub zone: i32, pub part: i32, // which part of the design it belongs to
    pub mon: HMONITOR,       // Pin and Window: of its bar
    pub slot: WString,       // Pin and Window: the app, so that a window takes over the place of its pin
}
impl Item { pub fn new() -> Self { Item { wide: true, ..Default::default() } } }
#[derive(Clone, Default)]
pub struct ItemLook { // what an app button or tray icon shows right now
    pub icon: BitmapPtr, pub badge: BitmapPtr,
    pub title: WString, pub count: WString,
    pub active: bool, pub flash: bool, pub minimized: bool, pub starting: bool,
    pub progress: i32, pub progressState: i32,
}
#[derive(Clone, Default)]
pub struct Scene { // the state of the PC, real or pretended
    pub apps: Vec<Item>, pub icons: Vec<Item>, // pins and windows in order; tray icons that stay visible
    pub look: Option<Rc<dyn Fn(&Item, i32) -> ItemLook>>,
    pub quick: QuickStatus,
    pub fresh: i32,
    pub media: MediaState,
    pub load: LoadState,
    pub now: SYSTEMTIME,
}
// Where one button is drawn right now and what it is doing. Everything here follows the layout with a delay.
#[derive(Clone)]
pub struct Act {
    pub key: WString,
    pub item: Item,
    pub look: ItemLook, // kept, so that a button can still be drawn on its way out
    pub at: f32, pub len: f32, pub toAt: f32, pub toLen: f32, pub vAt: f32, pub vLen: f32, // in pixels, along the space the bar may use
    pub in_: f32, pub glow: f32, pub press: f32, pub on: f32, // 0 to 1: there, under the mouse, pressed, in use
    pub size: f32, pub push: f32, // growing together with its neighbours
    pub gone: bool,               // on its way out
    pub busy: f64, pub wants: f64, pub tap: f64, // seconds since its app was started, since it wants attention, since the click; -1 is no
    pub tapAt: POINT,
    pub text: WString, pub was: WString, // of the clock, now and before
    pub roll: f32,
    pub content: u64, pub drawn: u64, // fingerprints: of what it shows, and of the last picture of it
    pub lo: i32, pub hi: i32,         // the part of the bar that picture took
}
impl Default for Act { fn default() -> Self { Act { key: WString::new(), item: Item::new(), look: ItemLook::default(), at: 0.0, len: 0.0, toAt: 0.0, toLen: 0.0, vAt: 0.0, vLen: 0.0, in_: 1.0, glow: 0.0, press: 0.0, on: 0.0, size: 1.0, push: 0.0, gone: false, busy: -1.0, wants: -1.0, tap: -1.0, tapAt: POINT::default(), text: WString::new(), was: WString::new(), roll: 1.0, content: 0, drawn: 0, lo: 0, hi: 0 } } }
// What answers to the mouse, drawn between the background and the buttons. Places are in units, along the space the bar may use.
#[derive(Clone, Copy, Default)] pub struct Bit { pub x: f32, pub y: f32, pub vx: f32, pub vy: f32, pub age: f32, pub life: f32, pub size: f32, pub seed: i32 }
#[derive(Clone, Default)]
pub struct Follow { // follow.cpp
    pub kind: i32,
    pub in_: bool,
    pub x: f32, pub up: f32, pub speed: f32, // where the effect is, a little behind the mouse; up: from the screen edge
    pub wait: f32,                           // nothing changes for so many seconds, unless the mouse moves
    pub seenX: f32, pub seenUp: f32, pub still: f32, pub fade: f32, pub t: f32, pub way: f32, pub debt: f32, // way: how far the mouse went; debt: bits still to come
    pub heat: Vec<f32>, pub high: Vec<f32>, pub pace: Vec<f32>, // for every few units along the bar: how much the mouse was there; the height and speed of water
    pub bits: Vec<Bit>,
    pub frog: Frog,
}
pub const kMostClicks: usize = 6; // Clicks::kMost
#[derive(Clone, Copy)] pub struct OneClick { pub at: f32, pub across: f32, pub strong: f32, pub age: f64, pub kind: i32, pub seed: i32 } // at: along the space, as BarView::mouse
impl Default for OneClick { fn default() -> Self { OneClick { at: 0.0, across: 0.0, strong: 1.0, age: 0.0, kind: 0, seed: 0 } } }
#[derive(Clone, Default)] pub struct Frog { // up: its feet, in its own squares; lasts: seconds of this leap, 0 while it sits; done: how much of it is over
    pub there: bool, pub left: bool, pub onCat: bool,
    pub x: f32, pub up: f32, pub still: f32, pub from: f32, pub to: f32, pub low: f32, pub arc: f32, pub lasts: f32, pub done: f32,
}
#[derive(Clone, Default)] pub struct Clicks { pub one: [OneClick; kMostClicks], pub n: i32, pub row: i32, pub when: f64 } // clicks.cpp: the clicks whose effects are still to be seen; row: how many came quickly after each other
#[derive(Clone)]
pub struct BarView {
    pub d: Design,
    pub theme: Theme,
    pub dpi: u32,
    pub size: SIZE,
    pub items: Vec<Item>,
    pub hot: i32, pub key: i32, pub down: i32, pub over: i32, // key: where the keyboard is; over: under something dragged in from another program
    pub dropTarget: bool,
    // --- movement: see motion.cpp
    pub space: i32, pub from: i32, // the length it may use, and where in there it starts
    pub bodyAt: f32, pub bodyLen: f32, pub vAt: f32, pub vLen: f32, // on its way there
    pub at: f32, pub len: f32,     // the same, with what growing icons add: this is what is drawn
    pub acts: Vec<Act>,            // one for each item, then those on their way out
    pub markAt: f32, pub markLen: f32, pub markIn: f32, // the mark that glides to the window in use
    pub mouse: f32, pub mouseAcross: f32, pub near_: f32, // for effects that follow the mouse; near_: 0 to 1, it is over the bar
    pub gentle: bool,              // all that moves now is small and slow: 62 pictures a second are enough
    pub stirredAt: f64,            // when the mouse last moved there
    pub left: Vec<(i32, i32)>,     // where buttons were that have just gone, still to be cleaned up
    pub carried: f32,              // where the button that is being dragged is held
    pub carriedOver: i32,          // the button whose place it would take
    pub now: f64,                  // the time of this picture, in seconds
    pub follow: Follow,
    pub clicks: Clicks,
    pub fxLive: bool, pub fxDue: bool, // effects still move; this picture shows them anew
    pub fxAt: f64, pub fxWait: f64,    // when they were last moved; the seconds from there to their next picture
    pub realLength: i32,           // in the preview: the length of the bar on the monitor, if that is longer; 0 otherwise
}
impl Default for BarView { fn default() -> Self { BarView { d: Design::default(), theme: Theme::new(), dpi: 96, size: SIZE::default(), items: vec![], hot: -1, key: -1, down: -1, over: -1, dropTarget: false, space: 0, from: 0, bodyAt: 0.0, bodyLen: 0.0, vAt: 0.0, vLen: 0.0, at: 0.0, len: 0.0, acts: vec![], markAt: 0.0, markLen: 0.0, markIn: 0.0, mouse: 0.0, mouseAcross: -1.0, near_: 0.0, gentle: false, stirredAt: 0.0, left: vec![], carried: 0.0, carriedOver: -1, now: 0.0, follow: Follow::default(), clicks: Clicks::default(), fxLive: false, fxDue: false, fxAt: 0.0, fxWait: 0.0, realLength: 0 } } }
impl BarView {
    pub fn px(&self, v: i32) -> i32 { mulDiv(v, self.dpi as i32, 96) }
    pub fn side(&self) -> bool { self.d.edge >= 2 }
    pub fn stirred(&self) -> bool { (self.near_ > 0.0 && self.near_ < 1.0) || seconds() - self.stirredAt < 0.2 } // what follows the mouse needs more pictures only while it moves
}
#[derive(Clone, Copy)] pub struct DrawTarget { pub px: *mut u32, pub stride: i32, pub clip: RECT }
impl Default for DrawTarget { fn default() -> Self { DrawTarget { px: std::ptr::null_mut(), stride: 0, clip: RECT::default() } } }
// ---- own.cpp
#[derive(Clone, Copy)] pub struct OwnPart { pub text: Txt, pub picture: Txt, pub open: Txt }
#[derive(Clone, Copy, Default)] pub struct MarkPlace { pub at: f32, pub len: f32 }
// ---- show.cpp: what moves behind the buttons
#[derive(Clone, Copy)] pub struct ShowArea { pub px: *mut u32, pub stride: i32, pub w: i32, pub h: i32 } // the bar alone, already with its background; premultiplied colours
// ---- canvas.cpp: keeps the picture of a bar and draws only what changed. Its methods and Drop are in canvas.rs
pub struct BarCanvas {
    pub(crate) dc_: HDC, pub(crate) bmp_: HBITMAP, pub(crate) old_: HGDIOBJ, pub(crate) out_: *mut u32,
    pub(crate) w_: i32, pub(crate) h_: i32,
    pub(crate) back_: Vec<u32>, pub(crate) mix_: Vec<u32>, pub(crate) front_: Vec<u32>, pub(crate) layer_: Vec<u32>,
    pub(crate) fx_: Vec<u32>, // what answers to the mouse: only the part fxAt_ of the picture, and nothing most of the time
    pub(crate) fxAt_: RECT,
    pub(crate) image_: PictureLayer, pub(crate) drawing_: PictureLayer, // only while something moves; else they are part of back_
    pub(crate) bar_: RECT,
    pub(crate) design_: Design,
    pub(crate) theme_: Theme,
    pub(crate) dpi_: u32,
    pub(crate) real_: i32,
    pub(crate) dropTarget_: bool, pub(crate) shown_: bool,
    pub(crate) mark_: [f32; 3],
    pub(crate) rim_: RimKeep,
}
impl Default for BarCanvas { fn default() -> Self { BarCanvas { dc_: HDC::default(), bmp_: HBITMAP::default(), old_: HGDIOBJ::default(), out_: std::ptr::null_mut(), w_: 0, h_: 0, back_: vec![], mix_: vec![], front_: vec![], layer_: vec![], fx_: vec![], fxAt_: RECT::default(), image_: PictureLayer::new(), drawing_: PictureLayer::new(), bar_: RECT::default(), design_: Design::default(), theme_: Theme::new(), dpi_: 0, real_: 0, dropTarget_: false, shown_: false, mark_: [0.0; 3], rim_: RimKeep::default() } } }
impl BarCanvas {
    pub fn dc(&self) -> HDC { self.dc_ }
    pub fn pixels(&self) -> *const u32 { self.out_ }
    pub fn size(&self) -> SIZE { sz(self.w_, self.h_) } // as long as the space for the bar, and with the headroom
    pub fn bar(&self) -> RECT { self.bar_ }             // where in the picture the bar is
}
// ---- frames.cpp
pub const WM_FRAME: u32 = WM_APP + 6;
// ---- popup.cpp
pub type HTHUMBNAIL = isize;
#[derive(Clone, Copy, Default)]
pub struct Took { // how long pictures take, for the log
    pub n: i32,
    pub sum: f64, pub most: f64,
    pub which: i32, // the longest one; the first ones also load icons and fonts
}
impl Took {
    pub const fn new() -> Self { Took { n: 0, sum: 0.0, most: 0.0, which: 0 } }
    pub fn add(&mut self, s: f64) { self.n += 1; self.sum += s; if s > self.most { self.most = s; self.which = self.n; } }
    pub fn each(&self) -> f64 { if self.n != 0 { self.sum / self.n as f64 * 1000.0 } else { 0.0 } }
}

// ---- brush.h's stage, which follow.rs, clicks.rs and show.rs draw on; the tools are in brush.rs
#[derive(Clone, Copy, Default, PartialEq, Debug)] pub struct Tone { pub r: f32, pub g: f32, pub b: f32 } // 0 to 1
#[derive(Clone, Copy)]
pub struct Stage {
    pub px: *mut u32,
    pub stride: i32, pub w: i32, pub h: i32,
    pub side: bool,
    pub edge: i32,
    pub u: f32, pub t: f32, pub power: f32,
    pub one: Tone, pub two: Tone,
    pub light: bool,
    pub mouse: f32, pub near_: f32, // along the bar, and 0 to 1 for how much it counts
    pub clip: RECT,                 // the pixels that dots and streaks may touch
}
