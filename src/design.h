// What a bar looks like. One Design describes everything a person can change; the real bars
// and the designer's preview are drawn from it by the same code in render.cpp.
#pragma once
#include "common.h"
#include "pictures.h"
#include <functional>
#include <map>

struct Design {
    // Which parts sit where, left to right. Names are in partName().
    std::wstring left = L"start apps", centre, right = L"tray status clock bell desktop";
    // Place and size, in units of 1/96 inch
    int edge = 0;                                  // 0 bottom, 1 top, 2 left, 3 right
    int height = 48, length = 100, fit = 0;        // length: percent of the monitor; fit: only as long as needed
    int away = 0, inset = 0;                       // distance from the edge, padding at both ends
    int reserve = 1, autoHide = 0, hideDelay = 500;
    int hideWhen = 0, showDelay = 0;               // hideWhen: 0 always, 1 while a window reaches it, 2 while one is maximized
    int none = 0;                                  // this monitor has no bar; its windows are on the main one
    // Background
    int mode = 0;                                  // 0 as Windows, 1 dark, 2 light
    int back = 0, opacity = 100, blur = 0;
    int solid = 0, faint = 100;                    // solid: opaque while a window is maximized; faint: strength while the mouse is elsewhere
    int gradient = 0, back2 = 0;                   // 0 none, 1 left to right, 2 top to bottom
    std::wstring image;
    int imageFit = 0, imageOpacity = 100;          // 0 fill, 1 tile, 2 as high as the bar and repeated, 3 the same once, 4 stretched
    int imageAt = 50, imageSpeed = 100;            // which part of it shows, or where it is, in percent; of an animation
    int imageBlur = 0, imageDark = 0, imageTint = 0;   // px; percent; 0 its own colours, 1 grey, 2 in the accent colour
    int imageDrift = 0;                            // a repeated one slides along: pixels in a second
    std::wstring buttonPicture;                    // behind the buttons of apps
    int buttonPictureOn = 0, buttonPictureFit = 0; // 0 the window in use, 1 open apps, 2 all; 0 filled, 1 stretched
    std::wstring drawing;                          // what somebody drew on the bar: a second picture, over everything that moves
    int drawingFit = 0, drawingAt = 50, drawingOpacity = 100;   // 0 as high as the bar, 1 stretched
    int corner = 0, border = 0, borderColour = 0, hairline = 1;
    // Colours; 0 is automatic
    int text = 0, accent = 0, hover = 0, active = 0, flash = 0, badge = 0;
    // App buttons
    int icon = 24, button = 44, gap = 4, margin = 4, buttonCorner = 5;
    int labels = 1, labelWidth = 160, group = 0, allMonitors = 0, pins = 1;
    int iconStyle = 0, iconColour = 0, dimMinimized = 0;   // 0 as they are, 1 grey, 2 one colour, 3 grey until the mouse comes
    int sort = 0;                                  // open windows without a pin: 0 as they were opened, 1 newest first, 2 by the name of the app
    std::wstring hidden;                           // programs that never get a button, "one.exe; two.exe"
    int hoverStyle = 0, grow = 25, smooth = 1;     // 0 highlight, 1 grow, 2 lift, 3 nothing, 4 grow with the neighbours, 5 a light at the mouse
    int labelText = 0;                             // 0 the title of the window, 1 the name of the app
    int labelsFor = 0;                             // titles: 0 on every button, 1 only for the window in use
    int badges = 0, progress = 1, several = 0;     // badges: 0 number, 1 dot, 2 none; several: more windows show 0 a second mark, 1 one each, 2 a number, 3 nothing
    int activeFill = 1, plates = 0;                // plates: every button has a background
    // A box around the button of an app, see boxes.cpp
    int appBox = 0, boxFor = 0, boxShape = 0;      // 0 none, 1 filled, 2 outline, 3 both, 4 glass, 5 raised, 6 neon, 7 corners; for: 0 all, 1 open apps, 2 the one in use
    int boxFill = 14, boxLine = 1, boxSpace = 1;   // percent, and pixels
    int boxFrom = 0, boxColour = 0, boxLineColour = 0, boxUsed = 0, boxShadow = 0;   // from: 0 a chosen colour, 1 the colour of the app's icon
    // The mark at an open app
    int mark = 0, markSide = 0, markSize = 3, markLong = 16, markColour = 0;   // 0 line, 1 dot, 2 full width, 3 frame, 4 none
    // Movement
    int motion = 1;                                // 0 as Windows, 1 quick, 2 calm, 3 springy, 4 off
    int arrive = 0;                                // new buttons: 0 grow, 1 rise, 2 fade, 3 pop up, 4 are just there
    int starting = 0, attention = 1, press = 0;    // starting: 0 bounce, 1 pulse, 2 light, 3 nothing; attention: 0 colour, 1 pulse, 2 hop, 3 shake; press: 0 dip, 1 ripple, 2 nothing
    int glide = 1, startMove = 1, roll = 1;        // the mark, the Start button, the digits of the clock
    // What moves behind the buttons: see show.cpp
    int show = 0, show1 = 0, show2 = 0, showPower = 70, showSpeed = 100, rest = 1, restFull = 0, touch = 1, everyTick = 0;   // rest: stands still on battery; restFull: and while something fills any screen; touch: the mouse changes it
    int rim = 0, rimColour = 0;                    // light along the edge: 0 none, 1 runs round, 2 breathes, 3 rainbow
    int follow = 0, followColour = 0, followHue = 1, followSize = 100, followPower = 85, followStay = 100;   // what answers to the mouse on the bar: see follow.cpp; followHue: 0 one colour, 1 changes along the bar, 2 as the mouse moves
    int clickShow = 1, clickHue = 0, click1 = 0, click2 = 0, clickSize = 100, clickSpeed = 100, clickButtons = 0, clickHop = 1;   // what a click on empty space starts: see clicks.cpp; clickHue: 0 the accent colour, 1 two of your own, 2 all of them
    // Clock
    int time = 1, hours = 0, seconds = 0;          // hours: 0 as Windows, 1 24, 2 12
    int date = 1, dateStyle = 0, oneLine = 0, dateFirst = 0;
    std::wstring dateFormat = L"ddd d MMM";
    int clockSize = 12, clockBold = 0, clockAlign = 0, clockColour = 0;   // 0 right, 1 centre, 2 left
    // Start button
    int startStyle = 0, startSize = 20, startColour = 0;   // 0 four squares, 1 circle, 2 dots, 3 lines, 4 text, 5 picture
    std::wstring startText = L"Start", startImage;
    // Tray and status
    int trayIcon = 16, trayButton = 28, glyph = 16;
    int network = 1, sound = 1, battery = 1, percent = 0, bellCount = 1;
    int calendar = 0;                              // the clock opens: 0 what fits, 1 Windows' notifications, 2 our calendar
    int panel = 0;                                 // the status icons open: 0 what fits, 1 Windows' quick settings, 2 our panel
    int loadStyle = 0, loadColour = 0;             // 0 numbers, 1 bars, 2 graph
    // The parts people fill themselves; see own.cpp
    std::wstring own1, ownPicture1, ownOpen1, own2, ownPicture2, ownOpen2, own3, ownPicture3, ownOpen3;
    int ownSize = 12, ownBold = 0, ownColour = 0, ownPlates = 0;
    // Mouse
    int preview = 1, previewDelay = 300, tips = 1;
    int click = 0, middle = 0;                     // click: on the window in use, 0 minimizes; middle: 0 another window, 1 close, 2 nothing, 3 minimize, 4 to the next monitor
    int groupClick = 0, lock = 0;                  // groupClick: several windows, 0 shows all, 1 the next one, 2 the one used last; lock: buttons cannot be dragged
    int key1 = 0, key2 = 0, key3 = 0;              // what Ctrl + Alt + Shift + 1, 2 and 3 do, see kEmpty; for the whole PC
    int volumeStep = 0, desktopOne = 0;            // desktopOne: "show desktop" clears only the monitor of its bar
    int previewSize = 1, emptyMiddle = 0, startOn = 0;   // startOn: the Windows key, 0 at the window in use, 1 at the mouse, 2 main monitor; counts for the whole PC
    int bring = 1;                                 // a window that shows what was opened from this desktop comes here
    int comeback = 1;                              // windows go back when this monitor was off and returns
    int wheel = 0, twice = 0;                      // wheel: 0 nothing, 1 volume, 2 next window, 3 shows and minimizes the one under the mouse; twice: on empty space, see kEmpty in design.cpp
    // Text
    int textEdge = 0;                              // a soft edge that keeps it readable: 0 over pictures and what moves, 1 always, 2 never
    std::wstring font = L"Segoe UI";
    int fontSize = 12, bold = 0;
    // Another look for some hours of the day; counts for the whole PC
    std::wstring nightDesign;                      // the name of a ready-made design or one of your own; empty: never
    int nightFrom = 20, nightTo = 7;
    std::wstring appDesigns;                       // "fm.exe=Neon grid;code.exe=...": the look of a bar while that app is the one in use on its monitor
    int daily = 0;                                 // another design every day: 1 of the ready-made ones, 2 of your own, 3 of both
};

