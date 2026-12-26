//! Port of src/design.cpp
use crate::common::*;
use std::sync::OnceLock;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Environment::GetEnvironmentVariableW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::*;

pub static g_designs: L<Designs> = L::new(Designs::default);
pub static g_previewing: G<bool> = G::new(false); // g_designs is what the designer tries out on the bars, not what is saved

// The filters for pickFile, with their \0. In C++ these two are in designer.cpp.
pub static kIcons: &str = "Pictures, icons and programs\0*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.ico;*.exe;*.dll\0All files\0*.*\0";
pub static kPictures: &str = "Pictures, animations and videos\0*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.ico;*.tif;*.tiff;*.webp;*.avif;*.heic;*.mp4;*.m4v;*.mov;*.wmv;*.avi;*.webm;*.mkv\0All files\0*.*\0";

// The C runtime's own, for what people paste: spaces, signs, limits and digits as in C++
extern "C" {
    fn wcstoul(t: *const u16, end: *mut *mut u16, base: i32) -> u32;
    fn _wtoi(t: *const u16) -> i32;
}

// ---- the list of settings ----------------------------------------------------
macro_rules! NUM { ($m:ident, $lo:expr, $hi:expr, $page:expr, $label:expr, $unit:expr, $when:expr) => { Field { type_: FieldType::Number, key: stringify!($m), num: Some(num!($m)), str: None, lo: $lo, hi: $hi, page: $page, label: $label, choices: $unit, when: $when } } }
macro_rules! YES { ($m:ident, $page:expr, $label:expr, $when:expr) => { Field { type_: FieldType::Toggle, key: stringify!($m), num: Some(num!($m)), str: None, lo: 0, hi: 1, page: $page, label: $label, choices: "", when: $when } } }
macro_rules! ONE { ($m:ident, $n:expr, $page:expr, $label:expr, $choices:expr, $when:expr) => { Field { type_: FieldType::Choice, key: stringify!($m), num: Some(num!($m)), str: None, lo: 0, hi: $n - 1, page: $page, label: $label, choices: $choices, when: $when } } }
macro_rules! COL { ($m:ident, $page:expr, $label:expr, $when:expr) => { Field { type_: FieldType::Colour, key: stringify!($m), num: Some(num!($m)), str: None, lo: 0, hi: 0, page: $page, label: $label, choices: "", when: $when } } }
macro_rules! TXT { ($type:ident, $m:ident, $page:expr, $label:expr, $when:expr) => { Field { type_: FieldType::$type, key: stringify!($m), num: None, str: Some(txt!($m)), lo: 0, hi: 0, page: $page, label: $label, choices: "", when: $when } } }

