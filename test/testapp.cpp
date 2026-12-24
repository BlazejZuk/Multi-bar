// A stand-in app for tests. testapp <title> <x> <y> [delay=ms] [jump=ms] [single] [max] [cls=Name] [w=..] [h=..]
//   jump: moves itself back to x,y after that long, like apps that restore their old position
//   single: a second copy only brings the first one's window forward
#include <windows.h>
#include <shellapi.h>
#include <shlobj.h>
#include <string>
static int X, Y;
#pragma pack(push, 4)
struct IconMsg { DWORD magic, message, cbSize, hWnd, uID, uFlags, cb, hIcon; WCHAR tip[128]; DWORD st, stm; WCHAR info[256]; DWORD ver; WCHAR title[64]; DWORD inf; GUID g; DWORD bal; };
#pragma pack(pop)
// Wine's own Shell_NotifyIcon uses another layout, so send what real Windows sends.
static LRESULT trayMsg(HWND h, DWORD what, const wchar_t* tip, DWORD ver) {
    IconMsg m = {0x34753423, what, 952, (DWORD)(DWORD_PTR)h, 7, NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP, WM_APP + 9, (DWORD)(DWORD_PTR)LoadIconW(0, IDI_WARNING)};
    lstrcpynW(m.tip, tip, 128); m.ver = ver;
    COPYDATASTRUCT c = {1, sizeof m, &m};
    return SendMessageW(FindWindowW(L"Shell_TrayWnd", 0), WM_COPYDATA, (WPARAM)h, (LPARAM)&c);
}
// file=path: pressing the mouse in the window starts dragging that file, as Explorer does
static std::wstring dragged;
struct Source : IDropSource {
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID id, void** p) { *p = id == IID_IUnknown || id == IID_IDropSource ? this : 0; return *p ? S_OK : E_NOINTERFACE; }
    ULONG STDMETHODCALLTYPE AddRef() { return 2; }
    ULONG STDMETHODCALLTYPE Release() { return 1; }
    HRESULT STDMETHODCALLTYPE QueryContinueDrag(BOOL esc, DWORD keys) { return esc ? DRAGDROP_S_CANCEL : keys & MK_LBUTTON ? S_OK : DRAGDROP_S_DROP; }
    HRESULT STDMETHODCALLTYPE GiveFeedback(DWORD) { return DRAGDROP_S_USEDEFAULTCURSORS; }
} source;
static void dragFile() {
    IShellItem* si = 0; IDataObject* d = 0; DWORD e = 0;
    if (SUCCEEDED(SHCreateItemFromParsingName(dragged.c_str(), 0, IID_PPV_ARGS(&si))) && SUCCEEDED(si->BindToHandler(0, BHID_DataObject, IID_PPV_ARGS(&d))))
        DoDragDrop(d, &source, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK, &e);
}
static std::wstring heard;
static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM w, LPARAM l) {
    static UINT created = RegisterWindowMessageW(L"TaskbarCreated");
    if (m == created && GetPropW(h, L"tray")) { trayMsg(h, NIM_ADD, L"Tray tip", 0); trayMsg(h, NIM_SETVERSION, L"", 4); }
    if (m == WM_APP + 9) {   // report clicks in the title so the test can read them
        UINT e = LOWORD(l);
        const wchar_t* n = e == WM_LBUTTONUP ? L" L" : e == WM_RBUTTONUP ? L" R" : e == WM_LBUTTONDBLCLK ? L" D" : e == NIN_SELECT ? L" S" : e == WM_CONTEXTMENU ? L" C" : L"";
        if (*n) { heard += n; SetWindowTextW(h, (L"Heard" + heard).c_str()); }
    }
    if (m == WM_LBUTTONDOWN && !dragged.empty()) { dragFile(); return 0; }
    if (m == WM_KEYUP && w == VK_LWIN && GetPropW(h, L"start")) ShowWindow(h, SW_HIDE);   // like the Start menu
    if (m == WM_DESTROY) { NOTIFYICONDATAW n = {sizeof n}; n.hWnd = h; n.uID = 5; Shell_NotifyIconW(NIM_DELETE, &n); PostQuitMessage(0); }
    if (m == WM_TIMER) { KillTimer(h, w); SetWindowPos(h, 0, X, Y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
    return DefWindowProcW(h, m, w, l);
}
int WINAPI wWinMain(HINSTANCE inst, HINSTANCE, PWSTR, int) {
    OleInitialize(0);
    for (int i = 4; i < __argc; i++) if (std::wstring(__wargv[i]) == L"aware") SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    std::wstring title = __argc > 1 ? __wargv[1] : L"None", cls = L"TestApp";
    X = __argc > 3 ? _wtoi(__wargv[2]) : 100; Y = __argc > 3 ? _wtoi(__wargv[3]) : 100;
    int delay = 0, jump = 0, w = 400, ht = 300; bool single = false, mx = false;
    for (int i = 4; i < __argc; i++) {
        std::wstring a = __wargv[i];
        if (a.compare(0, 6, L"delay=") == 0) delay = _wtoi(a.c_str() + 6);
        if (a.compare(0, 5, L"jump=") == 0) jump = _wtoi(a.c_str() + 5);
        if (a.compare(0, 2, L"w=") == 0) w = _wtoi(a.c_str() + 2);
        if (a.compare(0, 2, L"h=") == 0) ht = _wtoi(a.c_str() + 2);
        if (a.compare(0, 4, L"cls=") == 0) cls = a.substr(4);
        if (a.compare(0, 5, L"file=") == 0) dragged = a.substr(5);
        if (a == L"single") single = true;
        if (a == L"max") mx = true;
    }
    if (single) if (HWND o = FindWindowW(cls.c_str(), title.c_str())) { ShowWindow(o, SW_RESTORE); SetForegroundWindow(o); return 0; }
    Sleep(delay);
    WNDCLASSW wc = {}; wc.lpfnWndProc = proc; wc.hInstance = inst; wc.lpszClassName = cls.c_str();
    wc.hbrBackground = CreateSolidBrush(RGB(70, 110, 160)); wc.hIcon = LoadIconW(0, IDI_INFORMATION); wc.hCursor = LoadCursorW(0, IDC_ARROW);
    RegisterClassW(&wc);
    bool bar = cls.compare(0, 6, L"Shell_") == 0;
    HWND h = CreateWindowExW(bar ? WS_EX_TOOLWINDOW : 0, cls.c_str(), title.c_str(), bar || w >= 1000 ? WS_POPUP : WS_OVERLAPPEDWINDOW, X, Y, w, ht, 0, 0, inst, 0);
    for (int i = 4; i < __argc; i++) if (std::wstring(__wargv[i]) == L"tray") { SetPropW(h, L"tray", (HANDLE)1); trayMsg(h, NIM_ADD, L"Tray tip", 0); trayMsg(h, NIM_SETVERSION, L"", 4); }
    if (cls == L"Windows.UI.Core.CoreWindow") SetPropW(h, L"start", (HANDLE)1);
    ShowWindow(h, mx ? SW_MAXIMIZE : SW_SHOW);
    for (int i = 4; i < __argc; i++) if (std::wstring(__wargv[i]) == L"badge") {   // what ITaskbarList3 does inside
        Sleep(700);
        HWND band = (HWND)GetPropW(FindWindowW(L"Shell_TrayWnd", 0), L"TaskbandHWND");
        SendMessageW(band, WM_USER + 79, (WPARAM)h, (LPARAM)LoadIconW(0, IDI_ERROR));
        SendMessageW(band, WM_USER + 65, (WPARAM)h, 2);
        SendMessageW(band, WM_USER + 64, (WPARAM)h, 40000);
        SetWindowTextW(h, band ? L"Badged" : L"NoBand");
    }
    for (int i = 4; i < __argc; i++) if (std::wstring(__wargv[i]) == L"realbadge") {   // the way real programs do it
        ITaskbarList3* t = 0; Sleep(700);
        if (SUCCEEDED(CoCreateInstance(CLSID_TaskbarList, 0, CLSCTX_ALL, IID_PPV_ARGS(&t))) && SUCCEEDED(t->HrInit())) {
            t->SetOverlayIcon(h, LoadIconW(0, IDI_ERROR), L"test"); t->SetProgressState(h, TBPF_NORMAL); t->SetProgressValue(h, 60, 100); }
    } else if (std::wstring(__wargv[i]) == L"realtray") {
        NOTIFYICONDATAW n = {sizeof n}; n.hWnd = h; n.uID = 5; n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP; n.uCallbackMessage = WM_APP + 9; n.hIcon = LoadIconW(0, IDI_WARNING);
        lstrcpynW(n.szTip, L"Multi-bar test icon", 128); Shell_NotifyIconW(NIM_ADD, &n); }
    if (jump) SetTimer(h, 1, jump, 0);
    MSG m; while (GetMessageW(&m, 0, 0, 0) > 0) { TranslateMessage(&m); DispatchMessageW(&m); }
    return 0;
}