// Every setting once: how it is stored, and how the designer shows it.
struct Field {
    enum Type { Number, Toggle, Choice, Colour, Text, Picture, FontName, Parts, Open } type;
    const wchar_t* key;
    int Design::*num;
    std::wstring Design::*str;
    int lo, hi;
    const wchar_t* page;
    const wchar_t* label;
    const wchar_t* choices;                        // "First|Second", or the unit of a number
    bool (*when)(const Design&);                   // shown only if this holds
};
const std::vector<Field>& designFields();
bool same(const Design& a, const Design& b);
std::wstring designText(const Design& d);          // only what differs from the standard design
bool readDesign(const std::wstring& text, Design& d);   // false: not a design

enum class Kind { None, Start, Search, TaskView, Widgets, Apps, Pin, Window, Tray, Quick, Clock, Bell, Desktop, Icon, Space, Line, Music, Load, Own1, Own2, Own3 };
struct Part { Kind kind; const wchar_t* name; const wchar_t* label; };
const std::vector<Part>& parts();
std::vector<Kind> partsOf(const std::wstring& zone);
std::wstring zoneText(const std::vector<Kind>& v);
bool hasPart(const Design& d, Kind k);
bool forAll(const Field& f);                       // counts for the whole PC, not for one monitor
void setPart(Design& d, Kind k, bool on);          // puts it where Windows would