const kEmpty: &str = "Nothing|Shows the desktop|Opens Task Manager|Opens the designer|Opens the settings|Opens Start|Locks the PC|Turns the screens off|Mutes the sound|Moves all windows to the next monitor|Minimizes the windows of its monitor|Moves the window in use to the next monitor";
pub fn forAll(f: &Field) -> bool { f.num == Some(num!(startOn)) || f.num == Some(num!(key1)) || f.num == Some(num!(key2)) || f.num == Some(num!(key3)) || f.page == "Night" }
static kFields: &[Field] = &[
    TXT!(Parts, left, "Layout", "Left", None),
    TXT!(Parts, centre, "Layout", "Centre", None),
    TXT!(Parts, right, "Layout", "Right", None),

    ONE!(edge, 4, "Size and place", "Screen edge", "Bottom|Top|Left|Right", None),
    NUM!(height, 24, 160, "Size and place", "Thickness", "px", None),
    YES!(fit, "Size and place", "Only as long as its contents", None),
    NUM!(length, 30, 100, "Size and place", "Length", "%", Some(|d| d.fit == 0)),
    NUM!(away, 0, 40, "Size and place", "Distance from the edge", "px", None),
    NUM!(inset, 0, 60, "Size and place", "Space at both ends", "px", None),
    YES!(none, "Size and place", "No bar on this monitor", None),
    YES!(reserve, "Size and place", "Maximized windows stop at the bar", Some(|d| d.autoHide == 0)),
    YES!(autoHide, "Size and place", "Hide until the mouse is at the edge", None),
    ONE!(hideWhen, 3, "Size and place", "Hide it", "Always|When a window is in its way|When a window is maximized", Some(|d| d.autoHide != 0)),
    NUM!(showDelay, 0, 2000, "Size and place", "Come out after", "ms", Some(|d| d.autoHide != 0)),
    NUM!(hideDelay, 100, 3000, "Size and place", "Hide after", "ms", Some(|d| d.autoHide != 0)),

    ONE!(mode, 3, "Background", "Colours", "As Windows|Dark|Light", None),
    COL!(back, "Background", "Background", None),
    ONE!(gradient, 3, "Background", "Blend into a second colour", "No|Across|Down", None),
    COL!(back2, "Background", "Second colour", Some(|d| d.gradient != 0)),
    NUM!(opacity, 0, 100, "Background", "Opacity", "%", None),
    YES!(blur, "Background", "Blur what is behind", Some(|d| d.opacity < 100 && d.hoverStyle != 4)),
    NUM!(corner, 0, 60, "Background", "Round corners", "px", None),
    NUM!(border, 0, 6, "Background", "Outline", "px", None),
    COL!(borderColour, "Background", "Outline colour", Some(|d| d.border != 0)),
    YES!(hairline, "Background", "Thin line towards the desktop", Some(|d| d.border == 0)),

    YES!(solid, "Background", "Opaque while a window is maximized", Some(|d| d.opacity < 100)),
    NUM!(faint, 15, 100, "Background", "Strength while the mouse is elsewhere", "%", None),
    TXT!(Picture, image, "Own pictures", "Picture or animation", None),
    ONE!(imageFit, 5, "Own pictures", "How it fits", "Fills the bar|In its own size, repeated|As high as the bar, repeated|As high as the bar, once|Stretched", Some(|d| !d.image.empty())),
    NUM!(imageAt, 0, 100, "Own pictures", "Part that shows, or place", "%", Some(|d| !d.image.empty() && (d.imageFit == 0 || d.imageFit == 3))),
    NUM!(imageOpacity, 5, 100, "Own pictures", "Picture strength", "%", Some(|d| !d.image.empty())),
    NUM!(imageSpeed, 10, 300, "Own pictures", "Animation speed", "%", Some(|d| pictureMoves(&d.image))),
    NUM!(imageDrift, -80, 80, "Own pictures", "Picture slides along", "px/s", Some(|d| !d.image.empty() && (d.imageFit == 1 || d.imageFit == 2))),
    NUM!(imageDark, 0, 90, "Own pictures", "Darken the picture", "%", Some(|d| !d.image.empty())),
    NUM!(imageBlur, 0, 24, "Own pictures", "Blur the picture", "px", Some(|d| !d.image.empty())),
    ONE!(imageTint, 3, "Own pictures", "Colours of the picture", "Its own|Grey|Highlight colour", Some(|d| !d.image.empty())),
    TXT!(Picture, drawing, "Own pictures", "Drawing on the bar", Some(|d| !d.drawing.empty())),
    ONE!(drawingFit, 2, "Own pictures", "Drawing on a longer or shorter bar", "Keeps its shape|Is stretched", Some(|d| !d.drawing.empty())),
    NUM!(drawingAt, 0, 100, "Own pictures", "Place of the drawing", "%", Some(|d| !d.drawing.empty() && d.drawingFit == 0)),
    NUM!(drawingOpacity, 5, 100, "Own pictures", "Drawing strength", "%", Some(|d| !d.drawing.empty())),

    NUM!(icon, 12, 96, "App buttons", "Icon size", "px", None),
    NUM!(button, 20, 120, "App buttons", "Button width", "px", None),
    NUM!(gap, 0, 32, "App buttons", "Space between buttons", "px", None),
    NUM!(margin, 0, 24, "App buttons", "Space around buttons", "px", None),
    NUM!(buttonCorner, 0, 48, "App buttons", "Round corners", "px", None),
    YES!(labels, "App buttons", "Window titles", Some(|d| d.edge < 2)),
    ONE!(labelText, 2, "App buttons", "Titles show", "Window title|Name of the app", Some(|d| d.labels != 0 && d.edge < 2)),
    ONE!(labelsFor, 2, "App buttons", "Titles on", "All windows|The one in use", Some(|d| d.labels != 0 && d.edge < 2)),
    NUM!(labelWidth, 70, 400, "App buttons", "Width with title", "px", Some(|d| d.labels != 0 && d.edge < 2)),
    YES!(group, "App buttons", "One button per app", None),
    YES!(allMonitors, "App buttons", "Show the windows of every monitor", None),
    YES!(pins, "App buttons", "Show pinned apps that are not open", None),
    ONE!(iconStyle, 4, "App buttons", "Icons", "As they are|Grey|One colour|Grey until the mouse comes", None),
    COL!(iconColour, "App buttons", "Icon colour", Some(|d| d.iconStyle == 2)),
    YES!(dimMinimized, "App buttons", "Fade minimized windows", None),
    ONE!(badges, 3, "App buttons", "Unread messages as", "Number|Dot|Nothing", None),
    YES!(progress, "App buttons", "Progress of copies and downloads", None),
    ONE!(several, 4, "App buttons", "Several windows show", "A second mark|A mark for each|Their number|Nothing", Some(|d| d.group != 0)),
    ONE!(sort, 3, "App buttons", "Order of windows without a pin", "As they were opened|Newest first|By the name of the app", None),
    TXT!(Text, hidden, "App buttons", "Never show these (one.exe; two.exe)", None),
    YES!(plates, "App buttons", "Every button has a background", None),
    TXT!(Picture, buttonPicture, "App buttons", "Picture on the buttons", None),
    ONE!(buttonPictureOn, 3, "App buttons", "Picture on", "The window in use|Open apps|All apps", Some(|d| !d.buttonPicture.empty())),
    ONE!(buttonPictureFit, 2, "App buttons", "Picture on a button", "Fills it|Is stretched", Some(|d| !d.buttonPicture.empty())),

    ONE!(appBox, 8, "App boxes", "Box around each app", "None|Filled|Outline|Filled with an outline|Glass|Raised|Neon|Corners only", None),
    ONE!(boxFor, 3, "App boxes", "Around", "Every app|Open apps|The app in use", Some(|d| d.appBox != 0)),
    ONE!(boxShape, 6, "App boxes", "Shape", "Round corners|Square|Pill|Cut corners|Slanted|Tab", Some(|d| d.appBox != 0)),
    NUM!(boxSpace, 0, 10, "App boxes", "Space around the box", "px", Some(|d| d.appBox != 0)),
    ONE!(boxFrom, 2, "App boxes", "Colour", "My choice|From the app's icon", Some(|d| d.appBox != 0)),
    COL!(boxColour, "App boxes", "Box colour", Some(|d| d.appBox != 0 && d.boxFrom == 0)),
    COL!(boxUsed, "App boxes", "Colour of the app in use", Some(|d| d.appBox != 0)),
    NUM!(boxFill, 0, 100, "App boxes", "Fill strength", "%", Some(|d| d.appBox != 0 && d.appBox != 2)),
    NUM!(boxLine, 1, 6, "App boxes", "Line thickness", "px", Some(|d| d.appBox > 1)),
    COL!(boxLineColour, "App boxes", "Line colour", Some(|d| d.appBox > 1 && d.appBox != 5)),
    YES!(boxShadow, "App boxes", "Shadow below", Some(|d| d.appBox != 0)),
    ONE!(hoverStyle, 6, "Effects", "Under the mouse", "Highlight|Grow|Lift|Nothing|Grow with the neighbours|A light that follows the mouse", None),
    NUM!(grow, 5, 100, "Effects", "Grow by", "%", Some(|d| d.hoverStyle == 1 || d.hoverStyle == 4)),
    YES!(smooth, "Effects", "Smooth movement", Some(|d| d.hoverStyle != 3)),
    COL!(hover, "Effects", "Highlight colour", None),
    YES!(activeFill, "Effects", "Highlight the window in use", None),
    COL!(active, "Effects", "Window in use", Some(|d| d.activeFill != 0)),
    COL!(flash, "Effects", "App that wants attention", None),
    ONE!(mark, 5, "Effects", "Mark at open apps", "Line|Dot|Full width|Frame|None", None),
    ONE!(markSide, 2, "Effects", "Mark position", "Screen side|Desktop side", Some(|d| d.mark < 3)),
    NUM!(markSize, 1, 12, "Effects", "Mark thickness", "px", Some(|d| d.mark < 4)),
    NUM!(markLong, 4, 60, "Effects", "Mark length", "px", Some(|d| d.mark == 0)),
    COL!(markColour, "Effects", "Mark colour", Some(|d| d.mark < 4)),

    ONE!(show, 14, "Animation", "Behind the buttons", "Nothing|Flowing colours|Northern lights|Waves|Stars|Snow|Rain|Fireflies|Lava|Neon grid|Falling code|Dances to the sound|Fire|Bubbles", None),
    COL!(show1, "Animation", "First colour", Some(|d| d.show != 0)),
    COL!(show2, "Animation", "Second colour", Some(|d| d.show != 0)),
    NUM!(showPower, 5, 100, "Animation", "Strength", "%", Some(|d| d.show != 0)),
    ONE!(rim, 4, "Animation", "Light along the edge", "None|Runs round|Breathes|Rainbow", None),
    COL!(rimColour, "Animation", "Its colour", Some(|d| d.rim == 1 || d.rim == 2)),
    ONE!(follow, 15, "Animation", "Follows the mouse", "Nothing|Light|Comet|Water|Sparks|Grass|Dots|Columns|Lightning|Fire|Bubbles|Colours the whole bar|Rusty the cat|Kumek the frog|Rusty and Kumek", None),
    ONE!(followHue, 3, "Animation", "Its colours", "One colour|Change along the bar|Change as the mouse moves", Some(|d| d.follow != 0 && d.follow < 12)),
    COL!(followColour, "Animation", "Its colour ", Some(|d| d.follow != 0 && (d.followHue == 0 || d.follow >= 12))),
    NUM!(followSize, 40, 250, "Animation", "Its size", "%", Some(|d| d.follow != 0 && d.follow != 11)),
    NUM!(followPower, 10, 100, "Animation", "Its strength", "%", Some(|d| d.follow != 0)),
    NUM!(followStay, 20, 400, "Animation", "How long its trail stays", "%", Some(|d| d.follow != 0 && d.follow != 8 && d.follow < 12)),
    ONE!(clickShow, 13, "Animation", "A click on empty space", "Nothing|Ripple|Sparks|Confetti|Wave along the bar|Lightning|Water|Bouncing balls|Pixels|Hearts|Ink|Whirl|Another one every time", Some(|d| d.motion != 4)),
    ONE!(clickHue, 3, "Animation", "Colours of the click", "The accent colour|Two of your own|All colours", Some(|d| d.motion != 4 && d.clickShow != 0)),
    COL!(click1, "Animation", "The click's first colour", Some(|d| d.motion != 4 && d.clickShow != 0 && d.clickHue == 1)),
    COL!(click2, "Animation", "The click's second colour", Some(|d| d.motion != 4 && d.clickShow != 0 && d.clickHue == 1)),
    NUM!(clickSize, 40, 200, "Animation", "Size of the click", "%", Some(|d| d.motion != 4 && d.clickShow != 0)),
    NUM!(clickSpeed, 30, 200, "Animation", "Speed of the click", "%", Some(|d| d.motion != 4 && d.clickShow != 0)),
    YES!(clickHop, "Animation", "Buttons hop when it reaches them", Some(|d| d.motion != 4 && d.clickShow != 0 && (d.clickShow < 3 || (d.clickShow > 3 && d.clickShow < 7) || d.clickShow > 10))),
    YES!(clickButtons, "Animation", "Clicks on buttons do it too", Some(|d| d.motion != 4 && d.clickShow != 0)),
    NUM!(showSpeed, 10, 300, "Animation", "Speed", "%", Some(|d| d.show != 0 || d.rim != 0)),
    YES!(touch, "Animation", "It reacts to the mouse", Some(|d| d.show != 0)),
    YES!(restFull, "Animation", "Stand still during games and full-screen video", Some(|d| movesBehind(d) || answers(d))),
    YES!(rest, "Animation", "Stand still on battery", Some(|d| movesBehind(d) || answers(d))),
    ONE!(motion, 5, "Animation", "Buttons move", "As Windows|Quickly|Calmly|Like on springs|Not at all", None),
    YES!(everyTick, "Animation", "More than 120 pictures a second on faster monitors", Some(|d| d.motion != 4)),
    ONE!(arrive, 5, "Animation", "New buttons", "Grow|Rise from the edge|Fade in|Pop up|Are just there", Some(|d| d.motion != 4)),
    ONE!(starting, 4, "Animation", "While an app starts", "Its icon bounces|Its icon pulses|A light runs round it|Nothing", Some(|d| d.motion != 4)),
    ONE!(attention, 4, "Animation", "An app that wants attention", "Colour only|Pulses|Hops|Shakes", Some(|d| d.motion != 4)),
    ONE!(press, 3, "Animation", "A click", "Presses the icon|Makes a ripple|Shows nothing", Some(|d| d.motion != 4)),
    YES!(glide, "Animation", "The mark glides to the window in use", Some(|d| d.motion != 4 && d.mark != 4)),
    YES!(startMove, "Animation", "The Start button moves under the mouse", Some(|d| d.motion != 4 && d.startStyle != 4)),
    YES!(roll, "Animation", "The digits of the clock roll", Some(|d| d.motion != 4)),

    YES!(time, "Clock", "Time", None),
    ONE!(hours, 3, "Clock", "Hours", "As Windows|24|12", Some(|d| d.time != 0)),
    YES!(seconds, "Clock", "Seconds", Some(|d| d.time != 0)),
    YES!(date, "Clock", "Date", None),
    ONE!(dateStyle, 4, "Clock", "Date style", "Short|Long|2026-12-24|Own", Some(|d| d.date != 0)),
    TXT!(Text, dateFormat, "Clock", "Own style (d, MMM, yyyy)", Some(|d| d.date != 0 && d.dateStyle == 3)),
    YES!(oneLine, "Clock", "On one line", Some(|d| d.time != 0 && d.date != 0)),
    YES!(dateFirst, "Clock", "Date before the time", Some(|d| d.time != 0 && d.date != 0)),
    NUM!(clockSize, 8, 48, "Clock", "Text size", "px", None),
    YES!(clockBold, "Clock", "Bold", None),
    ONE!(clockAlign, 3, "Clock", "Align", "Right|Centre|Left", None),
    COL!(clockColour, "Clock", "Colour", None),
    ONE!(calendar, 3, "Clock", "The clock opens", "What fits the monitor|Windows' notifications|A calendar", None),

    ONE!(startStyle, 6, "Start button", "Look", "Squares|Circle|Dots|Lines|Text|Picture", None),
    TXT!(Text, startText, "Start button", "Text", Some(|d| d.startStyle == 4)),
    TXT!(Picture, startImage, "Start button", "Picture", Some(|d| d.startStyle == 5)),
    NUM!(startSize, 8, 96, "Start button", "Size", "px", None),
    COL!(startColour, "Start button", "Colour", Some(|d| d.startStyle != 5)),

    NUM!(trayIcon, 10, 48, "Tray and extras", "Tray icon size", "px", None),
    NUM!(trayButton, 18, 72, "Tray and extras", "Space per icon", "px", None),
    NUM!(glyph, 10, 40, "Tray and extras", "Status icon size", "px", None),
    YES!(network, "Tray and extras", "Network", None),
    YES!(sound, "Tray and extras", "Sound", None),
    YES!(battery, "Tray and extras", "Battery", None),
    YES!(percent, "Tray and extras", "Volume and battery as numbers", None),
    ONE!(panel, 3, "Tray and extras", "Status icons open", "What fits the monitor|Windows' quick settings|A panel for sound and network", None),
    YES!(bellCount, "Tray and extras", "Number on the bell", None),
    ONE!(loadStyle, 3, "Tray and extras", "Processor and memory as", "Numbers|Bars|Graph", Some(|d| hasPart(d, Kind::Load))),
    COL!(loadColour, "Tray and extras", "Processor and memory", Some(|d| hasPart(d, Kind::Load) && d.loadStyle != 0)),

    TXT!(Text, own1, "Own parts", "First: text", None),
    TXT!(Picture, ownPicture1, "Own parts", "First: picture", None),
    TXT!(Open, ownOpen1, "Own parts", "First: a click opens", None),
    TXT!(Text, own2, "Own parts", "Second: text", None),
    TXT!(Picture, ownPicture2, "Own parts", "Second: picture", None),
    TXT!(Open, ownOpen2, "Own parts", "Second: a click opens", None),
    TXT!(Text, own3, "Own parts", "Third: text", None),
    TXT!(Picture, ownPicture3, "Own parts", "Third: picture", None),
    TXT!(Open, ownOpen3, "Own parts", "Third: a click opens", None),
    NUM!(ownSize, 8, 48, "Own parts", "Text size", "px", None),
    YES!(ownBold, "Own parts", "Bold", None),
    COL!(ownColour, "Own parts", "Text colour", None),
    YES!(ownPlates, "Own parts", "Show them as buttons", None),

    YES!(preview, "Mouse and clicks", "Preview of the window under the mouse", None),
    ONE!(previewSize, 4, "Mouse and clicks", "Size of previews", "Small|Normal|Large|Very large", Some(|d| d.preview != 0)),
    NUM!(previewDelay, 50, 2000, "Mouse and clicks", "Preview after", "ms", Some(|d| d.preview != 0)),
    YES!(tips, "Mouse and clicks", "Names under the mouse", None),
    ONE!(click, 2, "Mouse and clicks", "Click on the window in use", "Minimizes it|Nothing", None),
    ONE!(middle, 5, "Mouse and clicks", "Middle click on an app", "Opens another window|Closes the window|Nothing|Minimizes the window|Moves it to the next monitor", None),
    ONE!(groupClick, 3, "Mouse and clicks", "Click on an app with several windows", "Shows all of them|Goes to the next one|Goes to the one used last", Some(|d| d.group != 0)),
    ONE!(wheel, 4, "Mouse and clicks", "Mouse wheel over the bar", "Nothing|Volume|Next window|Shows or minimizes the window under it", None),
    ONE!(twice, 12, "Mouse and clicks", "Double click on empty space", kEmpty, None),
    ONE!(emptyMiddle, 12, "Mouse and clicks", "Middle click on empty space", kEmpty, None),
    ONE!(key1, 12, "Mouse and clicks", "Ctrl + Alt + Shift + 1", kEmpty, None),
    ONE!(key2, 12, "Mouse and clicks", "Ctrl + Alt + Shift + 2", kEmpty, None),
    ONE!(key3, 12, "Mouse and clicks", "Ctrl + Alt + Shift + 3", kEmpty, None),
    YES!(lock, "Mouse and clicks", "Buttons cannot be dragged", None),
    ONE!(volumeStep, 3, "Mouse and clicks", "Volume per step of the wheel", "2%|4%|10%", None),
    YES!(desktopOne, "Mouse and clicks", "Show desktop clears only its own monitor", None),
    ONE!(startOn, 3, "Mouse and clicks", "The Windows key opens Start", "Where the window in use is|Where the mouse is|On the main monitor", None),
    YES!(bring, "Mouse and clicks", "Open files from the desktop on its monitor", None),
    YES!(comeback, "Mouse and clicks", "Windows return with this monitor", None),

    TXT!(FontName, font, "Text and colours", "Font", None),
    NUM!(fontSize, 8, 32, "Text and colours", "Text size", "px", None),
    YES!(bold, "Text and colours", "Bold", None),
    ONE!(textEdge, 3, "Text and colours", "Edge around texts", "Over pictures|Always|Never", None),
    COL!(text, "Text and colours", "Text and symbols", None),
    COL!(accent, "Text and colours", "Accent", None),
    COL!(badge, "Text and colours", "Badges", None),

    TXT!(Text, nightDesign, "Night", "Design at night", None),
    TXT!(Text, appDesigns, "Night", "Designs for single apps (one.exe=Neon grid)", None),
    ONE!(daily, 4, "Night", "Another design by itself", "Off|Ready-made ones|My own ones|All of them", None),
    ONE!(dailyStart, 2, "Night", "Another design comes", "Every day|A random one each time the PC starts", Some(|d| d.daily != 0)),
    NUM!(nightFrom, 0, 23, "Night", "From", "h", Some(|d| !d.nightDesign.empty())),
    NUM!(nightTo, 0, 23, "Night", "Until", "h", Some(|d| !d.nightDesign.empty())),
];
pub fn designFields() -> &'static [Field] { kFields }

