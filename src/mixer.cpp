// The volume of the speakers and of every app, and which speakers are in use, for the panel in
// panel.cpp. Read and changed away from the UI thread, and only while the panel is open.
#include "common.h"
#include <atomic>
#include <audiopolicy.h>
#include <endpointvolume.h>
#include <mmdeviceapi.h>
#include <mutex>
#include <propsys.h>
#include <thread>

static std::mutex g_lock;
static SoundState g_now;
static std::vector<SoundOrder> g_orders;
static HANDLE g_wake;
static std::atomic<HWND> g_tell{nullptr};

#ifdef MULTIBAR_TEST   // the test build has pretend speakers, since the test machine has none
bool readSound(SoundState& s, const std::vector<SoundOrder>& orders) {
    static SoundState fake = {60, false, {{L"C:\\t\\left.exe", 80, false, true}, {L"C:\\t\\solo.exe", 35, false, false}}, {{L"a", L"Speakers", true}, {L"b", L"Headphones", false}}};
    for (auto& o : orders) {
        logf(L"pretend sound: order %d, value %d", o.what, o.value);
        if (o.what == SoundOrder::Volume) fake.volume = o.value;
        if (o.what == SoundOrder::Mute) fake.muted = o.value;
        for (auto& a : fake.apps) if (a.exe == o.target) { if (o.what == SoundOrder::AppVolume) a.volume = o.value; if (o.what == SoundOrder::AppMute) a.muted = o.value; }
        if (o.what == SoundOrder::Output) for (auto& d : fake.outs) d.on = d.id == o.target;
    }
    s = fake;
    return true;
}
#else
// Windows has no documented way to choose the speakers. This is what its own settings use, unchanged since Windows 7.
struct PolicyConfig : IUnknown {
    virtual HRESULT STDMETHODCALLTYPE GetMixFormat() = 0;
    virtual HRESULT STDMETHODCALLTYPE GetDeviceFormat() = 0;
    virtual HRESULT STDMETHODCALLTYPE ResetDeviceFormat() = 0;
    virtual HRESULT STDMETHODCALLTYPE SetDeviceFormat() = 0;
    virtual HRESULT STDMETHODCALLTYPE GetProcessingPeriod() = 0;
    virtual HRESULT STDMETHODCALLTYPE SetProcessingPeriod() = 0;
    virtual HRESULT STDMETHODCALLTYPE GetShareMode() = 0;
    virtual HRESULT STDMETHODCALLTYPE SetShareMode() = 0;
    virtual HRESULT STDMETHODCALLTYPE GetPropertyValue() = 0;
    virtual HRESULT STDMETHODCALLTYPE SetPropertyValue() = 0;
    virtual HRESULT STDMETHODCALLTYPE SetDefaultEndpoint(PCWSTR id, ERole role) = 0;
};
static const GUID CLSID_PolicyConfig_ = {0x870af99c, 0x171d, 0x4f9e, {0xaf, 0x0d, 0xe6, 0x3d, 0xf4, 0x0c, 0x2b, 0xc9}};
static const GUID IID_PolicyConfig_ = {0xf8679f50, 0x850a, 0x41cf, {0x9c, 0x72, 0x43, 0x0f, 0x29, 0x02, 0x90, 0xc8}};
static const PROPERTYKEY kDeviceName = {{0xa45c254e, 0xdf1c, 0x4efd, {0x80, 0x20, 0x67, 0xd1, 0x46, 0xa8, 0x50, 0xe0}}, 14};