bool appsCentred(const Design& d);
void centreApps(Design& d);                        // to the centre, or back to the left


struct NamedDesign { std::wstring name, about; Design d; };
const std::vector<NamedDesign>& readyDesigns();
void keepWhole(Design& d, const Design& now);            // what a design must not change: settings for the whole PC, hidden apps
std::vector<std::pair<std::wstring, std::wstring>> appLooks(const std::wstring& t);   // the parts of appDesigns
struct BoxStyle { const wchar_t* name; Design d; };
const std::vector<BoxStyle>& boxStyles();
void useBoxes(Design& d, const Design& from);      // only what the boxes are, not their colours
Design dressed(const Design& look, const Design& now);   // the look of one, the habits and own parts of the other
std::vector<NamedDesign> savedDesigns();
bool saveDesign(const std::wstring& name, const Design& d);
void deleteDesign(const std::wstring& name);
bool pickFile(HWND owner, bool save, const wchar_t* filter, const wchar_t* ext, std::wstring& path);   // asks for a file
extern const wchar_t kPictures[], kIcons[];               // the filters for that

struct Designs {
    Design all;
    std::map<std::wstring, Design> own;            // monitors with a design of their own
    const Design& of(const std::wstring& monitor) const;
    Design now(const std::wstring& monitor, const std::wstring& exe = L"") const; // the same, or how it looks at this hour  // exe: of the window in use there
    Design& edit(const std::wstring& monitor);     // the one that monitor uses
    void load();
    bool save() const;
};
extern Designs g_designs;

Theme themeOf(const Design& d);
bool blurs(const Design& d);                        // it asks for blur, and Windows would do it
bool barsHave(Kind k);                             // bar.cpp: some bar shows that part

