// Live network, sound and battery state, read away from the UI thread: when Windows says that
// something changed, and now and then because it does not say everything.
#include "common.h"
#include <atomic>
#include <endpointvolume.h>
#include <inspectable.h>
#include <mmdeviceapi.h>
#include <mutex>
#include <thread>

static std::mutex g_lock;
static QuickStatus g_now;
static HANDLE g_wake;
static std::atomic<bool> g_rests{false};
static std::atomic<int> g_turn{0};      // volume steps asked for with the mouse wheel

QuickStatus quickStatus() {
    std::lock_guard<std::mutex> g(g_lock);
    return g_now;
}
static bool same(const QuickStatus& a, const QuickStatus& b) {
    return a.known == b.known && a.net == b.net && a.bars == b.bars && a.internet == b.internet && a.volume == b.volume &&
           a.muted == b.muted && a.battery == b.battery && a.charging == b.charging;
}

// ---- network: the same source the Windows icon uses ------------------------
struct ProfileStatics : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE GetConnectionProfiles(IUnknown**) = 0;
    virtual HRESULT STDMETHODCALLTYPE GetInternetConnectionProfile(IUnknown**) = 0;
};
struct Profile : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE ProfileName(void**) = 0;
    virtual HRESULT STDMETHODCALLTYPE GetNetworkConnectivityLevel(int*) = 0;
};
struct Profile2 : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE IsWwan(boolean*) = 0;
    virtual HRESULT STDMETHODCALLTYPE IsWlan(boolean*) = 0;
    virtual HRESULT STDMETHODCALLTYPE WwanDetails(IUnknown**) = 0;
    virtual HRESULT STDMETHODCALLTYPE WlanDetails(IUnknown**) = 0;
    virtual HRESULT STDMETHODCALLTYPE ServiceProviderGuid(IUnknown**) = 0;
    virtual HRESULT STDMETHODCALLTYPE GetSignalBars(IUnknown**) = 0;
};
struct ByteRef : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE Value(BYTE*) = 0;
};
static const GUID IID_ProfileStatics = {0x5074f851, 0x950d, 0x4165, {0x9c, 0x15, 0x36, 0x56, 0x19, 0x48, 0x1e, 0xea}};
static const GUID IID_Profile = {0x71ba143c, 0x598e, 0x49d0, {0x84, 0xeb, 0x8f, 0xeb, 0xae, 0xdc, 0xc1, 0x95}};
static const GUID IID_Profile2 = {0xe2045145, 0x4c9f, 0x400c, {0x91, 0x50, 0x7e, 0xc7, 0xd6, 0xe2, 0x88, 0x8a}};

