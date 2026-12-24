// The window with the settings and the designer (designer.cpp): what its pages are made of. A page is a
// function that draws from y down, inside r, and returns how high it is. It runs once for the input and
// for every picture, so "if (button(...))" is all there is to a button.
#pragma once
#include "design.h"

struct Input {
    POINT p = {-1, -1};
    bool down = false, pressed = false, released = false, right = false;
    int wheel = 0, key = 0;
    std::wstring chars;
};
struct Look { Gdiplus::Color bg, side, card, cardHot, line, text, dim, accent, onAccent, field; bool light; };
struct Monitor { std::wstring id, label; HMONITOR h; RECT rc; UINT dpi; };
extern HWND g_wnd;
extern Input g_in;
extern Gdiplus::Graphics* g_g;               // for what the functions below cannot draw; it is slower
extern Look g_look;
extern RECT g_clip;                          // the part of the window that is visible for this page
extern std::wstring g_active, g_focus;       // the control being dragged; the text box being typed in
extern bool g_again;                         // draw once more, because this picture is out of date already
extern UINT g_dpi;
extern float g_dt;                           // seconds since the last picture
extern double g_now;                         // seconds
extern std::function<void()> g_later;        // for dialogs: they open after the picture, never inside it
extern std::vector<Monitor> g_monitors;
extern std::wstring g_target;                // the monitor whose design is shown, or empty for all of them
extern Design g_d;                           // that design; change it and the rest follows, undo included
extern Designs g_edit;
extern Designs g_saved;                       // what the bars have

int px(double v);
RECT rect(int x, int y, int w, int h);
bool inside(const RECT& r);                  // the mouse is there
bool drawn(const RECT& r);                   // this part is being drawn; otherwise drawing it is a waste
bool clicked(const RECT& r);
void put(const RECT& r, const unsigned* from, int stride, bool over);   // pixels; over: they are see-through
void box(const RECT& r, double rad, const Gdiplus::Color& c);
void outline(const RECT& r, double rad, const Gdiplus::Color& c, double w = 1);
// Every text goes through tr() in say and widthOf, so pages just write it in English. Only texts with something put into them
// call tr themselves. What a person typed is drawn with sayAsIs.
int widthOf(const std::wstring& t, double size = 13, bool bold = false);
void say(const std::wstring& t, const RECT& r, const Gdiplus::Color& c, int align = 0, double size = 13, bool bold = false, bool wrap = false);
void sayAsIs(const std::wstring& t, const RECT& r, const Gdiplus::Color& c, int align = 0, double size = 13, bool bold = false, bool wrap = false);
void stir(const RECT& r);                    // this part needs another picture soon
float eased(const RECT& r, float to);
bool button(const std::wstring& t, const RECT& r, bool strong = false, bool enabled = true);
bool toggle(const RECT& r, bool on);         // true when it was clicked
int segments(const std::vector<std::wstring>& names, const RECT& r, int on);   // the one that was clicked, or -1
bool textBox(const std::wstring& id, const RECT& r, std::wstring& value, bool live, const std::wstring& hint = L"", int align = 0);
bool slider(const std::wstring& id, const RECT& r, int& v, int lo, int hi);
void openList(const RECT& by, std::vector<std::wstring> names, int current, std::function<void(int)> pick);
void chooser(const RECT& r, const std::vector<std::wstring>& names, int on, std::function<void(int)> pick);   // shows the choice and opens the list
void note(const std::wstring& t);            // a short message at the bottom
void lives(const RECT& r, std::function<bool(bool)> draw, std::function<bool()> keen = nullptr);   // a picture that moves by itself; see Alive
std::vector<std::wstring> split(const std::wstring& s);   // "First|Second", in the language of the person
void drawCard(const Design& d, const RECT& r);   // a piece of screen with that bar; it moves under the mouse
void replaceDesigns(const Designs& d);       // of all monitors at once
Scene fakeScene(const Design& d);            // the pretend apps of the preview
void redraw();                               // for what happens outside a picture
void commit();                               // after a change made in g_later
HWND barsWindow();                           // null while the bars are not running
void iconsChanged();                         // an app got another icon or rule
void changeLanguage(int n);                  // as languageChosen()
void tellBars();                             // they read all files again

// Rows for settings of the design
int fieldsPage(const RECT& r, int y, int left = 0);   // the page of the designer that is open; left: how many go in the left column
int fieldList(const RECT& r, int y, const std::vector<const Field*>& v, int left = 0);
std::vector<const Field*> fieldsOf(const wchar_t* page);          // those that have an effect now
std::vector<const Field*> fieldsOf(const std::vector<int Design::*>& v);
int heading(const RECT& r, int y, const std::wstring& t, const std::wstring& about = L"");
RECT card(const RECT& r, const std::wstring& t, const std::wstring& about = L"", BitmapPtr icon = nullptr);   // a row with a title; returns the space at its right end

// The sections of the window
enum class Section { Home, Monitors, Apps, Behaviour, Designer, General };
extern Section g_section;
void openSection(Section s);
void useNow(const Design& n);                   // the same, and the bars have it at once
void openDesignerPage(const wchar_t* name);
void pickMonitor(const std::wstring& id);    // whose design is shown

// settings.cpp
void useDesign(const Design& n);
bool finds(const std::wstring& text);        // it matches what somebody looks for
int rulesFound(const RECT& r, int y);
int homePage(const RECT& r, int y);
int monitorsPage(const RECT& r, int y);
int appsPage(const RECT& r, int y);
int behaviourPage(const RECT& r, int y);
int generalPage(const RECT& r, int y);
int iconsPage(const RECT& r, int y);         // on the designer's page for app buttons
// custom.cpp
int customPage(const RECT& r, int y);        // the designer's page for own pictures, drawings and animations
