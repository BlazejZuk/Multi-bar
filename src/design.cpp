#include "design.h"

Designs g_designs;

// ---- the list of settings ----------------------------------------------------
#define NUM(m, lo, hi, page, label, unit, when) {Field::Number, L## #m, &Design::m, nullptr, lo, hi, page, label, unit, when}
#define YES(m, page, label, when) {Field::Toggle, L## #m, &Design::m, nullptr, 0, 1, page, label, L"", when}
#define ONE(m, n, page, label, choices, when) {Field::Choice, L## #m, &Design::m, nullptr, 0, n - 1, page, label, choices, when}
#define COL(m, page, label, when) {Field::Colour, L## #m, &Design::m, nullptr, 0, 0, page, label, L"", when}
#define TXT(type, m, page, label, when) {Field::type, L## #m, nullptr, &Design::m, 0, 0, page, label, L"", when}
#define WHEN(x) [](const Design& d) -> bool { return x; }

static const wchar_t kEmpty[] = L"Nothing|Shows the desktop|Opens Task Manager|Opens the designer|Opens the settings|Opens Start|Locks the PC|Turns the screens off|Mutes the sound|Moves all windows to the next monitor|Minimizes the windows of its monitor|Moves the window in use to the next monitor";
bool forAll(const Field& f) { return f.num == &Design::startOn || f.num == &Design::key1 || f.num == &Design::key2 || f.num == &Design::key3 || !lstrcmpW(f.page, L"Night"); }
const std::vector<Field>& designFields() {
    static const std::vector<Field> f = {
        TXT(Parts, left, L"Layout", L"Left", nullptr),
        TXT(Parts, centre, L"Layout", L"Centre", nullptr),
        TXT(Parts, right, L"Layout", L"Right", nullptr),

        ONE(edge, 4, L"Size and place", L"Screen edge", L"Bottom|Top|Left|Right", nullptr),
        NUM(height, 24, 160, L"Size and place", L"Thickness", L"px", nullptr),
        YES(fit, L"Size and place", L"Only as long as its contents", nullptr),
        NUM(length, 30, 100, L"Size and place", L"Length", L"%", WHEN(!d.fit)),
        NUM(away, 0, 40, L"Size and place", L"Distance from the edge", L"px", nullptr),
        NUM(inset, 0, 60, L"Size and place", L"Space at both ends", L"px", nullptr),
        YES(none, L"Size and place", L"No bar on this monitor", nullptr),
        YES(reserve, L"Size and place", L"Maximized windows stop at the bar", WHEN(!d.autoHide)),
        YES(autoHide, L"Size and place", L"Hide until the mouse is at the edge", nullptr),
        ONE(hideWhen, 3, L"Size and place", L"Hide it", L"Always|When a window is in its way|When a window is maximized", WHEN(d.autoHide)),
        NUM(showDelay, 0, 2000, L"Size and place", L"Come out after", L"ms", WHEN(d.autoHide)),
        NUM(hideDelay, 100, 3000, L"Size and place", L"Hide after", L"ms", WHEN(d.autoHide)),

        ONE(mode, 3, L"Background", L"Colours", L"As Windows|Dark|Light", nullptr),
        COL(back, L"Background", L"Background", nullptr),
        ONE(gradient, 3, L"Background", L"Blend into a second colour", L"No|Across|Down", nullptr),
        COL(back2, L"Background", L"Second colour", WHEN(d.gradient)),
        NUM(opacity, 0, 100, L"Background", L"Opacity", L"%", nullptr),
        YES(blur, L"Background", L"Blur what is behind", WHEN(d.opacity < 100 && d.hoverStyle != 4)),
        NUM(corner, 0, 60, L"Background", L"Round corners", L"px", nullptr),
        NUM(border, 0, 6, L"Background", L"Outline", L"px", nullptr),
        COL(borderColour, L"Background", L"Outline colour", WHEN(d.border)),
        YES(hairline, L"Background", L"Thin line towards the desktop", WHEN(!d.border)),

        YES(solid, L"Background", L"Opaque while a window is maximized", WHEN(d.opacity < 100)),
        NUM(faint, 15, 100, L"Background", L"Strength while the mouse is elsewhere", L"%", nullptr),
        TXT(Picture, image, L"Own pictures", L"Picture or animation", nullptr),
        ONE(imageFit, 5, L"Own pictures", L"How it fits", L"Fills the bar|In its own size, repeated|As high as the bar, repeated|As high as the bar, once|Stretched", WHEN(!d.image.empty())),
        NUM(imageAt, 0, 100, L"Own pictures", L"Part that shows, or place", L"%", WHEN(!d.image.empty() && (d.imageFit == 0 || d.imageFit == 3))),
        NUM(imageOpacity, 5, 100, L"Own pictures", L"Picture strength", L"%", WHEN(!d.image.empty())),
        NUM(imageSpeed, 10, 300, L"Own pictures", L"Animation speed", L"%", WHEN(pictureMoves(d.image))),
        NUM(imageDrift, -80, 80, L"Own pictures", L"Picture slides along", L"px/s", WHEN(!d.image.empty() && (d.imageFit == 1 || d.imageFit == 2))),
        NUM(imageDark, 0, 90, L"Own pictures", L"Darken the picture", L"%", WHEN(!d.image.empty())),
        NUM(imageBlur, 0, 24, L"Own pictures", L"Blur the picture", L"px", WHEN(!d.image.empty())),
        ONE(imageTint, 3, L"Own pictures", L"Colours of the picture", L"Its own|Grey|Highlight colour", WHEN(!d.image.empty())),
        TXT(Picture, drawing, L"Own pictures", L"Drawing on the bar", WHEN(!d.drawing.empty())),
        ONE(drawingFit, 2, L"Own pictures", L"Drawing on a longer or shorter bar", L"Keeps its shape|Is stretched", WHEN(!d.drawing.empty())),
        NUM(drawingAt, 0, 100, L"Own pictures", L"Place of the drawing", L"%", WHEN(!d.drawing.empty() && !d.drawingFit)),
        NUM(drawingOpacity, 5, 100, L"Own pictures", L"Drawing strength", L"%", WHEN(!d.drawing.empty())),

        NUM(icon, 12, 96, L"App buttons", L"Icon size", L"px", nullptr),
        NUM(button, 20, 120, L"App buttons", L"Button width", L"px", nullptr),
        NUM(gap, 0, 32, L"App buttons", L"Space between buttons", L"px", nullptr),
        NUM(margin, 0, 24, L"App buttons", L"Space around buttons", L"px", nullptr),
        NUM(buttonCorner, 0, 48, L"App buttons", L"Round corners", L"px", nullptr),
        YES(labels, L"App buttons", L"Window titles", WHEN(d.edge < 2)),
        ONE(labelText, 2, L"App buttons", L"Titles show", L"Window title|Name of the app", WHEN(d.labels && d.edge < 2)),
        ONE(labelsFor, 2, L"App buttons", L"Titles on", L"All windows|The one in use", WHEN(d.labels && d.edge < 2)),
        NUM(labelWidth, 70, 400, L"App buttons", L"Width with title", L"px", WHEN(d.labels && d.edge < 2)),
        YES(group, L"App buttons", L"One button per app", nullptr),
        YES(allMonitors, L"App buttons", L"Show the windows of every monitor", nullptr),
        YES(pins, L"App buttons", L"Show pinned apps that are not open", nullptr),
        ONE(iconStyle, 4, L"App buttons", L"Icons", L"As they are|Grey|One colour|Grey until the mouse comes", nullptr),
        COL(iconColour, L"App buttons", L"Icon colour", WHEN(d.iconStyle == 2)),
        YES(dimMinimized, L"App buttons", L"Fade minimized windows", nullptr),
        ONE(badges, 3, L"App buttons", L"Unread messages as", L"Number|Dot|Nothing", nullptr),
        YES(progress, L"App buttons", L"Progress of copies and downloads", nullptr),
        ONE(several, 4, L"App buttons", L"Several windows show", L"A second mark|A mark for each|Their number|Nothing", WHEN(d.group)),
        ONE(sort, 3, L"App buttons", L"Order of windows without a pin", L"As they were opened|Newest first|By the name of the app", nullptr),
        TXT(Text, hidden, L"App buttons", L"Never show these (one.exe; two.exe)", nullptr),
        YES(plates, L"App buttons", L"Every button has a background", nullptr),
        TXT(Picture, buttonPicture, L"App buttons", L"Picture on the buttons", nullptr),
        ONE(buttonPictureOn, 3, L"App buttons", L"Picture on", L"The window in use|Open apps|All apps", WHEN(!d.buttonPicture.empty())),
        ONE(buttonPictureFit, 2, L"App buttons", L"Picture on a button", L"Fills it|Is stretched", WHEN(!d.buttonPicture.empty())),

        ONE(appBox, 8, L"App boxes", L"Box around each app", L"None|Filled|Outline|Filled with an outline|Glass|Raised|Neon|Corners only", nullptr),
        ONE(boxFor, 3, L"App boxes", L"Around", L"Every app|Open apps|The app in use", WHEN(d.appBox)),
        ONE(boxShape, 6, L"App boxes", L"Shape", L"Round corners|Square|Pill|Cut corners|Slanted|Tab", WHEN(d.appBox)),
        NUM(boxSpace, 0, 10, L"App boxes", L"Space around the box", L"px", WHEN(d.appBox)),
        ONE(boxFrom, 2, L"App boxes", L"Colour", L"My choice|From the app's icon", WHEN(d.appBox)),
        COL(boxColour, L"App boxes", L"Box colour", WHEN(d.appBox && !d.boxFrom)),
        COL(boxUsed, L"App boxes", L"Colour of the app in use", WHEN(d.appBox)),
        NUM(boxFill, 0, 100, L"App boxes", L"Fill strength", L"%", WHEN(d.appBox && d.appBox != 2)),
        NUM(boxLine, 1, 6, L"App boxes", L"Line thickness", L"px", WHEN(d.appBox > 1)),
        COL(boxLineColour, L"App boxes", L"Line colour", WHEN(d.appBox > 1 && d.appBox != 5)),
        YES(boxShadow, L"App boxes", L"Shadow below", WHEN(d.appBox)),
        ONE(hoverStyle, 6, L"Effects", L"Under the mouse", L"Highlight|Grow|Lift|Nothing|Grow with the neighbours|A light that follows the mouse", nullptr),
        NUM(grow, 5, 100, L"Effects", L"Grow by", L"%", WHEN(d.hoverStyle == 1 || d.hoverStyle == 4)),
        YES(smooth, L"Effects", L"Smooth movement", WHEN(d.hoverStyle != 3)),
        COL(hover, L"Effects", L"Highlight colour", nullptr),
        YES(activeFill, L"Effects", L"Highlight the window in use", nullptr),
        COL(active, L"Effects", L"Window in use", WHEN(d.activeFill)),
        COL(flash, L"Effects", L"App that wants attention", nullptr),
        ONE(mark, 5, L"Effects", L"Mark at open apps", L"Line|Dot|Full width|Frame|None", nullptr),
        ONE(markSide, 2, L"Effects", L"Mark position", L"Screen side|Desktop side", WHEN(d.mark < 3)),
        NUM(markSize, 1, 12, L"Effects", L"Mark thickness", L"px", WHEN(d.mark < 4)),
        NUM(markLong, 4, 60, L"Effects", L"Mark length", L"px", WHEN(d.mark == 0)),
        COL(markColour, L"Effects", L"Mark colour", WHEN(d.mark < 4)),

        ONE(show, 14, L"Animation", L"Behind the buttons", L"Nothing|Flowing colours|Northern lights|Waves|Stars|Snow|Rain|Fireflies|Lava|Neon grid|Falling code|Dances to the sound|Fire|Bubbles", nullptr),
        COL(show1, L"Animation", L"First colour", WHEN(d.show)),
        COL(show2, L"Animation", L"Second colour", WHEN(d.show)),
        NUM(showPower, 5, 100, L"Animation", L"Strength", L"%", WHEN(d.show)),
        ONE(rim, 4, L"Animation", L"Light along the edge", L"None|Runs round|Breathes|Rainbow", nullptr),
        COL(rimColour, L"Animation", L"Its colour", WHEN(d.rim == 1 || d.rim == 2)),
        ONE(follow, 13, L"Animation", L"Follows the mouse", L"Nothing|Light|Comet|Water|Sparks|Grass|Dots|Columns|Lightning|Fire|Bubbles|Colours the whole bar|A cat", nullptr),
        ONE(followHue, 3, L"Animation", L"Its colours", L"One colour|Change along the bar|Change as the mouse moves", WHEN(d.follow && d.follow != 12)),
        COL(followColour, L"Animation", L"Its colour ", WHEN(d.follow && (!d.followHue || d.follow == 12))),
        NUM(followSize, 40, 250, L"Animation", L"Its size", L"%", WHEN(d.follow && d.follow != 11)),
        NUM(followPower, 10, 100, L"Animation", L"Its strength", L"%", WHEN(d.follow)),
        NUM(followStay, 20, 400, L"Animation", L"How long its trail stays", L"%", WHEN(d.follow && d.follow != 8 && d.follow != 12)),
        ONE(clickShow, 13, L"Animation", L"A click on empty space", L"Nothing|Ripple|Sparks|Confetti|Wave along the bar|Lightning|Water|Bouncing balls|Pixels|Hearts|Ink|Whirl|Another one every time", WHEN(d.motion != 4)),
        ONE(clickHue, 3, L"Animation", L"Colours of the click", L"The accent colour|Two of your own|All colours", WHEN(d.motion != 4 && d.clickShow)),
        COL(click1, L"Animation", L"The click's first colour", WHEN(d.motion != 4 && d.clickShow && d.clickHue == 1)),
        COL(click2, L"Animation", L"The click's second colour", WHEN(d.motion != 4 && d.clickShow && d.clickHue == 1)),
        NUM(clickSize, 40, 200, L"Animation", L"Size of the click", L"%", WHEN(d.motion != 4 && d.clickShow)),
        NUM(clickSpeed, 30, 200, L"Animation", L"Speed of the click", L"%", WHEN(d.motion != 4 && d.clickShow)),
        YES(clickHop, L"Animation", L"Buttons hop when it reaches them", WHEN(d.motion != 4 && d.clickShow && (d.clickShow < 3 || (d.clickShow > 3 && d.clickShow < 7) || d.clickShow > 10))),
        YES(clickButtons, L"Animation", L"Clicks on buttons do it too", WHEN(d.motion != 4 && d.clickShow)),
        NUM(showSpeed, 10, 300, L"Animation", L"Speed", L"%", WHEN(d.show || d.rim)),
        YES(touch, L"Animation", L"It reacts to the mouse", WHEN(d.show)),
        YES(restFull, L"Animation", L"Stand still during games and full-screen video", WHEN(movesBehind(d) || answers(d))),
        YES(rest, L"Animation", L"Stand still on battery", WHEN(movesBehind(d) || answers(d))),
        ONE(motion, 5, L"Animation", L"Buttons move", L"As Windows|Quickly|Calmly|Like on springs|Not at all", nullptr),
        YES(everyTick, L"Animation", L"More than 120 pictures a second on faster monitors", WHEN(d.motion != 4)),
        ONE(arrive, 5, L"Animation", L"New buttons", L"Grow|Rise from the edge|Fade in|Pop up|Are just there", WHEN(d.motion != 4)),
        ONE(starting, 4, L"Animation", L"While an app starts", L"Its icon bounces|Its icon pulses|A light runs round it|Nothing", WHEN(d.motion != 4)),
        ONE(attention, 4, L"Animation", L"An app that wants attention", L"Colour only|Pulses|Hops|Shakes", WHEN(d.motion != 4)),
        ONE(press, 3, L"Animation", L"A click", L"Presses the icon|Makes a ripple|Shows nothing", WHEN(d.motion != 4)),
        YES(glide, L"Animation", L"The mark glides to the window in use", WHEN(d.motion != 4 && d.mark != 4)),
        YES(startMove, L"Animation", L"The Start button moves under the mouse", WHEN(d.motion != 4 && d.startStyle != 4)),
        YES(roll, L"Animation", L"The digits of the clock roll", WHEN(d.motion != 4)),

        YES(time, L"Clock", L"Time", nullptr),
        ONE(hours, 3, L"Clock", L"Hours", L"As Windows|24|12", WHEN(d.time)),
        YES(seconds, L"Clock", L"Seconds", WHEN(d.time)),
        YES(date, L"Clock", L"Date", nullptr),
        ONE(dateStyle, 4, L"Clock", L"Date style", L"Short|Long|2026-12-24|Own", WHEN(d.date)),
        TXT(Text, dateFormat, L"Clock", L"Own style (d, MMM, yyyy)", WHEN(d.date && d.dateStyle == 3)),
        YES(oneLine, L"Clock", L"On one line", WHEN(d.time && d.date)),
        YES(dateFirst, L"Clock", L"Date before the time", WHEN(d.time && d.date)),
        NUM(clockSize, 8, 48, L"Clock", L"Text size", L"px", nullptr),
        YES(clockBold, L"Clock", L"Bold", nullptr),
        ONE(clockAlign, 3, L"Clock", L"Align", L"Right|Centre|Left", nullptr),
        COL(clockColour, L"Clock", L"Colour", nullptr),
        ONE(calendar, 3, L"Clock", L"The clock opens", L"What fits the monitor|Windows' notifications|A calendar", nullptr),

        ONE(startStyle, 6, L"Start button", L"Look", L"Squares|Circle|Dots|Lines|Text|Picture", nullptr),
        TXT(Text, startText, L"Start button", L"Text", WHEN(d.startStyle == 4)),
        TXT(Picture, startImage, L"Start button", L"Picture", WHEN(d.startStyle == 5)),
        NUM(startSize, 8, 96, L"Start button", L"Size", L"px", nullptr),
        COL(startColour, L"Start button", L"Colour", WHEN(d.startStyle != 5)),

        NUM(trayIcon, 10, 48, L"Tray and extras", L"Tray icon size", L"px", nullptr),
        NUM(trayButton, 18, 72, L"Tray and extras", L"Space per icon", L"px", nullptr),
        NUM(glyph, 10, 40, L"Tray and extras", L"Status icon size", L"px", nullptr),
        YES(network, L"Tray and extras", L"Network", nullptr),
        YES(sound, L"Tray and extras", L"Sound", nullptr),
        YES(battery, L"Tray and extras", L"Battery", nullptr),
        YES(percent, L"Tray and extras", L"Volume and battery as numbers", nullptr),
        ONE(panel, 3, L"Tray and extras", L"Status icons open", L"What fits the monitor|Windows' quick settings|A panel for sound and network", nullptr),
        YES(bellCount, L"Tray and extras", L"Number on the bell", nullptr),
        ONE(loadStyle, 3, L"Tray and extras", L"Processor and memory as", L"Numbers|Bars|Graph", WHEN(hasPart(d, Kind::Load))),
        COL(loadColour, L"Tray and extras", L"Processor and memory", WHEN(hasPart(d, Kind::Load) && d.loadStyle)),

        TXT(Text, own1, L"Own parts", L"First: text", nullptr),
        TXT(Picture, ownPicture1, L"Own parts", L"First: picture", nullptr),
        TXT(Open, ownOpen1, L"Own parts", L"First: a click opens", nullptr),
        TXT(Text, own2, L"Own parts", L"Second: text", nullptr),
        TXT(Picture, ownPicture2, L"Own parts", L"Second: picture", nullptr),
        TXT(Open, ownOpen2, L"Own parts", L"Second: a click opens", nullptr),
        TXT(Text, own3, L"Own parts", L"Third: text", nullptr),
        TXT(Picture, ownPicture3, L"Own parts", L"Third: picture", nullptr),
        TXT(Open, ownOpen3, L"Own parts", L"Third: a click opens", nullptr),
        NUM(ownSize, 8, 48, L"Own parts", L"Text size", L"px", nullptr),
        YES(ownBold, L"Own parts", L"Bold", nullptr),
        COL(ownColour, L"Own parts", L"Text colour", nullptr),
        YES(ownPlates, L"Own parts", L"Show them as buttons", nullptr),

        YES(preview, L"Mouse and clicks", L"Preview of the window under the mouse", nullptr),
        ONE(previewSize, 4, L"Mouse and clicks", L"Size of previews", L"Small|Normal|Large|Very large", WHEN(d.preview)),
        NUM(previewDelay, 50, 2000, L"Mouse and clicks", L"Preview after", L"ms", WHEN(d.preview)),
        YES(tips, L"Mouse and clicks", L"Names under the mouse", nullptr),
        ONE(click, 2, L"Mouse and clicks", L"Click on the window in use", L"Minimizes it|Nothing", nullptr),
        ONE(middle, 5, L"Mouse and clicks", L"Middle click on an app", L"Opens another window|Closes the window|Nothing|Minimizes the window|Moves it to the next monitor", nullptr),
        ONE(groupClick, 3, L"Mouse and clicks", L"Click on an app with several windows", L"Shows all of them|Goes to the next one|Goes to the one used last", WHEN(d.group)),
        ONE(wheel, 4, L"Mouse and clicks", L"Mouse wheel over the bar", L"Nothing|Volume|Next window|Shows or minimizes the window under it", nullptr),
        ONE(twice, 12, L"Mouse and clicks", L"Double click on empty space", kEmpty, nullptr),
        ONE(emptyMiddle, 12, L"Mouse and clicks", L"Middle click on empty space", kEmpty, nullptr),
        ONE(key1, 12, L"Mouse and clicks", L"Ctrl + Alt + Shift + 1", kEmpty, nullptr),
        ONE(key2, 12, L"Mouse and clicks", L"Ctrl + Alt + Shift + 2", kEmpty, nullptr),
        ONE(key3, 12, L"Mouse and clicks", L"Ctrl + Alt + Shift + 3", kEmpty, nullptr),
        YES(lock, L"Mouse and clicks", L"Buttons cannot be dragged", nullptr),
        ONE(volumeStep, 3, L"Mouse and clicks", L"Volume per step of the wheel", L"2%|4%|10%", nullptr),
        YES(desktopOne, L"Mouse and clicks", L"Show desktop clears only its own monitor", nullptr),
        ONE(startOn, 3, L"Mouse and clicks", L"The Windows key opens Start", L"Where the window in use is|Where the mouse is|On the main monitor", nullptr),
        YES(bring, L"Mouse and clicks", L"Open files from the desktop on its monitor", nullptr),
        YES(comeback, L"Mouse and clicks", L"Windows return with this monitor", nullptr),

        TXT(FontName, font, L"Text and colours", L"Font", nullptr),
        NUM(fontSize, 8, 32, L"Text and colours", L"Text size", L"px", nullptr),
        YES(bold, L"Text and colours", L"Bold", nullptr),
        ONE(textEdge, 3, L"Text and colours", L"Edge around texts", L"Over pictures|Always|Never", nullptr),
        COL(text, L"Text and colours", L"Text and symbols", nullptr),
        COL(accent, L"Text and colours", L"Accent", nullptr),
        COL(badge, L"Text and colours", L"Badges", nullptr),

        TXT(Text, nightDesign, L"Night", L"Design at night", nullptr),
        TXT(Text, appDesigns, L"Night", L"Designs for single apps (one.exe=Neon grid)", nullptr),
        ONE(daily, 4, L"Night", L"Another design every day", L"Off|Ready-made ones|My own ones|All of them", nullptr),
        NUM(nightFrom, 0, 23, L"Night", L"From", L"h", WHEN(!d.nightDesign.empty())),
        NUM(nightTo, 0, 23, L"Night", L"Until", L"h", WHEN(!d.nightDesign.empty())),
    };
    return f;
}

