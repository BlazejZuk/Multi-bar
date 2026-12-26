//! Port of src/status.cpp
//! Live network, sound and battery state, read away from the UI thread: when Windows says that
//! something changed, and now and then because it does not say everything.
use crate::common::*;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering::SeqCst};
use std::sync::{Mutex, MutexGuard};
use windows::core::{s, w as wz, IInspectable_Vtbl, IUnknown, IUnknown_Vtbl, HRESULT, PCSTR};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Vtbl};
use windows::Win32::Media::Audio::{eMultimedia, eRender, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Vtbl, MMDeviceEnumerator, AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{CreateEventW, GetSystemTimes, SetEvent, WaitForSingleObject};

static g_now: Mutex<QuickStatus> = Mutex::new(QuickStatus { net: Net::Unknown, known: false, internet: false, muted: false, charging: false, bars: 0, volume: -1, battery: -1 }); // with g_lock
static g_wake: AllThreads<HANDLE> = AllThreads::none();
static g_rests: AtomicBool = AtomicBool::new(false);
static g_turn: AtomicI32 = AtomicI32::new(0); // volume steps asked for with the mouse wheel

fn locked() -> MutexGuard<'static, QuickStatus> { g_now.lock().unwrap_or_else(|e| e.into_inner()) }
fn wake() { unsafe { let _ = SetEvent(g_wake.v()); } }

pub fn quickStatus() -> QuickStatus { *locked() }
fn same(a: &QuickStatus, b: &QuickStatus) -> bool {
    a.known == b.known && a.net == b.net && a.bars == b.bars && a.internet == b.internet && a.volume == b.volume &&
        a.muted == b.muted && a.battery == b.battery && a.charging == b.charging
}

// ---- network: the same source the Windows icon uses ------------------------
type Ptr = *mut c_void;
#[repr(C)] struct ProfileStatics {
    base: IInspectable_Vtbl,
    GetConnectionProfiles: unsafe extern "system" fn(Ptr, *mut Ptr) -> HRESULT,
    GetInternetConnectionProfile: unsafe extern "system" fn(Ptr, *mut Ptr) -> HRESULT,
}
#[repr(C)] struct Profile {
    base: IInspectable_Vtbl,
    ProfileName: unsafe extern "system" fn(Ptr, *mut Ptr) -> HRESULT,
    GetNetworkConnectivityLevel: unsafe extern "system" fn(Ptr, *mut i32) -> HRESULT,
}
#[repr(C)] struct Profile2 {
    base: IInspectable_Vtbl,
    IsWwan: unsafe extern "system" fn(Ptr, *mut u8) -> HRESULT,
    IsWlan: unsafe extern "system" fn(Ptr, *mut u8) -> HRESULT,
    WwanDetails: unsafe extern "system" fn(Ptr, *mut Ptr) -> HRESULT,
    WlanDetails: unsafe extern "system" fn(Ptr, *mut Ptr) -> HRESULT,
    ServiceProviderGuid: unsafe extern "system" fn(Ptr, *mut Ptr) -> HRESULT,
    GetSignalBars: unsafe extern "system" fn(Ptr, *mut Ptr) -> HRESULT,
}
#[repr(C)] struct ByteRef {
    base: IInspectable_Vtbl,
    Value: unsafe extern "system" fn(Ptr, *mut u8) -> HRESULT,
}
const IID_ProfileStatics: GUID = GUID::from_values(0x5074f851, 0x950d, 0x4165, [0x9c, 0x15, 0x36, 0x56, 0x19, 0x48, 0x1e, 0xea]);
const IID_Profile: GUID = GUID::from_values(0x71ba143c, 0x598e, 0x49d0, [0x84, 0xeb, 0x8f, 0xeb, 0xae, 0xdc, 0xc1, 0x95]);
const IID_Profile2: GUID = GUID::from_values(0xe2045145, 0x4c9f, 0x400c, [0x91, 0x50, 0x7e, 0xc7, 0xd6, 0xe2, 0x88, 0x8a]);

/// The table of functions of an object that is only a pointer here
unsafe fn vt<T>(p: Ptr) -> &'static T { &**(p as *const *const T) }
unsafe fn release(p: Ptr) { (vt::<IUnknown_Vtbl>(p).Release)(p); }

