//! What the C++ program gets from its language and library, in the same shape: UTF-16 text (std::wstring), globals, min and max.
#![allow(non_snake_case, non_camel_case_types)]
use std::cell::{Cell, UnsafeCell};
use std::ffi::c_void;
use std::fmt;
use std::marker::PhantomData;
use std::ops::{Add, AddAssign, Deref, DerefMut};
use std::panic::Location;
use std::rc::Rc;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering::{Relaxed, SeqCst}};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, GetProcessIdOfThread, OpenThread, WaitForSingleObject, THREAD_QUERY_LIMITED_INFORMATION, THREAD_SYNCHRONIZE};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// std::wstring: any UTF-16 units, also broken ones, and places counted in units. Derefs to [u16].
#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WString(pub Vec<u16>);
pub const NPOS: usize = usize::MAX; // std::wstring::npos

/// Anything a `const std::wstring&` or `const wchar_t*` parameter takes: "literal", &w, w, &w[a..b]
pub trait Ws { fn ws(&self) -> WString; }
impl Ws for str { fn ws(&self) -> WString { WString(self.encode_utf16().collect()) } }
impl Ws for String { fn ws(&self) -> WString { self.as_str().ws() } }
impl Ws for WString { fn ws(&self) -> WString { self.clone() } }
impl Ws for [u16] { fn ws(&self) -> WString { WString(self.to_vec()) } }
impl Ws for HSTRING { fn ws(&self) -> WString { WString(self.to_vec()) } }
impl<T: Ws + ?Sized> Ws for &T { fn ws(&self) -> WString { (**self).ws() } }
impl<T: Ws + ?Sized> Ws for &mut T { fn ws(&self) -> WString { (**self).ws() } }
/// The same of a literal, shorter: w("text")
pub fn w(t: impl Ws) -> WString { t.ws() }

