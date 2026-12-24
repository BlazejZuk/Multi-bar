// MultiBar: an independent taskbar for every monitor.
#pragma once
#ifndef UNICODE
#define UNICODE
#define _UNICODE
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#define WINVER 0x0A00
#define _WIN32_WINNT 0x0A00
#define NTDDI_VERSION 0x0A000006
#include <windows.h>
#include <windowsx.h>
#include <shellapi.h>
#include <shlobj.h>
#include <objidl.h>
#include <algorithm>
#include <memory>
#include <string>
#include <deque>
#include <vector>
using std::min;
using std::max;
#include <gdiplus.h>

#define APP_NAME L"MultiBar"
#define APP_TITLE L"Multi-bar"     // shown to people; APP_NAME is for files and the registry
#define APP_VERSION L"0.14"

using BitmapPtr = std::shared_ptr<Gdiplus::Bitmap>;

// What identifies an application: a program file and/or its Windows app ID.
struct App {
    std::wstring name, target, args, aumid, dir;
};

struct Win {
    HWND hwnd = nullptr;
    HMONITOR mon = nullptr;
    std::wstring title;
    App app;
    BitmapPtr icon;
    DWORD_PTR iconIs = 0;       // the icon of the window that it was made from, 0 for one from elsewhere
    bool iconOld = false;       // the window may have another one by now
    ULONGLONG iconAt = 0;       // when it was last looked at
    bool flash = false;
    ULONGLONG used = 0;         // when it was last in front
    ULONGLONG moved = 0;        // when Multi-bar or the mouse moved it last
    BitmapPtr badge;            // small icon the app puts on its button, such as an unread count
    int progress = 0;           // 0 to 65534
    int progressState = 0;      // TBPF_ flags; 0 is none
};

// ---- util.cpp
void logf(const wchar_t* fmt, ...);
std::wstring lower(std::wstring s);
std::wstring baseName(const std::wstring& path);
std::wstring dirName(const std::wstring& path);
std::wstring dataDir();
std::wstring readText(const std::wstring& file);
bool writeText(const std::wstring& file, const std::wstring& text);
std::wstring className(HWND h);
bool sameRect(const RECT& a, const RECT& b);

// ---- lang.cpp: the language of what people read. Keep keys of files, names in them and the log in English.
void languageLoad();                         // from language.txt, or else the language of Windows
int languageChosen();                        // 0 as Windows, 1 English, 2 Polish
bool languageChoose(int n);
const wchar_t* tr(const wchar_t* english);   // the English text itself when there is no other
std::wstring tr(const std::wstring& english);
std::wstring tr(const wchar_t* english, const std::wstring& a, const std::wstring& b = L"");   // a goes where it says %1, b where it says %2
std::wstring trCount(int n, const wchar_t* english);   // "%1 window|%1 windows"
std::wstring trOnMonitor(const std::wstring& label);   // "On the left monitor", from a monitorLabel
const wchar_t* dateLocale();                 // for names of days and months: the formats of Windows, unless another language was chosen

// ---- apps.cpp
extern std::vector<Win> g_windows;           // in first-seen order
bool isCloaked(HWND h);                      // exists but is not on screen
bool isAppWindow(HWND h, bool needTitle);
App appOf(HWND h);
bool sameApp(const App& pinned, const App& running);
bool refreshWindows();                       // true when something visible changed
void forgetIcon(HWND h);
BitmapPtr iconToBitmap(HICON ic);
void setFlash(HWND h, bool on);
Win* findWin(HWND h);
std::wstring appName(const App& a);                 // as people know it: "Firefox", not "firefox"
BitmapPtr appIcon(const App& a, int px);
bool hasOwnIcon(const App& a);               // the person chose another picture for it
bool setOwnIcon(const App& a, const std::wstring& file);   // an empty file: its own icon again; false: not a picture
std::wstring homeOf(const App& a);           // the monitor (its stableId) on which it always opens, or empty
void setHome(const App& a, const std::wstring& monitor);
std::wstring lastMonitorOf(const App& a);    // where its window was that was used last; empty: not known
void setLastMonitor(App a, const std::wstring& id);
bool anyHome(const wchar_t* monitor);        // an app has that for its monitor
std::vector<App> appsWithChoices();          // those with an icon or a monitor of their own; can hold one twice
void appChoicesLoad();                       // again from the files, which the bars and the designer share
App resolveShortcut(const std::wstring& lnk);
std::wstring monitorLabel(HMONITOR m, bool forLog = false);   // "left monitor", or "monitor 2" when that is not clear; the log has it in English
HMONITOR monitorOf(HWND h);                  // for a minimized window, where it will come back
UINT dpiOf(HMONITOR m);
RECT placeOn(const RECT& r, const RECT& from, const RECT& to, UINT dpiFrom, UINT dpiTo, bool resize);   // the same relative place
bool moveToMonitor(HWND h, HMONITOR to);