type Create = unsafe extern "system" fn(PCWSTR, u32, *mut Ptr) -> HRESULT;
type Delete = unsafe extern "system" fn(Ptr) -> HRESULT;
type Factory = unsafe extern "system" fn(Ptr, *const GUID, *mut Ptr) -> HRESULT;

fn readNetwork(q: &mut QuickStatus) {
    static calls: L<(Option<Create>, Option<Delete>, Option<Factory>)> = L::new(|| unsafe {
        let dll = LoadLibraryExW(wz!("combase.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).unwrap_or_default();
        (std::mem::transmute(GetProcAddress(dll, s!("WindowsCreateString"))),
         std::mem::transmute(GetProcAddress(dll, s!("WindowsDeleteString"))),
         std::mem::transmute(GetProcAddress(dll, s!("RoGetActivationFactory"))))
    });
    static statics: G<Ptr> = G::new(std::ptr::null_mut());
    unsafe {
        if statics.v().is_null() {
            let name = w("Windows.Networking.Connectivity.NetworkInformation");
            let nameZ = name.z();
            let mut s: Ptr = std::ptr::null_mut();
            let (Some(create), Some(del), Some(factory)) = *calls.get() else { return };
            if create(PCWSTR(nameZ.as_ptr()), name.size() as u32, &mut s).is_err() { return; }
            let mut made: Ptr = std::ptr::null_mut();
            let _ = factory(s, &IID_ProfileStatics, &mut made);
            statics.set(made);
            let _ = del(s);
            if made.is_null() { return; }
        }
        let st = statics.v();
        q.net = Net::Offline;
        let mut u: Ptr = std::ptr::null_mut();
        if (vt::<ProfileStatics>(st).GetInternetConnectionProfile)(st, &mut u).is_err() || u.is_null() { return; }
        q.net = Net::Wired;
        let mut p: Ptr = std::ptr::null_mut();
        if (vt::<IUnknown_Vtbl>(u).QueryInterface)(u, &IID_Profile, &mut p).is_ok() {
            let mut level = 0;
            q.internet = (vt::<Profile>(p).GetNetworkConnectivityLevel)(p, &mut level).is_ok() && level == 3;
            release(p);
        }
        let mut p2: Ptr = std::ptr::null_mut();
        if (vt::<IUnknown_Vtbl>(u).QueryInterface)(u, &IID_Profile2, &mut p2).is_ok() {
            let (mut wlan, mut wwan) = (0u8, 0u8);
            let _ = (vt::<Profile2>(p2).IsWlan)(p2, &mut wlan);
            let _ = (vt::<Profile2>(p2).IsWwan)(p2, &mut wwan);
            if wlan != 0 || wwan != 0 {
                q.net = Net::Wireless;
                q.bars = 5;
                let mut r: Ptr = std::ptr::null_mut();
                if (vt::<Profile2>(p2).GetSignalBars)(p2, &mut r).is_ok() && !r.is_null() {
                    let mut v = 5u8;
                    if (vt::<ByteRef>(r).Value)(r, &mut v).is_ok() { q.bars = v as i32; }
                    release(r);
                }
            }
            release(p2);
        }
        release(u);
    }
}

// Windows tells when a cable or a Wi-Fi network comes or goes, but not how strong the signal is.
static g_netChanged: AtomicU64 = AtomicU64::new(0);
type NetCallback = unsafe extern "system" fn(Ptr, Ptr, i32);
unsafe extern "system" fn netChanged(_: Ptr, _: Ptr, _: i32) { g_netChanged.store(GetTickCount64(), SeqCst); wake(); }
fn netTells() -> bool {
    type Notify = unsafe extern "system" fn(u16, NetCallback, *const c_void, u8, *mut HANDLE) -> u32;
    static h: G<[HANDLE; 2]> = G::new([HANDLE(std::ptr::null_mut()); 2]);
    static ok: L<bool> = L::new(|| unsafe {
        let dll = LoadLibraryExW(wz!("iphlpapi.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32);
        let mut all = dll.is_ok();
        let dll = dll.unwrap_or_default();
        let names: [PCSTR; 2] = [s!("NotifyIpInterfaceChange"), s!("NotifyUnicastIpAddressChange")];
        let mut i = 0;
        while i < 2 && all {
            let n: Option<Notify> = std::mem::transmute(GetProcAddress(dll, names[i]));
            all = n.is_some_and(|n| n(0 /* AF_UNSPEC */, netChanged, std::ptr::null(), 0, &mut h.get()[i]) == 0 /* NO_ERROR */);
            i += 1;
        }
        all
    });
    *ok.get()
}

// ---- sound -----------------------------------------------------------------
// These two live as long as the program, so they do not count who uses them. Their tables are written out, because
// windows_core::implement would count, and would answer to more interfaces than these do.
#[repr(C)] struct Object<V: 'static>(&'static V);
unsafe fn answer<I: Interface>(this: Ptr, id: *const GUID, out: *mut Ptr) -> HRESULT {
    let ours = *id == IUnknown::IID || *id == I::IID;
    *out = if ours { this } else { std::ptr::null_mut() };
    if ours { S_OK } else { E_NOINTERFACE }
}
unsafe extern "system" fn addRef(_: Ptr) -> u32 { 2 }
unsafe extern "system" fn letGo(_: Ptr) -> u32 { 1 }

unsafe extern "system" fn volumeQuery(this: Ptr, id: *const GUID, out: *mut Ptr) -> HRESULT { answer::<IAudioEndpointVolumeCallback>(this, id, out) }
unsafe extern "system" fn onNotify(_: Ptr, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> HRESULT { wake(); S_OK }
static kVolumeTells: IAudioEndpointVolumeCallback_Vtbl = IAudioEndpointVolumeCallback_Vtbl {
    base__: IUnknown_Vtbl { QueryInterface: volumeQuery, AddRef: addRef, Release: letGo },
    OnNotify: onNotify,
};

static g_otherSpeakers: AtomicBool = AtomicBool::new(false);
fn speakersChanged() -> HRESULT { g_otherSpeakers.store(true, SeqCst); wake(); S_OK }
unsafe extern "system" fn speakersQuery(this: Ptr, id: *const GUID, out: *mut Ptr) -> HRESULT { answer::<IMMNotificationClient>(this, id, out) }
unsafe extern "system" fn onDeviceStateChanged(_: Ptr, _: PCWSTR, _: DEVICE_STATE) -> HRESULT { speakersChanged() }
unsafe extern "system" fn onDeviceAdded(_: Ptr, _: PCWSTR) -> HRESULT { S_OK }
unsafe extern "system" fn onDeviceRemoved(_: Ptr, _: PCWSTR) -> HRESULT { speakersChanged() }
unsafe extern "system" fn onDefaultDeviceChanged(_: Ptr, _: EDataFlow, _: ERole, _: PCWSTR) -> HRESULT { speakersChanged() }
unsafe extern "system" fn onPropertyValueChanged(_: Ptr, _: PCWSTR, _: PROPERTYKEY) -> HRESULT { S_OK }
static kSpeakersTell: IMMNotificationClient_Vtbl = IMMNotificationClient_Vtbl {
    base__: IUnknown_Vtbl { QueryInterface: speakersQuery, AddRef: addRef, Release: letGo },
    OnDeviceStateChanged: onDeviceStateChanged,
    OnDeviceAdded: onDeviceAdded,
    OnDeviceRemoved: onDeviceRemoved,
    OnDefaultDeviceChanged: onDefaultDeviceChanged,
    OnPropertyValueChanged: onPropertyValueChanged,
};
static g_volumeTells: Object<IAudioEndpointVolumeCallback_Vtbl> = Object(&kVolumeTells);
static g_speakersTell: Object<IMMNotificationClient_Vtbl> = Object(&kSpeakersTell);
static g_soundTells: G<bool> = G::new(false); // no need to ask twice a second

fn readSound(q: &mut QuickStatus, all: Option<&IMMDeviceEnumerator>, turn: i32) {
    static vol: G<Option<IAudioEndpointVolume>> = G::new(None);
    static found: G<u64> = G::new(0); // which speakers are in use is looked up only now and then
    static tells: G<bool> = G::new(false);
    static speakersTell: G<Option<bool>> = G::new(None);
    unsafe {
        let volumeObject = &g_volumeTells as *const _ as Ptr;
        let speakersObject = &g_speakersTell as *const _ as Ptr;
        let volumeTells = IAudioEndpointVolumeCallback::from_raw_borrowed(&volumeObject);
        if speakersTell.v().is_none() {
            speakersTell.set(Some(all.is_some_and(|a| a.RegisterEndpointNotificationCallback(IMMNotificationClient::from_raw_borrowed(&speakersObject)).is_ok())));
        }
        let speakers = speakersTell.v() == Some(true);
        let drop = || {
            if let Some(v) = vol.get().take() { if tells.v() { let _ = v.UnregisterControlChangeNotify(volumeTells); } } // and Release
            g_soundTells.set(false);
            tells.set(false);
        };
        let heard = g_otherSpeakers.swap(false, SeqCst);
        if vol.get().is_some() && (turn != 0 || heard || GetTickCount64().wrapping_sub(found.v()) > (if g_soundTells.v() { 30000 } else { 2500 })) { drop(); }
        if vol.get().is_none() {
            let dev = all.and_then(|a| a.GetDefaultAudioEndpoint(eRender, eMultimedia).ok());
            let Some(dev) = dev else { g_soundTells.set(speakers); return }; // no speakers: volume stays -1
            vol.set(dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok());
            std::mem::drop(dev);
            found.set(GetTickCount64());
            tells.set(vol.get().as_ref().is_some_and(|v| v.RegisterControlChangeNotify(volumeTells).is_ok()));
            g_soundTells.set(tells.v() && speakers);
        }
        let now = vol.copy();
        if let Some(o) = now {
            let level = o.GetMasterVolumeLevelScalar();
            let there = level.is_ok();
            if let Ok(mut v) = level {
                if turn != 0 {
                    v = min(1.0f32, max(0.0f32, v + turn as f32 * 0.02f32));
                    let _ = o.SetMasterVolumeLevelScalar(v, std::ptr::null());
                    if turn > 0 { let _ = o.SetMute(false, std::ptr::null()); }
                }
                q.volume = (v * 100.0f32 + 0.5f32) as i32;
            }
            q.muted = o.GetMute().is_ok_and(|m| m.as_bool());
            if !there { drop(); } // the speakers are gone
        }
    }
}

pub fn readQuickStatus(turn: i32) -> QuickStatus {
    static all: G<Option<IMMDeviceEnumerator>> = G::new(None); // only ever used from one thread
    unsafe {
        if all.get().is_none() { all.set(CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()); }
        let mut q = QuickStatus::default();
        q.known = true;
        static net: L<QuickStatus> = L::new(QuickStatus::default); // asking for the network takes far more work than the rest, and it rarely changes
        static asked: G<u64> = G::new(0);
        let now = GetTickCount64();
        let changed = g_netChanged.load(SeqCst);
        // After a change it takes some seconds until Windows knows whether there is internet.
        if asked.v() == 0 || now.wrapping_sub(asked.v()) > (if netTells() && now.wrapping_sub(changed) > 30000 { 14000 } else { 2900 }) {
            net.set(QuickStatus::default());
            readNetwork(&mut net.get());
            asked.set(now);
        }
        q.net = net.get().net;
        q.bars = net.get().bars;
        q.internet = net.get().internet;
        readSound(&mut q, all.get().as_ref(), turn);
        let mut p = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut p).is_ok() && p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100 {
            q.battery = p.BatteryLifePercent as i32;
            q.charging = p.ACLineStatus == 1;
        }
        q
    }
}

pub fn statusStart() {
    unsafe { g_wake.set(CreateEventW(None, false, false, None).unwrap_or_default()); }
    std::thread::spawn(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        loop {
            let q = readQuickStatus(g_turn.swap(0, SeqCst));
            let changed;
            {
                let mut g = locked();
                changed = !same(&q, &g);
                *g = q;
            }
            if changed && !g_mainWnd.v().0.is_null() { let _ = PostMessageW(Some(g_mainWnd.v()), WM_STATUS_CHANGED, WPARAM(0), LPARAM(0)); }
            WaitForSingleObject(g_wake.v(), if g_rests.load(SeqCst) { 10000 } else if g_soundTells.v() { 3000 } else { 500 });
        }
    });
}
pub fn statusRest(on: bool) {
    g_rests.store(on, SeqCst);
    if !on && !g_wake.v().0.is_null() { wake(); }
}
pub fn turnVolume(steps: i32) {
    g_turn.fetch_add(steps, SeqCst);
    wake();
}

// ---- how it looks ------------------------------------------------------------
pub fn quickGlyphs(q: &QuickStatus) -> Vec<QuickGlyph> { // characters of the Windows icon font
    let mut v = Vec::new();
    if q.net == Net::Wireless && q.internet {
        static bars: [u16; 6] = [0xE872, 0xE872, 0xE873, 0xE874, 0xE701, 0xE701];
        v.push(QuickGlyph { main: bars[max(0, min(5, q.bars)) as usize], faint: 0xE701 });
    } else if q.net == Net::Wired && q.internet { v.push(QuickGlyph { main: 0xE839, faint: 0 }); }
    else if q.net != Net::Unknown { v.push(QuickGlyph { main: 0, faint: 0xE774 }); } // pale globe: no internet
    if q.volume >= 0 {
        v.push(QuickGlyph { main: if q.muted { 0xE74F } else if q.volume == 0 { 0xE992 } else if q.volume < 34 { 0xE993 } else if q.volume < 67 { 0xE994 } else { 0xE995 },
                            faint: if q.muted { 0 } else { 0xE995 } });
    }
    if q.battery >= 0 {
        let n = (q.battery + 5) / 10;
        let mut c = if n == 10 { 0xE83F } else { 0xE850 + n };
        if q.charging { c = if n >= 9 { 0xE83E } else { 0xE85A + n }; }
        v.push(QuickGlyph { main: c as u16, faint: 0 });
    }
    v
}
pub fn quickText(q: &QuickStatus) -> WString {
    let mut t = WString::new();
    let mut line = |s: WString| { if !t.empty() { t += "\n"; } t += s; };
    if q.net == Net::Offline { line(tr("Not connected")); }
    else if q.net != Net::Unknown {
        line(tr(if q.net == Net::Wired { if q.internet { "Network cable: internet access" } else { "Network cable: no internet" } } else if q.internet { "Wi-Fi: internet access" } else { "Wi-Fi: no internet" }));
    }
    if q.volume >= 0 { line(tr1(if q.muted { "Sound: muted" } else { "Sound: %1%" }, ws!("{}", q.volume))); }
    if q.battery >= 0 { line(tr1(if q.charging { "Battery: %1%, plugged in" } else { "Battery: %1%" }, ws!("{}", q.battery))); }
    if t.empty() { tr("Quick settings") } else { t }
}

// ---- processor and memory ----------------------------------------------------------
static g_load: G<LoadState> = G::new(LoadState { cpu: 0, memory: 0, past: VecDeque::new() });
pub fn loadNow() -> LoadState { g_load.get().clone() }
/// true when there are new numbers
pub fn loadTick() -> bool {
    static last: G<u64> = G::new(0);
    static idleWas: G<u64> = G::new(0);
    static allWas: G<u64> = G::new(0);
    unsafe {
        if GetTickCount64().wrapping_sub(last.v()) < 1900 { return false; }
        last.set(GetTickCount64());
        let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        if GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)).is_err() { return false; }
        let n = |f: &FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        let (idle, all) = (n(&i), n(&k).wrapping_add(n(&u))); // the kernel's time includes the idle time
        let mut g = g_load.get();
        if allWas.v() != 0 && all > allWas.v() { g.cpu = max(0i64, min(100i64, 100i64.wrapping_sub((idle.wrapping_sub(idleWas.v()).wrapping_mul(100) / (all - allWas.v())) as i64))) as i32; }
        idleWas.set(idle);
        allWas.set(all);
        let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        if GlobalMemoryStatusEx(&mut m).is_ok() { g.memory = m.dwMemoryLoad as i32; }
        let cpu = g.cpu;
        g.past.push_back(cpu);
        while g.past.len() > 30 { g.past.pop_front(); }
        true
    }
}