pub fn same(a: &Design, b: &Design) -> bool {
    for f in designFields() {
        if match (f.num, f.str) { (Some(n), _) => a.num(n) != b.num(n), (_, Some(t)) => a.txt(t) != b.txt(t), _ => false } { return false; }
    }
    true
}

// ---- as text -------------------------------------------------------------------
const kHead: &str = "rustybar design 1";
pub const kDesigns: &str = ".rustybar"; // the ending of their files
pub const kStandard: &str = "RustyBar"; // the name of the standard one
fn standard() -> &'static Design { static standard: OnceLock<Design> = OnceLock::new(); standard.get_or_init(Design::default) }
pub fn designText(d: &Design) -> WString {
    let standard = standard();
    let mut t = w(kHead) + "\r\n";
    for f in designFields() {
        if let Some(s) = f.str { if d.txt(s) != standard.txt(s) { t += f.key; t += "="; t += oneLine(d.txt(s)); t += "\r\n"; } continue; }
        let Some(n) = f.num else { continue };
        if d.num(n) == standard.num(n) { continue; }
        let v = if f.type_ == FieldType::Colour { format!("#{:08X}", d.num(n)) } else { format!("{}", d.num(n)) };
        t += f.key; t += "="; t += v; t += "\r\n";
    }
    t
}

// How long a text may be. Nobody types that much, but the lists of apps can grow, and those end with a whole entry.
const kMostText: usize = 1000;
const kMostList: usize = 20000;
fn isList(f: &Field) -> bool { f.str == Some(txt!(hidden)) || f.str == Some(txt!(appDesigns)) }
fn shortened(f: &Field, v: WString) -> WString {
    let most = if isList(f) { kMostList } else { kMostText };
    if v.size() <= most { return v; }
    logf!("the text of {} has {} characters, {} were kept", f.key, v.size(), most);
    let t = v.substrn(0, most);
    let end = if isList(f) { t.rfindc(';') } else { NPOS };
    if end == NPOS { t } else { t.substrn(0, end) }
}
// A blank at the end of a text on the bar is there on purpose
fn keepsBlanks(f: &Field) -> bool { f.type_ == FieldType::Text && (f.page == "Own parts" || f.str == Some(txt!(startText)) || f.str == Some(txt!(dateFormat))) }
// Accepts anything a person may paste, so every value is brought into its range.
fn setField(d: &mut Design, key: &WString, mut v: WString) {
    for f in designFields() {
        if *key != f.key { continue; }
        if !keepsBlanks(f) { while !v.empty() && v.back() <= b' ' as u16 { v.pop_back(); } }
        if f.type_ == FieldType::Parts { v = zoneText(&partsOf(&v)); }
        if let Some(s) = f.str { *d.txtMut(s) = shortened(f, v.clone()); }
        else if let Some(n) = f.num {
            let z = v.z();
            if f.type_ == FieldType::Colour { *d.numMut(n) = unsafe { wcstoul(z.as_ptr().add((z[0] == b'#' as u16) as usize), std::ptr::null_mut(), 16) } as i32; }
            else { *d.numMut(n) = max(f.lo, min(f.hi, unsafe { _wtoi(z.as_ptr()) })); }
        }
    }
}
// Where the design begins, and whether MultiBar wrote it. At the start of a line if there is one: the same words can be in a text of its own
fn headOf(text: &WString) -> (usize, bool) {
    for a in [(lineOf(text, kHead, 0), lineOf(text, kOldHead, 0)), (text.find(kHead, 0), text.find(kOldHead, 0))] {
        if a.0 != NPOS || a.1 != NPOS { return if a.0 <= a.1 { (a.0, false) } else { (a.1, true) }; } // NPOS is the largest number
    }
    (NPOS, false)
}
pub fn isDesign(text: &WString) -> bool { headOf(text).0 != NPOS }
pub fn readDesign(text: &WString, d: &mut Design) -> bool {
    let (mut a, old) = headOf(text);
    if a == NPOS { return false; }
    *d = Design::default();
    while a < text.size() {
        let mut b = text.findc('\n', a);
        if b == NPOS { b = text.size(); }
        let mut line = text.substrn(a, b - a);
        while !line.empty() && line.back() == b'\r' as u16 { line.pop_back(); }
        let e = line.findc('=', 0);
        if e != NPOS { setField(d, &line.substrn(0, e), line.substr(e + 1)); }
        a = b + 1;
    }
    if old { oldDesignNames(d); }
    // One part cannot be in two places.
    let mut seen: Vec<Kind> = vec![];
    for z in [&mut d.left, &mut d.centre, &mut d.right] {
        let mut keep: Vec<Kind> = vec![];
        for k in partsOf(z) {
            let many = k == Kind::Space || k == Kind::Line;
            if !many && seen.contains(&k) { continue; }
            seen.push(k);
            keep.push(k);
        }
        *z = zoneText(&keep);
    }
    true
}

