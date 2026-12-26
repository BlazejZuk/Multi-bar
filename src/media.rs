//! Port of src/media.cpp
//! Which apps are playing something, and pressing their buttons. This is the public Windows
//! interface behind the media controls in quick settings (Windows.Media.Control).
#![allow(unexpected_cfgs)]
use crate::common::*;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Mutex, MutexGuard};
use windows::Media::Control::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{CreateEventW, SetEvent, Sleep, WaitForSingleObject};
use windows::Win32::System::WinRT::RoGetActivationFactory;

struct Shared { now: Vec<MediaState>, presses: Vec<(WString, i32)> } // g_now, g_presses
static g_lock: Mutex<Shared> = Mutex::new(Shared { now: Vec::new(), presses: Vec::new() });
fn lock() -> MutexGuard<'static, Shared> { g_lock.lock().unwrap_or_else(|e| e.into_inner()) }
static g_wake: G<HANDLE> = G::new(HANDLE(std::ptr::null_mut()));

// The factory is asked for directly: RequestAsync() of the crate would go on to look for DLLs when Windows has no such class.
fn manager() -> Option<GlobalSystemMediaTransportControlsSessionManager> {
    unsafe {
        let name = HSTRING::from("Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager");
        let st: IGlobalSystemMediaTransportControlsSessionManagerStatics = RoGetActivationFactory(&name).ok()?;
        let mut raw = std::ptr::null_mut();
        if (st.vtable().RequestAsync)(st.as_raw(), &mut raw).is_err() || raw.is_null() { return None; }
        let op = taken(GlobalSystemMediaTransportControlsSessionManager::RequestAsync, raw);
        let mut state = 0; // 0 started, 1 completed
        let mut i = 0;
        while i < 300 {
            match op.Status() { Ok(s) => state = s.0, Err(_) => break }
            if state != 0 { break; }
            Sleep(10);
            i += 1;
        }
        if state != 1 { return None; }
        op.GetResults().ok()
    }
}
/// raw as what that function returns: the crate with IAsyncOperation cannot be named here
unsafe fn taken<T: Interface>(_: fn() -> windows::core::Result<T>, raw: *mut std::ffi::c_void) -> T { T::from_raw(raw) }

// The test build (rustc --cfg RUSTYBAR_TEST) has a pretend player, since Wine has no media sessions
#[cfg(RUSTYBAR_TEST)]
static g_fake: G<MediaState> = G::new(MediaState { id: WString::new(), playing: false, previous: true, next: true, toggle: true });
#[cfg(RUSTYBAR_TEST)]
pub fn readMedia(out: &mut Vec<MediaState>, presses: &[(WString, i32)]) -> bool {
    let mut id = [0u16; MAX_PATH as usize];
    unsafe { windows::Win32::System::Environment::GetEnvironmentVariableW(windows::core::w!("RUSTYBAR_FAKE_MEDIA"), Some(&mut id)); }
    if id[0] == 0 { return true; }
    let fake = g_fake.get();
    fake.id = WString::upTo0(&id);
    for p in presses { logf!("pretend player: button {}", p.1); if p.1 == 0 { fake.playing = !fake.playing; } }
    out.push(fake.clone());
    true
}
#[cfg(not(RUSTYBAR_TEST))]
pub fn readMedia(out: &mut Vec<MediaState>, presses: &[(WString, i32)]) -> bool {
    static m: G<Option<GlobalSystemMediaTransportControlsSessionManager>> = G::new(None); // only ever used from one thread
    if m.get().is_none() { m.set(manager()); }
    let Some(now) = m.get().as_ref() else { return false };
    let Ok(all) = now.GetSessions() else { m.set(None); return false };
    let n = all.Size().unwrap_or(0);
    for i in 0..n {
        let Ok(s) = all.GetAt(i) else { continue };
        let mut v = MediaState::default();
        if let Ok(id) = s.SourceAppUserModelId() { v.id = WString::upTo0(&id); }
        for p in presses {
            if p.0 != v.id { continue; }
            // nobody waits for the answer
            if p.1 < 0 { let _ = s.TrySkipPreviousAsync(); }
            else if p.1 > 0 { let _ = s.TrySkipNextAsync(); }
            else { let _ = s.TryTogglePlayPauseAsync(); }
        }
        if let Ok(info) = s.GetPlaybackInfo() {
            v.playing = info.PlaybackStatus().map_or(false, |state| state.0 == 4); // 4 is playing
            if let Ok(c) = info.Controls() {
                let a = c.IsPreviousEnabled().unwrap_or(false);
                let b = c.IsNextEnabled().unwrap_or(false);
                let t = c.IsPlayPauseToggleEnabled().unwrap_or(false);
                let play = c.IsPlayEnabled().unwrap_or(false);
                let pause = c.IsPauseEnabled().unwrap_or(false);
                v.previous = a;
                v.next = b;
                v.toggle = t || play || pause;
            }
        }
        if !v.id.empty() && (v.previous || v.next || v.toggle) { out.push(v); }
    }
    true
}

fn same(a: &[MediaState], b: &[MediaState]) -> bool { a == b } // MediaState compares all its fields
static g_wantedUntil: AtomicU64 = AtomicU64::new(0);
static g_read: AtomicU64 = AtomicU64::new(0);
pub fn mediaWanted() {
    unsafe {
        let now = GetTickCount64();
        let slept = now >= g_wantedUntil.load(SeqCst) && now.wrapping_sub(g_read.load(SeqCst)) > 1000;
        g_wantedUntil.store(now + 4000, SeqCst);
        if slept && !g_wake.v().0.is_null() { let _ = SetEvent(g_wake.v()); }
    }
}
pub fn mediaStart() {
    unsafe { g_wake.set(CreateEventW(None, false, false, PCWSTR::null()).unwrap_or_default()); }
    std::thread::spawn(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut fails = 0;
        loop {
            let presses = std::mem::take(&mut lock().presses);
            let mut v = Vec::new();
            if readMedia(&mut v, &presses) { fails = 0; }
            else { fails += 1; if fails == 5 { logf!("media buttons: not available"); return; } }
            {
                let mut g = lock();
                if !same(&v, &g.now) { g.now = v; let _ = PostMessageW(Some(g_mainWnd.v()), WM_STATUS_CHANGED, WPARAM(0), LPARAM(0)); }
            }
            // Players need a moment to report the new state after a press.
            g_read.store(GetTickCount64(), SeqCst);
            WaitForSingleObject(g_wake.v(), if !presses.is_empty() { 200 } else if g_read.load(SeqCst) < g_wantedUntil.load(SeqCst) { 1000 } else { 15000 });
        }
    });
}
pub fn mediaPress(id: &WString, button: i32) { // -1 previous, 0 play or pause, 1 next
    lock().presses.push((id.clone(), button));
    unsafe { let _ = SetEvent(g_wake.v()); }
}

pub fn mediaNow() -> MediaState {
    let g = lock();
    for m in &g.now { if m.playing { return m.clone(); } }
    g.now.first().cloned().unwrap_or_default()
}

// Players name themselves by their app ID or just by their program file ("Spotify.exe").
pub fn mediaFor(a: &App, out: &mut MediaState) -> bool {
    let v = lock().now.clone();
    if v.is_empty() { return false; }
    let (exe, id) = (lower(baseName(&a.target)), lower(appIdOf(a)));
    let mut found = false;
    for m in &v {
        let s = lower(&m.id);
        if s != exe && s != id && s != lower(&a.aumid) && s != lower(&a.target) { continue; }
        if !found || (m.playing && !out.playing) { *out = m.clone(); }
        found = true;
    }
    found
}
