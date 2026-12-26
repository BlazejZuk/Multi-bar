//! Port of src/mixer.cpp
//! The volume of the speakers and of every app, and which speakers are in use, for the panel in
//! panel.rs. Read and changed away from the UI thread, and only while the panel is open.
use crate::common::*;
use std::ffi::c_void;
use std::sync::atomic::{AtomicPtr, Ordering::SeqCst};
use std::sync::{Mutex, MutexGuard};
use windows::core::{IUnknown, IUnknown_Vtbl, HRESULT};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eCommunications, eConsole, eMultimedia, eRender, AudioSessionStateActive, AudioSessionStateExpired, ERole, IAudioSessionControl2,
    IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ};
use windows::Win32::System::Threading::{CreateEventW, OpenProcess, QueryFullProcessImageNameW, SetEvent, WaitForSingleObject, INFINITE, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::System::Variant::VT_LPWSTR;

struct Shared { now: SoundState, orders: Vec<SoundOrder> } // g_now and g_orders, with g_lock
static g_lock: Mutex<Shared> = Mutex::new(Shared { now: SoundState { volume: -1, muted: false, apps: Vec::new(), outs: Vec::new() }, orders: Vec::new() });
static g_wake: G<HANDLE> = G::new(HANDLE(std::ptr::null_mut()));
static g_tell: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

fn locked() -> MutexGuard<'static, Shared> { g_lock.lock().unwrap_or_else(|e| e.into_inner()) }

/// The test build (--cfg RUSTYBAR_TEST) has pretend speakers, since the test machine has none
#[allow(unexpected_cfgs)]
#[cfg(RUSTYBAR_TEST)]
pub fn readSound(s: &mut SoundState, orders: &[SoundOrder]) -> bool {
    static fake: L<SoundState> = L::new(|| SoundState {
        volume: 60, muted: false,
        apps: vec![SoundApp { exe: w("C:\\t\\left.exe"), volume: 80, muted: false, active: true }, SoundApp { exe: w("C:\\t\\solo.exe"), volume: 35, muted: false, active: false }],
        outs: vec![SoundOut { id: w("a"), name: w("Speakers"), on: true }, SoundOut { id: w("b"), name: w("Headphones"), on: false }],
    });
    let f = fake.get();
    for o in orders {
        logf!("pretend sound: order {}, value {}", o.what as i32, o.value);
        if o.what == SoundWhat::Volume { f.volume = o.value; }
        if o.what == SoundWhat::Mute { f.muted = o.value != 0; }
        for a in f.apps.iter_mut() { if a.exe == o.target { if o.what == SoundWhat::AppVolume { a.volume = o.value; } if o.what == SoundWhat::AppMute { a.muted = o.value != 0; } } }
        if o.what == SoundWhat::Output { for d in f.outs.iter_mut() { d.on = d.id == o.target; } }
    }
    *s = f.clone();
    true
}

// Windows has no documented way to choose the speakers. This is what its own settings use, unchanged since Windows 7.
#[windows_core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait PolicyConfig: IUnknown {
    fn GetMixFormat(&self) -> HRESULT;
    fn GetDeviceFormat(&self) -> HRESULT;
    fn ResetDeviceFormat(&self) -> HRESULT;
    fn SetDeviceFormat(&self) -> HRESULT;
    fn GetProcessingPeriod(&self) -> HRESULT;
    fn SetProcessingPeriod(&self) -> HRESULT;
    fn GetShareMode(&self) -> HRESULT;
    fn SetShareMode(&self) -> HRESULT;
    fn GetPropertyValue(&self) -> HRESULT;
    fn SetPropertyValue(&self) -> HRESULT;
    fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}
const CLSID_PolicyConfig_: GUID = GUID::from_values(0x870af99c, 0x171d, 0x4f9e, [0xaf, 0x0d, 0xe6, 0x3d, 0xf4, 0x0c, 0x2b, 0xc9]);
const kDeviceName: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_values(0xa45c254e, 0xdf1c, 0x4efd, [0x80, 0x20, 0x67, 0xd1, 0x46, 0xa8, 0x50, 0xe0]), pid: 14 };