// ---- parts ---------------------------------------------------------------------
static kParts: &[Part] = &[
    Part { kind: Kind::Start, name: "start", label: "Start" },
    Part { kind: Kind::Search, name: "search", label: "Search" },
    Part { kind: Kind::TaskView, name: "taskview", label: "Task view" },
    Part { kind: Kind::Widgets, name: "widgets", label: "Widgets" },
    Part { kind: Kind::Apps, name: "apps", label: "Apps" },
    Part { kind: Kind::Tray, name: "tray", label: "Tray icons" },
    Part { kind: Kind::Quick, name: "status", label: "Status" },
    Part { kind: Kind::Clock, name: "clock", label: "Clock" },
    Part { kind: Kind::Bell, name: "bell", label: "Bell" },
    Part { kind: Kind::Music, name: "music", label: "Music buttons" },
    Part { kind: Kind::Load, name: "load", label: "Processor and memory" },
    Part { kind: Kind::Desktop, name: "desktop", label: "Show desktop" },
    Part { kind: Kind::Own1, name: "own1", label: "Own part 1" },
    Part { kind: Kind::Own2, name: "own2", label: "Own part 2" },
    Part { kind: Kind::Own3, name: "own3", label: "Own part 3" },
    Part { kind: Kind::Space, name: "space", label: "Space" },
    Part { kind: Kind::Line, name: "line", label: "Line" },
];
pub fn parts() -> &'static [Part] { kParts }
pub fn partsOf(zone: &WString) -> Vec<Kind> {
    let mut v = vec![];
    let mut a = 0;
    while a < zone.size() && v.len() < 40 {
        let mut b = zone.findc(' ', a);
        if b == NPOS { b = zone.size(); }
        for p in parts() { if zone.isAt(a, b - a, p.name) { v.push(p.kind); } }
        a = b + 1;
    }
    v
}
pub fn zoneText(v: &[Kind]) -> WString {
    let mut t = WString::new();
    for k in v { for p in parts() { if p.kind == *k { if !t.empty() { t += " "; } t += p.name; } } }
    t
}
pub fn hasPart(d: &Design, k: Kind) -> bool {
    for z in [&d.left, &d.centre, &d.right] { for o in partsOf(z) { if o == k { return true; } } }
    false
}
pub fn setPart(d: &mut Design, k: Kind, on: bool) {
    if hasPart(d, k) == on { return; }
    for (i, z) in [&mut d.left, &mut d.centre, &mut d.right].into_iter().enumerate() {
        let mut v = partsOf(z);
        if !on { v.retain(|o| *o != k); }
        else if k == Kind::Bell { if i == 2 { let at = v.iter().position(|o| *o == Kind::Desktop).unwrap_or(v.len()); v.insert(at, k); } } // only on the right
        else { // Search, Task view and Widgets go between Start and the apps
            if let Some(apps) = v.iter().position(|o| *o == Kind::Apps) { v.insert(apps, k); }
        }
        *z = zoneText(&v);
    }
    if on && !hasPart(d, k) { let t = w(if d.left.empty() { "" } else { " " }) + zoneText(&[k]); d.left += t; }
}
// Ready-made designs are looks. What clicks do and what somebody put into the own parts stays,
// unless the look has something to say about it.
pub fn keepWhole(d: &mut Design, now: &Design) {
    for f in designFields() {
        if !forAll(f) && f.str != Some(txt!(hidden)) { continue; }
        if let Some(n) = f.num { *d.numMut(n) = now.num(n); } else if let Some(s) = f.str { *d.txtMut(s) = now.txt(s).clone(); }
    }
}
pub fn dressed(look: &Design, now: &Design) -> Design {
    let standard = standard();
    let mut d = look.clone();
    for f in designFields() {
        let habit = f.page == "Mouse and clicks";
        let own = f.page == "Own parts" && f.str.is_some();
        if let (true, Some(n)) = (habit, f.num) { if d.num(n) == standard.num(n) { *d.numMut(n) = now.num(n); } }
        if let (true, Some(s)) = (own, f.str) { if d.txt(s).empty() { *d.txtMut(s) = now.txt(s).clone(); } }
    }
    d.none = now.none;
    keepWhole(&mut d, now);
    d
}