impl WString {
    pub const fn new() -> Self { WString(Vec::new()) }
    /// From a buffer that ends at its first 0, or with the buffer
    pub fn upTo0(b: &[u16]) -> Self { WString(b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())].to_vec()) }
    /// From a const wchar_t*; null gives an empty text
    pub unsafe fn fromPtr(p: *const u16) -> Self { if p.is_null() { return Self::new(); } let mut n = 0; while *p.add(n) != 0 { n += 1; } WString(std::slice::from_raw_parts(p, n).to_vec()) }
    pub unsafe fn fromPcw(p: PCWSTR) -> Self { Self::fromPtr(p.0) }
    /// c_str() for the functions of the windows crate: SomethingW(&t.h(), ...)
    pub fn h(&self) -> HSTRING { HSTRING::from_wide(&self.0) }
    /// c_str() as an owned buffer with its 0; keep it in a variable while Windows uses the pointer
    pub fn z(&self) -> Vec<u16> { let mut v = Vec::with_capacity(self.0.len() + 1); v.extend_from_slice(&self.0); v.push(0); v }
    pub fn size(&self) -> usize { self.0.len() }
    pub fn empty(&self) -> bool { self.0.is_empty() }
    pub fn clear(&mut self) { self.0.clear() }
    pub fn push(&mut self, c: u16) { self.0.push(c) }
    pub fn pushc(&mut self, c: char) { let mut b = [0; 2]; self.0.extend_from_slice(c.encode_utf16(&mut b)); }
    pub fn pop_back(&mut self) { self.0.pop(); }
    pub fn resize(&mut self, n: usize) { self.0.resize(n, 0) }
    pub fn back(&self) -> u16 { *self.0.last().unwrap() }
    /// find(text, from): NPOS when it is not there
    pub fn find(&self, t: impl Ws, from: usize) -> usize {
        let t = t.ws();
        if from > self.0.len() || t.0.len() > self.0.len() - from { return NPOS; }
        if t.0.is_empty() { return from; }
        self.0[from..].windows(t.0.len()).position(|x| x == &t.0[..]).map_or(NPOS, |i| i + from)
    }
    /// find(L'c', from)
    pub fn findc(&self, c: char, from: usize) -> usize { if from >= self.0.len() { return NPOS; } self.0[from..].iter().position(|&x| x == c as u32 as u16).map_or(NPOS, |i| i + from) }
    pub fn rfind(&self, t: impl Ws) -> usize { let t = t.ws(); if t.0.len() > self.0.len() { return NPOS; } (0..=self.0.len() - t.0.len()).rev().find(|&i| self.0[i..i + t.0.len()] == t.0[..]).unwrap_or(NPOS) }
    pub fn rfindc(&self, c: char) -> usize { self.0.iter().rposition(|&x| x == c as u32 as u16).unwrap_or(NPOS) }
    pub fn find_first_of(&self, set: impl Ws, from: usize) -> usize { let s = set.ws(); (from..self.0.len()).find(|&i| s.0.contains(&self.0[i])).unwrap_or(NPOS) }
    pub fn find_first_not_of(&self, set: impl Ws, from: usize) -> usize { let s = set.ws(); (from..self.0.len()).find(|&i| !s.0.contains(&self.0[i])).unwrap_or(NPOS) }
    pub fn find_last_of(&self, set: impl Ws) -> usize { let s = set.ws(); self.0.iter().rposition(|c| s.0.contains(c)).unwrap_or(NPOS) }
    pub fn find_last_not_of(&self, set: impl Ws) -> usize { let s = set.ws(); self.0.iter().rposition(|c| !s.0.contains(c)).unwrap_or(NPOS) }
    /// substr(from): panics past the end, where C++ throws
    pub fn substr(&self, from: usize) -> WString { WString(self.0[from..].to_vec()) }
    /// substr(from, count); count may reach past the end, or be NPOS
    pub fn substrn(&self, from: usize, n: usize) -> WString { let e = from.saturating_add(n).min(self.0.len()); WString(self.0[from..e].to_vec()) }
    pub fn erase(&mut self, from: usize, n: usize) { let e = from.saturating_add(n).min(self.0.len()); self.0.drain(from..e); }
    pub fn insert(&mut self, at: usize, t: impl Ws) { let t = t.ws(); self.0.splice(at..at, t.0); }
    pub fn replace(&mut self, from: usize, n: usize, t: impl Ws) { let e = from.saturating_add(n).min(self.0.len()); let t = t.ws(); self.0.splice(from..e, t.0); }
    pub fn starts(&self, t: impl Ws) -> bool { self.0.starts_with(&t.ws().0) }
    pub fn ends(&self, t: impl Ws) -> bool { self.0.ends_with(&t.ws().0) }
    /// compare(from, n, text) == 0
    pub fn isAt(&self, from: usize, n: usize, t: impl Ws) -> bool { from <= self.0.len() && self.0[from..from.saturating_add(n).min(self.0.len())] == t.ws().0[..] }
    /// _wtoi
    pub fn toi(&self) -> i32 { wtoi(&self.0) }
    pub fn text(&self) -> String { String::from_utf16_lossy(&self.0) }
}
/// _wtoi, the real one: it stops at the limits of an int, and knows the blanks and digits of other scripts
pub fn wtoi(t: &[u16]) -> i32 {
    extern "C" { fn _wtoi(t: *const u16) -> i32; }
    let mut z = Vec::with_capacity(t.len() + 1);
    z.extend_from_slice(t);
    z.push(0);
    unsafe { _wtoi(z.as_ptr()) }
}
/// wcstoll/wcstoul/wcstoull: the number and how many units were read (0: there is none). Base 16 takes "0x" too.
pub fn wcstoll(t: &[u16], base: u32) -> (i64, usize) {
    let mut i = 0;
    while i < t.len() && (t[i] == 32 || (9..=13).contains(&t[i])) { i += 1; }
    let neg = i < t.len() && t[i] == b'-' as u16;
    if i < t.len() && (t[i] == b'-' as u16 || t[i] == b'+' as u16) { i += 1; }
    let digit = |c: u16| char::from_u32(c as u32).and_then(|c| c.to_digit(base));
    if base == 16 && i + 2 < t.len() && t[i] == b'0' as u16 && t[i + 1] | 32 == b'x' as u16 && digit(t[i + 2]).is_some() { i += 2; }
    let (from, mut v) = (i, 0i128);
    while i < t.len() { if let Some(d) = digit(t[i]) { v = (v * base as i128 + d as i128).min(u64::MAX as i128); i += 1; } else { break; } }
    if i == from { return (0, 0); }
    ((if neg { -v } else { v }) as i64, i)
}
impl Deref for WString { type Target = [u16]; fn deref(&self) -> &[u16] { &self.0 } }
impl DerefMut for WString { fn deref_mut(&mut self) -> &mut [u16] { &mut self.0 } }
impl fmt::Display for WString { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.pad(&self.text()) } }
impl fmt::Debug for WString { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{:?}", self.text()) } }
impl From<&str> for WString { fn from(t: &str) -> Self { t.ws() } }
impl From<String> for WString { fn from(t: String) -> Self { t.ws() } }
impl From<&WString> for WString { fn from(t: &WString) -> Self { t.clone() } }
impl PartialEq<str> for WString { fn eq(&self, o: &str) -> bool { self.0.iter().copied().eq(o.encode_utf16()) } }
impl PartialEq<&str> for WString { fn eq(&self, o: &&str) -> bool { *self == **o } }
impl<T: Ws> Add<T> for WString { type Output = WString; fn add(mut self, t: T) -> WString { self += t; self } }
impl<T: Ws> Add<T> for &WString { type Output = WString; fn add(self, t: T) -> WString { self.clone() + t } }
impl<T: Ws> AddAssign<T> for WString { fn add_assign(&mut self, t: T) { self.0.extend_from_slice(&t.ws().0) } }

/// Text with something put into it: ws!("{} of {}", a, b)
#[macro_export] macro_rules! ws { ($($t:tt)*) => { $crate::base::WString::from(format!($($t)*)) } }
/// logf(L"...", ...), with Rust's placeholders
#[macro_export] macro_rules! logf { ($($t:tt)*) => { $crate::util::logLine(&format!($($t)*)) } }

/// A value that the whole program shares. It belongs to the one thread that uses it first, and only one part of the program may change it at a time.
/// The windows of this program call each other in the middle of everything: a call to Windows can run a window procedure, which changes the list that
/// the function further up is still reading. So get() lends the value: what it returns gives it back at the end of its block or statement, and
/// lending it for a change while somebody else has it, or using it from another thread, is a mistake that `misused` reports with both places.
/// RULES: take what you need out of it (a copy, an Rc) before a call that can run a window procedure: SendMessage, DestroyWindow, SetWindowPos,
/// TrackPopupMenu, DoDragDrop, callbacks. For several threads: std::sync::Mutex, atomics, `AllThreads`, or `Sent` in a OnceLock.
pub struct G<T> { value: UnsafeCell<T>, lent: Lending }
struct Lending {
    owner: AtomicU32,                        // the thread it belongs to, 0 before its first use
    count: Cell<u32>,                        // how many have it
    changing: Cell<bool>,                    // one of them changes it
    at: Cell<&'static Location<'static>>,    // where it was lent last
}
unsafe impl<T> Sync for G<T> {} // the owner is checked with every use
impl Lending {
    #[track_caller] const fn new() -> Self { Lending { owner: AtomicU32::new(0), count: Cell::new(0), changing: Cell::new(false), at: Cell::new(Location::caller()) } }
    /// false: another thread's
    #[track_caller] fn mine(&self) -> bool {
        let me = unsafe { GetCurrentThreadId() };
        let of = self.owner.load(Relaxed);
        if of == me { return true; }
        if (of == 0 || hasEnded(of)) && self.owner.compare_exchange(of, me, Relaxed, Relaxed).is_ok() { return true; }
        misused("another thread's value", Location::caller(), None);
        false
    }
    /// true: it has to be given back
    #[inline(never)] #[track_caller] fn lend(&self) -> bool {
        if !self.mine() { return false; }
        if self.changing.get() { misused("in use", Location::caller(), Some(self.at.get())); }
        self.count.set(self.count.get() + 1);
        self.at.set(Location::caller());
        true
    }
    #[inline(never)] #[track_caller] fn change(&self) {
        if self.count.get() > 1 { misused("in use", Location::caller(), Some(self.at.get())); }
        self.changing.set(true);
    }
    /// For a value that is copied or replaced at once
    #[inline(never)] #[track_caller] fn moment(&self, change: bool) { if self.mine() && (self.changing.get() || (change && self.count.get() > 0)) { misused("in use", Location::caller(), Some(self.at.get())); } }
}
/// A thread that is gone leaves its values to the next one: every test has a thread of its own
#[cold] fn hasEnded(thread: u32) -> bool {
    unsafe {
        let Ok(h) = OpenThread(THREAD_SYNCHRONIZE | THREAD_QUERY_LIMITED_INFORMATION, false, thread) else { return true };
        let ended = GetProcessIdOfThread(h) != GetCurrentProcessId() || WaitForSingleObject(h, if cfg!(debug_assertions) { 500 } else { 0 }) == WAIT_OBJECT_0; // a test that has just told its result
        let _ = CloseHandle(h);
        ended
    }
}
impl<T> G<T> {
    #[track_caller] pub const fn new(v: T) -> Self { G { value: UnsafeCell::new(v), lent: Lending::new() } }
    #[track_caller] #[inline] pub fn get(&self) -> Lent<'_, T> { Lent { of: self, counted: self.lent.lend(), changes: false, _here: PhantomData } }
    #[track_caller] #[inline] pub fn set(&self, v: T) { self.lent.moment(true); drop(unsafe { std::mem::replace(&mut *self.value.get(), v) }); } // the old one goes when the new one is there
    /// The value itself, and what lies in its place from now on
    #[track_caller] #[inline] pub fn put(&self, v: T) -> T { self.lent.moment(true); unsafe { std::mem::replace(&mut *self.value.get(), v) } }
}
impl<T: Default> G<T> { #[track_caller] #[inline] pub fn take(&self) -> T { self.put(T::default()) } }
impl<T: Clone> G<T> { #[track_caller] #[inline] pub fn copy(&self) -> T { self.get().clone() } }
impl<T: Copy> G<T> { #[track_caller] #[inline] pub fn v(&self) -> T { self.lent.moment(false); unsafe { *self.value.get() } } }
/// What G::get lends. Reading it goes together with others who read; the first change through it asks to be the only one.
pub struct Lent<'a, T> { of: &'a G<T>, counted: bool, changes: bool, _here: PhantomData<*const ()> } // the last keeps it in its thread
impl<T> Deref for Lent<'_, T> { type Target = T; #[inline] fn deref(&self) -> &T { unsafe { &*self.of.value.get() } } }
impl<T> DerefMut for Lent<'_, T> {
    #[track_caller] #[inline] fn deref_mut(&mut self) -> &mut T {
        if self.counted && !self.changes { self.of.lent.change(); self.changes = true; }
        unsafe { &mut *self.of.value.get() }
    }
}
impl<T> Drop for Lent<'_, T> {
    #[inline] fn drop(&mut self) {
        if !self.counted { return; }
        let l = &self.of.lent;
        l.count.set(l.count.get() - 1);
        if self.changes { l.changing.set(false); }
    }
}
/// Test versions (cargo test, cargo run) stop here. The finished program writes both places into its log, once for each, and goes on as it did before
/// there were checks: a taskbar that ends itself over something that mostly goes well helps nobody. The tests on fake monitors fail over such a line.
#[cold] #[inline(never)] fn misused(what: &str, at: &'static Location<'static>, by: Option<&'static Location<'static>>) {
    static TOLD: std::sync::Mutex<Vec<(&'static str, u32)>> = std::sync::Mutex::new(Vec::new());
    { let mut t = TOLD.lock().unwrap_or_else(|e| e.into_inner()); if !cfg!(debug_assertions) && (t.len() >= 50 || t.contains(&(at.file(), at.line()))) { return; } t.push((at.file(), at.line())); }
    let line = format!("shared data {what} at {}:{}{}", at.file(), at.line(), by.map_or(String::new(), |b| format!(", taken at {}:{}", b.file(), b.line())));
    crate::util::logLine(&line);
    if cfg!(debug_assertions) { panic!("{line}"); }
}
impl<T: Ws> Ws for Lent<'_, T> { fn ws(&self) -> WString { (**self).ws() } }
/// The same for a value that needs code to be made: static X: L<T> = L::new(|| ...); made at its first use
pub struct L<T: 'static>(G<Option<T>>, fn() -> T);
impl<T> L<T> {
    #[track_caller] pub const fn new(f: fn() -> T) -> Self { L(G::new(None), f) }
    #[track_caller] #[inline] fn make(&self) { if unsafe { (*self.0.value.get()).is_none() } { let v = (self.1)(); self.0.set(Some(v)); } }
    #[track_caller] #[inline] pub fn get(&self) -> Made<'_, T> { self.make(); Made(self.0.get()) }
    #[track_caller] #[inline] pub fn set(&self, v: T) { self.0.set(Some(v)); }
    /// The value itself; whoever asks before the next set() gets one that is newly made
    #[track_caller] pub fn take(&self) -> T { self.make(); self.0.put(None).unwrap() }
}
impl<T: Clone> L<T> { #[track_caller] #[inline] pub fn copy(&self) -> T { self.get().clone() } }
impl<T: Copy> L<T> { #[track_caller] #[inline] pub fn v(&self) -> T { *self.get() } }
pub struct Made<'a, T>(Lent<'a, Option<T>>);
impl<T> Deref for Made<'_, T> { type Target = T; #[inline] fn deref(&self) -> &T { self.0.as_ref().unwrap() } }
impl<T> DerefMut for Made<'_, T> { #[track_caller] #[inline] fn deref_mut(&mut self) -> &mut T { self.0.as_mut().unwrap() } }
/// A list that may change while others read it: the windows, the tray icons, the rows of a panel. Whoever reads has the entries as they were when they
/// asked, and they stay whole however long that takes. A change goes to the list alone: `how` gets the entry for a moment, and calls nothing of Windows.
pub struct List<T>(G<Vec<Rc<T>>>);
impl<T: Clone> List<T> {
    #[track_caller] pub const fn new() -> Self { List(G::new(Vec::new())) }
    #[track_caller] pub fn all(&self) -> Vec<Rc<T>> { self.0.get().clone() }
    #[track_caller] pub fn len(&self) -> usize { self.0.get().len() }
    #[track_caller] pub fn isEmpty(&self) -> bool { self.0.get().is_empty() }
    #[track_caller] pub fn at(&self, i: usize) -> Option<Rc<T>> { self.0.get().get(i).cloned() }
    #[track_caller] pub fn placeOf(&self, which: impl Fn(&T) -> bool) -> Option<usize> { self.0.get().iter().position(|t| which(t)) }
    #[track_caller] pub fn find(&self, which: impl Fn(&T) -> bool) -> Option<Rc<T>> { self.0.get().iter().find(|t| which(t)).cloned() }
    /// None: there is no such entry
    #[track_caller] pub fn changeAt<R>(&self, i: usize, how: impl FnOnce(&mut T) -> R) -> Option<R> { self.0.get().get_mut(i).map(|t| how(Rc::make_mut(t))) }
    #[track_caller] pub fn change<R>(&self, which: impl Fn(&T) -> bool, how: impl FnOnce(&mut T) -> R) -> Option<R> { let i = self.placeOf(which)?; self.changeAt(i, how) }
    #[track_caller] pub fn changeAll(&self, mut how: impl FnMut(&mut T)) { for t in self.0.get().iter_mut() { how(Rc::make_mut(t)); } }
    #[track_caller] pub fn push(&self, t: T) { self.0.get().push(Rc::new(t)); }
    #[track_caller] pub fn remove(&self, i: usize) -> Option<Rc<T>> { let mut l = self.0.get(); if i < l.len() { Some(l.remove(i)) } else { None } }
    /// Only those stay; true: some did not
    #[track_caller] pub fn keep(&self, which: impl Fn(&T) -> bool) -> bool { let mut l = self.0.get(); let n = l.len(); l.retain(|t| which(t)); l.len() != n }
    #[track_caller] pub fn set(&self, all: Vec<T>) { self.0.set(all.into_iter().map(Rc::new).collect()); }
    /// The whole list for another one, both as they are
    #[track_caller] pub fn put(&self, all: Vec<Rc<T>>) -> Vec<Rc<T>> { self.0.put(all) }
    #[track_caller] pub fn clear(&self) { self.0.set(Vec::new()); }
    #[track_caller] pub fn sortBy<K: Ord>(&self, key: impl Fn(&T) -> K) { self.0.get().sort_by_key(|t| key(t)); }
}
/// A window or another handle of Windows that all threads may use, for G<HWND> and G<HANDLE>
pub struct AllThreads<T>(AtomicPtr<c_void>, PhantomData<fn() -> T>);
pub trait Handle: Copy { fn ofRaw(p: *mut c_void) -> Self; fn raw(self) -> *mut c_void; }
impl Handle for HWND { fn ofRaw(p: *mut c_void) -> Self { HWND(p) } fn raw(self) -> *mut c_void { self.0 } }
impl Handle for HANDLE { fn ofRaw(p: *mut c_void) -> Self { HANDLE(p) } fn raw(self) -> *mut c_void { self.0 } }
impl<T: Handle> AllThreads<T> {
    pub const fn none() -> Self { AllThreads(AtomicPtr::new(std::ptr::null_mut()), PhantomData) }
    #[inline] pub fn v(&self) -> T { T::ofRaw(self.0.load(SeqCst)) }
    #[inline] pub fn set(&self, h: T) { self.0.store(h.raw(), SeqCst); }
}
/// Takes something to another thread that Rust would not let go, such as an HWND
#[derive(Clone, Copy)] pub struct Sent<T>(pub T);
unsafe impl<T> Send for Sent<T> {}
unsafe impl<T> Sync for Sent<T> {}
impl<T> Sent<T> { pub fn take(self) -> T { self.0 } }

/// What a posted message brings along. Any program can post a message to our windows, so it holds only a number, never an address: a number that is
/// not in the list brings nothing.
pub struct Parcels<T>(std::sync::Mutex<(usize, Vec<(usize, Sent<T>)>)>);
impl<T> Parcels<T> {
    pub const fn new() -> Self { Parcels(std::sync::Mutex::new((0, Vec::new()))) }
    fn list(&self) -> std::sync::MutexGuard<'_, (usize, Vec<(usize, Sent<T>)>)> { self.0.lock().unwrap_or_else(|e| e.into_inner()) }
    /// Err gives it back: the window is gone
    pub fn post(&self, h: HWND, msg: u32, v: T) -> Result<(), T> {
        let id = { let mut l = self.list(); l.0 = l.0.wrapping_add(1); let id = l.0; l.1.push((id, Sent(v))); id };
        if unsafe { PostMessageW(Some(h), msg, WPARAM(id), LPARAM(0)) }.is_ok() { return Ok(()); }
        self.take(WPARAM(id)).map_or(Ok(()), Err)
    }
    pub fn take(&self, wp: WPARAM) -> Option<T> {
        let mut l = self.list();
        let i = l.1.iter().position(|x| x.0 == wp.0)?;
        Some(l.1.remove(i).1.take())
    }
}
/// What the address in a message of Windows points to, or None where nothing can be read: such a message can come from any program too
pub fn pointedAt<T: Copy>(lp: LPARAM) -> Option<T> {
    let mut v = std::mem::MaybeUninit::<T>::uninit();
    unsafe { ReadProcessMemory(GetCurrentProcess(), lp.0 as *const _, v.as_mut_ptr() as *mut _, std::mem::size_of::<T>(), None).is_ok().then(|| v.assume_init()) }
}

/// std::min and std::max, for floats too and with their order
#[inline] pub fn min<T: PartialOrd>(a: T, b: T) -> T { if b < a { b } else { a } }
#[inline] pub fn max<T: PartialOrd>(a: T, b: T) -> T { if a < b { b } else { a } }
/// std::lround
#[inline] pub fn lround(v: f64) -> i32 { v.round() as i32 }