bool same(const Design& a, const Design& b) {
    for (auto& f : designFields())
        if (f.num ? a.*f.num != b.*f.num : a.*f.str != b.*f.str) return false;
    return true;
}

// ---- as text -------------------------------------------------------------------
static const wchar_t* kHead = L"multi-bar design 1";
std::wstring designText(const Design& d) {
    static const Design standard;
    std::wstring t = std::wstring(kHead) + L"\r\n";
    for (auto& f : designFields()) {
        if (f.str) { if (d.*f.str != standard.*f.str) t += std::wstring(f.key) + L"=" + d.*f.str + L"\r\n"; continue; }
        if (d.*f.num == standard.*f.num) continue;
        wchar_t v[20];
        _snwprintf(v, 20, f.type == Field::Colour ? L"#%08X" : L"%d", d.*f.num);
        t += std::wstring(f.key) + L"=" + v + L"\r\n";
    }
    return t;
}

// Accepts anything a person may paste, so every value is brought into its range.
static void setField(Design& d, const std::wstring& key, std::wstring v) {
    for (auto& f : designFields()) {
        if (key != f.key) continue;
        if (f.type == Field::Parts) v = zoneText(partsOf(v));
        if (f.str) d.*f.str = v.substr(0, 1000);
        else if (f.type == Field::Colour) d.*f.num = (int)wcstoul(v.c_str() + (v[0] == L'#'), nullptr, 16);
        else d.*f.num = max(f.lo, min(f.hi, _wtoi(v.c_str())));
    }
}
bool readDesign(const std::wstring& text, Design& d) {
    size_t a = text.find(kHead);
    if (a == std::wstring::npos) return false;
    d = Design();
    while (a < text.size()) {
        size_t b = text.find(L'\n', a);
        if (b == std::wstring::npos) b = text.size();
        std::wstring line = text.substr(a, b - a);
        while (!line.empty() && line.back() <= L' ') line.pop_back();
        size_t e = line.find(L'=');
        if (e != std::wstring::npos) setField(d, line.substr(0, e), line.substr(e + 1));
        a = b + 1;
    }
    // One part cannot be in two places.
    std::vector<Kind> seen;
    for (auto* z : {&d.left, &d.centre, &d.right}) {
        std::vector<Kind> keep;
        for (Kind k : partsOf(*z)) {
            bool many = k == Kind::Space || k == Kind::Line;
            if (!many && std::find(seen.begin(), seen.end(), k) != seen.end()) continue;
            seen.push_back(k);
            keep.push_back(k);
        }
        *z = zoneText(keep);
    }
    return true;
}