// ---- ready-made ones ------------------------------------------------------------
const fn c(argb: u32) -> i32 { argb as i32 }
pub fn readyDesigns() -> &'static [NamedDesign] {
    static v: OnceLock<Vec<NamedDesign>> = OnceLock::new();
    v.get_or_init(makeReady)
}
fn makeReady() -> Vec<NamedDesign> {
    let mut v: Vec<NamedDesign> = vec![];
    let mut add = |name: &str, about: &str, change: fn(&mut Design)| {
        let mut n = NamedDesign { name: w(name), about: w(about), d: Design::default() };
        change(&mut n.d);
        v.push(n);
    };
    add(kStandard, "The standard bar", |_| {});
    add("Windows 11", "Centred icons, no titles", |d| {
        d.left = w("widgets"); d.centre = w("start search taskview apps"); d.labels = 0; d.group = 1; d.clickShow = 0;
    });
    // The ones that move
    add("Northern lights", "Green curtains over a night sky", |d| {
        d.mode = 1; d.back = c(0xFF070B18); d.back2 = c(0xFF0B1530); d.gradient = 2; d.accent = c(0xFF52F5B0); d.text = c(0xFFF1FFF9); d.show = 2; d.showPower = 85; d.showSpeed = 80;
        d.away = 8; d.inset = 8; d.corner = 18; d.border = 1; d.borderColour = c(0x4052F5B0); d.height = 54; d.icon = 28; d.button = 46; d.left = WString::new(); d.centre = w("start apps");
        d.labels = 0; d.group = 1; d.hoverStyle = 5; d.active = c(0x38FFFFFF); d.buttonCorner = 12; d.mark = 1; d.markSize = 5; d.motion = 2; d.startStyle = 1; d.starting = 2; d.clickShow = 10; d.clickHue = 1; d.click1 = c(0xFF52F5B0); d.click2 = c(0xFF7A5CFF);
    });
    add("Magnifying dock", "Icons grow around the mouse", |d| {
        d.left = WString::new(); d.centre = w("start apps line tray status clock"); d.right = WString::new(); d.fit = 1; d.away = 8; d.inset = 10; d.height = 62; d.icon = 40; d.button = 50; d.margin = 6;
        d.corner = 22; d.border = 1; d.borderColour = c(0x50FFFFFF); d.opacity = 72; d.labels = 0; d.group = 1; d.hoverStyle = 4; d.grow = 60; d.motion = 3; d.arrive = 3;
        d.attention = 2; d.activeFill = 0; d.mark = 1; d.markSize = 5; d.startSize = 32; d.clickShow = 7;
    });
    add("Neon grid", "Back to the eighties", |d| {
        d.mode = 1; d.back = c(0xFF12061F); d.back2 = c(0xFF1E0A33); d.gradient = 2; d.accent = c(0xFFFF2BD6); d.text = c(0xFFE9FBFF); d.show = 9; d.showPower = 80; d.height = 58; d.icon = 28;
        d.button = 48; d.labels = 0; d.group = 1; d.hairline = 0; d.hover = c(0x4000E5FF); d.active = c(0x50FF2BD6); d.buttonCorner = 8; d.mark = 3; d.markSize = 2; d.markColour = c(0xFF00E5FF);
        d.left = w("start"); d.centre = w("apps"); d.startStyle = 3; d.startColour = c(0xFFFF2BD6); d.clockBold = 1; d.hoverStyle = 2; d.badge = c(0xFF7C3AED); d.press = 1; d.clickShow = 4;
    });
    add("Equalizer", "Moves with what you hear", |d| {
        d.mode = 1; d.back = c(0xFF08080C); d.show = 11; d.show1 = c(0xFF00E5FF); d.show2 = c(0xFFFF2BD6); d.showPower = 85; d.accent = c(0xFF00E5FF); d.text = c(0xFFFFFFFF); d.height = 52; d.icon = 26;
        d.button = 46; d.labels = 0; d.group = 1; d.hairline = 0; d.buttonCorner = 23; d.active = c(0x40FFFFFF); d.mark = 1; d.markSize = 5; d.startStyle = 2; d.hoverStyle = 1; d.grow = 20; d.clickShow = 8;
    });
    add("Deep space", "Stars, near and far", |d| {
        d.mode = 1; d.back = c(0xFF05060F); d.back2 = c(0xFF140B2E); d.gradient = 1; d.show = 4; d.show1 = c(0xFF6FA8FF); d.show2 = c(0xFFC77DFF); d.showPower = 100; d.accent = c(0xFFB7A6FF);
        d.text = c(0xFFF0EDFF); d.labels = 0; d.group = 1; d.hairline = 0; d.left = w("clock"); d.centre = w("start apps"); d.right = w("tray status bell desktop"); d.clockAlign = 2;
        d.hoverStyle = 5; d.startStyle = 1; d.startMove = 1; d.active = c(0x33B7A6FF); d.buttonCorner = 10; d.motion = 2; d.clickShow = 11;
    });
    add("Winter", "It snows on the bar", |d| {
        d.mode = 1; d.back = c(0xFF14304C); d.back2 = c(0xFF3A6E98); d.gradient = 2; d.show = 5; d.showPower = 90; d.showSpeed = 80; d.accent = c(0xFFBFE6FF); d.text = c(0xFFFFFFFF); d.height = 54;
        d.icon = 28; d.button = 46; d.labels = 0; d.group = 1; d.hairline = 0; d.left = WString::new(); d.centre = w("start apps"); d.buttonCorner = 14; d.hover = c(0x38FFFFFF); d.active = c(0x55FFFFFF);
        d.mark = 1; d.markSize = 5; d.hoverStyle = 2; d.motion = 2; d.arrive = 1; d.clickShow = 2; d.clickHue = 1; d.click1 = c(0xFFFFFFFF); d.click2 = c(0xFFBFE6FF);
    });
    add("Christmas Eve", "Red, green, gold and snow", |d| {
        d.mode = 1; d.back = c(0xFF7A0F1C); d.back2 = c(0xFF0E4A2C); d.gradient = 1; d.show = 5; d.showPower = 80; d.accent = c(0xFFFFD166); d.text = c(0xFFFFF8E7); d.border = 1;
        d.borderColour = c(0xFFD9A441); d.away = 6; d.inset = 8; d.corner = 16; d.height = 54; d.icon = 28; d.button = 46; d.labels = 0; d.group = 1; d.left = WString::new(); d.centre = w("start apps");
        d.rim = 1; d.rimColour = c(0xFFFFD166); d.showSpeed = 60; d.hoverStyle = 2; d.attention = 2; d.arrive = 3; d.badge = c(0xFFC8102E); d.active = c(0x40FFFFFF); d.startColour = c(0xFFFFD166); d.clickShow = 3;
    });
    add("Lava lamp", "Slow, warm and round", |d| {
        d.mode = 1; d.back = c(0xFF23050F); d.back2 = c(0xFF3C0A18); d.gradient = 2; d.show = 8; d.showPower = 75; d.showSpeed = 70; d.accent = c(0xFFFFC145); d.text = c(0xFFFFF3E3); d.away = 8;
        d.inset = 12; d.corner = 30; d.height = 60; d.icon = 30; d.button = 48; d.fit = 1; d.left = WString::new(); d.centre = w("start apps line tray status clock"); d.right = WString::new(); d.labels = 0; d.group = 1;
        d.buttonCorner = 24; d.hover = c(0x40FFFFFF); d.active = c(0x66200408); d.startStyle = 1; d.startColour = c(0xFFFFE3B0); d.mark = 1; d.markSize = 5; d.markColour = c(0xFFFFFFFF); d.motion = 3; d.hoverStyle = 1; d.clickShow = 10;
    });
    add("Campfire", "Glowing embers", |d| {
        d.mode = 1; d.back = c(0xFF120A07); d.show = 12; d.showPower = 85; d.accent = c(0xFFFFA552); d.text = c(0xFFFFEFDD); d.hairline = 0; d.height = 52; d.icon = 26; d.button = 46; d.labels = 0;
        d.group = 1; d.buttonCorner = 10; d.active = c(0x4DFFFFFF); d.hoverStyle = 5; d.startStyle = 3; d.markColour = c(0xFFFFE0A3); d.motion = 2; d.clickShow = 2;
    });
    add("Aquarium", "Bubbles on their way up", |d| {
        d.mode = 1; d.back = c(0xFF04233D); d.back2 = c(0xFF063A52); d.gradient = 2; d.show = 13; d.showPower = 90; d.accent = c(0xFF6FF0F2); d.text = c(0xFFEFFEFF); d.away = 6; d.inset = 6; d.corner = 26;
        d.border = 1; d.borderColour = c(0x506FF0F2); d.height = 54; d.icon = 28; d.button = 46; d.labels = 0; d.group = 1; d.left = w("start"); d.centre = w("apps"); d.buttonCorner = 22;
        d.hoverStyle = 2; d.press = 1; d.mark = 1; d.markSize = 5; d.startStyle = 1; d.arrive = 1; d.motion = 3; d.clickShow = 6;
    });
    add("Rainy night", "Calm, dark and wet", |d| {
        d.mode = 1; d.back = c(0xFF0E1620); d.back2 = c(0xFF1B2B3D); d.gradient = 2; d.opacity = 88; d.show = 6; d.showPower = 90; d.accent = c(0xFF8FB9E8); d.text = c(0xFFE4EEF8); d.labelWidth = 170;
        d.mark = 2; d.markSize = 2; d.hoverStyle = 5; d.motion = 2; d.hairline = 0; d.active = c(0x30A8CBF0); d.clickShow = 5;
    });
    add("Fireflies", "A garden in summer", |d| {
        d.mode = 1; d.back = c(0xFF0A1710); d.back2 = c(0xFF14291C); d.gradient = 2; d.show = 7; d.showPower = 100; d.accent = c(0xFFFFE066); d.text = c(0xFFF4FBEF); d.labels = 0; d.group = 1; d.hairline = 0;
        d.left = w("start apps"); d.hoverStyle = 5; d.mark = 1; d.markSize = 5; d.buttonCorner = 16; d.active = c(0x30FFE066); d.startStyle = 2; d.motion = 2; d.arrive = 2; d.clickShow = 2;
    });
    add("Falling code", "Green letters on black", |d| {
        d.mode = 1; d.back = c(0xFF000300); d.show = 10; d.showPower = 58; d.accent = c(0xFF39FF6A); d.text = c(0xFFC9FFD6); d.font = w("Consolas"); d.iconStyle = 2; d.iconColour = c(0xFF39FF6A); d.buttonCorner = 0;
        d.mark = 3; d.markSize = 1; d.hover = c(0x3339FF6A); d.active = c(0x2639FF6A); d.hairline = 0; d.startStyle = 4; d.startText = w(">_"); d.startSize = 18; d.starting = 1; d.seconds = 1;
        d.oneLine = 1; d.date = 0; d.attention = 3; d.badge = c(0xFF0B7A2B); d.clickShow = 8;
    });
    add("Liquid colours", "One colour runs into the next", |d| {
        d.mode = 1; d.back = c(0xFF5B2A86); d.show = 1; d.show1 = c(0xFFFF6B6B); d.show2 = c(0xFF6A5CFF); d.showPower = 100; d.accent = c(0xFFFFFFFF); d.text = c(0xFFFFFFFF); d.away = 8; d.inset = 8; d.corner = 20;
        d.labels = 0; d.group = 1; d.left = WString::new(); d.centre = w("start apps"); d.height = 52; d.button = 46; d.hover = c(0x40FFFFFF); d.active = c(0x5AFFFFFF); d.buttonCorner = 14; d.mark = 1; d.markSize = 5;
        d.hoverStyle = 1; d.hairline = 0; d.badge = c(0xFF1E1240); d.clickShow = 10; d.clickHue = 2;
    });
    add("Seaside", "Light, with slow waves", |d| {
        d.mode = 2; d.back = c(0xFFFFFBF2); d.back2 = c(0xFFEAF7FB); d.gradient = 2; d.show = 3; d.show1 = c(0xFF57C4E5); d.show2 = c(0xFFA8E6CF); d.showPower = 65; d.showSpeed = 70; d.accent = c(0xFF0B7FAB);
        d.text = c(0xFF17343F); d.labels = 0; d.group = 1; d.height = 54; d.icon = 28; d.button = 46; d.buttonCorner = 16; d.left = WString::new(); d.centre = w("start apps"); d.hover = c(0x70FFFFFF); d.active = c(0xB0FFFFFF);
        d.mark = 1; d.markSize = 5; d.motion = 2; d.hairline = 0; d.clickShow = 6;
    });
    add("Rainbow edge", "Black, with a ring of colours", |d| {
        d.mode = 1; d.back = c(0xFF0B0B0F); d.rim = 3; d.away = 8; d.inset = 8; d.corner = 18; d.labels = 0; d.group = 1; d.left = w("start"); d.centre = w("apps"); d.accent = c(0xFFFFFFFF); d.hoverStyle = 5;
        d.buttonCorner = 12; d.mark = 1; d.markSize = 5; d.height = 52; d.starting = 2; d.press = 1; d.clickShow = 1; d.clickHue = 2;
    });
    add("Meadow", "Grass grows where the mouse goes", |d| {
        d.mode = 2; d.back = c(0xFFCDEBFA); d.back2 = c(0xFFF3FBEF); d.gradient = 2; d.follow = 5; d.followHue = 0; d.followStay = 200; d.followPower = 100; d.accent = c(0xFF3E8E41); d.text = c(0xFF1F3B24);
        d.labels = 0; d.group = 1; d.height = 54; d.icon = 28; d.button = 46; d.buttonCorner = 14; d.left = WString::new(); d.centre = w("start apps"); d.hover = c(0x60FFFFFF); d.active = c(0xA0FFFFFF); d.hairline = 0;
    });
    add("Storm", "Lightning at the mouse, in the rain", |d| {
        d.mode = 1; d.back = c(0xFF0A0D18); d.back2 = c(0xFF1A2036); d.gradient = 2; d.show = 6; d.showPower = 55; d.follow = 8; d.followHue = 0; d.followColour = c(0xFF8FA8FF); d.accent = c(0xFF9DB4FF); d.text = c(0xFFE8EEFF);
        d.labels = 0; d.group = 1; d.hairline = 0; d.height = 50; d.press = 1;
    });
    add("Cat on the bar", "Rusty runs after the mouse, then sleeps", |d| {
        d.mode = 1; d.back = c(0xFF241C2E); d.back2 = c(0xFF37283F); d.gradient = 2; d.follow = 12; d.followPower = 100; d.accent = c(0xFFFFB266); d.text = c(0xFFFFF1E0); d.hairline = 0; d.height = 52; d.buttonCorner = 10;
        d.labels = 0; d.group = 1; d.mark = 1; d.markSize = 5; d.hoverStyle = 2;
    });
    add("Frog pond", "Kumek hops after the mouse and catches flies", |d| {
        d.mode = 1; d.back = c(0xFF0C2B33); d.back2 = c(0xFF14463F); d.gradient = 2; d.follow = 13; d.followPower = 100; d.accent = c(0xFF9BE36B); d.text = c(0xFFEFFBE8); d.hairline = 0; d.height = 52; d.buttonCorner = 16;
        d.labels = 0; d.group = 1; d.mark = 1; d.markSize = 5; d.hoverStyle = 2; d.clickShow = 6;
    });
    add("Best friends", "Rusty and Kumek, together", |d| {
        d.mode = 2; d.back = c(0xFFFFF1DC); d.back2 = c(0xFFE3F3D3); d.gradient = 2; d.follow = 14; d.followPower = 100; d.accent = c(0xFFD9772B); d.text = c(0xFF3B2A1C); d.hairline = 0; d.height = 54; d.buttonCorner = 14;
        d.labels = 0; d.group = 1; d.hover = c(0x70FFFFFF); d.active = c(0xB0FFFFFF); d.mark = 1; d.markSize = 5; d.hoverStyle = 2;
    });
    add("Paint", "Black, and the mouse colours it", |d| {
        d.mode = 1; d.back = c(0xFF07070A); d.follow = 1; d.followHue = 1; d.followStay = 300; d.followSize = 130; d.accent = c(0xFFFFFFFF); d.text = c(0xFFFFFFFF); d.labels = 0; d.group = 1; d.left = WString::new(); d.centre = w("start apps");
        d.hoverStyle = 1; d.hairline = 0; d.mark = 1; d.markSize = 5; d.height = 52;
    });
    // The ones that stay calm
    add("Windows 10", "Square, full-width marks", |d| {
        d.left = w("start search taskview apps"); d.height = 40; d.margin = 0; d.gap = 0; d.button = 48; d.labels = 0; d.group = 1;
        d.buttonCorner = 0; d.mark = 2; d.markSize = 2; d.mode = 1; d.back = c(0xFF101010); d.hairline = 0; d.startSize = 16; d.clickShow = 0;
    });
    add("Classic", "Grey, raised, with titles", |d| {
        d.mode = 2; d.back = c(0xFFC0C0C0); d.back2 = c(0xFFD8D8D8); d.gradient = 2; d.height = 36; d.margin = 4; d.buttonCorner = 0; d.gap = 3; d.icon = 16;
        d.plates = 1; d.active = c(0xFFFFFFFF); d.hover = c(0x60FFFFFF); d.mark = 4; d.startStyle = 4; d.startText = w("Start"); d.startSize = 14;
        d.startColour = c(0xFF000000); d.font = w("Tahoma"); d.border = 1; d.borderColour = c(0xFF808080); d.right = w("line tray status clock bell");
        d.oneLine = 1; d.date = 0; d.clickShow = 0;
    });
    add("Coloured boxes", "Each app in the colour of its icon", |d| {
        d.mode = 1; d.back = c(0xFF14161C); d.labels = 0; d.group = 1; d.button = 50; d.gap = 5; d.height = 54; d.margin = 4; d.left = w("start"); d.centre = w("apps"); d.buttonCorner = 11;
        d.appBox = 3; d.boxFrom = 1; d.boxFill = 24; d.boxSpace = 1; d.mark = 1; d.markSize = 4; d.hoverStyle = 2; d.hairline = 0;
    });
    add("Tabs", "Open apps as tabs with titles", |d| {
        d.mode = 1; d.back = c(0xFF1B1D23); d.margin = 0; d.gap = 2; d.buttonCorner = 9; d.appBox = 3; d.boxShape = 5; d.boxFor = 1; d.boxFill = 16; d.boxSpace = 4; d.mark = 4; d.hairline = 0;
    });
    add("Dock", "Floating, icons grow", |d| {
        d.left = WString::new(); d.centre = w("start line apps line tray status clock"); d.right = WString::new(); d.fit = 1; d.away = 8; d.inset = 8; d.height = 64; d.icon = 40;
        d.button = 52; d.margin = 6; d.corner = 20; d.border = 1; d.labels = 0; d.group = 1; d.opacity = 80; d.blur = 1; d.hoverStyle = 1; d.grow = 30;
        d.activeFill = 0; d.mark = 1; d.markSize = 5; d.startSize = 28;
    });
    add("Top line", "A slim bar at the top", |d| {
        d.edge = 1; d.height = 30; d.margin = 2; d.icon = 16; d.button = 32; d.labels = 0; d.group = 1; d.left = w("start apps"); d.centre = w("clock");
        d.right = w("tray status bell"); d.oneLine = 1; d.dateStyle = 3; d.clockAlign = 1; d.clockBold = 1; d.startSize = 14; d.markLong = 10; d.markSize = 2;
        d.trayButton = 24;
    });
    add("Islands", "Floating and see-through", |d| {
        d.opacity = 0; d.away = 6; d.inset = 6; d.plates = 1; d.buttonCorner = 14; d.hairline = 0; d.margin = 2; d.gap = 6; d.labels = 0; d.button = 48;
        d.centre = w("start apps"); d.left = WString::new(); d.group = 1; d.mark = 1; d.markSize = 4;
    });
    add("Glass", "Blurred and see-through", |d| {
        d.opacity = 45; d.blur = 1; d.left = WString::new(); d.centre = w("start apps"); d.labels = 0; d.group = 1; d.hairline = 1;
    });
    add("Quiet", "Grey icons, nothing extra", |d| {
        d.left = WString::new(); d.centre = w("apps"); d.right = w("clock"); d.date = 0; d.iconStyle = 1; d.labels = 0; d.group = 1; d.height = 40; d.icon = 20; d.margin = 3;
        d.button = 38; d.hairline = 0; d.markSize = 2; d.markLong = 8; d.dimMinimized = 1; d.clickShow = 0;
    });
    add("Neon", "Dark blue with bright edges", |d| {
        d.mode = 1; d.back = c(0xFF0B1026); d.back2 = c(0xFF2A0F3D); d.gradient = 1; d.accent = c(0xFF00E5FF); d.text = c(0xFFE6F7FF); d.border = 1;
        d.borderColour = c(0xFF7C3AED); d.hover = c(0x3300E5FF); d.active = c(0x55FF2BD6); d.mark = 3; d.markSize = 2; d.markColour = c(0xFFFF2BD6); d.buttonCorner = 10;
        d.startStyle = 1; d.away = 6; d.inset = 6; d.corner = 14; d.labels = 0; d.seconds = 1; d.badge = c(0xFFFF2BD6); d.clickShow = 5;
    });
    add("Sunset", "Warm colours", |d| {
        d.mode = 1; d.back = c(0xFF7A1F3D); d.back2 = c(0xFFC8553D); d.gradient = 1; d.accent = c(0xFFFFD166); d.hover = c(0x40FFFFFF); d.active = c(0x5AFFFFFF);
        d.text = c(0xFFFFF4E6); d.startStyle = 2; d.hairline = 0; d.labels = 0; d.left = w("start"); d.centre = w("apps"); d.buttonCorner = 12; d.clickShow = 9;
    });
    add("Paper", "Light and round", |d| {
        d.mode = 2; d.back = c(0xFFFBF7EF); d.text = c(0xFF3B342A); d.accent = c(0xFFB4532A); d.away = 8; d.inset = 6; d.corner = 24; d.border = 1;
        d.borderColour = c(0xFFE3D9C6); d.buttonCorner = 18; d.startStyle = 3; d.length = 80; d.labels = 0; d.group = 1; d.hoverStyle = 2;
    });
    add("Big and clear", "Large icons and text", |d| {
        d.height = 80; d.icon = 44; d.button = 72; d.labelWidth = 260; d.fontSize = 18; d.clockSize = 20; d.clockBold = 1; d.trayIcon = 26; d.trayButton = 44;
        d.glyph = 26; d.startSize = 38; d.markSize = 5; d.markLong = 32; d.mode = 1; d.back = c(0xFF000000); d.text = c(0xFFFFFFFF); d.accent = c(0xFFFFD400);
    });
    add("Compact", "Small, many windows fit", |d| {
        d.height = 32; d.icon = 16; d.button = 28; d.margin = 2; d.gap = 2; d.labelWidth = 130; d.fontSize = 11; d.clockSize = 11; d.oneLine = 1; d.startSize = 14;
        d.trayButton = 22; d.trayIcon = 14; d.glyph = 14; d.markSize = 2;
    });
    v
}