static void readNetwork(QuickStatus& q) {
    using Create = HRESULT(WINAPI*)(LPCWSTR, UINT32, void**);
    using Delete = HRESULT(WINAPI*)(void*);
    using Factory = HRESULT(WINAPI*)(void*, REFIID, void**);
    static HMODULE dll = LoadLibraryExW(L"combase.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    static Create create = (Create)(void*)GetProcAddress(dll, "WindowsCreateString");
    static Delete del = (Delete)(void*)GetProcAddress(dll, "WindowsDeleteString");
    static Factory factory = (Factory)(void*)GetProcAddress(dll, "RoGetActivationFactory");
    static ProfileStatics* statics = nullptr;
    if (!statics) {
        static const wchar_t name[] = L"Windows.Networking.Connectivity.NetworkInformation";
        void* s = nullptr;
        if (!create || !del || !factory || FAILED(create(name, ARRAYSIZE(name) - 1, &s))) return;
        factory(s, IID_ProfileStatics, (void**)&statics);
        del(s);
        if (!statics) return;
    }
    q.net = QuickStatus::Offline;
    IUnknown* u = nullptr;
    if (FAILED(statics->GetInternetConnectionProfile(&u)) || !u) return;
    q.net = QuickStatus::Wired;
    Profile* p = nullptr;
    if (SUCCEEDED(u->QueryInterface(IID_Profile, (void**)&p))) {
        int level = 0;
        q.internet = SUCCEEDED(p->GetNetworkConnectivityLevel(&level)) && level == 3;
        p->Release();
    }
    Profile2* p2 = nullptr;
    if (SUCCEEDED(u->QueryInterface(IID_Profile2, (void**)&p2))) {
        boolean wlan = 0, wwan = 0;
        p2->IsWlan(&wlan);
        p2->IsWwan(&wwan);
        if (wlan || wwan) {
            q.net = QuickStatus::Wireless;
            q.bars = 5;
            IUnknown* r = nullptr;
            if (SUCCEEDED(p2->GetSignalBars(&r)) && r) {
                BYTE v = 5;
                if (SUCCEEDED(((ByteRef*)r)->Value(&v))) q.bars = v;
                r->Release();
            }
        }
        p2->Release();
    }
    u->Release();
}

// Windows tells when a cable or a Wi-Fi network comes or goes, but not how strong the signal is.
static std::atomic<ULONGLONG> g_netChanged{0};
static void WINAPI netChanged(void*, void*, int) { g_netChanged = GetTickCount64(); SetEvent(g_wake); }
static bool netTells() {
    using Notify = DWORD(WINAPI*)(USHORT, void(WINAPI*)(void*, void*, int), void*, BOOLEAN, HANDLE*);
    static HMODULE dll = LoadLibraryExW(L"iphlpapi.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    static HANDLE h[2];
    static const bool ok = [] {
        bool all = dll != nullptr;
        const char* names[] = {"NotifyIpInterfaceChange", "NotifyUnicastIpAddressChange"};
        for (int i = 0; i < 2 && all; i++) {
            Notify n = (Notify)(void*)GetProcAddress(dll, names[i]);
            all = n && n(AF_UNSPEC, netChanged, nullptr, FALSE, &h[i]) == NO_ERROR;
        }
        return all;
    }();
    return ok;
}

// ---- sound -----------------------------------------------------------------
// These two live as long as the program, so they do not count who uses them.
struct VolumeTells : IAudioEndpointVolumeCallback {
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID id, void** out) override {
        bool ours = id == __uuidof(IUnknown) || id == __uuidof(IAudioEndpointVolumeCallback);
        *out = ours ? this : nullptr;
        return ours ? S_OK : E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return 2; }
    ULONG STDMETHODCALLTYPE Release() override { return 1; }
    HRESULT STDMETHODCALLTYPE OnNotify(AUDIO_VOLUME_NOTIFICATION_DATA*) override { SetEvent(g_wake); return S_OK; }
};
static std::atomic<bool> g_otherSpeakers{false};
struct SpeakersTell : IMMNotificationClient {
    HRESULT changed() { g_otherSpeakers = true; SetEvent(g_wake); return S_OK; }
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID id, void** out) override {
        bool ours = id == __uuidof(IUnknown) || id == __uuidof(IMMNotificationClient);
        *out = ours ? this : nullptr;
        return ours ? S_OK : E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return 2; }
    ULONG STDMETHODCALLTYPE Release() override { return 1; }
    HRESULT STDMETHODCALLTYPE OnDeviceStateChanged(LPCWSTR, DWORD) override { return changed(); }
    HRESULT STDMETHODCALLTYPE OnDeviceAdded(LPCWSTR) override { return S_OK; }
    HRESULT STDMETHODCALLTYPE OnDeviceRemoved(LPCWSTR) override { return changed(); }
    HRESULT STDMETHODCALLTYPE OnDefaultDeviceChanged(EDataFlow, ERole, LPCWSTR) override { return changed(); }
    HRESULT STDMETHODCALLTYPE OnPropertyValueChanged(LPCWSTR, const PROPERTYKEY) override { return S_OK; }
};
static VolumeTells g_volumeTells;
static SpeakersTell g_speakersTell;
static bool g_soundTells;   // no need to ask twice a second

static void readSound(QuickStatus& q, IMMDeviceEnumerator* all, int turn) {
    static IAudioEndpointVolume* vol;
    static ULONGLONG found;   // which speakers are in use is looked up only now and then
    static bool tells;
    static const bool speakers = all && SUCCEEDED(all->RegisterEndpointNotificationCallback(&g_speakersTell));
    auto drop = [&] {
        if (tells) vol->UnregisterControlChangeNotify(&g_volumeTells);
        vol->Release();
        vol = nullptr;
        tells = g_soundTells = false;
    };
    bool heard = g_otherSpeakers.exchange(false);
    if (vol && (turn || heard || GetTickCount64() - found > (g_soundTells ? 30000 : 2500))) drop();
    if (!vol) {
        IMMDevice* dev = nullptr;
        if (!all || FAILED(all->GetDefaultAudioEndpoint(eRender, eMultimedia, &dev))) { g_soundTells = speakers; return; }   // no speakers: volume stays -1
        if (FAILED(dev->Activate(__uuidof(IAudioEndpointVolume), CLSCTX_ALL, nullptr, (void**)&vol))) vol = nullptr;
        dev->Release();
        found = GetTickCount64();
        tells = vol && SUCCEEDED(vol->RegisterControlChangeNotify(&g_volumeTells));
        g_soundTells = tells && speakers;
    }
    if (vol) {
        float v = 0;
        BOOL mute = FALSE;
        bool there = SUCCEEDED(vol->GetMasterVolumeLevelScalar(&v));
        if (there) {
            if (turn) {
                v = min(1.0f, max(0.0f, v + turn * 0.02f));
                vol->SetMasterVolumeLevelScalar(v, nullptr);
                if (turn > 0) vol->SetMute(FALSE, nullptr);
            }
            q.volume = (int)(v * 100 + 0.5f);
        }
        vol->GetMute(&mute);
        q.muted = mute;
        if (!there) drop();   // the speakers are gone
    }
}