static std::wstring idOf(IMMDevice* d) {
    LPWSTR s = nullptr;
    std::wstring id;
    if (d && SUCCEEDED(d->GetId(&s)) && s) { id = s; CoTaskMemFree(s); }
    return id;
}
static std::wstring inUse(IMMDeviceEnumerator* all, ERole role) {
    IMMDevice* d = nullptr;
    if (FAILED(all->GetDefaultAudioEndpoint(eRender, role, &d)) || !d) return L"";
    std::wstring id = idOf(d);
    d->Release();
    return id;
}
static bool useOutput(IMMDeviceEnumerator* all, const std::wstring& id) {
    // A headset that is only for calls stays the one for calls.
    bool calls = inUse(all, eCommunications) == inUse(all, eMultimedia);
    PolicyConfig* p = nullptr;
    HRESULT hr = CoCreateInstance(CLSID_PolicyConfig_, nullptr, CLSCTX_ALL, IID_PolicyConfig_, (void**)&p);
    if (SUCCEEDED(hr)) {
        for (ERole r : {eConsole, eMultimedia, eCommunications}) if (SUCCEEDED(hr) && (r != eCommunications || calls)) hr = p->SetDefaultEndpoint(id.c_str(), r);
        p->Release();
    }
    logf(L"other speakers: %ls (%lx)", SUCCEEDED(hr) ? L"ok" : L"FAILED", hr);
    return SUCCEEDED(hr);
}
static void readApps(SoundState& s, IMMDevice* dev, const std::vector<SoundOrder>& orders) {
    IAudioSessionManager2* m = nullptr;
    IAudioSessionEnumerator* all = nullptr;
    int n = 0;
    if (FAILED(dev->Activate(__uuidof(IAudioSessionManager2), CLSCTX_ALL, nullptr, (void**)&m))) return;
    if (SUCCEEDED(m->GetSessionEnumerator(&all))) all->GetCount(&n);
    for (int i = 0; i < n; i++) {
        IAudioSessionControl* c = nullptr;
        IAudioSessionControl2* c2 = nullptr;
        ISimpleAudioVolume* v = nullptr;
        if (FAILED(all->GetSession(i, &c))) continue;
        AudioSessionState state = AudioSessionStateExpired;
        c->GetState(&state);
        DWORD pid = 0;
        if (state != AudioSessionStateExpired && SUCCEEDED(c->QueryInterface(__uuidof(IAudioSessionControl2), (void**)&c2)) &&
            c2->IsSystemSoundsSession() != S_OK && SUCCEEDED(c2->GetProcessId(&pid)) && pid && SUCCEEDED(c->QueryInterface(__uuidof(ISimpleAudioVolume), (void**)&v))) {
            wchar_t exe[MAX_PATH] = L"";
            DWORD len = MAX_PATH;
            if (HANDLE p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid)) { QueryFullProcessImageNameW(p, 0, exe, &len); CloseHandle(p); }
            if (exe[0]) {
                for (auto& o : orders) {
                    if (o.target != exe) continue;
                    if (o.what == SoundOrder::AppVolume) v->SetMasterVolume(o.value / 100.0f, nullptr);
                    if (o.what == SoundOrder::AppMute) v->SetMute(o.value, nullptr);
                }
                float f = 0;
                BOOL mute = FALSE;
                v->GetMasterVolume(&f);
                v->GetMute(&mute);
                SoundApp a = {exe, (int)(f * 100 + 0.5f), mute != 0, state == AudioSessionStateActive};
                auto it = std::find_if(s.apps.begin(), s.apps.end(), [&](const SoundApp& x) { return x.exe == a.exe; });
                if (it == s.apps.end()) s.apps.push_back(a);        // an app can have several; the one that plays counts
                else if (a.active && !it->active) *it = a;
            }
        }
        if (v) v->Release();
        if (c2) c2->Release();
        c->Release();
    }
    if (all) all->Release();
    m->Release();
    std::stable_sort(s.apps.begin(), s.apps.end(), [](const SoundApp& a, const SoundApp& b) { return a.active > b.active; });
}
bool readSound(SoundState& s, const std::vector<SoundOrder>& orders) {
    static IMMDeviceEnumerator* all = nullptr;   // only ever used from one thread
    if (!all && FAILED(CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL, __uuidof(IMMDeviceEnumerator), (void**)&all))) return false;
    for (auto& o : orders) if (o.what == SoundOrder::Output) useOutput(all, o.target);
    IMMDevice* dev = nullptr;
    std::wstring now;
    if (SUCCEEDED(all->GetDefaultAudioEndpoint(eRender, eMultimedia, &dev)) && dev) {
        now = idOf(dev);
        IAudioEndpointVolume* v = nullptr;
        if (SUCCEEDED(dev->Activate(__uuidof(IAudioEndpointVolume), CLSCTX_ALL, nullptr, (void**)&v))) {
            for (auto& o : orders) {
                if (o.what == SoundOrder::Volume) v->SetMasterVolumeLevelScalar(o.value / 100.0f, nullptr);
                if (o.what == SoundOrder::Mute) v->SetMute(o.value, nullptr);
            }
            float f = 0;
            BOOL mute = FALSE;
            if (SUCCEEDED(v->GetMasterVolumeLevelScalar(&f))) s.volume = (int)(f * 100 + 0.5f);
            v->GetMute(&mute);
            s.muted = mute;
            v->Release();
        }
        readApps(s, dev, orders);
        dev->Release();
    }
    IMMDeviceCollection* list = nullptr;
    UINT n = 0;
    if (SUCCEEDED(all->EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE, &list)) && list) {
        list->GetCount(&n);
        for (UINT i = 0; i < n; i++) {
            IMMDevice* d = nullptr;
            IPropertyStore* p = nullptr;
            if (FAILED(list->Item(i, &d))) continue;
            SoundOut o;
            o.id = idOf(d);
            o.on = o.id == now;
            PROPVARIANT v;
            PropVariantInit(&v);
            if (SUCCEEDED(d->OpenPropertyStore(STGM_READ, &p))) {
                if (SUCCEEDED(p->GetValue(kDeviceName, &v)) && v.vt == VT_LPWSTR && v.pwszVal) o.name = v.pwszVal;
                PropVariantClear(&v);
                p->Release();
            }
            d->Release();
            if (!o.name.empty()) s.outs.push_back(o);
        }
        list->Release();
    }
    return true;
}
#endif