fn idOf(d: &IMMDevice) -> WString {
    let mut id = WString::new();
    unsafe { if let Ok(s) = d.GetId() { if !s.is_null() { id = WString::fromPtr(s.0); CoTaskMemFree(Some(s.0 as *const c_void)); } } }
    id
}
fn inUse(all: &IMMDeviceEnumerator, role: ERole) -> WString {
    match unsafe { all.GetDefaultAudioEndpoint(eRender, role) } { Ok(d) => idOf(&d), Err(_) => WString::new() }
}
fn useOutput(all: &IMMDeviceEnumerator, id: &WString) -> bool {
    // A headset that is only for calls stays the one for calls.
    let calls = inUse(all, eCommunications) == inUse(all, eMultimedia);
    let mut hr = S_OK;
    unsafe {
        match CoCreateInstance::<_, PolicyConfig>(&CLSID_PolicyConfig_, None, CLSCTX_ALL) {
            Ok(p) => {
                let id = id.z();
                for r in [eConsole, eMultimedia, eCommunications] { if hr.is_ok() && (r != eCommunications || calls) { hr = p.SetDefaultEndpoint(PCWSTR(id.as_ptr()), r); } }
            }
            Err(e) => hr = e.code(),
        }
    }
    logf!("other speakers: {} ({:x})", if hr.is_ok() { "ok" } else { "FAILED" }, hr.0);
    hr.is_ok()
}
fn readApps(s: &mut SoundState, dev: &IMMDevice, orders: &[SoundOrder]) {
    unsafe {
        let Ok(m) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { return };
        if let Ok(all) = m.GetSessionEnumerator() {
            let n = all.GetCount().unwrap_or(0);
            for i in 0..n {
                let Ok(c) = all.GetSession(i) else { continue };
                let state = c.GetState().unwrap_or(AudioSessionStateExpired);
                if state == AudioSessionStateExpired { continue; }
                let Ok(c2) = c.cast::<IAudioSessionControl2>() else { continue };
                if c2.IsSystemSoundsSession() == S_OK { continue; }
                let Ok(pid) = c2.GetProcessId() else { continue };
                if pid == 0 { continue; }
                let Ok(v) = c.cast::<ISimpleAudioVolume>() else { continue };
                let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { continue };
                let exe = ofAnyLength(|b| {
                    let mut len = b.len() as u32;
                    if QueryFullProcessImageNameW(p, PROCESS_NAME_FORMAT(0), PWSTR(b.as_mut_ptr()), &mut len).is_ok() { len } else if GetLastError() == ERROR_INSUFFICIENT_BUFFER { b.len() as u32 } else { 0 }
                });
                let _ = CloseHandle(p);
                if exe.empty() { continue; }
                for o in orders {
                    if o.target != exe { continue; }
                    if o.what == SoundWhat::AppVolume { let _ = v.SetMasterVolume(o.value as f32 / 100.0f32, std::ptr::null()); }
                    if o.what == SoundWhat::AppMute { let _ = v.SetMute(o.value != 0, std::ptr::null()); }
                }
                let f = v.GetMasterVolume().unwrap_or(0.0);
                let mute = v.GetMute().is_ok_and(|b| b.as_bool());
                let a = SoundApp { exe, volume: (f * 100.0f32 + 0.5f32) as i32, muted: mute, active: state == AudioSessionStateActive };
                match s.apps.iter_mut().find(|x| x.exe == a.exe) {
                    None => s.apps.push(a), // an app can have several; the one that plays counts
                    Some(it) => if a.active && !it.active { *it = a; }
                }
            }
        }
    }
    s.apps.sort_by(|a, b| b.active.cmp(&a.active)); // stable
}
#[allow(unexpected_cfgs)]
#[cfg(not(RUSTYBAR_TEST))]
pub fn readSound(s: &mut SoundState, orders: &[SoundOrder]) -> bool {
    static g_all: G<Option<IMMDeviceEnumerator>> = G::new(None); // only ever used from one thread
    unsafe {
        if g_all.get().is_none() { g_all.set(CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()); }
        let Some(all) = g_all.get().as_ref() else { return false };
        for o in orders { if o.what == SoundWhat::Output { useOutput(all, &o.target); } }
        let mut now = WString::new();
        if let Ok(dev) = all.GetDefaultAudioEndpoint(eRender, eMultimedia) {
            now = idOf(&dev);
            if let Ok(v) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                for o in orders {
                    if o.what == SoundWhat::Volume { let _ = v.SetMasterVolumeLevelScalar(o.value as f32 / 100.0f32, std::ptr::null()); }
                    if o.what == SoundWhat::Mute { let _ = v.SetMute(o.value != 0, std::ptr::null()); }
                }
                if let Ok(f) = v.GetMasterVolumeLevelScalar() { s.volume = (f * 100.0f32 + 0.5f32) as i32; }
                s.muted = v.GetMute().is_ok_and(|b| b.as_bool());
            }
            readApps(s, &dev, orders);
        }
        if let Ok(list) = all.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) {
            let n = list.GetCount().unwrap_or(0);
            for i in 0..n {
                let Ok(d) = list.Item(i) else { continue };
                let mut o = SoundOut::default();
                o.id = idOf(&d);
                o.on = o.id == now;
                if let Ok(p) = d.OpenPropertyStore(STGM_READ) {
                    if let Ok(v) = p.GetValue(&kDeviceName) { // PropVariantClear is its Drop
                        let a = &v.Anonymous.Anonymous;
                        if a.vt == VT_LPWSTR && !a.Anonymous.pwszVal.is_null() { o.name = WString::fromPtr(a.Anonymous.pwszVal.0); }
                    }
                }
                if !o.name.empty() { s.outs.push(o); }
            }
        }
    }
    true
}