QuickStatus readQuickStatus(int turn) {
    static IMMDeviceEnumerator* all = nullptr;   // only ever used from one thread
    if (!all) CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL, __uuidof(IMMDeviceEnumerator), (void**)&all);
    QuickStatus q;
    q.known = true;
    static QuickStatus net;   // asking for the network takes far more work than the rest, and it rarely changes
    static ULONGLONG asked;
    ULONGLONG now = GetTickCount64(), changed = g_netChanged;
    // After a change it takes some seconds until Windows knows whether there is internet.
    if (!asked || now - asked > (netTells() && now - changed > 30000 ? 14000 : 2900)) {
        net = QuickStatus();
        readNetwork(net);
        asked = now;
    }
    q.net = net.net;
    q.bars = net.bars;
    q.internet = net.internet;
    readSound(q, all, turn);
    SYSTEM_POWER_STATUS p;
    if (GetSystemPowerStatus(&p) && !(p.BatteryFlag & 128) && p.BatteryLifePercent <= 100) {
        q.battery = p.BatteryLifePercent;
        q.charging = p.ACLineStatus == 1;
    }
    return q;
}

void statusStart() {
    g_wake = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    std::thread([] {
        CoInitializeEx(nullptr, COINIT_MULTITHREADED);
        for (;;) {
            QuickStatus q = readQuickStatus(g_turn.exchange(0));
            bool changed;
            {
                std::lock_guard<std::mutex> g(g_lock);
                changed = !same(q, g_now);
                g_now = q;
            }
            if (changed && g_mainWnd) PostMessageW(g_mainWnd, WM_STATUS_CHANGED, 0, 0);
            WaitForSingleObject(g_wake, g_rests ? 10000 : g_soundTells ? 3000 : 500);
        }
    }).detach();
}
void statusRest(bool on) {
    g_rests = on;
    if (!on && g_wake) SetEvent(g_wake);
}
void turnVolume(int steps) {
    g_turn += steps;
    SetEvent(g_wake);
}

// ---- how it looks ------------------------------------------------------------
std::vector<QuickGlyph> quickGlyphs(const QuickStatus& q) {   // characters of the Windows icon font
    std::vector<QuickGlyph> v;
    if (q.net == QuickStatus::Wireless && q.internet) {
        static const wchar_t bars[] = {0xE872, 0xE872, 0xE873, 0xE874, 0xE701, 0xE701};
        v.push_back({bars[max(0, min(5, q.bars))], 0xE701});
    } else if (q.net == QuickStatus::Wired && q.internet) v.push_back({0xE839, 0});
    else if (q.net != QuickStatus::Unknown) v.push_back({0, 0xE774});   // pale globe: no internet
    if (q.volume >= 0)
        v.push_back({(wchar_t)(q.muted ? 0xE74F : q.volume == 0 ? 0xE992 : q.volume < 34 ? 0xE993 : q.volume < 67 ? 0xE994 : 0xE995),
                     (wchar_t)(q.muted ? 0 : 0xE995)});
    if (q.battery >= 0) {
        int n = (q.battery + 5) / 10;
        wchar_t c = n == 10 ? 0xE83F : 0xE850 + n;
        if (q.charging) c = n >= 9 ? 0xE83E : 0xE85A + n;
        v.push_back({c, 0});
    }
    return v;
}
std::wstring quickText(const QuickStatus& q) {
    std::wstring t;
    auto line = [&](const std::wstring& s) { t += (t.empty() ? L"" : L"\n") + s; };
    if (q.net == QuickStatus::Offline) line(tr(L"Not connected"));
    else if (q.net != QuickStatus::Unknown)
        line(tr(q.net == QuickStatus::Wired ? q.internet ? L"Network cable: internet access" : L"Network cable: no internet" : q.internet ? L"Wi-Fi: internet access" : L"Wi-Fi: no internet"));
    if (q.volume >= 0) line(tr(q.muted ? L"Sound: muted" : L"Sound: %1%", std::to_wstring(q.volume)));
    if (q.battery >= 0) line(tr(q.charging ? L"Battery: %1%, plugged in" : L"Battery: %1%", std::to_wstring(q.battery)));
    return t.empty() ? tr(L"Quick settings") : t;
}

// ---- processor and memory ----------------------------------------------------------
static LoadState g_load;
LoadState loadNow() { return g_load; }
bool loadTick() {
    static ULONGLONG last = 0, idleWas = 0, allWas = 0;
    if (GetTickCount64() - last < 1900) return false;
    last = GetTickCount64();
    FILETIME i, k, u;
    if (!GetSystemTimes(&i, &k, &u)) return false;
    auto n = [](const FILETIME& f) { return (ULONGLONG)f.dwHighDateTime << 32 | f.dwLowDateTime; };
    ULONGLONG idle = n(i), all = n(k) + n(u);   // the kernel's time includes the idle time
    if (allWas && all > allWas) g_load.cpu = (int)max(0LL, min(100LL, 100 - (LONGLONG)((idle - idleWas) * 100 / (all - allWas))));
    idleWas = idle;
    allWas = all;
    MEMORYSTATUSEX m = {sizeof m};
    if (GlobalMemoryStatusEx(&m)) g_load.memory = (int)m.dwMemoryLoad;
    g_load.past.push_back(g_load.cpu);
    while (g_load.past.size() > 30) g_load.past.pop_front();
    return true;
}