// ---- files -----------------------------------------------------------------------
fn designsDir() -> WString {
    let d = dataDir() + "\\designs";
    unsafe { let _ = CreateDirectoryW(&d.h(), None); }
    d + "\\"
}
/// The name of its file for a design of that name
pub fn designFile(n: &WString) -> WString {
    let mut n = n.clone();
    let not = w("\\/:*?\"<>|");
    for c in n.iter_mut() { if *c < 32 || not.contains(c) { *c = b'_' as u16; } }
    while !n.empty() && (n.back() == b' ' as u16 || n.back() == b'.' as u16) { n.pop_back(); }
    n.substrn(0, 60)
}
pub fn savedDesigns() -> Vec<NamedDesign> { savedDesignsAll().0 }
pub fn savedDesignsAll() -> (Vec<NamedDesign>, bool) { // false: one of them cannot be read now
    let (mut v, mut all) = (vec![], true);
    let mut fd = WIN32_FIND_DATAW::default();
    let dir = designsDir();
    unsafe {
        let Ok(f) = FindFirstFileW(&(&dir + "*" + kDesigns).h(), &mut fd) else { return (v, all) };
        loop {
            let mut n = NamedDesign::default();
            let file = WString::upTo0(&fd.cFileName);
            n.name = file.substrn(0, file.size().wrapping_sub(9));
            match readBytes(&(&dir + &file), true) { Ok(b) => if readDesign(&wide(&b), &mut n.d) { v.push(n); }, Err(_) => all = false }
            if FindNextFileW(f, &mut fd).is_err() { break; }
        }
        let _ = FindClose(f);
    }
    (v, all)
}
pub fn goodDesignName(name: &WString) -> bool { !designFile(name).empty() }
pub fn designSaved(name: &WString) -> bool { goodDesignName(name) && fileIsThere(&(designsDir() + designFile(name) + kDesigns)) } // there is one with that name
pub fn saveDesign(name: &WString, d: &Design) -> bool { goodDesignName(name) && writeBytes(&(designsDir() + designFile(name) + kDesigns), &narrow(&designText(d)), true) }
pub fn deleteDesign(name: &WString) { unsafe { let _ = DeleteFileW(&(designsDir() + designFile(name) + kDesigns).h()); } }