pub fn soundWatch(tell: HWND) { // sends WM_SOUND_CHANGED to that window until called with none
    g_tell.store(tell.0, SeqCst);
    unsafe {
        if g_wake.v().0.is_null() && !tell.0.is_null() {
            g_wake.set(CreateEventW(None, false, false, None).unwrap_or_default());
            std::thread::spawn(|| {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                loop {
                    if g_tell.load(SeqCst).is_null() { WaitForSingleObject(g_wake.v(), INFINITE); }
                    let orders = std::mem::take(&mut locked().orders);
                    let mut s = SoundState::default();
                    readSound(&mut s, &orders);
                    { let mut g = locked(); if g.orders.is_empty() { g.now = s; } } // newer orders: this is old already
                    let h = g_tell.load(SeqCst);
                    if !h.is_null() { let _ = PostMessageW(Some(HWND(h)), WM_SOUND_CHANGED, WPARAM(0), LPARAM(0)); }
                    WaitForSingleObject(g_wake.v(), 700);
                }
            });
        }
        if !g_wake.v().0.is_null() { let _ = SetEvent(g_wake.v()); }
    }
}
pub fn soundNow() -> SoundState { locked().now.clone() }
pub fn soundSet(o: &SoundOrder) {
    {
        let mut guard = locked();
        let g = &mut *guard;
        match g.orders.iter_mut().find(|x| x.what == o.what && x.target == o.target) {
            None => g.orders.push(o.clone()), // while a slider moves, only its last place counts
            Some(it) => it.value = o.value,
        }
        // Shown at once, before Windows has answered.
        if o.what == SoundWhat::Volume { g.now.volume = o.value; }
        if o.what == SoundWhat::Mute { g.now.muted = o.value != 0; }
        for a in g.now.apps.iter_mut() { if a.exe == o.target { if o.what == SoundWhat::AppVolume { a.volume = o.value; } if o.what == SoundWhat::AppMute { a.muted = o.value != 0; } } }
        if o.what == SoundWhat::Output { for d in g.now.outs.iter_mut() { d.on = d.id == o.target; } }
    }
    unsafe { if !g_wake.v().0.is_null() { let _ = SetEvent(g_wake.v()); } }
}