// ---- rules.cpp: on which monitor windows open. rules.txt has what counts for all apps, monitors.txt the apps with a
// rule of their own. The bars and the settings share these files; after a change send "MultiBar.DesignChanged".
struct Rules {                               // 0 is always how it was before there were rules
    int bar = 0, start = 0, desktop = 0, other = 0, size = 0, insist = 0;
};
struct RuleField { const wchar_t* key; int Rules::*num; const wchar_t* label; const wchar_t* about; const wchar_t* choices; };   // choices: "First|Second"
const std::vector<RuleField>& ruleFields();
extern Rules g_rules;
void rulesLoad();
bool rulesSave();
struct AppRule {
    std::wstring monitor;                    // empty: no rule; a stableId; or "main", "mouse", "last"
    int place = 0;                           // one of appPlaces()
    bool strict = false;                     // also when it is opened from the bar of another monitor
};
const wchar_t* appPlaces();                  // "As the app likes|In the middle|Fills the monitor|Left half|..."
AppRule ruleOf(const App& a);
void setRule(const App& a, const AppRule& r);   // one that says nothing is removed
std::wstring stableId(const std::wstring& device);   // a monitor's name that survives restarts
void stableIdsForget();                      // the monitors changed
HMONITOR monitorNamed(const std::wstring& id);       // null when it is not there
void rulesTick();                            // remembers where apps are, if a rule asks for that

// ---- places.cpp
void placesTick();                           // remembers where windows are, and puts them back when a monitor returns

// ---- launch.cpp
void activateWindow(HWND h);
void activateTick();
void activateForget();                       // the user wants something else by now
bool activating(HWND h);                     // we are bringing it to the front right now
void claimInput();                           // gives us the right to bring a window to the front
void launchSettings(const wchar_t* page, HMONITOR mon);   // "ms-settings:..."
void launchTaskManager(HMONITOR mon);
// owner: the app whose window to expect. files: documents to open with a store app.
void launchApp(const App& a, HMONITOR mon, const App* owner = nullptr, const std::vector<std::wstring>* files = nullptr);
bool isStoreApp(const App& a);
void launchOnShown(HWND h);                  // a window appeared
void launchOnForeground(HWND h);
void launchTick();
bool launchBusy();                                 // an app is starting, or a window is still on its way
bool launchWaits(const App& a, HMONITOR mon);   // started there, and its window is not here yet
static const UINT WM_STARTED = WM_APP + 7;
void launchStarted(LPARAM lp);
void launchDesktopTick();
void launchStartOpens();
void launchStartClosed();                    // without choosing anything: the next new window has nothing to do with it
void launchGone(HWND h);                     // a window was destroyed
void launchForget(HWND h);                   // the user took over: stop placing this window

// ---- jumplist.cpp
struct JumpItem {
    enum Kind { Entry, Header, Separator } kind = Entry;
    std::wstring title;
    App run;
    bool document = false;                   // run.target is a file to open, not a program
};
std::vector<JumpItem> jumpList(const App& a);
void jumpListPrepare();
std::wstring appIdOf(const App& a);           // the ID Windows knows the app by
std::wstring jumpListFileId(const std::wstring& appId);
bool readCustomJumpList(const std::wstring& file, const std::wstring& id, std::vector<JumpItem>& out);