// ---- render.cpp
struct Item {
    Kind kind = Kind::None;
    RECT rc = {};
    App app;                 // Pin
    HWND hwnd = nullptr;     // Window (the one used last, if the button stands for several), Icon
    std::vector<HWND> all;   // Window: every window behind the button
    UINT id = 0;             // Icon
    bool wide = true;        // Window: there is room for its title
    int zone = 0, part = 0;  // which part of the design it belongs to
    HMONITOR mon = nullptr;  // Pin and Window: of its bar
    std::wstring slot;       // Pin and Window: the app, so that a window takes over the place of its pin
};
struct ItemLook {            // what an app button or tray icon shows right now
    BitmapPtr icon, badge;
    std::wstring title, count;
    bool active = false, flash = false, minimized = false, starting = false;
    int progress = 0, progressState = 0;
};
struct Scene {               // the state of the PC, real or pretended
    std::vector<Item> apps, icons;   // pins and windows in order; tray icons that stay visible
    std::function<ItemLook(const Item&, int px)> look;
    QuickStatus quick;
    int fresh = 0;
    MediaState media;
    LoadState load;
    SYSTEMTIME now = {};
};
// Where one button is drawn right now and what it is doing. Everything here follows the layout with a delay.
struct Act {
    std::wstring key;
    Item item;
    ItemLook look;                        // kept, so that a button can still be drawn on its way out
    float at = 0, len = 0, toAt = 0, toLen = 0, vAt = 0, vLen = 0;   // in pixels, along the space the bar may use
    float in = 1, glow = 0, press = 0, on = 0;   // 0 to 1: there, under the mouse, pressed, in use
    float size = 1, push = 0;             // growing together with its neighbours
    bool gone = false;                    // on its way out
    double busy = -1, wants = -1, tap = -1;   // seconds since its app was started, since it wants attention, since the click; -1 is no
    POINT tapAt = {};
    std::wstring text, was;               // of the clock, now and before
    float roll = 1;
    unsigned long long content = 0, drawn = 0;   // fingerprints: of what it shows, and of the last picture of it
    int lo = 0, hi = 0;                   // the part of the bar that picture took
};
// What answers to the mouse, drawn between the background and the buttons. Places are in units, along the space the bar may use.
struct Follow {                           // follow.cpp
    int kind = 0;
    bool in = false;
    float x = 0, up = 0, speed = 0;       // where the effect is, a little behind the mouse; up: from the screen edge
    float wait = 0;                       // nothing changes for so many seconds, unless the mouse moves
    float seenX = 0, seenUp = 0, still = 0, fade = 0, t = 0, way = 0, debt = 0;   // way: how far the mouse went; debt: bits still to come
    std::vector<float> heat, high, pace;  // for every few units along the bar: how much the mouse was there; the height and speed of water
    struct Bit { float x, y, vx, vy, age, life, size; int seed; };
    std::vector<Bit> bits;
};
struct Clicks {                           // clicks.cpp: the clicks whose effects are still to be seen
    static const int kMost = 6;
    struct One { float at = 0, across = 0, strong = 1; double age = 0; int kind = 0, seed = 0; } one[kMost];   // at: along the space, as BarView::mouse
    int n = 0, row = 0;                   // row: how many came quickly after each other
    double when = 0;
};
double seconds();                                   // since the start of the PC, exactly
struct BarView {
    Design d;
    Theme theme;
    UINT dpi = 96;
    SIZE size = {};
    std::vector<Item> items;
    int hot = -1, down = -1, over = -1;   // over: under something dragged in from another program
    bool dropTarget = false;
    // --- movement: see motion.cpp
    int space = 0, from = 0;              // the length it may use, and where in there it starts
    float bodyAt = 0, bodyLen = 0, vAt = 0, vLen = 0;   // on its way there
    float at = 0, len = 0;                // the same, with what growing icons add: this is what is drawn
    std::vector<Act> acts;                // one for each item, then those on their way out
    float markAt = 0, markLen = 0, markIn = 0;   // the mark that glides to the window in use
    float mouse = 0, mouseAcross = -1, near_ = 0; // for effects that follow the mouse; near_: 0 to 1, it is over the bar
    bool gentle = false;                  // all that moves now is small and slow: 62 pictures a second are enough
    double stirredAt = 0;                 // when the mouse last moved there
    std::vector<std::pair<int, int>> left;   // where buttons were that have just gone, still to be cleaned up
    float carried = 0;                    // where the button that is being dragged is held
    int carriedOver = -1;                 // the button whose place it would take
    double now = 0;                       // the time of this picture, in seconds
    Follow follow;
    Clicks clicks;
    bool fxLive = false, fxDue = false;   // effects still move; this picture shows them anew
    double fxAt = 0, fxWait = 0;          // when they were last moved; the seconds from there to their next picture
    int realLength = 0;                   // in the preview: the length of the bar on the monitor, if that is longer; 0 otherwise
    int px(int v) const { return MulDiv(v, dpi, 96); }
    bool side() const { return d.edge >= 2; }
    bool stirred() const { return (near_ > 0 && near_ < 1) || ::seconds() - stirredAt < 0.2; }   // what follows the mouse needs more pictures only while it moves
};
void layoutBar(BarView& b, const Scene& s, int maxLength);   // sets size.cx and items; size.cy must be set
void paintBar(Gdiplus::Graphics& g, BarView& b, const Scene& s);   // all of it at once, standing still
void drawBack(Gdiplus::Graphics& g, const BarView& b, SIZE z, bool pictures = true);   // false: somebody else adds the pictures
void drawItems(Gdiplus::Graphics& g, BarView& b, const Scene& s, int lo, int hi);   // those that touch this part
unsigned long long pictureOf(const BarView& b, const Act& a, int n, int& lo, int& hi);
unsigned long long contentOf(const BarView& b, const Scene& s, const Item& it, const ItemLook& k);
struct DrawTarget { unsigned* px; int stride; RECT clip; };
void drawInto(const DrawTarget& t);                 // the pixels behind the Graphics that drawItems gets next, so that it can copy ready pictures; {} for none
void keptTidy();                                    // frees ready pictures that nobody used since the last call
int hitItem(const BarView& b, POINT p);
std::wstring clockText(const Design& d, const SYSTEMTIME& t);