// ---- parts ---------------------------------------------------------------------
const std::vector<Part>& parts() {
    static const std::vector<Part> p = {
        {Kind::Start, L"start", L"Start"}, {Kind::Search, L"search", L"Search"}, {Kind::TaskView, L"taskview", L"Task view"},
        {Kind::Widgets, L"widgets", L"Widgets"}, {Kind::Apps, L"apps", L"Apps"}, {Kind::Tray, L"tray", L"Tray icons"},
        {Kind::Quick, L"status", L"Status"}, {Kind::Clock, L"clock", L"Clock"}, {Kind::Bell, L"bell", L"Bell"},
        {Kind::Music, L"music", L"Music buttons"},
        {Kind::Load, L"load", L"Processor and memory"}, {Kind::Desktop, L"desktop", L"Show desktop"}, {Kind::Own1, L"own1", L"Own part 1"}, {Kind::Own2, L"own2", L"Own part 2"},
        {Kind::Own3, L"own3", L"Own part 3"}, {Kind::Space, L"space", L"Space"}, {Kind::Line, L"line", L"Line"}};
    return p;
}
std::vector<Kind> partsOf(const std::wstring& zone) {
    std::vector<Kind> v;
    size_t a = 0;
    while (a < zone.size() && v.size() < 40) {
        size_t b = zone.find(L' ', a);
        if (b == std::wstring::npos) b = zone.size();
        for (auto& p : parts()) if (zone.compare(a, b - a, p.name) == 0) v.push_back(p.kind);
        a = b + 1;
    }
    return v;
}
std::wstring zoneText(const std::vector<Kind>& v) {
    std::wstring t;
    for (Kind k : v) for (auto& p : parts()) if (p.kind == k) t += (t.empty() ? L"" : L" ") + std::wstring(p.name);
    return t;
}
bool hasPart(const Design& d, Kind k) {
    for (auto* z : {&d.left, &d.centre, &d.right}) for (Kind o : partsOf(*z)) if (o == k) return true;
    return false;
}
void setPart(Design& d, Kind k, bool on) {
    if (hasPart(d, k) == on) return;
    for (auto* z : {&d.left, &d.centre, &d.right}) {
        auto v = partsOf(*z);
        if (!on) v.erase(std::remove(v.begin(), v.end(), k), v.end());
        else if (k == Kind::Bell) { if (z == &d.right) v.insert(std::find(v.begin(), v.end(), Kind::Desktop), k); }
        else {   // Search, Task view and Widgets go between Start and the apps
            auto apps = std::find(v.begin(), v.end(), Kind::Apps);
            if (apps != v.end()) v.insert(apps, k);
        }
        *z = zoneText(v);
    }
    if (on && !hasPart(d, k)) d.left += (d.left.empty() ? L"" : L" ") + zoneText({k});
}

