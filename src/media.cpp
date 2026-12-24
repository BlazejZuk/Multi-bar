// Which apps are playing something, and pressing their buttons. This is the public Windows
// interface behind the media controls in quick settings (Windows.Media.Control).
#include "common.h"
#include <atomic>
#include <inspectable.h>
#include <mutex>
#include <thread>

static std::mutex g_lock;
static std::vector<MediaState> g_now;
static std::vector<std::pair<std::wstring, int>> g_presses;
static HANDLE g_wake;

struct AsyncInfo : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE Id(UINT*) = 0;
    virtual HRESULT STDMETHODCALLTYPE Status(int*) = 0;
    virtual HRESULT STDMETHODCALLTYPE ErrorCode(HRESULT*) = 0;
    virtual HRESULT STDMETHODCALLTYPE Cancel() = 0;
    virtual HRESULT STDMETHODCALLTYPE Close() = 0;
};
struct Operation : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE SetCompleted(void*) = 0;
    virtual HRESULT STDMETHODCALLTYPE Completed(void**) = 0;
    virtual HRESULT STDMETHODCALLTYPE Results(void*) = 0;
};
struct Controls : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE Play(boolean*) = 0;
    virtual HRESULT STDMETHODCALLTYPE Pause(boolean*) = 0;
    virtual HRESULT STDMETHODCALLTYPE Stop(boolean*) = 0;
    virtual HRESULT STDMETHODCALLTYPE Record(boolean*) = 0;
    virtual HRESULT STDMETHODCALLTYPE Forward(boolean*) = 0;
    virtual HRESULT STDMETHODCALLTYPE Rewind(boolean*) = 0;
    virtual HRESULT STDMETHODCALLTYPE Next(boolean*) = 0;
    virtual HRESULT STDMETHODCALLTYPE Previous(boolean*) = 0;
    virtual HRESULT STDMETHODCALLTYPE ChannelUp(boolean*) = 0;
    virtual HRESULT STDMETHODCALLTYPE ChannelDown(boolean*) = 0;
    virtual HRESULT STDMETHODCALLTYPE Toggle(boolean*) = 0;
};
struct PlaybackInfo : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE GetControls(Controls**) = 0;
    virtual HRESULT STDMETHODCALLTYPE Status(int*) = 0;   // 4 is playing
};
struct Session : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE AppId(void**) = 0;
    virtual HRESULT STDMETHODCALLTYPE MediaProperties(Operation**) = 0;
    virtual HRESULT STDMETHODCALLTYPE Timeline(IUnknown**) = 0;
    virtual HRESULT STDMETHODCALLTYPE GetPlaybackInfo(PlaybackInfo**) = 0;
    virtual HRESULT STDMETHODCALLTYPE TryPlay(Operation**) = 0;
    virtual HRESULT STDMETHODCALLTYPE TryPause(Operation**) = 0;
    virtual HRESULT STDMETHODCALLTYPE TryStop(Operation**) = 0;
    virtual HRESULT STDMETHODCALLTYPE TryRecord(Operation**) = 0;
    virtual HRESULT STDMETHODCALLTYPE TryForward(Operation**) = 0;
    virtual HRESULT STDMETHODCALLTYPE TryRewind(Operation**) = 0;
    virtual HRESULT STDMETHODCALLTYPE TryNext(Operation**) = 0;
    virtual HRESULT STDMETHODCALLTYPE TryPrevious(Operation**) = 0;
    virtual HRESULT STDMETHODCALLTYPE TryChannelUp(Operation**) = 0;
    virtual HRESULT STDMETHODCALLTYPE TryChannelDown(Operation**) = 0;
    virtual HRESULT STDMETHODCALLTYPE TryToggle(Operation**) = 0;
};
struct Sessions : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE GetAt(UINT, Session**) = 0;
    virtual HRESULT STDMETHODCALLTYPE Size(UINT*) = 0;
};
struct Manager : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE Current(Session**) = 0;
    virtual HRESULT STDMETHODCALLTYPE All(Sessions**) = 0;
};
struct ManagerStatics : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE Request(Operation**) = 0;
};
static const GUID IID_ManagerStatics = {0x2050c4ee, 0x11a0, 0x57de, {0xae, 0xd7, 0xc9, 0x7c, 0x70, 0x33, 0x82, 0x45}};
static const GUID IID_AsyncInfo_ = {0x00000036, 0, 0, {0xC0, 0, 0, 0, 0, 0, 0, 0x46}};