// ---- own.cpp
struct OwnPart { std::wstring Design::*text, Design::*picture, Design::*open; };
const OwnPart& ownPart(int n);
int ownIndex(Kind k);                               // or -1
bool ownUses(const Design& d, const wchar_t* what);   // some own part on the bar has this in its text
std::wstring ownText(const std::wstring& pattern, const Scene& s, bool widest = false);   // widest: for measuring
void ownOpen(const std::wstring& what, HMONITOR mon);
SYSTEMTIME addDays(const SYSTEMTIME& t, int days);
int daysBetween(const SYSTEMTIME& a, const SYSTEMTIME& b);   // both without a time
int weekOf(const SYSTEMTIME& t);                    // the number of its week
Gdiplus::Color colourOf(int c);
void drawPart(Gdiplus::Graphics& g, Kind k, float cx, float cy, float u, const Gdiplus::Color& c);
void drawStart(Gdiplus::Graphics& g, const Design& d, float cx, float cy, float u, const Gdiplus::Color& c, float alive = 0, double now = 0);
void drawMediaButton(Gdiplus::Graphics& g, int button, bool playing, float cx, float cy, float u, const Gdiplus::Color& c);
bool haveGlyphs();
const std::wstring& glyphFont();                    // Windows' font of symbols
void drawText(Gdiplus::Graphics& g, const std::wstring& t, const RECT& r, const std::wstring& font, float px, bool bold,
              const Gdiplus::Color& c, int align = 0, bool wrap = false);   // align: 0 left, 1 centre, 2 right
Gdiplus::SizeF measure(const std::wstring& t, const std::wstring& font, float px, bool bold);

// ---- motion.cpp: buttons move to where the layout puts them
void settleBar(BarView& b, const Scene& s);         // after every layout: finds out what is new, gone or different
bool stepBar(BarView& b, double seconds);           // true while something still moves
void restBar(BarView& b);                           // everything to its end at once
bool moves(const Design& d);                        // animations are on
int mouseOn(BarView& b, POINT p, bool in);          // tells it where the mouse is; returns the button there or -1
// ---- effects.cpp: what answers to the mouse
double stepEffects(BarView& b, bool may);           // after stepBar; returns the seconds until they need another picture, or a very long time. may: false on battery, in games ...
bool effectsSpan(const BarView& b, int& lo, int& hi);   // the pixels along the space that they cover now
void paintEffects(const BarView& b, unsigned* px, int stride, int w, int h, const RECT& part);   // px: where the first pixel of the bar would be
bool answers(const Design& d);                      // it has such effects
struct Stage;                                       // brush.h
bool stepFollow(BarView& b, double dt);             // true while something moves
bool followStirs(const BarView& b);                 // the mouse moved, came or left since the last step
bool followSpan(const BarView& b, int& lo, int& hi);
void paintFollow(const BarView& b, const Stage& s);   // a place x on the bar is at x - b.at on the stage
bool stepClicks(BarView& b, double dt);
void clickOn(BarView& b, POINT p);                  // starts it; p: in the bar
float clickHop(const BarView& b, const Act& a);     // how high it lifts that button now, in whole pixels
bool clicksSpan(const BarView& b, int& lo, int& hi);
void paintClicks(const BarView& b, const Stage& s);

int headroom(const BarView& b);                     // how far icons may reach over the bar's edge
struct MarkPlace { float at, len; };
bool boxed(const Design& d, const Item& it);
void drawBox(Gdiplus::Graphics& g, const BarView& b, const ItemLook& k, const RECT& r, float on, float light);
void fillBox(Gdiplus::Graphics& g, const BarView& b, const RECT& r, const Gdiplus::Color& c);   // in the shape of the boxes
MarkPlace markOf(const BarView& b, const Act& a, bool active);   // along the bar