// Ready-made designs are looks. What clicks do and what somebody put into the own parts stays,
// unless the look has something to say about it.
void keepWhole(Design& d, const Design& now) {
    for (auto& f : designFields()) {
        if (!forAll(f) && f.str != &Design::hidden) continue;
        if (f.num) d.*f.num = now.*f.num; else d.*f.str = now.*f.str;
    }
}
Design dressed(const Design& look, const Design& now) {
    static const Design standard;
    Design d = look;
    for (auto& f : designFields()) {
        bool habit = !lstrcmpW(f.page, L"Mouse and clicks"), own = !lstrcmpW(f.page, L"Own parts") && f.str;
        if (habit && d.*f.num == standard.*f.num) d.*f.num = now.*f.num;
        if (own && (d.*f.str).empty()) d.*f.str = now.*f.str;
    }
    d.none = now.none;
    keepWhole(d, now);
    return d;
}

// ---- ready-made ones ------------------------------------------------------------
const std::vector<NamedDesign>& readyDesigns() {
    static std::vector<NamedDesign> v;
    if (!v.empty()) return v;
    auto add = [&](const wchar_t* name, const wchar_t* about, auto change) {
        NamedDesign n = {name, about, Design()};
        change(n.d);
        v.push_back(n);
    };
    add(L"Multi-bar", L"The standard bar", [](Design&) {});
    add(L"Windows 11", L"Centred icons, no titles", [](Design& d) {
        d.left = L"widgets"; d.centre = L"start search taskview apps"; d.labels = 0; d.group = 1; d.clickShow = 0;
    });
    // The ones that move
    add(L"Northern lights", L"Green curtains over a night sky", [](Design& d) {
        d.mode = 1; d.back = 0xFF070B18; d.back2 = 0xFF0B1530; d.gradient = 2; d.accent = 0xFF52F5B0; d.text = 0xFFF1FFF9; d.show = 2; d.showPower = 85; d.showSpeed = 80;
        d.away = 8; d.inset = 8; d.corner = 18; d.border = 1; d.borderColour = 0x4052F5B0; d.height = 54; d.icon = 28; d.button = 46; d.left = L""; d.centre = L"start apps";
        d.labels = 0; d.group = 1; d.hoverStyle = 5; d.active = 0x38FFFFFF; d.buttonCorner = 12; d.mark = 1; d.markSize = 5; d.motion = 2; d.startStyle = 1; d.starting = 2; d.clickShow = 10; d.clickHue = 1; d.click1 = 0xFF52F5B0; d.click2 = 0xFF7A5CFF;
    });
    add(L"Magnifying dock", L"Icons grow around the mouse", [](Design& d) {
        d.left = L""; d.centre = L"start apps line tray status clock"; d.right = L""; d.fit = 1; d.away = 8; d.inset = 10; d.height = 62; d.icon = 40; d.button = 50; d.margin = 6;
        d.corner = 22; d.border = 1; d.borderColour = 0x50FFFFFF; d.opacity = 72; d.labels = 0; d.group = 1; d.hoverStyle = 4; d.grow = 60; d.motion = 3; d.arrive = 3;
        d.attention = 2; d.activeFill = 0; d.mark = 1; d.markSize = 5; d.startSize = 32; d.clickShow = 7;
    });
    add(L"Neon grid", L"Back to the eighties", [](Design& d) {
        d.mode = 1; d.back = 0xFF12061F; d.back2 = 0xFF1E0A33; d.gradient = 2; d.accent = 0xFFFF2BD6; d.text = 0xFFE9FBFF; d.show = 9; d.showPower = 80; d.height = 58; d.icon = 28;
        d.button = 48; d.labels = 0; d.group = 1; d.hairline = 0; d.hover = 0x4000E5FF; d.active = 0x50FF2BD6; d.buttonCorner = 8; d.mark = 3; d.markSize = 2; d.markColour = 0xFF00E5FF;
        d.left = L"start"; d.centre = L"apps"; d.startStyle = 3; d.startColour = 0xFFFF2BD6; d.clockBold = 1; d.hoverStyle = 2; d.badge = 0xFF7C3AED; d.press = 1; d.clickShow = 4;
    });
    add(L"Equalizer", L"Moves with what you hear", [](Design& d) {
        d.mode = 1; d.back = 0xFF08080C; d.show = 11; d.show1 = 0xFF00E5FF; d.show2 = 0xFFFF2BD6; d.showPower = 85; d.accent = 0xFF00E5FF; d.text = 0xFFFFFFFF; d.height = 52; d.icon = 26;
        d.button = 46; d.labels = 0; d.group = 1; d.hairline = 0; d.buttonCorner = 23; d.active = 0x40FFFFFF; d.mark = 1; d.markSize = 5; d.startStyle = 2; d.hoverStyle = 1; d.grow = 20; d.clickShow = 8;
    });
    add(L"Deep space", L"Stars, near and far", [](Design& d) {
        d.mode = 1; d.back = 0xFF05060F; d.back2 = 0xFF140B2E; d.gradient = 1; d.show = 4; d.show1 = 0xFF6FA8FF; d.show2 = 0xFFC77DFF; d.showPower = 100; d.accent = 0xFFB7A6FF;
        d.text = 0xFFF0EDFF; d.labels = 0; d.group = 1; d.hairline = 0; d.left = L"clock"; d.centre = L"start apps"; d.right = L"tray status bell desktop"; d.clockAlign = 2;
        d.hoverStyle = 5; d.startStyle = 1; d.startMove = 1; d.active = 0x33B7A6FF; d.buttonCorner = 10; d.motion = 2; d.clickShow = 11;
    });
    add(L"Winter", L"It snows on the bar", [](Design& d) {
        d.mode = 1; d.back = 0xFF14304C; d.back2 = 0xFF3A6E98; d.gradient = 2; d.show = 5; d.showPower = 90; d.showSpeed = 80; d.accent = 0xFFBFE6FF; d.text = 0xFFFFFFFF; d.height = 54;
        d.icon = 28; d.button = 46; d.labels = 0; d.group = 1; d.hairline = 0; d.left = L""; d.centre = L"start apps"; d.buttonCorner = 14; d.hover = 0x38FFFFFF; d.active = 0x55FFFFFF;
        d.mark = 1; d.markSize = 5; d.hoverStyle = 2; d.motion = 2; d.arrive = 1; d.clickShow = 2; d.clickHue = 1; d.click1 = 0xFFFFFFFF; d.click2 = 0xFFBFE6FF;
    });
    add(L"Christmas Eve", L"Red, green, gold and snow", [](Design& d) {
        d.mode = 1; d.back = 0xFF7A0F1C; d.back2 = 0xFF0E4A2C; d.gradient = 1; d.show = 5; d.showPower = 80; d.accent = 0xFFFFD166; d.text = 0xFFFFF8E7; d.border = 1;
        d.borderColour = 0xFFD9A441; d.away = 6; d.inset = 8; d.corner = 16; d.height = 54; d.icon = 28; d.button = 46; d.labels = 0; d.group = 1; d.left = L""; d.centre = L"start apps";
        d.rim = 1; d.rimColour = 0xFFFFD166; d.showSpeed = 60; d.hoverStyle = 2; d.attention = 2; d.arrive = 3; d.badge = 0xFFC8102E; d.active = 0x40FFFFFF; d.startColour = 0xFFFFD166; d.clickShow = 3;
    });
    add(L"Lava lamp", L"Slow, warm and round", [](Design& d) {
        d.mode = 1; d.back = 0xFF23050F; d.back2 = 0xFF3C0A18; d.gradient = 2; d.show = 8; d.showPower = 75; d.showSpeed = 70; d.accent = 0xFFFFC145; d.text = 0xFFFFF3E3; d.away = 8;
        d.inset = 12; d.corner = 30; d.height = 60; d.icon = 30; d.button = 48; d.fit = 1; d.left = L""; d.centre = L"start apps line tray status clock"; d.right = L""; d.labels = 0; d.group = 1;
        d.buttonCorner = 24; d.hover = 0x40FFFFFF; d.active = 0x66200408; d.startStyle = 1; d.startColour = 0xFFFFE3B0; d.mark = 1; d.markSize = 5; d.markColour = 0xFFFFFFFF; d.motion = 3; d.hoverStyle = 1; d.clickShow = 10;
    });
    add(L"Campfire", L"Glowing embers", [](Design& d) {
        d.mode = 1; d.back = 0xFF120A07; d.show = 12; d.showPower = 85; d.accent = 0xFFFFA552; d.text = 0xFFFFEFDD; d.hairline = 0; d.height = 52; d.icon = 26; d.button = 46; d.labels = 0;
        d.group = 1; d.buttonCorner = 10; d.active = 0x4DFFFFFF; d.hoverStyle = 5; d.startStyle = 3; d.markColour = 0xFFFFE0A3; d.motion = 2; d.clickShow = 2;
    });
    add(L"Aquarium", L"Bubbles on their way up", [](Design& d) {
        d.mode = 1; d.back = 0xFF04233D; d.back2 = 0xFF063A52; d.gradient = 2; d.show = 13; d.showPower = 90; d.accent = 0xFF6FF0F2; d.text = 0xFFEFFEFF; d.away = 6; d.inset = 6; d.corner = 26;
        d.border = 1; d.borderColour = 0x506FF0F2; d.height = 54; d.icon = 28; d.button = 46; d.labels = 0; d.group = 1; d.left = L"start"; d.centre = L"apps"; d.buttonCorner = 22;
        d.hoverStyle = 2; d.press = 1; d.mark = 1; d.markSize = 5; d.startStyle = 1; d.arrive = 1; d.motion = 3; d.clickShow = 6;
    });
    add(L"Rainy night", L"Calm, dark and wet", [](Design& d) {
        d.mode = 1; d.back = 0xFF0E1620; d.back2 = 0xFF1B2B3D; d.gradient = 2; d.opacity = 88; d.show = 6; d.showPower = 90; d.accent = 0xFF8FB9E8; d.text = 0xFFE4EEF8; d.labelWidth = 170;
        d.mark = 2; d.markSize = 2; d.hoverStyle = 5; d.motion = 2; d.hairline = 0; d.active = 0x30A8CBF0; d.clickShow = 5;
    });
    add(L"Fireflies", L"A garden in summer", [](Design& d) {
        d.mode = 1; d.back = 0xFF0A1710; d.back2 = 0xFF14291C; d.gradient = 2; d.show = 7; d.showPower = 100; d.accent = 0xFFFFE066; d.text = 0xFFF4FBEF; d.labels = 0; d.group = 1; d.hairline = 0;
        d.left = L"start apps"; d.hoverStyle = 5; d.mark = 1; d.markSize = 5; d.buttonCorner = 16; d.active = 0x30FFE066; d.startStyle = 2; d.motion = 2; d.arrive = 2; d.clickShow = 2;
    });
    add(L"Falling code", L"Green letters on black", [](Design& d) {
        d.mode = 1; d.back = 0xFF000300; d.show = 10; d.showPower = 58; d.accent = 0xFF39FF6A; d.text = 0xFFC9FFD6; d.font = L"Consolas"; d.iconStyle = 2; d.iconColour = 0xFF39FF6A; d.buttonCorner = 0;
        d.mark = 3; d.markSize = 1; d.hover = 0x3339FF6A; d.active = 0x2639FF6A; d.hairline = 0; d.startStyle = 4; d.startText = L">_"; d.startSize = 18; d.starting = 1; d.seconds = 1;
        d.oneLine = 1; d.date = 0; d.attention = 3; d.badge = 0xFF0B7A2B; d.clickShow = 8;
    });
    add(L"Liquid colours", L"One colour runs into the next", [](Design& d) {
        d.mode = 1; d.back = 0xFF5B2A86; d.show = 1; d.show1 = 0xFFFF6B6B; d.show2 = 0xFF6A5CFF; d.showPower = 100; d.accent = 0xFFFFFFFF; d.text = 0xFFFFFFFF; d.away = 8; d.inset = 8; d.corner = 20;
        d.labels = 0; d.group = 1; d.left = L""; d.centre = L"start apps"; d.height = 52; d.button = 46; d.hover = 0x40FFFFFF; d.active = 0x5AFFFFFF; d.buttonCorner = 14; d.mark = 1; d.markSize = 5;
        d.hoverStyle = 1; d.hairline = 0; d.badge = 0xFF1E1240; d.clickShow = 10; d.clickHue = 2;
    });
    add(L"Seaside", L"Light, with slow waves", [](Design& d) {
        d.mode = 2; d.back = 0xFFFFFBF2; d.back2 = 0xFFEAF7FB; d.gradient = 2; d.show = 3; d.show1 = 0xFF57C4E5; d.show2 = 0xFFA8E6CF; d.showPower = 65; d.showSpeed = 70; d.accent = 0xFF0B7FAB;
        d.text = 0xFF17343F; d.labels = 0; d.group = 1; d.height = 54; d.icon = 28; d.button = 46; d.buttonCorner = 16; d.left = L""; d.centre = L"start apps"; d.hover = 0x70FFFFFF; d.active = 0xB0FFFFFF;
        d.mark = 1; d.markSize = 5; d.motion = 2; d.hairline = 0; d.clickShow = 6;
    });
    add(L"Rainbow edge", L"Black, with a ring of colours", [](Design& d) {
        d.mode = 1; d.back = 0xFF0B0B0F; d.rim = 3; d.away = 8; d.inset = 8; d.corner = 18; d.labels = 0; d.group = 1; d.left = L"start"; d.centre = L"apps"; d.accent = 0xFFFFFFFF; d.hoverStyle = 5;
        d.buttonCorner = 12; d.mark = 1; d.markSize = 5; d.height = 52; d.starting = 2; d.press = 1; d.clickShow = 1; d.clickHue = 2;
    });
    add(L"Meadow", L"Grass grows where the mouse goes", [](Design& d) {
        d.mode = 2; d.back = 0xFFCDEBFA; d.back2 = 0xFFF3FBEF; d.gradient = 2; d.follow = 5; d.followHue = 0; d.followStay = 200; d.followPower = 100; d.accent = 0xFF3E8E41; d.text = 0xFF1F3B24;
        d.labels = 0; d.group = 1; d.height = 54; d.icon = 28; d.button = 46; d.buttonCorner = 14; d.left = L""; d.centre = L"start apps"; d.hover = 0x60FFFFFF; d.active = 0xA0FFFFFF; d.hairline = 0;
    });
    add(L"Storm", L"Lightning at the mouse, in the rain", [](Design& d) {
        d.mode = 1; d.back = 0xFF0A0D18; d.back2 = 0xFF1A2036; d.gradient = 2; d.show = 6; d.showPower = 55; d.follow = 8; d.followHue = 0; d.followColour = 0xFF8FA8FF; d.accent = 0xFF9DB4FF; d.text = 0xFFE8EEFF;
        d.labels = 0; d.group = 1; d.hairline = 0; d.height = 50; d.press = 1;
    });
    add(L"Cat on the bar", L"It runs after the mouse, then sleeps", [](Design& d) {
        d.mode = 1; d.back = 0xFF241C2E; d.back2 = 0xFF37283F; d.gradient = 2; d.follow = 12; d.followPower = 100; d.accent = 0xFFFFB266; d.text = 0xFFFFF1E0; d.hairline = 0; d.height = 52; d.buttonCorner = 10;
        d.labels = 0; d.group = 1; d.mark = 1; d.markSize = 5; d.hoverStyle = 2;
    });
    add(L"Paint", L"Black, and the mouse colours it", [](Design& d) {
        d.mode = 1; d.back = 0xFF07070A; d.follow = 1; d.followHue = 1; d.followStay = 300; d.followSize = 130; d.accent = 0xFFFFFFFF; d.text = 0xFFFFFFFF; d.labels = 0; d.group = 1; d.left = L""; d.centre = L"start apps";
        d.hoverStyle = 1; d.hairline = 0; d.mark = 1; d.markSize = 5; d.height = 52;
    });
    // The ones that stay calm
    add(L"Windows 10", L"Square, full-width marks", [](Design& d) {
        d.left = L"start search taskview apps"; d.height = 40; d.margin = 0; d.gap = 0; d.button = 48; d.labels = 0; d.group = 1;
        d.buttonCorner = 0; d.mark = 2; d.markSize = 2; d.mode = 1; d.back = 0xFF101010; d.hairline = 0; d.startSize = 16; d.clickShow = 0;
    });
    add(L"Classic", L"Grey, raised, with titles", [](Design& d) {
        d.mode = 2; d.back = 0xFFC0C0C0; d.back2 = 0xFFD8D8D8; d.gradient = 2; d.height = 36; d.margin = 4; d.buttonCorner = 0; d.gap = 3; d.icon = 16;
        d.plates = 1; d.active = 0xFFFFFFFF; d.hover = 0x60FFFFFF; d.mark = 4; d.startStyle = 4; d.startText = L"Start"; d.startSize = 14;
        d.startColour = 0xFF000000; d.font = L"Tahoma"; d.border = 1; d.borderColour = 0xFF808080; d.right = L"line tray status clock bell";
        d.oneLine = 1; d.date = 0; d.clickShow = 0;
    });
    add(L"Coloured boxes", L"Each app in the colour of its icon", [](Design& d) {
        d.mode = 1; d.back = 0xFF14161C; d.labels = 0; d.group = 1; d.button = 50; d.gap = 5; d.height = 54; d.margin = 4; d.left = L"start"; d.centre = L"apps"; d.buttonCorner = 11;
        d.appBox = 3; d.boxFrom = 1; d.boxFill = 24; d.boxSpace = 1; d.mark = 1; d.markSize = 4; d.hoverStyle = 2; d.hairline = 0;
    });
    add(L"Tabs", L"Open apps as tabs with titles", [](Design& d) {
        d.mode = 1; d.back = 0xFF1B1D23; d.margin = 0; d.gap = 2; d.buttonCorner = 9; d.appBox = 3; d.boxShape = 5; d.boxFor = 1; d.boxFill = 16; d.boxSpace = 4; d.mark = 4; d.hairline = 0;
    });
    add(L"Dock", L"Floating, icons grow", [](Design& d) {
        d.left = L""; d.centre = L"start line apps line tray status clock"; d.right = L""; d.fit = 1; d.away = 8; d.inset = 8; d.height = 64; d.icon = 40;
        d.button = 52; d.margin = 6; d.corner = 20; d.border = 1; d.labels = 0; d.group = 1; d.opacity = 80; d.blur = 1; d.hoverStyle = 1; d.grow = 30;
        d.activeFill = 0; d.mark = 1; d.markSize = 5; d.startSize = 28;
    });
    add(L"Top line", L"A slim bar at the top", [](Design& d) {
        d.edge = 1; d.height = 30; d.margin = 2; d.icon = 16; d.button = 32; d.labels = 0; d.group = 1; d.left = L"start apps"; d.centre = L"clock";
        d.right = L"tray status bell"; d.oneLine = 1; d.dateStyle = 3; d.clockAlign = 1; d.clockBold = 1; d.startSize = 14; d.markLong = 10; d.markSize = 2;
        d.trayButton = 24;
    });
    add(L"Islands", L"Floating and see-through", [](Design& d) {
        d.opacity = 0; d.away = 6; d.inset = 6; d.plates = 1; d.buttonCorner = 14; d.hairline = 0; d.margin = 2; d.gap = 6; d.labels = 0; d.button = 48;
        d.centre = L"start apps"; d.left = L""; d.group = 1; d.mark = 1; d.markSize = 4;
    });
    add(L"Glass", L"Blurred and see-through", [](Design& d) {
        d.opacity = 45; d.blur = 1; d.left = L""; d.centre = L"start apps"; d.labels = 0; d.group = 1; d.hairline = 1;
    });
    add(L"Quiet", L"Grey icons, nothing extra", [](Design& d) {
        d.left = L""; d.centre = L"apps"; d.right = L"clock"; d.date = 0; d.iconStyle = 1; d.labels = 0; d.group = 1; d.height = 40; d.icon = 20; d.margin = 3;
        d.button = 38; d.hairline = 0; d.markSize = 2; d.markLong = 8; d.dimMinimized = 1; d.clickShow = 0;
    });
    add(L"Neon", L"Dark blue with bright edges", [](Design& d) {
        d.mode = 1; d.back = 0xFF0B1026; d.back2 = 0xFF2A0F3D; d.gradient = 1; d.accent = 0xFF00E5FF; d.text = 0xFFE6F7FF; d.border = 1;
        d.borderColour = 0xFF7C3AED; d.hover = 0x3300E5FF; d.active = 0x55FF2BD6; d.mark = 3; d.markSize = 2; d.markColour = 0xFFFF2BD6; d.buttonCorner = 10;
        d.startStyle = 1; d.away = 6; d.inset = 6; d.corner = 14; d.labels = 0; d.seconds = 1; d.badge = 0xFFFF2BD6; d.clickShow = 5;
    });
    add(L"Sunset", L"Warm colours", [](Design& d) {
        d.mode = 1; d.back = 0xFF7A1F3D; d.back2 = 0xFFC8553D; d.gradient = 1; d.accent = 0xFFFFD166; d.hover = 0x40FFFFFF; d.active = 0x5AFFFFFF;
        d.text = 0xFFFFF4E6; d.startStyle = 2; d.hairline = 0; d.labels = 0; d.left = L"start"; d.centre = L"apps"; d.buttonCorner = 12; d.clickShow = 9;
    });
    add(L"Paper", L"Light and round", [](Design& d) {
        d.mode = 2; d.back = 0xFFFBF7EF; d.text = 0xFF3B342A; d.accent = 0xFFB4532A; d.away = 8; d.inset = 6; d.corner = 24; d.border = 1;
        d.borderColour = 0xFFE3D9C6; d.buttonCorner = 18; d.startStyle = 3; d.length = 80; d.labels = 0; d.group = 1; d.hoverStyle = 2;
    });
    add(L"Big and clear", L"Large icons and text", [](Design& d) {
        d.height = 80; d.icon = 44; d.button = 72; d.labelWidth = 260; d.fontSize = 18; d.clockSize = 20; d.clockBold = 1; d.trayIcon = 26; d.trayButton = 44;
        d.glyph = 26; d.startSize = 38; d.markSize = 5; d.markLong = 32; d.mode = 1; d.back = 0xFF000000; d.text = 0xFFFFFFFF; d.accent = 0xFFFFD400;
    });
    add(L"Compact", L"Small, many windows fit", [](Design& d) {
        d.height = 32; d.icon = 16; d.button = 28; d.margin = 2; d.gap = 2; d.labelWidth = 130; d.fontSize = 11; d.clockSize = 11; d.oneLine = 1; d.startSize = 14;
        d.trayButton = 22; d.trayIcon = 14; d.glyph = 14; d.markSize = 2;
    });
    return v;
}