pub fn appLooks(t: &WString) -> Vec<(WString, WString)> {
    let mut v = vec![];
    let mut a = 0;
    while a < t.size() {
        let e = min(t.findc(';', a), t.size());
        let is = t.findc('=', a);
        if is < e && is > a && is + 1 < e { v.push((lower(t.substrn(a, is - a)), t.substrn(is + 1, e - is - 1))); }
        a = e + 1;
    }
    v
}
// The look with that name, or none. Files are read again now and then: this is asked for every two seconds.
static g_namedAt: G<u64> = G::new(0);
fn lookNamed(name: &WString) -> Option<Rc<Design>> {
    static all: G<BTreeMap<WString, Rc<Design>>> = G::new(BTreeMap::new());
    let tick = || unsafe { GetTickCount64() };
    if all.get().is_empty() || tick() - g_namedAt.v() > 30000 {
        g_namedAt.set(tick());
        let mut now = BTreeMap::new();
        for d in savedDesigns() { now.insert(d.name, Rc::new(d.d)); }
        for d in readyDesigns() { now.insert(d.name.clone(), Rc::new(d.d.clone())); }
        all.set(now);
    }
    let look = all.get().get(name).cloned();
    look
}
// ---- another design each time the PC starts
// It is remembered in a part of the registry that Windows forgets when somebody signs out or shuts down, but not in sleep. The time
// since the start would not do: after shutting down with "fast startup" it goes on counting.
fn sessionKey() -> WString { w("Software\\") + APP_NAME + if unsafe { GetEnvironmentVariableW(windows::core::w!("RUSTYBAR_HOME"), None) } != 0 { ".TestSession" } else { ".Session" } }
static g_random: G<(i32, WString)> = G::new((0, WString::new())); // which kind of designs, and the one that was picked
pub fn looksForget() { g_random.set((0, WString::new())); g_namedAt.set(0); } // look them up again: the settings can have picked another, or saved one
fn randomDesign(kind: i32) -> Option<Rc<Design>> {
    if g_random.get().0 != kind {
        let mut buf = [0u16; 200];
        let mut size = std::mem::size_of_val(&buf) as u32;
        let had = unsafe { RegGetValueW(HKEY_CURRENT_USER, &sessionKey().h(), windows::core::w!("Design"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) } == ERROR_SUCCESS;
        let t = WString::upTo0(&buf); // "1=Neon grid"
        if had && t.starts(&ws!("{}=", kind)) { g_random.set((kind, t.substr(2))); }
    }
    let (of, name) = g_random.copy();
    if of == kind { if let Some(look) = lookNamed(&name) { return Some(look); } }
    lookNamed(&randomPick(kind))
}
pub fn randomPick(kind: i32) -> WString { // returns its name; empty when there is none of that kind
    use std::hash::{BuildHasher, Hasher};
    let mut names: Vec<WString> = vec![];
    if kind != 2 { names.extend(readyDesigns().iter().map(|d| d.name.clone())); }
    if kind != 1 { names.extend(savedDesigns().into_iter().map(|d| d.name)); }
    let file = dataDir() + "\\random.txt"; // the one before, so that it is never the same twice
    let last = readText(&file);
    if names.len() > 1 { names.retain(|n| *n != last); }
    let chance = std::collections::hash_map::RandomState::new().build_hasher().finish() as usize;
    let name = if names.is_empty() { WString::new() } else { names.swap_remove(chance % names.len()) };
    g_random.set((kind, name.clone()));
    g_namedAt.set(0); // it can be a new one
    if name.empty() { return name; }
    writeText(&file, &name);
    let t = (ws!("{}=", kind) + &name).z();
    unsafe {
        let mut k = HKEY::default();
        if RegCreateKeyExW(HKEY_CURRENT_USER, &sessionKey().h(), None, PCWSTR::null(), REG_OPTION_VOLATILE, KEY_SET_VALUE, None, &mut k, None) == ERROR_SUCCESS {
            let _ = RegSetValueExW(k, windows::core::w!("Design"), None, REG_SZ, Some(std::slice::from_raw_parts(t.as_ptr() as *const u8, t.len() * 2)));
            let _ = RegCloseKey(k);
        }
    }
    name
}
// design.txt: the design for all monitors, then one block per monitor that has its own.
const kMonitor: &str = "monitor: ";
pub fn lineOf(t: &WString, start: &str, from: usize) -> usize { // where a line begins that way. The same words can be in a text somebody wrote
    let mut a = t.find(start, from);
    while a != NPOS && a != 0 && t[a - 1] != b'\n' as u16 { a = t.find(start, a + 1); }
    a
}
impl Designs {
    pub fn of(&self, monitor: &WString) -> &Design { self.own.get(monitor).unwrap_or(&self.all) }
    pub fn now(&self, monitor: &WString, exe: &WString) -> Design { // exe: of the window in use there, or empty
        let day = self.of(monitor);
        let all = &self.all;
        let mut look: Option<Rc<Design>> = None;
        let mut app = false;
        if !exe.empty() && !all.appDesigns.empty() {
            for a in appLooks(&all.appDesigns) { if a.0 == *exe { look = lookNamed(&a.1); if look.is_some() { app = true; break; } } }
        }
        let t = unsafe { GetLocalTime() };
        let hour = t.wHour as i32;
        let in_ = !all.nightDesign.empty() && all.nightFrom != all.nightTo && (if all.nightFrom < all.nightTo { hour >= all.nightFrom && hour < all.nightTo } else { hour >= all.nightFrom || hour < all.nightTo });
        if look.is_none() && in_ { look = lookNamed(&all.nightDesign); }
        if look.is_none() && !in_ && all.daily != 0 && all.dailyStart != 0 { look = randomDesign(all.daily); }
        else if look.is_none() && !in_ && all.daily != 0 {
            static own: G<Vec<NamedDesign>> = G::new(Vec::new());
            static at: G<u64> = G::new(0);
            let tick = || unsafe { GetTickCount64() };
            if at.v() == 0 || tick() - at.v() > 30000 { at.set(tick()); own.set(savedDesigns()); }
            let ready = readyDesigns();
            let mine = own.get();
            let first = if all.daily == 2 { 0 } else { ready.len() };
            let n = first + if all.daily == 1 { 0 } else { mine.len() };
            if n != 0 {
                let i = daysBetween(&SYSTEMTIME { wYear: 2020, wMonth: 1, wDay: 1, ..Default::default() }, &SYSTEMTIME { wYear: t.wYear, wMonth: t.wMonth, wDay: t.wDay, ..Default::default() }) as usize % n;
                look = Some(Rc::new(if i < first { ready[i].d.clone() } else { mine[i - first].d.clone() }));
            }
        }
        let Some(look) = look else { return day.clone() };
        let mut d = dressed(&look, day);
        d.edge = day.edge; // windows should not have to move twice a day
        d.autoHide = day.autoHide;
        d.reserve = day.reserve;
        d.none = day.none;
        if app { // and nothing may jump when another window comes to the front
            d.height = day.height;
            d.away = day.away;
            d.blur = day.blur;
        }
        d
    }
    pub fn edit(&mut self, monitor: &WString) -> &mut Design {
        if self.own.contains_key(monitor) { self.own.get_mut(monitor).unwrap() } else { &mut self.all }
    }
    // What the bars show: the design that is being tried out, but only while the window of the designer is there.
    // Without it the saved one counts, so nothing stays if that window ends in a way nobody planned.
    pub fn loadShown(&mut self) {
        let t = if designerWindow().0.is_null() { Err(No::Missing) } else { readBytes(&previewFile(), true) };
        if t == Err(No::Busy) { return; } // what they show stays
        let t = t.map_or_else(|_| WString::new(), |b| wide(&b));
        g_previewing.set(!t.empty());
        if t.empty() { self.load(); } else { *self = Designs::parse(&t); }
    }
    pub fn savePreview(&self) -> bool {
        let mut d = self.clone();
        d.all.daily = 0; // these would show another design instead
        d.all.nightDesign = WString::new();
        d.all.appDesigns = WString::new();
        writeText(previewFile(), d.text())
    }
    pub fn load(&mut self) -> bool { // false: the file is there but cannot be read, and what is here stays
        *self = match keptRead("design.txt") { Kept::Busy => return false, Kept::Text(t) => Designs::parse(&t), _ => Designs::before() };
        true
    }
    fn before() -> Designs { // up to 0.7 the few choices were in settings.txt
        let mut d = Designs::default();
        let (all, cfg) = (&mut d.all, g_cfg.get());
        all.labels = cfg.labels as i32;
        all.group = cfg.group as i32;
        all.autoHide = cfg.autoHide as i32;
        setPart(all, Kind::Search, cfg.search);
        setPart(all, Kind::TaskView, cfg.taskView);
        setPart(all, Kind::Widgets, cfg.widgets);
        setPart(all, Kind::Bell, cfg.bell);
        if cfg.centre { std::mem::swap(&mut all.left, &mut all.centre); }
        d
    }
    pub fn parse(t: &WString) -> Designs {
        let mut all = Designs::default();
        let mut a = 0;
        let mut monitor = WString::new();
        // Up to 0.18 this was off unless somebody switched it on. A file from then that has it on for all bars but not for one means that one:
        // since then only "off" is written, so such a line is never one of ours.
        const kOne: &str = "desktopOne=";
        let onThen = lineOf(&t.substrn(0, lineOf(t, kMonitor, 0)), "desktopOne=1", 0) != NPOS;
        while a != NPOS {
            let b = lineOf(t, kMonitor, a);
            let mut d = Design::default();
            let one = t.substrn(a, if b == NPOS { b } else { b - a });
            if readDesign(&one, &mut d) {
                if onThen && !monitor.empty() && lineOf(&one, kOne, 0) == NPOS { d.desktopOne = 0; }
                if monitor.empty() { all.all = d; }
                else { all.own.insert(monitor.clone(), d); }
            }
            if b == NPOS { break; }
            let from = b + kMonitor.len();
            a = t.findc('\n', from);
            monitor = t.substrn(from, if a == NPOS { a } else { a - from });
            while !monitor.empty() && monitor.back() <= b' ' as u16 { monitor.pop_back(); }
        }
        all
    }
    pub fn text(&self) -> WString {
        let mut t = designText(&self.all);
        for (id, d) in &self.own { t += w(kMonitor) + oneLine(id) + "\r\n" + designText(d); }
        t
    }
    pub fn save(&self) -> bool { keptWrite("design.txt", &self.text()) }
}
fn previewFile() -> WString { dataDir() + "\\preview.txt" }
pub fn endPreview() { unsafe { let _ = DeleteFileW(&previewFile().h()); } }
pub fn designerWindow() -> HWND { unsafe { FindWindowW(windows::core::w!("RustyBar.Designer"), None).unwrap_or_default() } }

pub fn appsCentred(d: &Design) -> bool {
    for k in partsOf(&d.centre) { if k == Kind::Apps { return true; } }
    false
}
pub fn centreApps(d: &mut Design) { // everything on the left side moves to the centre, or back
    let back = appsCentred(d);
    let (from, to) = if back { (&mut d.centre, &mut d.left) } else { (&mut d.left, &mut d.centre) };
    let gap = if to.empty() || from.empty() { "" } else { " " };
    *to += gap;
    *to += &*from;
    from.clear();
}

// ---- monitors --------------------------------------------------------------------
static g_ids: G<BTreeMap<WString, WString>> = G::new(BTreeMap::new()); // Windows needs long to answer, and it is asked every few seconds
pub fn stableIdsForget() { g_ids.get().clear(); }
pub fn stableId(device: &WString) -> WString {
    static since: G<u64> = G::new(0);
    let tick = || unsafe { GetTickCount64() };
    if tick() - since.v() > 15000 { since.set(tick()); g_ids.get().clear(); }
    if let Some(it) = g_ids.get().get(device) { return it.clone(); }
    // \\.\DISPLAY1 can swap between restarts; the interface name follows the actual screen.
    let mut d = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
    if unsafe { EnumDisplayDevicesW(&device.h(), 0, &mut d, 1 /* EDD_GET_DEVICE_INTERFACE_NAME */) }.as_bool() && d.DeviceID[0] != 0 {
        let id = WString::upTo0(&d.DeviceID);
        g_ids.get().insert(device.clone(), id.clone());
        return id;
    }
    device.clone()
}

// ---- colours -----------------------------------------------------------------------
fn regDword(key: &str, name: &str, def: u32) -> u32 {
    let (mut v, mut n) = (def, 4u32);
    unsafe { let _ = RegGetValueW(HKEY_CURRENT_USER, &w(key).h(), &w(name).h(), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut n)); }
    v
}
pub fn colourOf(c: i32) -> Color { Color(c as u32) }
// With "Transparency effects" off in Windows' settings, a blurred window becomes solid black.
pub fn blurs(d: &Design) -> bool {
    static looked: G<u64> = G::new(0);
    static on: G<bool> = G::new(true);
    let tick = || unsafe { GetTickCount64() };
    if looked.v() == 0 || tick() - looked.v() > 2000 {
        looked.set(tick());
        on.set(regDword("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "EnableTransparency", 1) != 0);
    }
    on.v() && d.blur != 0 && d.opacity < 100 && d.hoverStyle != 4 // icons that grow out of the bar need a window larger than it, and Windows blurs all of a window
}
fn lightness(c: Color) -> f64 { // as the eye sees it, 0 to 1
    let part = |v: i32| { let x = v as f64 / 255.0; if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } };
    0.2126 * part(c.GetR()) + 0.7152 * part(c.GetG()) + 0.0722 * part(c.GetB())
}
fn contrast(a: Color, b: Color) -> f64 {
    let (x, y) = (lightness(a), lightness(b));
    if x > y { (x + 0.05) / (y + 0.05) } else { (y + 0.05) / (x + 0.05) }
}
fn readableOn(mut c: Color, back: Color) -> Color { // a colour that hardly shows is moved towards white or black
    if contrast(c, back) >= 3.0 { return c; }
    let to = if lightness(back) < 0.18 { 255 } else { 0 };
    let mut i = 0;
    while i < 20 && contrast(c, back) < 5.0 {
        let step = |v: i32| (v + (to - v) / 8) as u8 as i32;
        c = Color::argb(c.GetA(), step(c.GetR()), step(c.GetG()), step(c.GetB()));
        i += 1;
    }
    c
}
pub fn themeOf(d: &Design) -> Theme {
    if let Some(k) = contrastNow() { // high contrast: only colours that somebody has chosen in Windows
        let ref_ = |c: Color| COLORREF(c.GetR() as u32 | (c.GetG() as u32) << 8 | (c.GetB() as u32) << 16);
        return Theme { bg: k.back, bg2: k.back, hover: k.tint(), active: k.tint(), text: k.text, dim: k.text, accent: k.mark, flash: k.tint(), border: k.text, line: k.text, badge: k.mark, textRef: ref_(k.text), light: contrastOf(k.back, Color::rgb(0, 0, 0)) > 4.5 };
    }
    let light = d.mode == 2 || (d.mode == 0 && regDword("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "SystemUsesLightTheme", 0) != 0);
    let ac = regDword("Software\\Microsoft\\Windows\\DWM", "AccentColor", 0xFFD47800); // ABGR
    let accent = Color::rgb((ac & 255) as i32, (ac >> 8 & 255) as i32, (ac >> 16 & 255) as i32);
    let argb = Color::argb;
    let rgb = Color::rgb;
    let mut t = if light {
        Theme { bg: rgb(238, 238, 238), bg2: rgb(210, 214, 222), hover: argb(150, 255, 255, 255), active: argb(230, 255, 255, 255), text: rgb(27, 27, 27),
                dim: argb(120, 90, 90, 90), accent, flash: argb(255, 244, 178, 102), border: argb(90, 128, 128, 128), line: argb(90, 128, 128, 128), badge: accent, textRef: COLORREF(0), light: true }
    } else {
        Theme { bg: rgb(32, 32, 32), bg2: rgb(52, 56, 70), hover: argb(22, 255, 255, 255), active: argb(38, 255, 255, 255), text: rgb(255, 255, 255),
                dim: argb(140, 200, 200, 200), accent, flash: argb(255, 150, 84, 20), border: argb(90, 160, 160, 160), line: argb(90, 128, 128, 128), badge: accent, textRef: COLORREF(0), light: false }
    };
    if d.accent != 0 { t.badge = colourOf(d.accent); t.accent = t.badge; }
    if d.back != 0 { t.bg = colourOf(d.back | c(0xFF000000)); }
    if d.back2 != 0 { t.bg2 = colourOf(d.back2 | c(0xFF000000)); }
    if d.accent == 0 { t.accent = readableOn(t.accent, t.bg); } // Windows' own accent can be as dark as the bar
    if d.text != 0 { t.text = colourOf(d.text); t.dim = argb(130, t.text.GetR(), t.text.GetG(), t.text.GetB()); }
    let mut bright = if d.text != 0 || !isKept(&d.image) || d.imageOpacity < 60 || d.imageFit == 3 { -1 } else { pictureLight(&d.image) };
    if bright >= 0 { // letters that can be read on the picture
        let of = |c: Color| (c.GetR() * 77 + c.GetG() * 150 + c.GetB() * 29) >> 8;
        if d.imageTint == 2 { bright = bright * of(t.accent) / 255; }
        bright = (bright * (100 - d.imageDark) / 100 * d.imageOpacity + of(t.bg) * (100 - d.imageOpacity)) / 100;
        if bright > 165 { t.text = rgb(27, 27, 27); t.dim = argb(120, 90, 90, 90); t.hover = argb(24, 0, 0, 0); t.active = argb(46, 0, 0, 0); t.flash = argb(255, 244, 178, 102); }
        else if bright < 110 { t.text = rgb(255, 255, 255); t.dim = argb(140, 200, 200, 200); t.hover = argb(28, 255, 255, 255); t.active = argb(52, 255, 255, 255); t.flash = argb(255, 150, 84, 20); }
    }
    if d.hover != 0 { t.hover = colourOf(d.hover); }
    if d.active != 0 { t.active = colourOf(d.active); }
    if d.flash != 0 { t.flash = colourOf(d.flash); }
    if d.borderColour != 0 { t.border = colourOf(d.borderColour); }
    if d.badge != 0 { t.badge = colourOf(d.badge); }
    t.textRef = COLORREF(t.text.GetR() as u32 | (t.text.GetG() as u32) << 8 | (t.text.GetB() as u32) << 16);
    t
}