void soundWatch(HWND tell) {   // sends WM_SOUND_CHANGED to that window until called with none
    g_tell = tell;
    if (!g_wake && tell) {
        g_wake = CreateEventW(nullptr, FALSE, FALSE, nullptr);
        std::thread([] {
            CoInitializeEx(nullptr, COINIT_MULTITHREADED);
            for (;;) {
                if (!g_tell) WaitForSingleObject(g_wake, INFINITE);
                std::vector<SoundOrder> orders;
                { std::lock_guard<std::mutex> g(g_lock); orders.swap(g_orders); }
                SoundState s;
                readSound(s, orders);
                { std::lock_guard<std::mutex> g(g_lock); if (g_orders.empty()) g_now = s; }   // newer orders: this is old already
                if (HWND h = g_tell) PostMessageW(h, WM_SOUND_CHANGED, 0, 0);
                WaitForSingleObject(g_wake, 700);
            }
        }).detach();
    }
    if (g_wake) SetEvent(g_wake);
}
SoundState soundNow() {
    std::lock_guard<std::mutex> g(g_lock);
    return g_now;
}
void soundSet(const SoundOrder& o) {
    {
        std::lock_guard<std::mutex> g(g_lock);
        auto it = std::find_if(g_orders.begin(), g_orders.end(), [&](const SoundOrder& x) { return x.what == o.what && x.target == o.target; });
        if (it == g_orders.end()) g_orders.push_back(o);   // while a slider moves, only its last place counts
        else it->value = o.value;
        // Shown at once, before Windows has answered.
        if (o.what == SoundOrder::Volume) g_now.volume = o.value;
        if (o.what == SoundOrder::Mute) g_now.muted = o.value;
        for (auto& a : g_now.apps) if (a.exe == o.target) { if (o.what == SoundOrder::AppVolume) a.volume = o.value; if (o.what == SoundOrder::AppMute) a.muted = o.value; }
        if (o.what == SoundOrder::Output) for (auto& d : g_now.outs) d.on = d.id == o.target;
    }
    if (g_wake) SetEvent(g_wake);
}
