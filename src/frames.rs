//! Port of src/frames.cpp
//! The clock of everything that moves. It ticks with the pictures of the monitor, 60 or 240 times a
//! second, and only while somebody asks for the next tick.
use crate::common::*;
use std::ffi::c_void;
use std::sync::atomic::{AtomicI64, AtomicPtr, AtomicU64, Ordering::SeqCst};
use std::sync::OnceLock;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::Environment::GetEnvironmentVariableW;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Threading::*;

/// std::atomic<double>
struct AtomicF64(AtomicU64);
impl AtomicF64 {
    const fn new() -> Self { AtomicF64(AtomicU64::new(0)) } // the bits of 0.0 are 0
    fn load(&self) -> f64 { f64::from_bits(self.0.load(SeqCst)) }
    fn store(&self, v: f64) { self.0.store(v.to_bits(), SeqCst) }
}

// Both are set once, before the clock's thread starts.
static g_asked: G<HANDLE> = G::new(HANDLE(std::ptr::null_mut()));
static g_sleep: G<HANDLE> = G::new(HANDLE(std::ptr::null_mut()));
static g_tell: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static g_pause: AtomicF64 = AtomicF64::new();
static g_due: AtomicF64 = AtomicF64::new(); // for the tests: when the next tick was wanted, and when the clock sent it
static g_sent: AtomicF64 = AtomicF64::new();

pub fn seconds() -> f64 {
    static per: AtomicI64 = AtomicI64::new(0);
    let mut p = per.load(SeqCst);
    unsafe {
        if p == 0 { let _ = QueryPerformanceFrequency(&mut p); per.store(p, SeqCst); }
        let mut n = 0i64;
        let _ = QueryPerformanceCounter(&mut n);
        n as f64 / p as f64
    }
}
fn sleepFor(s: f64, open: bool) -> bool { // exact, unlike Sleep; open: a new request ends it, and it returns false
    unsafe {
        let t = -((s * 1e7) as i64);
        if s <= 0.0 || SetWaitableTimer(g_sleep.v(), &t, 0, None, None, false).is_err() { return true; }
        let both = [g_sleep.v(), g_asked.v()];
        WaitForMultipleObjects(&both[..if open { 2 } else { 1 }], false, 1000).0 != WAIT_OBJECT_0.0 + 1
    }
}
fn waitForPicture() {
    // Windows 11 has a clock that follows the fastest monitor; older Windows only this wait.
    type Wait = unsafe extern "system" fn(u32, *const HANDLE, u32) -> u32;
    static wait: OnceLock<Option<Wait>> = OnceLock::new();
    let f = *wait.get_or_init(|| unsafe {
        let dll = LoadLibraryExW(windows::core::w!("dcomp.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        GetProcAddress(dll, windows::core::s!("DCompositionWaitForCompositorClock")).map(|p| std::mem::transmute::<_, Wait>(p))
    });
    unsafe {
        if let Some(f) = f { f(0, std::ptr::null(), 50); }
        else { let _ = DwmFlush(); }
    }
}
pub fn framesTell(h: HWND) {
    g_tell.store(h.0, SeqCst);
    if !g_asked.v().0.is_null() { return; }
    unsafe {
        g_asked.set(CreateEventW(None, false, false, PCWSTR::null()).unwrap_or_default());
        g_sleep.set(CreateWaitableTimerExW(None, PCWSTR::null(), 2 /* CREATE_WAITABLE_TIMER_HIGH_RESOLUTION */, TIMER_ALL_ACCESS.0).unwrap_or_default());
        if g_sleep.v().0.is_null() { g_sleep.set(CreateWaitableTimerW(None, false, PCWSTR::null()).unwrap_or_default()); }
    }
    std::thread::spawn(|| unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
        let mut last = 0f64;
        loop {
            WaitForSingleObject(g_asked.v(), INFINITE);
            while !sleepFor(last + g_pause.load() - seconds(), true) {}
            waitForPicture();
            let mut now = seconds();
            if now - last < 0.002 { // neither clock waits here, as with the screen off
                sleepFor(last + 1.0 / 60.0 - now, false);
                now = seconds();
            }
            last = now;
            g_sent.store(now);
            let _ = PostMessageW(Some(HWND(g_tell.load(SeqCst))), WM_FRAME, WPARAM(0), LPARAM(0));
        }
    });
}
pub fn framesStart() {
    static trace: OnceLock<bool> = OnceLock::new();
    let traced = *trace.get_or_init(|| unsafe { GetEnvironmentVariableW(windows::core::w!("RUSTYBAR_HOME"), None) > 0 });
    let (now, due, sent) = (seconds(), g_due.load(), g_sent.load());
    if traced && due != 0.0 && now - due > 0.03 { logf!("slow: a picture came {:.0} ms late, {:.0} ms after the clock sent it", (now - due) * 1000.0, if sent > due { (now - sent) * 1000.0 } else { -1.0 }); }
    g_due.store(0.0);
    g_pause.store(1e9);
}
pub fn frameNext(pause: f64) {
    if pause < g_pause.load() { // several can ask, and the first one counts
        g_pause.store(pause);
        g_due.store(seconds() + pause);
    }
    unsafe { let _ = SetEvent(g_asked.v()); }
}