// ---- shell.cpp
struct WinTaskbar { HWND hwnd; HMONITOR mon; RECT rc; bool primary; };
std::vector<WinTaskbar> windowsTaskbars();
bool windowsTaskbarAutoHides();
void hideWindowsTaskbars();
void showWindowsTaskbars();
void startWatchdog();
int  runWatchdog(DWORD pid);
void openStart(HMONITOR mon);
void openSearch(HMONITOR mon);
void pressWinKey(WORD key);                  // Win+key, or just Win when 0
bool isStartHost(HWND h);
bool startIsOpen();
void closeStart();
HMONITOR startMenuMonitor();                 // where Start is open, or null
void watchWinKey();
void onWinKey();
void onWinNumber(bool newWindow);
HMONITOR monitorInUse();                     // of the window in front, or of the mouse
void openQuick(HMONITOR mon);
bool quickFits(HMONITOR mon);                // Windows' own quick settings can be shown there
void panelTick();
bool setWorkArea(const RECT& area);          // until Windows works it out again
enum { HOTKEY_EXIT = 1, HOTKEY_WIN = 2, HOTKEY_WIN_SHIFT = 3, HOTKEY_OWN = 10 };   // own: and the next ones, for Ctrl + Alt + Shift + 1, 2, 3

// ---- tray.cpp
struct TrayIcon {
    HWND hwnd = nullptr;
    UINT id = 0, callback = 0, version = 0;
    GUID guid = {};
    std::wstring tip, exe;
    BitmapPtr icon;
    bool hidden = false, promoted = false;
    RECT screen = {};
};
extern std::vector<TrayIcon> g_trayIcons;
void trayInit(HINSTANCE inst);
void trayDestroy();
bool trayAnnouncing();                       // true while we send TaskbarCreated ourselves
void trayKeepFront();
void trayAskForBadges();                     // apps set them again when told their button is new
bool trayTick();
TrayIcon* findTray(HWND h, UINT id);
void trayMouse(HWND h, UINT id, UINT msg);
void trayHover(HWND h, UINT id, bool in);
std::wstring trayTip(HWND h, UINT id);
void trayPopupToggle(HMONITOR mon, UINT dpi, const RECT& anchor, int edge);
void trayPopupUpdate();
void trayPopupClose();
HMONITOR trayPopupMonitor();                 // where the pop-up is open, or null

// ---- status.cpp
struct QuickStatus {
    enum Net { Unknown, Offline, Wired, Wireless } net = Unknown;
    bool known = false, internet = false, muted = false, charging = false;
    int bars = 0;                            // Wi-Fi strength, 0 to 5
    int volume = -1, battery = -1;           // percent; -1 when there is no speaker or battery
};
struct QuickGlyph { wchar_t main, faint; };  // faint is drawn behind, 0 for none
static const UINT WM_STATUS_CHANGED = WM_APP + 3;
void statusStart();
void statusRest(bool on);                    // nobody can see it
QuickStatus quickStatus();
QuickStatus readQuickStatus(int turn);
void turnVolume(int steps);
std::vector<QuickGlyph> quickGlyphs(const QuickStatus& q);
std::wstring quickText(const QuickStatus& q);

// ---- mixer.cpp, and panel.cpp: panels on the monitor of the bar that was clicked
struct SoundApp { std::wstring exe; int volume = 0; bool muted = false, active = false; };
struct SoundOut { std::wstring id, name; bool on = false; };
struct SoundState { int volume = -1; bool muted = false; std::vector<SoundApp> apps; std::vector<SoundOut> outs; };   // in percent
struct SoundOrder { enum What { Volume, Mute, AppVolume, AppMute, Output } what; std::wstring target; int value; };
static const UINT WM_SOUND_CHANGED = WM_APP + 5;
void soundWatch(HWND tell);
SoundState soundNow();
void soundSet(const SoundOrder& o);
bool readSound(SoundState& s, const std::vector<SoundOrder>& orders);
struct PanelKind;
void panelToggle(const PanelKind& kind, HMONITOR mon, UINT dpi, const RECT& anchor, int edge);
void panelClose();
HMONITOR panelMonitor();                     // where it is open, or null

// ---- notify.cpp
struct NotifyState { bool known = false; int fresh = 0; };   // fresh: arrived since the last look
void notifyStart();
void notifySeen();
NotifyState notifyState();
std::wstring storeBadge(const App& a);       // a number, a dot, or nothing
std::wstring badgeText(std::string xml);
bool readNotifications(unsigned long long since, NotifyState& state, std::vector<std::pair<std::wstring, std::wstring>>& badges);

struct LoadState { int cpu = 0, memory = 0; std::deque<int> past; };   // in percent; past: the processor, newest last
LoadState loadNow();
bool loadTick();                             // true when there are new numbers