struct WinRt {
    HRESULT(WINAPI* create)(LPCWSTR, UINT32, void**);
    HRESULT(WINAPI* del)(void*);
    LPCWSTR(WINAPI* raw)(void*, UINT32*);
    HRESULT(WINAPI* factory)(void*, REFIID, void**);
    bool ok;
    WinRt() {
        HMODULE d = LoadLibraryExW(L"combase.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
        create = (decltype(create))(void*)GetProcAddress(d, "WindowsCreateString");
        del = (decltype(del))(void*)GetProcAddress(d, "WindowsDeleteString");
        raw = (decltype(raw))(void*)GetProcAddress(d, "WindowsGetStringRawBuffer");
        factory = (decltype(factory))(void*)GetProcAddress(d, "RoGetActivationFactory");
        ok = create && del && raw && factory;
    }
};
static WinRt& rt() { static WinRt r; return r; }

static Manager* manager() {
    static const wchar_t name[] = L"Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager";
    if (!rt().ok) return nullptr;
    void* s = nullptr;
    ManagerStatics* st = nullptr;
    Operation* op = nullptr;
    AsyncInfo* info = nullptr;
    Manager* m = nullptr;
    if (FAILED(rt().create(name, ARRAYSIZE(name) - 1, &s))) return nullptr;
    rt().factory(s, IID_ManagerStatics, (void**)&st);
    rt().del(s);
    if (st && SUCCEEDED(st->Request(&op)) && op && SUCCEEDED(op->QueryInterface(IID_AsyncInfo_, (void**)&info))) {
        int state = 0;   // 0 started, 1 completed
        for (int i = 0; i < 300 && SUCCEEDED(info->Status(&state)) && state == 0; i++) Sleep(10);
        if (state != 1 || FAILED(op->Results(&m))) m = nullptr;
    }
    if (info) info->Release();
    if (op) op->Release();
    if (st) st->Release();
    return m;
}

#ifdef MULTIBAR_TEST   // the test build has a pretend player, since Wine has no media sessions
static MediaState g_fake = {L"", false, true, true, true};
bool readMedia(std::vector<MediaState>& out, const std::vector<std::pair<std::wstring, int>>& presses) {
    wchar_t id[MAX_PATH] = L"";
    GetEnvironmentVariableW(L"MULTIBAR_FAKE_MEDIA", id, MAX_PATH);
    if (!id[0]) return true;
    g_fake.id = id;
    for (auto& p : presses) { logf(L"pretend player: button %d", p.second); if (p.second == 0) g_fake.playing = !g_fake.playing; }
    out.push_back(g_fake);
    return true;
}
#else
bool readMedia(std::vector<MediaState>& out, const std::vector<std::pair<std::wstring, int>>& presses) {
    static Manager* m = nullptr;   // only ever used from one thread
    if (!m) m = manager();
    if (!m) return false;
    Sessions* all = nullptr;
    UINT n = 0;
    if (FAILED(m->All(&all)) || !all) { m->Release(); m = nullptr; return false; }
    all->Size(&n);
    for (UINT i = 0; i < n; i++) {
        Session* s = nullptr;
        if (FAILED(all->GetAt(i, &s)) || !s) continue;
        MediaState v;
        void* id = nullptr;
        if (SUCCEEDED(s->AppId(&id)) && id) { v.id = rt().raw(id, nullptr); rt().del(id); }
        for (auto& p : presses) {
            if (p.first != v.id) continue;
            Operation* op = nullptr;
            if (p.second < 0) s->TryPrevious(&op);
            else if (p.second > 0) s->TryNext(&op);
            else s->TryToggle(&op);
            if (op) op->Release();
        }
        PlaybackInfo* info = nullptr;
        if (SUCCEEDED(s->GetPlaybackInfo(&info)) && info) {
            int state = 0;
            Controls* c = nullptr;
            info->Status(&state);
            v.playing = state == 4;
            if (SUCCEEDED(info->GetControls(&c)) && c) {
                boolean a = 0, b = 0, t = 0, play = 0, pause = 0;
                c->Previous(&a);
                c->Next(&b);
                c->Toggle(&t);
                c->Play(&play);
                c->Pause(&pause);
                v.previous = a;
                v.next = b;
                v.toggle = t || play || pause;
                c->Release();
            }
            info->Release();
        }
        s->Release();
        if (!v.id.empty() && (v.previous || v.next || v.toggle)) out.push_back(v);
    }
    all->Release();
    return true;
}
#endif

static bool same(const std::vector<MediaState>& a, const std::vector<MediaState>& b) {
    if (a.size() != b.size()) return false;
    for (size_t i = 0; i < a.size(); i++)
        if (a[i].id != b[i].id || a[i].playing != b[i].playing || a[i].previous != b[i].previous || a[i].next != b[i].next ||
            a[i].toggle != b[i].toggle) return false;
    return true;
}
static std::atomic<ULONGLONG> g_wantedUntil{0}, g_read{0};
void mediaWanted() {
    ULONGLONG now = GetTickCount64();
    bool slept = now >= g_wantedUntil && now - g_read > 1000;
    g_wantedUntil = now + 4000;
    if (slept && g_wake) SetEvent(g_wake);
}
void mediaStart() {
    g_wake = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    std::thread([] {
        CoInitializeEx(nullptr, COINIT_MULTITHREADED);
        int fails = 0;
        for (;;) {
            std::vector<std::pair<std::wstring, int>> presses;
            { std::lock_guard<std::mutex> g(g_lock); presses.swap(g_presses); }
            std::vector<MediaState> v;
            if (readMedia(v, presses)) fails = 0;
            else if (++fails == 5) { logf(L"media buttons: not available"); return; }
            {
                std::lock_guard<std::mutex> g(g_lock);
                if (!same(v, g_now)) { g_now = v; PostMessageW(g_mainWnd, WM_STATUS_CHANGED, 0, 0); }
            }
            // Players need a moment to report the new state after a press.
            g_read = GetTickCount64();
            WaitForSingleObject(g_wake, !presses.empty() ? 200 : g_read < g_wantedUntil ? 1000 : 15000);
        }
    }).detach();
}
void mediaPress(const std::wstring& id, int button) {
    { std::lock_guard<std::mutex> g(g_lock); g_presses.push_back({id, button}); }
    SetEvent(g_wake);
}

MediaState mediaNow() {
    std::lock_guard<std::mutex> g(g_lock);
    for (auto& m : g_now) if (m.playing) return m;
    return g_now.empty() ? MediaState() : g_now[0];
}

// Players name themselves by their app ID or just by their program file ("Spotify.exe").
bool mediaFor(const App& a, MediaState& out) {
    std::vector<MediaState> v;
    { std::lock_guard<std::mutex> g(g_lock); v = g_now; }
    if (v.empty()) return false;
    std::wstring exe = lower(baseName(a.target)), id = lower(appIdOf(a));
    bool found = false;
    for (auto& m : v) {
        std::wstring s = lower(m.id);
        if (s != exe && s != id && s != lower(a.aumid) && s != lower(a.target)) continue;
        if (!found || (m.playing && !out.playing)) out = m;
        found = true;
    }
    return found;
}