// ---- files -----------------------------------------------------------------------
static std::wstring designsDir() {
    std::wstring d = dataDir() + L"\\designs";
    CreateDirectoryW(d.c_str(), nullptr);
    return d + L"\\";
}
static std::wstring fileName(std::wstring n) {
    for (auto& c : n) if (c < 32 || wcschr(L"\\/:*?\"<>|", c)) c = L'_';
    while (!n.empty() && (n.back() == L' ' || n.back() == L'.')) n.pop_back();
    return n.substr(0, 60);
}
std::vector<NamedDesign> savedDesigns() {
    std::vector<NamedDesign> v;
    WIN32_FIND_DATAW fd;
    std::wstring dir = designsDir();
    HANDLE f = FindFirstFileW((dir + L"*.multibar").c_str(), &fd);
    if (f == INVALID_HANDLE_VALUE) return v;
    do {
        NamedDesign n;
        n.name = std::wstring(fd.cFileName).substr(0, wcslen(fd.cFileName) - 9);
        if (readDesign(readText(dir + fd.cFileName), n.d)) v.push_back(n);
    } while (FindNextFileW(f, &fd));
    FindClose(f);
    return v;
}
bool saveDesign(const std::wstring& name, const Design& d) {
    std::wstring n = fileName(name);
    return !n.empty() && writeText(designsDir() + n + L".multibar", designText(d));
}
void deleteDesign(const std::wstring& name) { DeleteFileW((designsDir() + fileName(name) + L".multibar").c_str()); }