// ---- media.cpp
struct MediaState { std::wstring id; bool playing = false, previous = false, next = false, toggle = false; };
void mediaStart();
void mediaWanted();                                   // somebody is looking: keep it up to date for the next seconds
bool mediaFor(const App& a, MediaState& out);
MediaState mediaNow();                                // the one that plays, or else the first; no id is none
void mediaPress(const std::wstring& id, int button);   // -1 previous, 0 play or pause, 1 next
bool readMedia(std::vector<MediaState>& out, const std::vector<std::pair<std::wstring, int>>& presses);

// ---- drop.cpp
struct Dragged { std::vector<std::wstring> files; App app; bool isApp = false; };
struct DropSite {                            // what bar.cpp answers while something is dragged over a bar
    virtual DWORD over(HWND bar, POINT screen, const Dragged& d) = 0;   // DROPEFFECT_
    virtual void leave(HWND bar) = 0;
    virtual void drop(HWND bar, POINT screen, const Dragged& d) = 0;
};
void acceptDrops(HWND bar, DropSite* site);
void refuseDrops(HWND bar);

// ---- preview.cpp
struct Hover;
void previewTick();
void previewOpen(const Hover& v);            // now, without waiting for the mouse to rest
void previewClose();
HMONITOR previewMonitor();                   // where a preview is open, or null
void previewBlock();                         // none until the mouse is on another button
void roundCorners(HWND h);

// ---- config.cpp
struct Config {
    struct Pins { std::wstring monitor; std::vector<App> apps; };
    bool labels = true, group = false, centre = false, autoHide = false;
    bool search = false, taskView = false, widgets = false, bell = true;
    unsigned long long seen = 0;             // when the notification centre was last open
    bool firstRun = false;
    std::vector<Pins> pins;
    std::vector<App>& pinsFor(const std::wstring& monitor);
    void load();
    void importFromDualBar();                // 0.1 was called DualBar
    void save();
};
extern Config g_cfg;
bool startsWithWindows();
void setStartsWithWindows(bool on);

// ---- designer.cpp
int runDesigner(HINSTANCE inst, const std::wstring& monitor, bool settings = false);   // settings: open on the first section instead of the designer

// ---- bar.cpp
void barsInit(HINSTANCE inst);
void barsSync();                             // create/move bars to match the monitors
void barsRebuild();
void barsDestroy();
void barsOwnKey(int n);                      // Ctrl + Alt + Shift + 1 is number 0
void barsDesignChanged();                    // the designer saved something
void barsIconsChanged();
bool barsShowSeconds();
bool barsShowLoad();
void barsReport();                           // for tests: writes where every button is
void openDesigner(const std::wstring& monitor, bool settings = false);
void barsRepaint();
void barsFrame();                            // the next picture of everything that moves
void barsRest(bool on);                      // nobody can see them: the screen is off or locked
void barsHoverTick();
bool barsHide();                             // some bar hides itself, so somebody has to watch the mouse
void barsTick();
void barsFullscreen();                       // steps aside for full-screen apps
struct Hover { HWND window = nullptr; std::vector<HWND> windows; HMONITOR mon = nullptr; UINT dpi = 96; RECT button = {}; int edge = 0, delay = 300, size = 1; };   // delay: in ms, -1 for only when clicked
void barsWindows();                          // windows may have come into the way
void barsAutoHide();
void barsNumber(int n, bool newWindow, HMONITOR mon);   // Windows key + number
Hover barsHover();                           // the window button under the mouse, if any
// The colours of pop-ups and previews, which follow the design for all monitors.
struct Theme {
    Gdiplus::Color bg, bg2, hover, active, text, dim, accent, flash, border, badge;
    COLORREF textRef = 0;
    bool light = false;
};
extern Theme g_theme;
void fillRound(Gdiplus::Graphics& g, const RECT& r, float rad, const Gdiplus::Color& c);
void drawTrayIcon(Gdiplus::Graphics& g, const TrayIcon& t, int x, int y, int size);
std::wstring popupFont();
POINT beside(const RECT& button, int edge, HMONITOR mon, SIZE size, int gap);   // where a pop-up of that size goes
void showTip(const RECT& over, UINT dpi, const std::wstring& text, int edge = 0);   // beside a rectangle; empty text hides it
void barsTipTick();
extern HWND g_mainWnd;
void requestExit();
void paceCheck();                                  // the mouse came: regular looks around at full pace again