// ---- show.cpp: what moves behind the buttons
struct ShowArea { unsigned* px; int stride, w, h; };   // the bar alone, already with its background; premultiplied colours
void paintShow(const BarView& b, const ShowArea& a, double t);
void paintRim(const BarView& b, const ShowArea& a, double t);
RECT rimArea(const BarView& b, int w, int h);       // the part of the bar that it can change
Gdiplus::Color showColour(const Design& d, const Theme& t, int which);   // its first or second colour
double showPause(const Design& d, bool mouse = false);                  // seconds between two pictures; 0: nothing moves behind this design
bool movesBehind(const Design& d);                  // something behind the buttons moves by itself
void clipToBar(const BarView& b, unsigned* px, int stride, int w, int h, const RECT& part);   // only that part
void clipToBar(const BarView& b, unsigned* px, int w, int h);   // empties what is outside of its outline and round corners
Lay layOf(const BarView& b);                         // of its picture
Lay layOfDrawing(const BarView& b);
extern bool g_pretendSound;                         // the designer moves to a pretend beat while the PC is silent
double soundLevel(double ago);                      // 0 to 1, how loud the PC was that many seconds ago

// ---- canvas.cpp: keeps the picture of a bar and draws only what changed
class BarCanvas {
public:
    ~BarCanvas();
    // Draws the bar as it is now and returns the part of the picture that is different, or an empty rectangle.
    RECT paint(BarView& b, const Scene& s, bool show);
    HDC dc() const { return dc_; }
    const unsigned* pixels() const { return out_; }
    SIZE size() const { return {w_, h_}; }          // as long as the space for the bar, and with the headroom
    RECT bar() const { return bar_; }               // where in the picture the bar is
private:
    void resize(int w, int h);
    HDC dc_ = nullptr;
    HBITMAP bmp_ = nullptr;
    HGDIOBJ old_ = nullptr;
    unsigned* out_ = nullptr;
    int w_ = 0, h_ = 0;
    std::vector<unsigned> back_, mix_, front_, layer_;
    std::vector<unsigned> fx_;                      // what answers to the mouse: only the part fxAt_ of the picture, and nothing most of the time
    RECT fxAt_ = {};
    PictureLayer image_, drawing_;                  // only while something moves; else they are part of back_
    RECT bar_ = {};
    Design design_;
    Theme theme_;
    UINT dpi_ = 0;
    int real_ = 0;
    bool dropTarget_ = false, shown_ = false;
    float mark_[3] = {};
};
#ifdef __GNUC__
#define WIDE __attribute__((target("avx2")))
#else
#define WIDE
#endif
bool wideSteps();                                   // this processor can do eight pixels at a time (AVX2); functions for that are marked WIDE
void blendOver(unsigned* to, const unsigned* below, const unsigned* above, int n);   // to = above over below

// ---- frames.cpp
static const UINT WM_FRAME = WM_APP + 6;
void framesTell(HWND h);                            // the window that gets WM_FRAME
void framesStart();                                // when it does, before anybody asks for the next one
void frameNext(double pause = 0);                   // one, at the next picture of the monitor that is at least this far away
// ---- popup.cpp: our small windows fade in, glide to a new place, and fade out
typedef HANDLE HTHUMBNAIL;
void softPlace(HWND h, const RECT& to, int edge);  // edge: of the bar it belongs to
void softClose(HWND h, const std::vector<HTHUMBNAIL>& pictures = {});   // also destroys it and the live pictures in it
bool softMoves(HWND h);
void softFrame();
RECT softSize(HWND h);                              // what it will have when it has arrived
void softPaint(HWND h, void (*draw)(HDC dc, const RECT& c));   // answers WM_PAINT; while the window glides, one drawing in its final size is enough
void softRedraw(HWND h);                            // there is something new to see in it
double barsPace();                                  // the least time between two pictures of something that moves
struct Took {                                       // how long pictures take, for the log
    int n = 0;
    double sum = 0, most = 0;
    int which = 0;                                  // the longest one; the first ones also load icons and fonts
    void add(double s) { n++; sum += s; if (s > most) { most = s; which = n; } }
    double each() const { return n ? sum / n * 1000 : 0; }
};