const Design& Designs::of(const std::wstring& monitor) const {
    auto it = own.find(monitor);
    return it == own.end() ? all : it->second;
}
std::vector<std::pair<std::wstring, std::wstring>> appLooks(const std::wstring& t) {
    std::vector<std::pair<std::wstring, std::wstring>> v;
    for (size_t a = 0; a < t.size();) {
        size_t e = min(t.find(L';', a), t.size()), is = t.find(L'=', a);
        if (is < e && is > a && is + 1 < e) v.push_back({lower(t.substr(a, is - a)), t.substr(is + 1, e - is - 1)});
        a = e + 1;
    }
    return v;
}
// The look with that name, or none. Files are read again now and then: this is asked for every two seconds.
static const Design* lookNamed(const std::wstring& name) {
    static std::map<std::wstring, Design> all;
    static ULONGLONG at;
    if (all.empty() || GetTickCount64() - at > 30000) {
        at = GetTickCount64();
        all.clear();
        for (auto& d : savedDesigns()) all[d.name] = d.d;
        for (auto& d : readyDesigns()) all[d.name] = d.d;
    }
    auto it = all.find(name);
    return it == all.end() ? nullptr : &it->second;
}
Design Designs::now(const std::wstring& monitor, const std::wstring& exe) const {
    const Design& day = of(monitor);
    const Design* look = nullptr;
    bool app = false;
    if (!exe.empty() && !all.appDesigns.empty())
        for (auto& a : appLooks(all.appDesigns)) if (a.first == exe && (look = lookNamed(a.second))) { app = true; break; }
    SYSTEMTIME t;
    GetLocalTime(&t);
    bool in = !all.nightDesign.empty() && all.nightFrom != all.nightTo && (all.nightFrom < all.nightTo ? t.wHour >= all.nightFrom && t.wHour < all.nightTo : t.wHour >= all.nightFrom || t.wHour < all.nightTo);
    if (!look && in) look = lookNamed(all.nightDesign);
    if (!look && !in && all.daily) {
        static std::vector<NamedDesign> own;
        static ULONGLONG at;
        if (!at || GetTickCount64() - at > 30000) { at = GetTickCount64(); own = savedDesigns(); }
        auto& ready = readyDesigns();
        size_t first = all.daily == 2 ? 0 : ready.size(), n = first + (all.daily == 1 ? 0 : own.size());
        if (n) {
            size_t i = daysBetween({2020, 1, 0, 1}, {t.wYear, t.wMonth, 0, t.wDay}) % n;
            look = i < first ? &ready[i].d : &own[i - first].d;
        }
    }
    if (!look) return day;
    Design d = dressed(*look, day);
    d.edge = day.edge;   // windows should not have to move twice a day
    d.autoHide = day.autoHide;
    d.reserve = day.reserve;
    d.none = day.none;
    if (app) {           // and nothing may jump when another window comes to the front
        d.height = day.height;
        d.away = day.away;
        d.blur = day.blur;
    }
    return d;
}
Design& Designs::edit(const std::wstring& monitor) {
    auto it = own.find(monitor);
    return it == own.end() ? all : it->second;
}
// design.txt: the design for all monitors, then one block per monitor that has its own.
static const wchar_t* kMonitor = L"monitor: ";
void Designs::load() {
    std::wstring t = readText(dataDir() + L"\\design.txt");
    *this = Designs();
    if (t.empty()) {   // before 0.8 the few choices were in settings.txt
        all.labels = g_cfg.labels;
        all.group = g_cfg.group;
        all.autoHide = g_cfg.autoHide;
        setPart(all, Kind::Search, g_cfg.search);
        setPart(all, Kind::TaskView, g_cfg.taskView);
        setPart(all, Kind::Widgets, g_cfg.widgets);
        setPart(all, Kind::Bell, g_cfg.bell);
        if (g_cfg.centre) std::swap(all.left, all.centre);
        return;
    }
    size_t a = 0;
    std::wstring monitor;
    while (a != std::wstring::npos) {
        size_t b = t.find(kMonitor, a);
        Design d;
        if (readDesign(t.substr(a, b == std::wstring::npos ? b : b - a), d)) {
            if (monitor.empty()) all = d;
            else own[monitor] = d;
        }
        if (b == std::wstring::npos) break;
        size_t from = b + wcslen(kMonitor);
        a = t.find(L'\n', from);
        monitor = t.substr(from, a == std::wstring::npos ? a : a - from);
        while (!monitor.empty() && monitor.back() <= L' ') monitor.pop_back();
    }
}
bool Designs::save() const {
    std::wstring t = designText(all);
    for (auto& o : own) t += kMonitor + o.first + L"\r\n" + designText(o.second);
    return writeText(dataDir() + L"\\design.txt", t);
}

bool appsCentred(const Design& d) {
    for (Kind k : partsOf(d.centre)) if (k == Kind::Apps) return true;
    return false;
}
void centreApps(Design& d) {   // everything on the left side moves to the centre, or back
    bool back = appsCentred(d);
    std::wstring &from = back ? d.centre : d.left, &to = back ? d.left : d.centre;
    to += (to.empty() || from.empty() ? L"" : L" ") + from;
    from.clear();
}

// ---- monitors --------------------------------------------------------------------
static std::map<std::wstring, std::wstring> g_ids;   // Windows needs long to answer, and it is asked every few seconds
void stableIdsForget() { g_ids.clear(); }
std::wstring stableId(const std::wstring& device) {
    static ULONGLONG since;
    if (GetTickCount64() - since > 15000) { since = GetTickCount64(); g_ids.clear(); }
    auto it = g_ids.find(device);
    if (it != g_ids.end()) return it->second;
    // \\.\DISPLAY1 can swap between restarts; the interface name follows the actual screen.
    DISPLAY_DEVICEW d = {sizeof d};
    if (EnumDisplayDevicesW(device.c_str(), 0, &d, 1 /* EDD_GET_DEVICE_INTERFACE_NAME */) && d.DeviceID[0]) return g_ids[device] = d.DeviceID;
    return device;
}

// ---- colours -----------------------------------------------------------------------
static DWORD regDword(const wchar_t* key, const wchar_t* name, DWORD def) {
    DWORD v = def, n = sizeof v;
    RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, nullptr, &v, &n);
    return v;
}
Gdiplus::Color colourOf(int c) { return Gdiplus::Color((BYTE)(c >> 24), (BYTE)(c >> 16), (BYTE)(c >> 8), (BYTE)c); }
// With "Transparency effects" off in Windows' settings, a blurred window becomes solid black.
bool blurs(const Design& d) {
    static ULONGLONG looked = 0;
    static bool on = true;
    if (!looked || GetTickCount64() - looked > 2000) {
        looked = GetTickCount64();
        on = regDword(L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", L"EnableTransparency", 1);
    }
    return on && d.blur && d.opacity < 100 && d.hoverStyle != 4;   // icons that grow out of the bar need a window larger than it, and Windows blurs all of a window
}
static double lightness(const Gdiplus::Color& c) {   // as the eye sees it, 0 to 1
    auto part = [](BYTE v) { double x = v / 255.0; return x <= 0.03928 ? x / 12.92 : pow((x + 0.055) / 1.055, 2.4); };
    return 0.2126 * part(c.GetR()) + 0.7152 * part(c.GetG()) + 0.0722 * part(c.GetB());
}
static double contrast(const Gdiplus::Color& a, const Gdiplus::Color& b) {
    double x = lightness(a), y = lightness(b);
    return x > y ? (x + 0.05) / (y + 0.05) : (y + 0.05) / (x + 0.05);
}
static Gdiplus::Color readableOn(Gdiplus::Color c, const Gdiplus::Color& back) {   // a colour that hardly shows is moved towards white or black
    if (contrast(c, back) >= 3) return c;
    int to = lightness(back) < 0.18 ? 255 : 0;
    for (int i = 0; i < 20 && contrast(c, back) < 5; i++) {
        auto step = [&](BYTE v) { return (BYTE)(v + (to - v) / 8); };
        c = Gdiplus::Color(c.GetA(), step(c.GetR()), step(c.GetG()), step(c.GetB()));
    }
    return c;
}
Theme themeOf(const Design& d) {
    using Gdiplus::Color;
    bool light = d.mode == 2 || (d.mode == 0 && regDword(L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", L"SystemUsesLightTheme", 0));
    DWORD ac = regDword(L"Software\\Microsoft\\Windows\\DWM", L"AccentColor", 0xFFD47800);   // ABGR
    Color accent(ac & 255, ac >> 8 & 255, ac >> 16 & 255);
    Theme t;
    t.light = light;
    if (light) t = {Color(238, 238, 238), Color(210, 214, 222), Color(150, 255, 255, 255), Color(230, 255, 255, 255), Color(27, 27, 27),
                    Color(120, 90, 90, 90), accent, Color(255, 244, 178, 102), Color(90, 128, 128, 128), accent, 0, true};
    else t = {Color(32, 32, 32), Color(52, 56, 70), Color(22, 255, 255, 255), Color(38, 255, 255, 255), Color(255, 255, 255),
              Color(140, 200, 200, 200), accent, Color(255, 150, 84, 20), Color(90, 160, 160, 160), accent, 0, false};
    if (d.accent) t.accent = t.badge = colourOf(d.accent);
    if (d.back) t.bg = colourOf(d.back | 0xFF000000);
    if (d.back2) t.bg2 = colourOf(d.back2 | 0xFF000000);
    if (!d.accent) t.accent = readableOn(t.accent, t.bg);   // Windows' own accent can be as dark as the bar
    if (d.text) { t.text = colourOf(d.text); t.dim = Color(130, t.text.GetR(), t.text.GetG(), t.text.GetB()); }
    int bright = d.text || !isKept(d.image) || d.imageOpacity < 60 || d.imageFit == 3 ? -1 : pictureLight(d.image);
    if (bright >= 0) {   // letters that can be read on the picture
        auto of = [](const Color& c) { return (c.GetR() * 77 + c.GetG() * 150 + c.GetB() * 29) >> 8; };
        if (d.imageTint == 2) bright = bright * of(t.accent) / 255;
        bright = (bright * (100 - d.imageDark) / 100 * d.imageOpacity + of(t.bg) * (100 - d.imageOpacity)) / 100;
        if (bright > 165) { t.text = Color(27, 27, 27); t.dim = Color(120, 90, 90, 90); t.hover = Color(24, 0, 0, 0); t.active = Color(46, 0, 0, 0); t.flash = Color(255, 244, 178, 102); }
        else if (bright < 110) { t.text = Color(255, 255, 255); t.dim = Color(140, 200, 200, 200); t.hover = Color(28, 255, 255, 255); t.active = Color(52, 255, 255, 255); t.flash = Color(255, 150, 84, 20); }
    }
    if (d.hover) t.hover = colourOf(d.hover);
    if (d.active) t.active = colourOf(d.active);
    if (d.flash) t.flash = colourOf(d.flash);
    if (d.borderColour) t.border = colourOf(d.borderColour);
    if (d.badge) t.badge = colourOf(d.badge);
    t.textRef = RGB(t.text.GetR(), t.text.GetG(), t.text.GetB());
    return t;
}
