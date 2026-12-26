//! Port of src/pictures.cpp
//! Pictures people bring along: still ones, animations, and what they draw themselves.
//! A file from outside is read once, by a helper process that may do very little, and kept in a
//! simple format of our own. The bars and the designer only ever read that.
use crate::common::*;
use std::arch::x86_64::*;
use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::{size_of, size_of_val, transmute};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{OnceLock, Weak};
use windows::core::{s, w as wide_, HRESULT};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Media::MediaFoundation::*; // only constants and interfaces: its functions are looked up by hand, see readVideo
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::StructuredStorage::{CreateStreamOnHGlobal, PropVariantClear, PROPVARIANT};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IStream, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, STREAM_SEEK_SET};
use windows::Win32::System::Diagnostics::Debug::{SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX};
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::SystemInformation::{GetSystemTimeAsFileTime, GetTickCount64};
use windows::Win32::System::SystemServices::SE_GROUP_INTEGRITY;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::{VT_UI2, VT_UI4, VT_UI8};
use windows::Win32::System::IO::OVERLAPPED;

// ---- limits ------------------------------------------------------------------------
// What a picture may cost, whatever somebody brings along.
const kMostSide: i32 = 3840;
const kMostIcon: i32 = 256; // the side of an icon, which is all that is kept of a picture chosen as one
const kMostFrames: i32 = 600;
const kMostPixels: i64 = 20000000; // of all frames together: 80 MB on disk at worst
const kMostFilm: i64 = 52000000; // the same for videos, whose pixels take less room
const kMostFrame: i64 = 9500000; // of one frame of a video, a little more than 4K: decoders keep many of them, and need 1.4 GB for 4500 x 3000
const kFilmEach: i32 = 50; // ms between two pictures of a video, and how much of it is taken
const kFilmLength: i32 = 20000;
const kMostStored: i64 = 500 << 20; // of all kept pictures, before unused ones go
const kMostFile: i64 = 200 << 20; // of a file from outside
const kMostHelper: usize = 1536 << 20; // memory of the helper process
const kHelperTime: u32 = 60000; // ms
const kShortest: i32 = 33; // ms of a frame, 30 a second
const kBand: i32 = 16; // rows that are stored together

// ---- our format -----------------------------------------------------------------------
// Head, then the time of each frame, then where each band of rows is, then the bands. A band is plain
// pixels or packed: a count with the top bit set and one pixel that repeats, or a count and that many pixels.
// Bands of a video hold the brightness of every pixel and the colour of every four, as videos themselves do.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Head { magic: [u8; 8], w: u32, h: u32, frames: u32, band: u32 }
const kMagic: [u8; 8] = [b'M', b'B', b'P', b'I', b'C', 1, 0, 0];
const kTop: u32 = 0x80000000;
const kFilm: u32 = 0x40000000;

fn bytesOf(p: &[u32]) -> &[u8] { unsafe { std::slice::from_raw_parts(p.as_ptr() as *const u8, p.len() * 4) } }

fn pack(p: &[u32]) -> Vec<u32> {
    let n = p.len();
    let mut v: Vec<u32> = Vec::new();
    let mut i = 0;
    while i < n {
        let mut run = 1;
        while i + run < n && p[i + run] == p[i] { run += 1; }
        if run >= 3 { v.push(kTop | run as u32); v.push(p[i]); i += run; continue; }
        let from = i;
        while i < n && !(i + 2 < n && p[i] == p[i + 1] && p[i] == p[i + 2]) { i += 1; }
        v.push((i - from) as u32);
        v.extend_from_slice(&p[from..i]);
    }
    v
}
fn unpack(p: &[u32], to: &mut [u32]) -> bool {
    let (n, want) = (p.len(), to.len());
    let (mut i, mut o) = (0usize, 0usize);
    while i < n {
        let count = (p[i] & !kTop) as usize;
        let run = p[i] & kTop != 0;
        i += 1;
        if count == 0 || count > want - o || (if run { 1 } else { count }) > n - i { return false; }
        if run { to[o..o + count].fill(p[i]); i += 1; }
        else { to[o..o + count].copy_from_slice(&p[i..i + count]); i += count; }
        o += count;
    }
    o == want
}
fn filmSize(w: i32, rows: i32) -> usize { (w as usize * rows as usize + ((w + 1) / 2) as usize * ((rows + 1) / 2) as usize * 2 + 3) & !3usize }
#[inline(always)] fn byteOf(v: i32) -> u8 { if v < 0 { 0 } else if v > 255 { 255 } else { v as u8 } }
fn toFilm(p: &[u32], w: i32, rows: i32, out: &mut Vec<u8>) {
    out.clear();
    out.resize(filmSize(w, rows), 0);
    let (hw, hh) = ((w + 1) / 2, (rows + 1) / 2);
    let (Y, UV) = out.split_at_mut(w as usize * rows as usize);
    let (U, V) = UV.split_at_mut(hw as usize * hh as usize);
    for (y, &c) in Y.iter_mut().zip(p) { let (r, g, b) = ((c >> 16 & 255) as i32, (c >> 8 & 255) as i32, (c & 255) as i32); *y = ((77 * r + 150 * g + 29 * b + 128) >> 8) as u8; }
    for y in 0..hh {
        for x in 0..hw {
            let (mut r, mut g, mut b) = (0i32, 0i32, 0i32);
            for k in 0..4 { let c = p[min(rows - 1, y * 2 + (k >> 1)) as usize * w as usize + min(w - 1, x * 2 + (k & 1)) as usize]; r += (c >> 16 & 255) as i32; g += (c >> 8 & 255) as i32; b += (c & 255) as i32; }
            U[(y * hw + x) as usize] = byteOf(((-43 * r - 85 * g + 128 * b + 512) >> 10) + 128);
            V[(y * hw + x) as usize] = byteOf(((128 * r - 107 * g - 21 * b + 512) >> 10) + 128);
        }
    }
}
/// `in_` holds filmSize(w, rows) bytes, `out` w * rows pixels: rows() and readPicture() see to that
unsafe fn fromFilm(in_: *const u8, w: i32, rows: i32, out: *mut u32) {
    let (hw, hh) = ((w + 1) / 2, (rows + 1) / 2);
    let U = in_.add(w as usize * rows as usize);
    let V = U.add(hw as usize * hh as usize);
    for y in 0..rows {
        let (Y, u_, v_, to) = (in_.add(y as usize * w as usize), U.add((y / 2) as usize * hw as usize), V.add((y / 2) as usize * hw as usize), out.add(y as usize * w as usize));
        for x in 0..w as usize {
            let (l, u, v) = (*Y.add(x) as i32, *u_.add(x / 2) as i32 - 128, *v_.add(x / 2) as i32 - 128);
            *to.add(x) = 0xFF000000 | (byteOf(l + ((359 * v + 128) >> 8)) as u32) << 16 | (byteOf(l - ((88 * u + 183 * v + 128) >> 8)) as u32) << 8 | byteOf(l + ((454 * u + 128) >> 8)) as u32;
        }
    }
}
fn writeAll(f: HANDLE, p: &[u8]) -> bool {
    let mut did = 0u32;
    p.is_empty() || (unsafe { WriteFile(f, Some(p), Some(&mut did), None) }.is_ok() && did as usize == p.len())
}
/// p: room for n bytes
unsafe fn readAt(f: HANDLE, at: u32, p: *mut u8, n: usize) -> bool {
    let mut o = OVERLAPPED::default();
    o.Anonymous.Anonymous.Offset = at;
    let mut got = 0u32;
    n == 0 || (ReadFile(f, Some(std::slice::from_raw_parts_mut(p, n)), Some(&mut got), Some(&mut o)).is_ok() && got as usize == n)
}
fn bandsOf(h: i32) -> i32 { h.wrapping_add(kBand - 1) / kBand }
fn goodSize(w: i64, h: i64, n: i64) -> bool {
    w > 0 && h > 0 && n > 0 && w <= kMostSide as i64 && h <= kMostSide as i64 && n <= kMostFrames as i64 && w * h * n <= kMostFilm
}
/// CreateFileW as C++ has it: INVALID_HANDLE_VALUE when it fails
fn openFile(path: &WString, access: u32, share: FILE_SHARE_MODE, pass: Option<*const SECURITY_ATTRIBUTES>, how: FILE_CREATION_DISPOSITION, flags: FILE_FLAGS_AND_ATTRIBUTES) -> HANDLE {
    unsafe { CreateFileW(&path.h(), access, share, pass, how, flags, None) }.unwrap_or(INVALID_HANDLE_VALUE)
}
const kNoFlags: FILE_FLAGS_AND_ATTRIBUTES = FILE_FLAGS_AND_ATTRIBUTES(0);

struct Writer { // frame by frame, so that a long animation never has to be in memory
    ok: bool,
    f_: HANDLE,
    w_: i32, h_: i32,
    film_: bool,
    at_: u32,
    bytes_: Vec<u8>,
    delays_: Vec<u32>, table_: Vec<u32>,
}
impl Writer {
    fn new(f: HANDLE, w: i32, h: i32, frames: i32, film: bool) -> Self {
        let at = size_of::<Head>().wrapping_add(frames.wrapping_mul(4) as usize).wrapping_add((frames as usize).wrapping_mul(bandsOf(h) as usize).wrapping_mul(8)) as u32;
        let ok = goodSize(w as i64, h as i64, frames as i64) && (film || w as i64 * h as i64 * frames as i64 <= kMostPixels) && unsafe { SetFilePointer(f, at as i32, None, FILE_BEGIN) } != INVALID_SET_FILE_POINTER;
        Writer { ok, f_: f, w_: w, h_: h, film_: film, at_: at, bytes_: Vec::new(), delays_: Vec::new(), table_: Vec::new() }
    }
    fn add(&mut self, px: &[u32], delay: i32) {
        self.delays_.push(max(kShortest, min(60000, delay)) as u32);
        let mut y = 0;
        while self.ok && y < self.h_ {
            let n = min(kBand, self.h_ - y) as usize * self.w_ as usize;
            let from = y as usize * self.w_ as usize;
            let p = &px[from..from + n];
            let small_ = pack(p);
            let packed = small_.len() < n * 9 / 10;
            let mut size = (if packed { small_.len() } else { n }) * 4;
            let rows = (n / self.w_ as usize) as i32;
            let film = self.film_ && size > filmSize(self.w_, rows);
            if film { toFilm(p, self.w_, rows, &mut self.bytes_); size = self.bytes_.len(); }
            self.ok = writeAll(self.f_, if film { &self.bytes_[..] } else if packed { bytesOf(&small_) } else { bytesOf(p) });
            self.table_.push(self.at_);
            self.table_.push(size as u32 | if film { kFilm } else if packed { kTop } else { 0 });
            self.at_ = self.at_.wrapping_add(size as u32);
            y += kBand;
        }
    }
    fn last(&mut self, delay: i32) { if let Some(d) = self.delays_.last_mut() { *d = max(kShortest, min(60000, delay)) as u32; } } // known only now
    fn count(&self) -> i32 { self.delays_.len() as i32 }
    fn finish(&mut self) -> bool { // can hold fewer frames than announced
        if !self.ok || self.delays_.is_empty() { return false; }
        let h = Head { magic: kMagic, w: self.w_ as u32, h: self.h_ as u32, frames: self.delays_.len() as u32, band: kBand as u32 };
        unsafe { SetFilePointer(self.f_, 0, None, FILE_BEGIN); }
        self.ok = writeAll(self.f_, unsafe { std::slice::from_raw_parts(&h as *const Head as *const u8, size_of::<Head>()) }) && writeAll(self.f_, bytesOf(&self.delays_)) && writeAll(self.f_, bytesOf(&self.table_));
        self.ok
    }
}

impl Drop for Picture { fn drop(&mut self) { if self.file != INVALID_HANDLE_VALUE { unsafe { let _ = CloseHandle(self.file); } } } }
// Believes nothing the file says about itself.
pub fn readPicture(path: &WString) -> Option<Arc<Picture>> {
    let mut p = Picture::default();
    p.file = openFile(path, GENERIC_READ.0, FILE_SHARE_READ | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL);
    let mut size = 0i64;
    let mut h = Head::default();
    if p.file == INVALID_HANDLE_VALUE || unsafe { GetFileSizeEx(p.file, &mut size) }.is_err() || size > 0x7FFFFFFF || !unsafe { readAt(p.file, 0, &mut h as *mut Head as *mut u8, size_of::<Head>()) } { return None; }
    if h.magic != kMagic || h.band != kBand as u32 || !goodSize(h.w as i64, h.h as i64, h.frames as i64) { return None; }
    p.w = h.w as i32;
    p.h = h.h as i32;
    let bands = bandsOf(p.h);
    let mut t = vec![0u32; h.frames as usize];
    let mut b = vec![0u32; h.frames as usize * bands as usize * 2];
    if !unsafe { readAt(p.file, size_of::<Head>() as u32, t.as_mut_ptr() as *mut u8, t.len() * 4) } || !unsafe { readAt(p.file, (size_of::<Head>() + t.len() * 4) as u32, b.as_mut_ptr() as *mut u8, b.len() * 4) } { return None; }
    for &d in &t {
        if d < kShortest as u32 || d > 60000 { return None; }
        p.delays.push(d as i32);
        p.length += d as f64 / 1000.0;
    }
    for i in (0..b.len()).step_by(2) {
        let k = Band { at: b[i], size: b[i + 1] & !(kTop | kFilm), packed: b[i + 1] & kTop != 0, film: b[i + 1] & kFilm != 0 };
        let rows = min(kBand, p.h - (i / 2 % bands as usize) as i32 * kBand);
        let full = if k.film { filmSize(p.w, rows) } else { rows as usize * p.w as usize * 4 };
        if k.size % 4 != 0 || (k.film && k.packed) || k.at as u64 + k.size as u64 > size as u64 || (if k.packed { k.size as usize > full } else { k.size as usize != full }) { return None; }
        p.bands.push(k);
    }
    Some(Arc::new(p))
}
thread_local! { static ROOM: RefCell<(Vec<u32>, Vec<u32>)> = const { RefCell::new((Vec::new(), Vec::new())) }; } // raw, band
impl Picture {
    pub fn frames(&self) -> i32 { self.delays.len() as i32 }
    /// t: in seconds, any
    pub fn frameAt(&self, t: f64) -> i32 {
        if self.frames() < 2 { return 0; }
        let mut t = t % self.length;
        if t < 0.0 { t += self.length; }
        for i in 0..self.frames() { t -= self.delays[i as usize] as f64 / 1000.0; if t < 0.0 { return i; } }
        self.frames() - 1
    }
    /// premultiplied; to: exclusive
    pub fn rows(&self, frame: i32, from: i32, to: i32, out: &mut Vec<u32>) -> bool {
        let (w, h) = (self.w as usize, self.h);
        let from = max(0, from);
        let to = min(h, to);
        if frame < 0 || frame >= self.frames() || from >= to { return false; }
        out.resize((to - from) as usize * w, 0);
        ROOM.with_borrow_mut(|(raw, band)| {
            let mut k = from / kBand;
            while k * kBand < to {
                let b = self.bands[frame as usize * bandsOf(h) as usize + k as usize];
                let top = k * kBand;
                let rows = min(kBand, h - top);
                let (a, e) = (max(from, top), min(to, top + rows));
                band.resize(rows as usize * w, 0);
                raw.resize(b.size as usize / 4, 0);
                // readPicture has seen to it that b.size is that of the buffer
                if !unsafe { readAt(self.file, b.at, if b.packed || b.film { raw.as_mut_ptr() } else { band.as_mut_ptr() } as *mut u8, b.size as usize) } { return false; }
                if b.film { unsafe { fromFilm(raw.as_ptr() as *const u8, self.w, rows, band.as_mut_ptr()); } }
                if b.packed && !unpack(raw, band) { return false; }
                let n = (e - a) as usize * w;
                let (o, i) = ((a - from) as usize * w, (a - top) as usize * w);
                out[o..o + n].copy_from_slice(&band[i..i + n]);
                k += 1;
            }
            true
        })
    }
}

// ---- the kept ones ---------------------------------------------------------------------
fn dir() -> WString {
    static D: OnceLock<WString> = OnceLock::new(); // a file from outside is brought in by a thread of its own
    D.get_or_init(|| { let d = dataDir() + "\\pictures"; unsafe { let _ = CreateDirectoryW(&d.h(), None); } d + "\\" }).clone()
}
const kExt: &str = ".mbpic";
/// The value of a setting that names a picture: ":" and the name of a kept picture. Settings made
/// before 0.13 can hold the path of a file instead: oldPicturesBring brings those in.
pub fn isKept(n: &WString) -> bool { // a plain file name, never a way into another folder
    n.size() > 1 && n.size() < 100 && n[0] == b':' as u16 && n.find_first_of("\\/:*?\"<>|", 1) == NPOS && n[1] != b'.' as u16
}
fn pathOf(name: &WString) -> WString { dir() + name.substr(1) + kExt }
pub fn pictureIsHere(name: &WString) -> bool { isKept(name) && readPicture(&pathOf(name)).is_some() }
/// a file in our format, going by how it begins; whoever opens it checks the rest
pub fn isPicture(bytes: &[u8]) -> bool { bytes.starts_with(&kMagic) }
/// to show to people
pub fn pictureTitle(n: &WString) -> WString {
    if !isKept(n) { return baseName(n); }
    let e = n.rfindc(' ');
    n.substrn(1, if e == NPOS { e } else { e - 1 })
}
pub fn openPicture(name: &WString) -> Option<Arc<Picture>> {
    static OPEN: G<BTreeMap<WString, (Weak<Picture>, u64)>> = G::new(BTreeMap::new()); // second: when it was found missing
    if !isKept(name) { return None; }
    let mut open = OPEN.get();
    let o = open.entry(name.clone()).or_default();
    if let Some(p) = o.0.upgrade() { return Some(p); }
    if o.1 != 0 && unsafe { GetTickCount64() } - o.1 < 3000 { return None; }
    let p = readPicture(&pathOf(name));
    *o = match &p { Some(p) => (Arc::downgrade(p), 0), None => (Weak::new(), unsafe { GetTickCount64() }) };
    p
}
/// the shortest of its frames in ms, 0 if it stands still
pub fn pictureDelay(name: &WString) -> i32 { // asked very often
    static KNOWN: G<BTreeMap<WString, i32>> = G::new(BTreeMap::new()); // a name always means the same picture
    if name.empty() || name[0] != b':' as u16 { return 0; }
    if let Some(&d) = KNOWN.get().get(name) { return d; }
    let Some(p) = openPicture(name) else { return 0 };
    let d = if p.frames() > 1 { p.delays.iter().copied().min().unwrap_or(0) } else { 0 };
    KNOWN.get().insert(name.clone(), d);
    d
}
pub fn pictureMoves(name: &WString) -> bool { pictureDelay(name) > 0 }

fn cleanTitle(t: &WString) -> WString {
    let mut t = t.clone();
    let bad = w("\\/:*?\"<>|=");
    let (dot, space) = (b'.' as u16, b' ' as u16);
    for c in t.iter_mut() { if *c < 32 || bad.contains(c) { *c = b'_' as u16; } }
    while !t.empty() && (t[0] == dot || t[0] == space) { t.erase(0, 1); }
    t = t.substrn(0, 40);
    while !t.empty() && (t.back() == space || t.back() == dot) { t.pop_back(); }
    if t.empty() { w("Picture") } else { t }
}
struct Side { // a file on the side that gets its name when it is complete
    path: WString,
    f: HANDLE,
}
impl Side {
    fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let path = dir() + ws!("new{}-{}.tmp", unsafe { GetCurrentProcessId() }, COUNT.fetch_add(1, Ordering::SeqCst).wrapping_add(1));
        let pass = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: null_mut(), bInheritHandle: TRUE };
        let f = openFile(&path, GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_NONE, Some(&pass), CREATE_ALWAYS, FILE_ATTRIBUTE_TEMPORARY);
        Side { path, f }
    }
    fn shut(&mut self) { if self.f != INVALID_HANDLE_VALUE { unsafe { let _ = CloseHandle(self.f); } } self.f = INVALID_HANDLE_VALUE; }
    /// The name of what is kept, or nothing
    fn keep(&mut self, title: &WString) -> WString {
        let mut name = WString::new();
        if self.keepAs(|hash| { name = w(":") + cleanTitle(title) + ws!(" {:016x}", hash); pathOf(&name) }) { name } else { WString::new() }
    }
    fn keepAs(&mut self, place: impl FnOnce(u64) -> WString) -> bool { // named after what is in it, so that the same picture is kept once
        let mut hash = 1469598103934665603u64;
        let mut buf = vec![0u8; 1 << 20];
        let mut got = 0u32;
        unsafe {
            SetFilePointer(self.f, 0, None, FILE_BEGIN);
            while ReadFile(self.f, Some(&mut buf), Some(&mut got), None).is_ok() && got != 0 {
                for &b in &buf[..got as usize] { hash = (hash ^ b as u64).wrapping_mul(1099511628211); }
            }
            self.shut();
            if readPicture(&self.path).is_none() { return false; }
            let to = place(hash);
            if MoveFileExW(&self.path.h(), &to.h(), MOVEFILE_REPLACE_EXISTING).is_err() { // in use, so it is there already
                if readPicture(&to).is_none() { return false; }
                let _ = DeleteFileW(&self.path.h());
            }
            let _ = SetFileAttributesW(&to.h(), FILE_ATTRIBUTE_NORMAL);
            self.path.clear();
            true
        }
    }
}
impl Drop for Side { fn drop(&mut self) { self.shut(); if !self.path.empty() { unsafe { let _ = DeleteFileW(&self.path.h()); } } } }
fn roomLeft() -> bool { // a full disk troubles all of Windows, so large files are not brought in on the last of it
    let mut free_ = 0u64;
    unsafe { GetDiskFreeSpaceExW(&dir().h(), Some(&mut free_), None, None) }.is_err() || free_ > kMostStored as u64
}
/// Keeps a picture and returns its name, or nothing. Frames are premultiplied, all of the same size.
pub fn keepPicture(title: &WString, w: i32, h: i32, frames: &[Frame]) -> WString {
    let mut s = Side::new();
    if s.f == INVALID_HANDLE_VALUE { return WString::new(); }
    let mut out = Writer::new(s.f, w, h, frames.len() as i32, false);
    for f in frames { if out.ok && f.px.len() == (w as usize).wrapping_mul(h as usize) { out.add(&f.px, f.delay); } }
    if out.finish() { s.keep(title) } else { WString::new() }
}

// First the text, as before 0.13, then for each picture a line with its size and name, and its file as it is.
// A copy of all settings says in its first line how long its text is (kCopyHead), so nothing in it can be taken for its end.
const kPicture: &[u8] = b"\r\n#picture ";
pub const kCopyHead: &str = "rustybar settings 2 ";
const kMostPackageText: usize = 32 << 20;
/// std::string::find
fn findBytes(s: &[u8], t: &[u8], from: usize) -> usize {
    if from > s.len() { return NPOS; }
    s[from..].windows(t.len()).position(|x| x == t).map_or(NPOS, |i| i + from)
}
/// _strtoi64(s, nullptr, 10): spaces, a sign, digits; it stops at the limits
fn number(s: &[u8]) -> i64 {
    let mut i = 0;
    while i < s.len() && (s[i] == 32 || (9..=13).contains(&s[i])) { i += 1; }
    let neg = i < s.len() && s[i] == b'-';
    if i < s.len() && (s[i] == b'-' || s[i] == b'+') { i += 1; }
    let mut v = 0i64;
    while i < s.len() && s[i].is_ascii_digit() {
        let d = (s[i] - b'0') as i64;
        v = v.saturating_mul(10);
        v = if neg { v.saturating_sub(d) } else { v.saturating_add(d) };
        i += 1;
    }
    v
}
fn copyBytes(from: HANDLE, to: HANDLE, mut n: i64) -> bool {
    let mut buf = vec![0u8; 1 << 20];
    let mut got = 0u32;
    while n > 0 {
        let most = min(n, buf.len() as i64) as usize;
        if unsafe { ReadFile(from, Some(&mut buf[..most]), Some(&mut got), None) }.is_err() || got == 0 || !writeAll(to, &buf[..got as usize]) { return false; }
        n -= got as i64;
    }
    true
}
/// A design, or a copy of all settings, in one file together with its pictures, for somebody else or another PC
pub fn savePackage(path: &WString, text: &[u8], names: &[WString]) -> bool {
    unsafe {
        let side = path + ".new";
        let f = openFile(&side, GENERIC_WRITE.0, FILE_SHARE_NONE, None, CREATE_ALWAYS, kNoFlags);
        if f == INVALID_HANDLE_VALUE { return false; }
        let mut ok = writeAll(f, text);
        for n in names {
            if !isKept(n) { continue; }
            let p = openFile(&pathOf(n), GENERIC_READ.0, FILE_SHARE_READ, None, OPEN_EXISTING, kNoFlags);
            if p == INVALID_HANDLE_VALUE { continue; }
            let mut size = 0i64;
            let _ = GetFileSizeEx(p, &mut size);
            let mut head = kPicture.to_vec();
            head.extend_from_slice(size.to_string().as_bytes());
            head.push(b' ');
            head.extend_from_slice(&narrow(n));
            head.extend_from_slice(b"\r\n");
            ok = ok && writeAll(f, &head) && copyBytes(p, f, size);
            let _ = CloseHandle(p);
        }
        ok = ok && FlushFileBuffers(f).is_ok();
        let _ = CloseHandle(f);
        if !ok || MoveFileExW(&side.h(), &path.h(), MOVEFILE_REPLACE_EXISTING).is_err() { let _ = DeleteFileW(&side.h()); return false; }
        true
    }
}
pub struct Package {
    pub text: Vec<u8>,
    pub names: BTreeMap<WString, WString>, // of its pictures: in the text, and the one they have here. Empty: it was no picture
    pub whole: bool, // no picture had to be left out
}
impl Package {
    /// A design in it, with the names that its pictures have here
    pub fn named(&self, t: &WString) -> WString {
        let mut out = WString::new();
        let mut a = 0;
        while a < t.size() {
            let b = min(t.findc('\n', a), t.size());
            let mut end = b;
            while end > a && t[end - 1] == b'\r' as u16 { end -= 1; }
            let e = t.findc('=', a);
            match if e < end { self.names.get(&t.substrn(e + 1, end - e - 1)) } else { None } {
                Some(here) => { out += &t[a..e + 1]; out += here; out += &t[end..b]; }
                None => out += &t[a..b],
            }
            if b < t.size() { out += "\n"; }
            a = b + 1;
        }
        out
    }
    pub fn design(&self) -> WString { self.named(&wide(&self.text)) }
}
/// Where the text ends and the first picture can begin
fn textEnd(head: &[u8], size: i64) -> Option<i64> {
    if let Some(rest) = head.strip_prefix(kCopyHead.as_bytes()) {
        let line = findBytes(rest, b"\r\n", 0);
        if line == NPOS { return None; }
        let (from, n) = ((kCopyHead.len() + line + 2) as i64, number(rest));
        return if n >= 0 && n <= kMostPackageText as i64 && from + n <= min(size, head.len() as i64) { Some(from + n) } else { None };
    }
    let at = findBytes(head, kPicture, 0);
    if at != NPOS { Some(at as i64) } else if size <= head.len() as i64 { Some(size) } else { None }
}
pub fn openPackage(path: &WString) -> Option<Package> {
    unsafe {
        let f = openFile(path, GENERIC_READ.0, FILE_SHARE_READ, None, OPEN_EXISTING, kNoFlags);
        if f == INVALID_HANDLE_VALUE { return None; }
        let mut size = 0i64;
        let _ = GetFileSizeEx(f, &mut size);
        let mut head = vec![0u8; min(size, kMostPackageText as i64 + 100) as usize];
        let mut got = 0u32;
        let _ = ReadFile(f, Some(&mut head), Some(&mut got), None);
        head.truncate(got as usize);
        let Some(at) = textEnd(&head, size) else { let _ = CloseHandle(f); return None };
        head.truncate(at as usize);
        let mut p = Package { text: head, names: BTreeMap::new(), whole: true };
        let mut sum = 0i64;
        let mut next = at;
        for _ in 0..1000 {
            if next >= size { break; }
            let (mut line, mut ok) = (vec![0u8; 400], false);
            if SetFilePointerEx(f, next, None, FILE_BEGIN).is_ok() && ReadFile(f, Some(&mut line), Some(&mut got), None).is_ok() {
                line.truncate(got as usize);
                let skip = kPicture.len();
                let (end, gap) = (findBytes(&line, b"\r\n", skip), findBytes(&line, b" ", skip));
                if !line.starts_with(kPicture) { break; } // something else that somebody put at the end
                if end != NPOS && gap != NPOS && gap < end {
                    let n = number(&line[skip..]);
                    let name = wide(&line[gap + 1..end]);
                    let to = next + end as i64 + 2;
                    if n > 0 && n <= kMostPixels * 5 && to + n <= size && isKept(&name) && roomLeft() && { sum += n; sum <= kMostStored } { // past what we keep, the design comes without the rest
                        next = to + n;
                        let mut s = Side::new();
                        ok = s.f != INVALID_HANDLE_VALUE && SetFilePointerEx(f, to, None, FILE_BEGIN).is_ok() && copyBytes(f, s.f, n);
                        if ok {
                            let here = s.keep(&pictureTitle(&name)); // checks it, and names it after what is really in it
                            p.whole &= !here.empty();
                            p.names.insert(name, here);
                        }
                    }
                }
            }
            if !ok { p.whole = false; break; }
        }
        let _ = CloseHandle(f);
        Some(p)
    }
}
/// the newest first
pub fn keptPictures() -> Vec<KeptPicture> {
    let mut v = Vec::new();
    unsafe {
        let mut fd = WIN32_FIND_DATAW::default();
        let ext = w(kExt);
        let Ok(f) = FindFirstFileW(&(dir() + "*" + &ext).h(), &mut fd) else { return v };
        loop {
            let n = WString::upTo0(&fd.cFileName);
            if n.size() > ext.size() && n.ends(&ext) {
                let n = w(":") + n.substrn(0, n.size() - ext.size());
                if isKept(&n) { v.push(KeptPicture { name: n, size: (fd.nFileSizeHigh as i64) << 32 | fd.nFileSizeLow as i64, when: whenOf(&fd.ftLastWriteTime) }); }
            }
            if FindNextFileW(f, &mut fd).is_err() { break; }
        }
        let _ = FindClose(f);
    }
    v.sort_by(|a, b| b.when.cmp(&a.when));
    v
}
fn whenOf(t: &FILETIME) -> u64 { (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64 }
pub fn isDrawing(name: &WString) -> bool { name.starts(":Drawing ") }
pub fn deletePicture(name: &WString) { if isKept(name) { unsafe { let _ = DeleteFileW(&pathOf(name).h()); } } }
/// over 500 MB the oldest go that nothing uses, but never a drawing
pub fn tidyPictures(needed: &[WString]) {
    let all = keptPictures();
    let mut sum = 0i64;
    for k in &all { sum += k.size; }
    for k in all.iter().rev() {
        if sum <= kMostStored { break; }
        if isDrawing(&k.name) || needed.contains(&k.name) { continue; }
        deletePicture(&k.name);
        sum -= k.size;
    }
    unsafe {
        let mut fd = WIN32_FIND_DATAW::default(); // what a crash left half done
        let ft = GetSystemTimeAsFileTime();
        let Ok(f) = FindFirstFileW(&(dir() + "new*.tmp").h(), &mut fd) else { return };
        loop {
            if whenOf(&ft).wrapping_sub(whenOf(&fd.ftLastWriteTime)) > 36000000000 { let _ = DeleteFileW(&(dir() + WString::upTo0(&fd.cFileName)).h()); }
            if FindNextFileW(f, &mut fd).is_err() { break; }
        }
        let _ = FindClose(f);
    }
}

// ---- the helper process: turns any picture into ours ---------------------------------------
const kFine: i32 = 0;
const kBroken: i32 = 10;
const kUnknown: i32 = 11;
const kNoRoom: i32 = 12;
const kLargeFilm: i32 = 13;
#[derive(Clone, Copy, Default)] struct Fitted { w: i32, h: i32 }
static g_forIcon: AtomicBool = AtomicBool::new(false); // the helper was asked for an icon: small, and the first frame is enough
fn mostFrames() -> i32 { if g_forIcon.load(Ordering::Relaxed) { 1 } else { kMostFrames } }
fn fitted(w: f64, h: f64, frames: i32, most: i64) -> Fitted { // within the limits, never larger than it was
    let mut f = min(1.0, (if g_forIcon.load(Ordering::Relaxed) { kMostIcon } else { kMostSide }) as f64 / max(w, h));
    f = min(f, (most as f64 * 0.98 / (w * h * max(1, frames) as f64)).sqrt());
    Fitted { w: max(1, (w * f) as i32), h: max(1, (h * f) as i32) }
}
/// Room for a PropertyItem of n bytes, aligned for it
fn itemRoom(n: u32) -> Vec<u64> { vec![0u64; (n as usize).max(size_of::<PropertyItem>()).div_ceil(8)] }
fn readWithGdi(in_: &IStream, out: HANDLE) -> i32 {
    let raw = Bitmap::fromStream(in_);
    let (mut w, mut h) = (raw.GetWidth(), raw.GetHeight());
    if raw.GetLastStatus() != Ok_ || w <= 0 || h <= 0 { return kUnknown; }
    if w as i64 * h as i64 > 120000000 { return kNoRoom; }
    // How it was held while the photo was taken
    let n = raw.GetPropertyItemSize(PropertyTagOrientation);
    if n != 0 {
        let mut b = itemRoom(n);
        let p = b.as_mut_ptr() as *mut PropertyItem;
        // RotateNoneFlipNone, RotateNoneFlipNone, RotateNoneFlipX, Rotate180FlipNone, Rotate180FlipX, Rotate90FlipX, Rotate90FlipNone, Rotate270FlipX, Rotate270FlipNone
        const turn: [i32; 9] = [0, 0, 4, 2, 6, 5, 1, 7, 3];
        if raw.GetPropertyItem(PropertyTagOrientation, n, p) == Ok_ && unsafe { (*p).length } >= 2 {
            let held = unsafe { ((*p).value as *const u16).read_unaligned() };
            if held <= 8 && held > 1 {
                raw.RotateFlip(turn[held as usize]);
                w = raw.GetWidth();
                h = raw.GetHeight();
            }
        }
    }
    let time = FrameDimensionTime;
    let n = max(1, raw.GetFrameCount(&time) as i32);
    let mut delay = vec![100i32; n as usize];
    let size = if n > 1 { raw.GetPropertyItemSize(PropertyTagFrameDelay) } else { 0 };
    if size != 0 {
        let mut b = itemRoom(size);
        let p = b.as_mut_ptr() as *mut PropertyItem;
        if raw.GetPropertyItem(PropertyTagFrameDelay, size, p) == Ok_ {
            let (length, value) = unsafe { ((*p).length as i32, (*p).value as *const u32) };
            let mut i = 0i32;
            while i < n && (i + 1).wrapping_mul(4) <= length { let d = min(6000u32, unsafe { value.add(i as usize).read_unaligned() }) as i32 * 10; delay[i as usize] = if d <= 10 { 100 } else { d }; i += 1; } // too short means 100 ms everywhere
        }
    }
    // Frames that come faster than we show them are left out, and their time goes to the one before.
    #[derive(Clone, Copy)] struct Shown { frame: i32, delay: i32 }
    let mut show: Vec<Shown> = Vec::new();
    let most = min(n, 20000);
    let mut owed = 0f64;
    for i in 0..most {
        let d = delay[i as usize];
        if let Some(last) = show.last_mut() { if owed + 1.0 < kShortest as f64 { owed += d as f64; last.delay += d; continue; } }
        if show.len() as i32 == mostFrames() { break; }
        show.push(Shown { frame: i, delay: d });
        owed = d as f64;
    }
    let mut z = fitted(w as f64, h as f64, show.len() as i32, kMostPixels);
    if show.len() > 1 && z.h < 40 && h >= 40 { // very long: rather its beginning than a blur
        let keep = max(2.0, kMostPixels as f64 * 0.98 / (w as f64 * 40.0 / h as f64 * 40.0));
        if show.len() as f64 > keep { show.truncate(keep as usize); }
        z = fitted(w as f64, h as f64, show.len() as i32, kMostPixels);
    }
    let mut to = Writer::new(out, z.w, z.h, show.len() as i32, false);
    let mut px = vec![0u32; z.w as usize * z.h as usize];
    let edge = ImageAttributes::new();
    edge.SetWrapMode(WrapModeTileFlipXY);
    for s in &show {
        if n > 1 && raw.SelectActiveFrame(&time, s.frame as u32) != Ok_ { break; }
        px.fill(0);
        {
            let b = Bitmap::over(z.w, z.h, z.w * 4, PixelFormat32bppPARGB, px.as_mut_ptr());
            let g = Graphics::fromImage(&b);
            g.SetInterpolationMode(if z.w == w { InterpolationModeNearestNeighbor } else { InterpolationModeHighQualityBicubic });
            g.SetPixelOffsetMode(PixelOffsetModeHalf);
            if g.DrawImagePart(&raw, RectF::new(0, 0, z.w, z.h), 0, 0, w, h, Some(&edge)) != Ok_ { break; }
        }
        to.add(&px, s.delay);
        if !to.ok { return kNoRoom; }
    }
    if to.finish() { kFine } else { kBroken }
}
// What GDI+ does not know, Windows' newer decoders may: WebP, AVIF, HEIC
fn readWithWic(in_: &IStream, out: HANDLE) -> i32 {
    unsafe {
        let Ok(make) = CoCreateInstance::<_, IWICImagingFactory>(&CLSID_WICImagingFactory2, None, CLSCTX_INPROC_SERVER) else { return kUnknown }; // wincodec.h: from Windows 8 on the plain name means the second factory
        let Ok(file) = make.CreateDecoderFromStream(in_, null(), WICDecodeMetadataCacheOnDemand) else { return kUnknown };
        let Ok(mut n) = file.GetFrameCount() else { return kUnknown };
        if n == 0 { return kUnknown; }
        n = min(n, mostFrames() as u32);
        let mut to: Option<Writer> = None;
        let mut z = Fitted::default();
        let mut i = 0u32;
        while i < n {
            let (mut fw, mut fh) = (0u32, 0u32);
            let Ok(frame) = file.GetFrame(i) else { break };
            if frame.GetSize(&mut fw, &mut fh).is_err() || fw == 0 || fh == 0 { break; }
            if i == 0 {
                let (w, h) = (fw, fh);
                if w as u64 * h as u64 > 120000000 { return kNoRoom; }
                let mut k = 1;
                while k < n { // frames that are only a part of the picture would need putting together: then the first one is all
                    let (mut a, mut b) = (0u32, 0u32);
                    let same = match file.GetFrame(k) { Ok(other) => other.GetSize(&mut a, &mut b).is_ok() && a == w && b == h, Err(_) => false };
                    if !same { n = 1; }
                    k += 1;
                }
                z = fitted(w as f64, h as f64, n as i32, kMostPixels);
                to = Some(Writer::new(out, z.w, z.h, n as i32, false));
            }
            let mut delay = 100i32;
            if n > 1 {
                if let Ok(about) = frame.GetMetadataQueryReader() {
                    let mut v = PROPVARIANT::default();
                    if about.GetMetadataByName(wide_!("/ANMF/FrameDuration"), &mut v).is_ok() {
                        let is = &v.Anonymous.Anonymous;
                        delay = if is.vt == VT_UI4 { min(60000u32, is.Anonymous.ulVal) as i32 } else if is.vt == VT_UI2 { is.Anonymous.uiVal as i32 } else { 100 };
                    }
                    let _ = PropVariantClear(&mut v);
                }
            }
            let mut px = vec![0u32; z.w as usize * z.h as usize];
            let Ok(plain) = make.CreateFormatConverter() else { break };
            if plain.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).is_err() { break; }
            let Ok(small_) = make.CreateBitmapScaler() else { break };
            if small_.Initialize(&plain, z.w as u32, z.h as u32, WICBitmapInterpolationModeFant).is_err() { break; }
            if small_.CopyPixels(null(), z.w as u32 * 4, std::slice::from_raw_parts_mut(px.as_mut_ptr() as *mut u8, px.len() * 4)).is_err() { break; }
            let Some(to) = to.as_mut() else { break };
            to.add(&px, if delay < 15 { 100 } else { delay });
            if !to.ok { return kNoRoom; }
            i += 1;
        }
        if to.is_some_and(|mut t| t.finish()) { kFine } else { kUnknown }
    }
}

// The size of a film's pictures, and how they lie in memory
#[derive(Clone, Copy)] struct Shape { w: i32, h: i32, stride: i32, left: i32, top: i32, cw: i32, ch: i32 } // cw, ch: the part that is picture; decoders fill up to whole blocks
unsafe fn shapeOf(video: &IMFSourceReader, first: u32, form: usize) -> Option<Shape> {
    let t = video.GetCurrentMediaType(first).ok()?;
    let size = t.GetUINT64(&MF_MT_FRAME_SIZE).ok()?;
    let w = (size >> 32) as u32 as i32;
    let h = (size & 0xFFFFFFFF) as u32 as i32;
    let s = t.GetUINT32(&MF_MT_DEFAULT_STRIDE).unwrap_or(0);
    let stride = if s != 0 { s as i32 } else if form != 0 { w } else { w.wrapping_mul(4) };
    let (mut left, mut top, mut cw, mut ch) = (0, 0, w, h);
    #[repr(C)] #[derive(Clone, Copy, Default)] struct Area { xPart: u16, x: i16, yPart: u16, y: i16, w: i32, h: i32 }
    let mut a = Area::default();
    let mut got = 0u32;
    if t.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, std::slice::from_raw_parts_mut(&mut a as *mut Area as *mut u8, size_of::<Area>()), Some(&mut got)).is_ok() && got as usize == size_of::<Area>()
        && a.x >= 0 && a.y >= 0 && a.w > 15 && a.h > 15 && a.w <= w.wrapping_sub(a.x as i32) && a.h <= h.wrapping_sub(a.y as i32) {
        left = a.x as i32 & !1;
        top = a.y as i32 & !1;
        cw = a.w - if a.w < w { 2 } else { 0 }; // the last pixels already have some of the filling in their colour
        ch = a.h - if a.h < h { 2 } else { 0 };
    }
    let good = w > 0 && h > 0 && w <= 8192 && h <= 8192 && (if form != 0 { stride >= w } else { stride.wrapping_abs() >= w * 4 }) && stride.wrapping_abs() <= 65536;
    good.then_some(Shape { w, h, stride, left, top, cw, ch })
}
// Videos, read by Windows itself. Only the pictures: the sound is left out.
fn readVideo(in_: &IStream, out: HANDLE) -> i32 {
    type Start = unsafe extern "system" fn(u32, u32) -> HRESULT;
    type Attributes = unsafe extern "system" fn(*mut Option<IMFAttributes>, u32) -> HRESULT;
    type MediaType = unsafe extern "system" fn(*mut Option<IMFMediaType>) -> HRESULT;
    type BytesOf = unsafe extern "system" fn(*mut c_void, *mut Option<IMFByteStream>) -> HRESULT;
    type ReaderOf = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut Option<IMFSourceReader>) -> HRESULT;
    unsafe {
        let plat = LoadLibraryExW(wide_!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32);
        let read = LoadLibraryExW(wide_!("mfreadwrite.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32); // some editions of Windows have neither
        let (Ok(plat), Ok(read)) = (plat, read) else { return kUnknown };
        let start: Option<Start> = transmute(GetProcAddress(plat, s!("MFStartup")));
        let attributes: Option<Attributes> = transmute(GetProcAddress(plat, s!("MFCreateAttributes")));
        let mediaType: Option<MediaType> = transmute(GetProcAddress(plat, s!("MFCreateMediaType")));
        let bytesOf: Option<BytesOf> = transmute(GetProcAddress(plat, s!("MFCreateMFByteStreamOnStream")));
        let readerOf: Option<ReaderOf> = transmute(GetProcAddress(read, s!("MFCreateSourceReaderFromByteStream")));
        let (Some(start), Some(attributes), Some(mediaType), Some(bytesOf), Some(readerOf)) = (start, attributes, mediaType, bytesOf, readerOf) else { return kUnknown };
        if start(MF_VERSION, MFSTARTUP_LITE).is_err() { return kUnknown; }
        let mut bytes: Option<IMFByteStream> = None;
        let mut how: Option<IMFAttributes> = None;
        let mut video: Option<IMFSourceReader> = None;
        let mut want: Option<IMFMediaType> = None;
        let first = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        if bytesOf(in_.as_raw(), &mut bytes).is_err() || attributes(&mut how, 1).is_err() { return kUnknown; }
        let (Some(bytes), Some(how)) = (&bytes, &how) else { return kUnknown };
        if how.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1).is_err() || readerOf(bytes.as_raw(), how.as_raw(), &mut video).is_err() { return kUnknown; }
        let Some(video) = &video else { return kUnknown };
        let _ = video.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false);
        if video.SetStreamSelection(first, true).is_err() || mediaType(&mut want).is_err() { return kUnknown; }
        let Some(want) = &want else { return kUnknown };
        if want.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).is_err() { return kUnknown; }
        // Windows can turn every video into plain pixels. Where it does not, the forms that decoders give are turned here.
        // Those of large videos are asked for first: decoders keep many pictures, and plain pixels take nearly three times the memory.
        let forms: [GUID; 4] = [MFVideoFormat_RGB32, MFVideoFormat_NV12, MFVideoFormat_I420, MFVideoFormat_IYUV];
        let mut form: Option<usize> = None;
        {
            let large = video.GetNativeMediaType(first, 0).and_then(|own| own.GetUINT64(&MF_MT_FRAME_SIZE)).is_ok_and(|size| (size >> 32) * (size & 0xFFFFFFFF) > 2500000);
            for i in [if large { 1 } else { 0 }, if large { 0 } else { 1 }, 2, 3] {
                if want.SetGUID(&MF_MT_SUBTYPE, &forms[i]).is_ok() && video.SetCurrentMediaType(first, None, want).is_ok() { form = Some(i); break; }
            }
        }
        let Some(form) = form else { return kUnknown };
        let Some(mut a) = shapeOf(video, first, form) else { return kNoRoom };
        if a.w as i64 * a.h as i64 > kMostFrame { return kLargeFilm; }
        let mut length = kFilmLength as i64; // ms
        if let Ok(mut v) = video.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION) {
            let is = &v.Anonymous.Anonymous;
            if is.vt == VT_UI8 { length = max(1, min(kFilmLength as i64, (is.Anonymous.uhVal / 10000) as i64)); }
            let _ = PropVariantClear(&mut v);
        }
        let n = min(kMostFrames as i64, length / kFilmEach as i64 + 2) as i32;
        let z = fitted(a.cw as f64, a.ch as f64, n, kMostFilm);
        let mut to = Writer::new(out, z.w, z.h, n, true);
        let mut px = vec![0u32; z.w as usize * z.h as usize];
        let mut full: Vec<u32> = Vec::new();
        let mut spare: Vec<u8> = Vec::new();
        let began = GetTickCount64();
        let (mut shown, mut origin) = (-1i64, -1i64);
        while to.ok && to.count() < n && GetTickCount64() - began < (kHelperTime * 3 / 4) as u64 {
            let mut flags = 0u32;
            let mut when = 0i64;
            let mut sample: Option<IMFSample> = None;
            if video.ReadSample(first, 0, None, Some(&mut flags), Some(&mut when), Some(&mut sample)).is_err() || flags & (MF_SOURCE_READERF_ERROR.0 | MF_SOURCE_READERF_ENDOFSTREAM.0) as u32 != 0 { break; }
            if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 { match shapeOf(video, first, form) { Some(b) => a = b, None => break } }
            let Some(sample) = sample else { continue };
            when /= 10000;
            if origin < 0 { origin = when; }
            when -= origin;
            if when >= length { break; }
            if shown >= 0 && when < shown + kFilmEach as i64 - 5 { continue; }
            let mut p: *mut u8 = null_mut();
            let mut size = 0u32;
            let Ok(data) = sample.ConvertToContiguousBuffer() else { break };
            if data.Lock(&mut p, None, Some(&mut size)).is_err() { break; }
            let Shape { w, h, stride, left, top, cw, ch } = a;
            let halfStride = if form > 1 { (stride + 1) / 2 } else { stride };
            let halfRows = (h + 1) / 2;
            let need = if form != 0 { stride as u64 * h as u64 + halfStride as u64 * halfRows as u64 * if form > 1 { 2 } else { 1 } } else { stride.wrapping_abs() as u64 * (h - 1) as u64 + (w * 4) as u64 };
            let whole = size as u64 >= need;
            let by = if form != 0 && cw / 2 >= z.w && ch / 2 >= z.h { 2 } else { 1 }; // half the size is enough for a much smaller result
            let (fw, fh) = (cw / by, ch / by);
            if whole && form != 0 {
                full.resize(fw as usize * fh as usize, 0);
                let U = stride as usize * h as usize;
                let V = if form > 1 { U + halfStride as usize * halfRows as usize } else { U + 1 };
                let step = if form > 1 { 1usize } else { 2 };
                for y in 0..fh {
                    let Y = top + y * by;
                    let one = p.add(Y as usize * stride as usize + left as usize) as *const u8;
                    let two = if by > 1 { one.add(stride as usize) } else { one };
                    let along = (Y / 2) as usize * halfStride as usize + (left / 2) as usize * step;
                    let u_ = p.add(U + along) as *const u8;
                    let mut v_ = p.wrapping_add(V + along) as *const u8;
                    // An odd width without room for its last colour: C++ reads one byte past the end here
                    let columns = ((fw - 1) * by / 2) as usize * step + 1;
                    if V + along + columns > size as usize {
                        spare.clear();
                        spare.resize(columns, 128);
                        let there = (size as usize).saturating_sub(V + along);
                        std::ptr::copy_nonoverlapping(v_, spare.as_mut_ptr(), there);
                        v_ = spare.as_ptr();
                    }
                    let to_ = full.as_mut_ptr().add(y as usize * fw as usize);
                    for x in 0..fw as usize {
                        let X = x * by as usize;
                        let light = if by > 1 { (*one.add(X) as i32 + *one.add(X + 1) as i32 + *two.add(X) as i32 + *two.add(X + 1) as i32 + 2) >> 2 } else { *one.add(X) as i32 };
                        let l = 298 * (light - 16) + 128;
                        let (u, v) = (*u_.add(X / 2 * step) as i32 - 128, *v_.add(X / 2 * step) as i32 - 128);
                        *to_.add(x) = 0xFF000000 | (byteOf((l + 459 * v) >> 8) as u32) << 16 | (byteOf((l - 55 * u - 136 * v) >> 8) as u32) << 8 | byteOf((l + 541 * u) >> 8) as u32;
                    }
                }
            }
            if whole {
                let corner = if form != 0 { full.as_mut_ptr() } else { (if stride < 0 { p.add(-(stride as isize) as usize * (h - 1) as usize) } else { p }).offset(top as isize * stride as isize + (left * 4) as isize) as *mut u32 };
                let from = Bitmap::over(fw, fh, if form != 0 { fw * 4 } else { stride }, PixelFormat32bppRGB, corner);
                let small_ = Bitmap::over(z.w, z.h, z.w * 4, PixelFormat32bppPARGB, px.as_mut_ptr());
                let g = Graphics::fromImage(&small_);
                g.SetInterpolationMode(InterpolationModeHighQualityBilinear);
                g.SetPixelOffsetMode(PixelOffsetModeHalf);
                let edge = ImageAttributes::new();
                edge.SetWrapMode(WrapModeTileFlipXY);
                g.DrawImagePart(&from, RectF::new(0, 0, z.w, z.h), 0, 0, fw, fh, Some(&edge));
            }
            let _ = data.Unlock();
            if !whole { break; }
            for c in px.iter_mut() { *c |= 0xFF000000; }
            if shown >= 0 { to.last((when - shown) as i32); }
            to.add(&px, kFilmEach);
            shown = when;
        }
        if !to.ok { kNoRoom } else if to.finish() { kFine } else { kUnknown }
    }
}
#[repr(C)] struct GdiplusInput { version: u32, callback: *mut c_void, noThread: i32, noCodecs: i32 }
#[link(name = "gdiplus")]
extern "system" { fn GdiplusStartup(token: *mut usize, input: *const GdiplusInput, out: *mut c_void) -> i32; } // gdip::startup does not say whether it worked

// ---- icons in programs and .ico files ------------------------------------------------------
// The first icon of the file, in its largest size, as PrivateExtractIcons finds it. That one takes only the name of a
// file, which the helper cannot open, so the few tables on the way to the icon are read here. Everything they say is checked.
struct Outside { f: HANDLE, size: u64 }
impl Outside {
    fn read(&self, at: u64, n: usize) -> Option<Vec<u8>> {
        if n == 0 || n > 32 << 20 || at.checked_add(n as u64)? > self.size { return None; }
        let mut v = vec![0u8; n];
        unsafe { readAt(self.f, u32::try_from(at).ok()?, v.as_mut_ptr(), n) }.then_some(v)
    }
}
fn u16At(b: &[u8], at: usize) -> Option<usize> { Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?) as usize) }
fn u32At(b: &[u8], at: usize) -> Option<usize> { Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize) }
#[derive(Clone, Copy)] struct OneIcon { side: usize, bits: usize, bytes: usize, at: usize } // at: its place in the file, or its number in a program
/// The list of sizes: each line is 16 bytes in a file and 14 in a program, where a number takes the place of the address. The best comes first
fn iconSizes(b: &[u8], line: usize) -> Option<Vec<OneIcon>> {
    if u16At(b, 0)? != 0 || u16At(b, 2)? != 1 { return None; }
    let mut v = Vec::new();
    for i in 0..u16At(b, 4)? {
        let o = 6 + i * line;
        let Some(&side) = b.get(o) else { break };
        let (Some(bits), Some(bytes), Some(at)) = (u16At(b, o + 6), u32At(b, o + 8), if line == 16 { u32At(b, o + 12) } else { u16At(b, o + 12) }) else { break };
        v.push(OneIcon { side: if side == 0 { 256 } else { side as usize }, bits, bytes, at });
    }
    v.sort_by(|a, b| (b.side, b.bits).cmp(&(a.side, a.bits)));
    Some(v)
}
/// Where the resources of a program are
struct Resources<'a> { f: &'a Outside, sections: Vec<[usize; 3]>, top: usize } // address, length and place in the file of each
impl Resources<'_> {
    fn of(f: &Outside) -> Option<Resources<'_>> {
        let start = u32At(&f.read(0, 64)?, 60)? as u64;
        let head = f.read(start, 24)?;
        if &head[..4] != b"PE\0\0" { return None; }
        let (count, size) = (u16At(&head, 6)?, u16At(&head, 20)?);
        let more = f.read(start + 24, size)?;
        let top = u32At(&more, if u16At(&more, 0)? == 0x20B { 128 } else { 112 })?;
        let table = f.read(start + 24 + size as u64, count.checked_mul(40)?)?;
        let sections = table.chunks_exact(40).map(|s| Some([u32At(s, 12)?, u32At(s, 16)?, u32At(s, 20)?])).collect::<Option<Vec<_>>>()?;
        (top != 0).then_some(Resources { f, sections, top })
    }
    fn at(&self, address: usize, n: usize) -> Option<Vec<u8>> {
        let s = self.sections.iter().find(|s| address >= s[0] && address - s[0] < s[1])?;
        if n > s[1] - (address - s[0]) { return None; }
        self.f.read((s[2] + address - s[0]) as u64, n)
    }
    /// The entry with that number in a folder, or its first one: where it leads, counted from the top
    fn entry(&self, folder: usize, number: Option<usize>) -> Option<usize> {
        let head = self.at(self.top + folder, 16)?;
        let n = u16At(&head, 12)? + u16At(&head, 14)?;
        let all = self.at(self.top + folder + 16, n * 8)?;
        (0..n).find(|i| number.is_none() || u32At(&all, i * 8) == number).and_then(|i| u32At(&all, i * 8 + 4))
    }
    fn data(&self, kind: usize, number: Option<usize>) -> Option<Vec<u8>> {
        const FOLDER: usize = 0x80000000;
        let mut at = self.entry(0, Some(kind))?;
        for number in [number, None] { // then its language, of which the first will do
            if at & FOLDER == 0 { return None; }
            at = self.entry(at & !FOLDER, number)?;
        }
        if at & FOLDER != 0 { return None; }
        let where_ = self.at(self.top + at, 16)?;
        self.at(u32At(&where_, 0)?, u32At(&where_, 4)?)
    }
}
fn keepIcon(data: &[u8], out: HANDLE) -> bool {
    unsafe {
        let Ok(ic) = CreateIconFromResourceEx(data, true, 0x00030000, 0, 0, LR_DEFAULTCOLOR) else { return false };
        let px = iconPixels(ic);
        let _ = DestroyIcon(ic);
        let Some((w, h, px)) = px else { return false };
        let mut to = Writer::new(out, w, h, 1, false);
        to.add(&px, 100);
        to.finish()
    }
}
/// None: neither a program nor an icon file, or an icon that others may be able to read
fn readIcon(f: &Outside, out: HANDLE) -> Option<i32> {
    let head = f.read(0, 6)?;
    if &head[..2] == b"MZ" {
        let r = Resources::of(f)?;
        let sizes = r.data(14, None).and_then(|b| iconSizes(&b, 14)).unwrap_or_default();
        let done = sizes.iter().any(|i| r.data(3, Some(i.at)).is_some_and(|data| keepIcon(&data, out)));
        return Some(if done { kFine } else { kUnknown });
    }
    let sizes = f.read(0, 6 + 16 * u16At(&head, 4)?).and_then(|b| iconSizes(&b, 16))?;
    sizes.iter().any(|i| f.read(i.at as u64, i.bytes).is_some_and(|data| keepIcon(&data, out))).then_some(kFine)
}
/// what the helper process does
pub fn runPictureHelper(in_: HANDLE, out: HANDLE, icon: bool) -> i32 {
    unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
        let mut size = 0i64;
        if GetFileSizeEx(in_, &mut size).is_err() || size <= 0 { return kNoRoom; }
        g_forIcon.store(icon, Ordering::Relaxed);
        if icon { if let Some(done) = readIcon(&Outside { f: in_, size: size as u64 }, out) { return done; } } // of a large program only a little is read
        if size > kMostFile { return kNoRoom; }
        let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, size as usize) else { return kNoRoom };
        let p = GlobalLock(mem) as *mut u8;
        let read = !p.is_null() && readAt(in_, 0, p, size as usize);
        let _ = GlobalUnlock(mem);
        if !read { return kBroken; }
        let Ok(s) = CreateStreamOnHGlobal(mem, true) else { return kBroken };
        let mut token = 0usize;
        if GdiplusStartup(&mut token, &GdiplusInput { version: 1, callback: null_mut(), noThread: 0, noCodecs: 0 }, null_mut()) != Ok_ { return kBroken; }
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut result = kUnknown;
        let mut film = false; // videos start with one of these; anything else never gets as far as the video reader
        let b = GlobalLock(mem) as *const u8;
        if !b.is_null() {
            if size > 64 {
                let b = std::slice::from_raw_parts(b, 12);
                film = &b[4..8] == b"ftyp" || &b[4..8] == b"moov" || &b[..4] == b"\x1A\x45\xDF\xA3" || &b[..4] == b"\x30\x26\xB2\x75" || (&b[..4] == b"RIFF" && &b[8..12] == b"AVI ");
            }
            let _ = GlobalUnlock(mem);
        }
        let ways: [(fn(&IStream, HANDLE) -> i32, bool); 3] = [(readWithGdi, false), (readWithWic, false), (readVideo, true)];
        for (way, video) in ways {
            if video && (!film || icon) { break; }
            let _ = s.Seek(0, STREAM_SEEK_SET, None);
            result = way(&s, out);
            if result != kUnknown { break; }
        }
        std::mem::forget(s); // C++ never releases it either: the process ends now
        result
    }
}

// A copy of our own rights without the privileges and with the lowest trust, so that a picture that
// takes over the helper can change nothing on the PC. Null when that does not work.
unsafe fn lowToken() -> HANDLE {
    let none = HANDLE(null_mut());
    let (mut own, mut low) = (none, none);
    if OpenProcessToken(GetCurrentProcess(), TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT, &mut own).is_err() { return none; }
    if CreateRestrictedToken(own, DISABLE_MAX_PRIVILEGE, None, None, None, &mut low).is_err() { low = none; }
    let _ = CloseHandle(own);
    if low.0.is_null() { return none; }
    let label = SID_IDENTIFIER_AUTHORITY { Value: [0, 0, 0, 0, 0, 16] };
    let mut sid = PSID::default();
    let mut ok = false;
    if AllocateAndInitializeSid(&label, 1, 0x1000 /* low */, 0, 0, 0, 0, 0, 0, 0, &mut sid).is_ok() {
        let l = TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: sid, Attributes: SE_GROUP_INTEGRITY as u32 } };
        ok = SetTokenInformation(low, TokenIntegrityLevel, &l as *const _ as *const c_void, size_of::<TOKEN_MANDATORY_LABEL>() as u32 + GetLengthSid(sid)).is_ok();
        FreeSid(sid);
    }
    if !ok { let _ = CloseHandle(low); return none; }
    low
}
/// Brings in a file from outside. Takes a moment, so not from the thread of a window.
pub fn importPicture(path: &WString, problem: &mut WString) -> WString {
    let Some(mut side) = readOutside(path, false, problem) else { return WString::new() };
    let title = baseName(path);
    let dot = title.rfindc('.');
    let name = side.keep(&if dot != 0 && dot != NPOS { title.substrn(0, dot) } else { title });
    if !name.empty() { problem.clear(); }
    name
}
/// The same for the icon of an app, from a picture, an icon or a program. Returns the file with it, one of iconsDir()
pub fn importIcon(path: &WString) -> WString {
    let mut problem = WString::new();
    let mut side = readOutside(path, true, &mut problem);
    if side.is_none() && lower(path).starts(lower(windowsDir() + "\\")) { // Windows keeps the pictures of its own programs beside them
        let there = windowsDir() + "\\SystemResources\\" + baseName(path) + ".mun";
        if unsafe { GetFileAttributesW(&there.h()) } != INVALID_FILE_ATTRIBUTES { side = readOutside(&there, true, &mut problem); }
    }
    let mut file = WString::new();
    unsafe { let _ = CreateDirectoryW(&iconsDir().h(), None); }
    if side.is_some_and(|mut s| s.keepAs(|hash| { file = iconsDir() + ws!("{:016x}", hash) + kExt; file.clone() })) { file } else { WString::new() }
}
fn readOutside(path: &WString, icon: bool, problem: &mut WString) -> Option<Side> {
    unsafe {
        *problem = w("That picture could not be read.");
        let pass = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: null_mut(), bInheritHandle: TRUE };
        if !roomLeft() { *problem = w("There is too little room left on the disk."); return None; }
        let in_ = openFile(path, GENERIC_READ.0, FILE_SHARE_READ, Some(&pass), OPEN_EXISTING, kNoFlags);
        if in_ == INVALID_HANDLE_VALUE { return None; }
        let side = Side::new();
        let mut size = 0i64;
        if side.f == INVALID_HANDLE_VALUE || GetFileSizeEx(in_, &mut size).is_err() || (size > kMostFile && !icon) {
            if side.f != INVALID_HANDLE_VALUE { *problem = w("That file is too large. 200 MB is the most."); }
            let _ = CloseHandle(in_);
            return None;
        }
        let job = CreateJobObjectW(None, PCWSTR::null()).ok();
        let mut limit = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limit.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_PROCESS_MEMORY | JOB_OBJECT_LIMIT_ACTIVE_PROCESS | JOB_OBJECT_LIMIT_PRIORITY_CLASS;
        limit.BasicLimitInformation.ActiveProcessLimit = 1;
        limit.BasicLimitInformation.PriorityClass = BELOW_NORMAL_PRIORITY_CLASS.0;
        limit.ProcessMemoryLimit = kMostHelper;
        let limited = job.is_some_and(|job| SetInformationJobObject(job, JobObjectExtendedLimitInformation, &limit as *const _ as *const c_void, size_of_val(&limit) as u32).is_ok());
        let ui = JOBOBJECT_BASIC_UI_RESTRICTIONS { UIRestrictionsClass: JOB_OBJECT_UILIMIT_DESKTOP | JOB_OBJECT_UILIMIT_EXITWINDOWS | JOB_OBJECT_UILIMIT_GLOBALATOMS | JOB_OBJECT_UILIMIT_HANDLES |
            JOB_OBJECT_UILIMIT_READCLIPBOARD | JOB_OBJECT_UILIMIT_WRITECLIPBOARD | JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS | JOB_OBJECT_UILIMIT_DISPLAYSETTINGS };
        if let Some(job) = job { let _ = SetInformationJobObject(job, JobObjectBasicUIRestrictions, &ui as *const _ as *const c_void, size_of_val(&ui) as u32); }

        let exe = exePath();
        let mut line = (w("\"") + &exe + ws!("\" --{} {} {}", if icon { "icon" } else { "picture" }, in_.0 as usize, side.f.0 as usize)).z();
        let both = [in_, side.f];
        let mut si = STARTUPINFOEXW::default();
        si.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        let mut n = 0usize;
        let _ = InitializeProcThreadAttributeList(None, 1, None, &mut n);
        let mut list = vec![0u64; n.div_ceil(8)];
        si.lpAttributeList = LPPROC_THREAD_ATTRIBUTE_LIST(list.as_mut_ptr() as *mut c_void);
        let only = InitializeProcThreadAttributeList(Some(si.lpAttributeList), 1, None, &mut n).is_ok() // it gets these two files and nothing else
            && UpdateProcThreadAttribute(si.lpAttributeList, 0, PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize, Some(both.as_ptr() as *const c_void), size_of_val(&both), None, None).is_ok();
        let mut pi = PROCESS_INFORMATION::default();
        let flags = CREATE_SUSPENDED | CREATE_NO_WINDOW | EXTENDED_STARTUPINFO_PRESENT;
        let low = lowToken();
        // An empty token would mean our own rights, so it has to be there before Windows is asked
        let runs = limited && only && !low.0.is_null() && CreateProcessAsUserW(Some(low), &toStart(&exe).h(), Some(PWSTR(line.as_mut_ptr())), None, None, true, flags, None, PCWSTR::null(), &si.StartupInfo, &mut pi).is_ok();
        if !runs { let e = GetLastError().0; logf!("pictures: the helper with low trust does not start ({})", e); } // and then nothing is read at all
        let mut code = kBroken as u32;
        if runs {
            if job.is_some_and(|job| AssignProcessToJobObject(job, pi.hProcess).is_ok()) {
                ResumeThread(pi.hThread);
                if WaitForSingleObject(pi.hProcess, kHelperTime) != WAIT_OBJECT_0 { code = kNoRoom as u32; }
                else { let _ = GetExitCodeProcess(pi.hProcess, &mut code); }
            }
            let _ = TerminateProcess(pi.hProcess, 1);
            WaitForSingleObject(pi.hProcess, 5000);
            let _ = CloseHandle(pi.hThread);
            let _ = CloseHandle(pi.hProcess);
        }
        if only { DeleteProcThreadAttributeList(si.lpAttributeList); }
        if !low.0.is_null() { let _ = CloseHandle(low); }
        if let Some(job) = job { let _ = CloseHandle(job); }
        let _ = CloseHandle(in_);
        logf!("pictures: {} KB read, result {}", size / 1024, code);
        if code == kUnknown as u32 { *problem = w("This kind of file is not a picture RustyBar can read."); }
        if code == kNoRoom as u32 { *problem = w("That picture is too large."); }
        if code == kLargeFilm as u32 { *problem = w("That video is too large. 4K is the most: 4096 x 2160."); }
        (code == kFine as u32).then_some(side)
    }
}

// ---- scaling ---------------------------------------------------------------------------------
// For each pixel of the result: from which one on, and how much of each. The parts add up to 256.
struct Mix { from: i32, part: Vec<u16> }
fn mixes(from: f64, len: f64, n: i32, size: i32) -> Vec<Mix> {
    let mut v = Vec::with_capacity(n as usize);
    let each = len / n as f64;
    let wide = max(1.0, each); // smaller: the average; larger: between the two nearest
    let more = if each < 1.0 { 0.5 } else { 0.0 };
    let mut w: Vec<f64> = Vec::new();
    for i in 0..n {
        let c = from + (i as f64 + 0.5) * each;
        let a = max(0, min(size - 1, (c - wide / 2.0 - more + 1e-6).floor() as i32));
        let b = max(a, min(size - 1, ((c + wide / 2.0 + more - 1e-6).ceil() as i32).wrapping_sub(1)));
        w.clear();
        let mut sum = 0.0;
        for k in a..=b {
            let x = if each < 1.0 { max(0.0, 1.0 - (k as f64 + 0.5 - c).abs()) } else { max(0.0, min(k as f64 + 1.0, c + wide / 2.0) - max(k as f64, c - wide / 2.0)) };
            w.push(x);
            sum += x;
        }
        if sum <= 0.0 { sum = 1.0; w[0] = 1.0; }
        let mut part: Vec<u16> = Vec::with_capacity(w.len());
        let mut left = 256i32;
        let mut most = 0;
        for k in 0..w.len() {
            let p = (w[k] / sum * 256.0) as i32 as u16;
            part.push(p);
            left -= p as i32;
            if w[k] > w[most] { most = k; }
        }
        part[most] = (part[most] as i32 + left) as u16;
        v.push(Mix { from: a, part });
    }
    v
}
// A soft one, by the mean of what lies around, twice. around: the other end comes next, for repeated ones
fn blurred(px: &mut [u32], w: i32, h: i32, r: i32, around: bool) {
    static LINE: G<Vec<u32>> = G::new(Vec::new());
    unsafe {
        let zero = _mm_setzero_si128();
        for turn in 0..4 {
            let down = turn & 1 != 0;
            let (n, rows, step) = if down { (h, w, w) } else { (w, h, 1) };
            let R = min(r, (n - 1) / 2);
            if R < 1 { continue; }
            let mut line = LINE.get();
            line.resize(n as usize, 0);
            let line = line.as_mut_ptr();
            let part = _mm_set1_ps(1.0f32 / (2 * R + 1) as f32);
            let at = |i: i32| { let i = if i < 0 { if around { i + n } else { 0 } } else if i >= n { if around { i - n } else { n - 1 } } else { i }; _mm_unpacklo_epi16(_mm_unpacklo_epi8(_mm_cvtsi32_si128(*line.add(i as usize) as i32), zero), zero) };
            for k in 0..rows as usize {
                let p = px.as_mut_ptr().add(if down { k } else { k * w as usize });
                for i in 0..n as usize { *line.add(i) = *p.add(i * step as usize); }
                let mut sum = zero;
                for i in -R..=R { sum = _mm_add_epi32(sum, at(i)); }
                for i in 0..n {
                    let v = _mm_cvtps_epi32(_mm_mul_ps(_mm_cvtepi32_ps(sum), part));
                    *p.add(i as usize * step as usize) = _mm_cvtsi128_si32(_mm_packus_epi16(_mm_packs_epi32(v, v), zero)) as u32;
                    sum = _mm_add_epi32(sum, _mm_sub_epi32(at(i + R + 1), at(i - R)));
                }
            }
        }
    }
}
fn coloured(px: &mut [u32], dark: i32, tint: u32) {
    let keep = (256 * (100 - dark) / 100) as u32;
    let (tr, tg, tb) = (tint >> 16 & 255, tint >> 8 & 255, tint & 255);
    for p in px {
        let (a, mut r, mut g, mut b) = (*p >> 24, *p >> 16 & 255, *p >> 8 & 255, *p & 255);
        if tint != 0 {
            let light = (r * 77 + g * 150 + b * 29) >> 8;
            r = light * tr / 255; g = light * tg / 255; b = light * tb / 255;
        }
        *p = a << 24 | (r.wrapping_mul(keep) >> 8) << 16 | (g.wrapping_mul(keep) >> 8) << 8 | b.wrapping_mul(keep) >> 8;
    }
}
// The part of a frame at x, y that is sw by sh large becomes w by h.
fn scaled(p: &Picture, frame: i32, x: f64, y: f64, sw: f64, sh: f64, w: i32, h: i32, out: &mut Vec<u32>) -> bool {
    static SRC: G<Vec<u32>> = G::new(Vec::new());
    static MID: G<Vec<u32>> = G::new(Vec::new());
    static SUM: G<Vec<u16>> = G::new(Vec::new());
    let (mut src, mut mid, mut sum) = (SRC.get(), MID.get(), SUM.get());
    let (down, across) = (mixes(y, sh, h, p.h), mixes(x, sw, w, p.w));
    let last = &down[h as usize - 1];
    let (top, end) = (down[0].from, last.from + last.part.len() as i32);
    if !p.rows(frame, top, end, &mut src) { return false; }
    let wide = w as usize;
    unsafe {
        let zero = _mm_setzero_si128();
        mid.resize(wide * (end - top) as usize, 0);
        for r in 0..(end - top) as usize {
            let s = src.as_ptr().add(r * p.w as usize);
            let d = mid.as_mut_ptr().add(r * wide);
            for (i, m) in across.iter().enumerate() {
                let mut t = _mm_set1_epi16(128);
                let from = s.add(m.from as usize);
                for (k, &part) in m.part.iter().enumerate() {
                    if part != 0 { t = _mm_add_epi16(t, _mm_mullo_epi16(_mm_unpacklo_epi8(_mm_cvtsi32_si128(*from.add(k) as i32), zero), _mm_set1_epi16(part as i16))); }
                }
                *d.add(i) = _mm_cvtsi128_si32(_mm_packus_epi16(_mm_srli_epi16(t, 8), zero)) as u32;
            }
        }
        out.resize(wide * h as usize, 0);
        sum.resize(wide * 4 + 8, 0);
        for (j, m) in down.iter().enumerate() {
            sum.fill(128);
            let sums = sum.as_mut_ptr();
            for (k, &part) in m.part.iter().enumerate() {
                if part == 0 { continue; }
                let s = mid.as_ptr().add(((m.from - top) as usize + k) * wide);
                let by = _mm_set1_epi16(part as i16);
                let mut i = 0;
                while i + 2 <= wide {
                    let t = sums.add(i * 4) as *mut __m128i;
                    _mm_storeu_si128(t, _mm_add_epi16(_mm_loadu_si128(t), _mm_mullo_epi16(_mm_unpacklo_epi8(_mm_loadl_epi64(s.add(i) as *const __m128i), zero), by)));
                    i += 2;
                }
                if i < wide { for q in 0..4 { let t = sums.add(i * 4 + q); *t = (*t as u32 + (*s.add(i) >> (q * 8) & 255) * part as u32) as u16; } }
            }
            let d = out.as_mut_ptr().add(j * wide);
            let mut i = 0;
            while i + 2 <= wide {
                _mm_storel_epi64(d.add(i) as *mut __m128i, _mm_packus_epi16(_mm_srli_epi16(_mm_loadu_si128(sums.add(i * 4) as *const __m128i), 8), zero));
                i += 2;
            }
            if i < wide { *d.add(i) = (*sums.add(i * 4) >> 8) as u32 | ((*sums.add(i * 4 + 1) >> 8) as u32) << 8 | ((*sums.add(i * 4 + 2) >> 8) as u32) << 16 | ((*sums.add(i * 4 + 3) >> 8) as u32) << 24; }
        }
    }
    true
}
/// not larger than that, for icons
pub fn firstFrame(name: &WString, most: i32, frame: i32) -> BitmapPtr {
    let p = openPicture(name)?;
    let f = min(1.0, most as f64 / max(p.w, p.h) as f64);
    let (w, h) = (max(1, (p.w as f64 * f) as i32), max(1, (p.h as f64 * f) as i32));
    let mut px = Vec::new();
    if !scaled(&p, max(0, min(frame, p.frames() - 1)), 0.0, 0.0, p.w as f64, p.h as f64, w, h, &mut px) { return None; }
    let b = Arc::new(Bitmap::new(w, h, PixelFormat32bppPARGB));
    let mut d = BitmapData::default();
    let all = Rect::new(0, 0, w, h);
    if b.LockBits(&all, ImageLockModeWrite, PixelFormat32bppPARGB, &mut d) != Ok_ { return None; }
    for y in 0..h as usize { unsafe { std::ptr::copy_nonoverlapping(px[y * w as usize..][..w as usize].as_ptr() as *const u8, (d.Scan0 as *mut u8).offset(y as isize * d.Stride as isize), w as usize * 4); } }
    b.UnlockBits(&mut d);
    Some(b)
}
/// one of the files of importIcon, in the middle of a square
pub fn keptIcon(file: &WString, side: i32) -> Option<Vec<u32>> {
    let p = readPicture(file)?;
    let f = side as f64 / max(p.w, p.h) as f64;
    let (w, h) = (min(side, max(1, lround(p.w as f64 * f))), min(side, max(1, lround(p.h as f64 * f))));
    let mut px = Vec::new();
    if !scaled(&p, 0, 0.0, 0.0, p.w as f64, p.h as f64, w, h, &mut px) { return None; }
    let mut out = vec![0u32; (side * side) as usize];
    for y in 0..h as usize { let to = (y + ((side - h) / 2) as usize) * side as usize + ((side - w) / 2) as usize; out[to..to + w as usize].copy_from_slice(&px[y * w as usize..][..w as usize]); }
    Some(out)
}
/// how bright it is, 0 to 255; -1: gone, or mostly see-through
pub fn pictureLight(name: &WString) -> i32 {
    static KNOWN: G<BTreeMap<WString, i32>> = G::new(BTreeMap::new()); // a name always means the same picture
    if let Some(&l) = KNOWN.get().get(name) { return l; }
    let Some(p) = openPicture(name) else { return -1 };
    let mut px = Vec::new();
    let (w, h, n) = (min(64, p.w), min(64, p.h), min(8, p.frames())); // a video often starts dark
    let (mut light, mut solid) = (0i64, 0i64);
    for i in 0..n {
        if !scaled(&p, p.frames() * i / n, 0.0, 0.0, p.w as f64, p.h as f64, w, h, &mut px) { return -1; }
        for &v in &px { solid += (v >> 24) as i64; light += ((v >> 16 & 255) * 77 + (v >> 8 & 255) * 150 + (v & 255) * 29) as i64; }
    }
    let l = if solid < 153i64 * w as i64 * h as i64 * n as i64 { -1 } else { (light / 256 * 255 / solid) as i32 };
    KNOWN.get().insert(name.clone(), l);
    l
}
pub fn fadePixels(px: &mut [u32], percent: i32) {
    if percent >= 100 { return; }
    let k = max(0, percent) as u32 * 256 / 100;
    for p in px { let v = *p; if v != 0 { *p = ((v & 0xFF00FF).wrapping_mul(k) >> 8 & 0xFF00FF) | ((v >> 8 & 0xFF00FF).wrapping_mul(k) & 0xFF00FF00); } }
}

// ---- on a bar -----------------------------------------------------------------------------------
fn mixed(a: u32, b: u32, k: u32) -> u32 {
    ((((a & 0xFF00FF).wrapping_mul(256 - k)).wrapping_add((b & 0xFF00FF).wrapping_mul(k)) >> 8) & 0xFF00FF) | ((((a >> 8) & 0xFF00FF).wrapping_mul(256 - k)).wrapping_add(((b >> 8) & 0xFF00FF).wrapping_mul(k)) & 0xFF00FF00)
}
impl PictureLayer {
    /// Returns None when there is nothing to draw
    pub fn paint(&mut self, name: &WString, lay: &Lay, w: i32, h: i32, scale96: i32, side: bool, t: f64) -> Option<&[u32]> {
        let (length, real) = (if side { h } else { w }, lay.real);
        if real <= length || length <= 0 || real > 16384 || lay.fit == 1 || lay.fit == 2 { self.cut_ = Vec::new(); return if self.whole(name, lay, w, h, scale96, side, t) { Some(&self.out_) } else { None }; }
        // A preview shorter than the bar has the buttons of both ends, so it shows the picture there: its ends
        // (and its middle), each fading into the next.
        let was = self.shown_; // none of these slides
        let same = !self.key_.empty() && self.cut_.len() as i32 == w.wrapping_mul(h);
        let key = self.key_.clone();
        if !self.whole(name, lay, if side { w } else { real }, if side { real } else { h }, scale96, side, t) { return None; }
        if same && was == self.shown_ && key == self.key_ && self.cutMiddle_ == lay.middle && self.cutFrom_ == real { return Some(&self.cut_); }
        self.cutMiddle_ = lay.middle;
        self.cutFrom_ = real;
        self.cut_.resize(w as usize * h as usize, 0);
        #[derive(Clone, Copy, Default)] struct Part { end: i32, shift: i32 }
        let mut parts = [Part::default(); 3];
        let mut n;
        let soft = max(1, min(length / 8, mulDiv(96, scale96, 96)));
        if lay.middle { parts[0] = Part { end: length / 3, shift: 0 }; parts[1] = Part { end: length * 2 / 3, shift: (real - length) / 2 }; n = 2; }
        else { parts[0] = Part { end: length * 7 / 10, shift: 0 }; n = 1; }
        parts[n] = Part { end: length + soft, shift: real - length };
        n += 1;
        let l = length as usize;
        let (mut one, mut two, mut much) = (vec![0usize; l], vec![0usize; l], vec![0u32; l]); // from where, and how much of the second, of 256
        let mut k = 0;
        for i in 0..length {
            while i >= parts[k].end + soft / 2 { k += 1; }
            let into = if k + 1 < n { i - (parts[k].end - soft / 2) } else { 0 };
            one[i as usize] = (i + parts[k].shift) as usize;
            two[i as usize] = (i + parts[if into > 0 { k + 1 } else { k }].shift) as usize;
            much[i as usize] = if into > 0 { min(256, into * 256 / soft) as u32 } else { 0 };
        }
        let (p, w, real) = (&self.out_[..], w as usize, real as usize);
        for y in 0..h as usize {
            for x in 0..w {
                let i = if side { y } else { x };
                self.cut_[y * w + x] = if side { mixed(p[one[i] * w + x], p[two[i] * w + x], much[i]) } else { mixed(p[y * real + one[i]], p[y * real + two[i]], much[i]) };
            }
        }
        Some(&self.cut_)
    }
    /// it would be another frame now
    pub fn changes(&self, t: f64) -> bool { self.pic_.as_ref().is_some_and(|p| p.frameAt(t) != self.shown_ || self.offset(t) != self.off_) }
    /// how far a sliding one is now
    fn offset(&self, t: f64) -> i32 {
        if self.drift_ == 0.0 || self.every_ < 1 { return 0; }
        let at = (-t * self.drift_ as f64) % self.every_ as f64; // to the right, or down, when it is more than 0
        min(self.every_ - 1, (if at < 0.0 { at + self.every_ as f64 } else { at }) as i32)
    }
    /// false: nothing to draw; true: it is in out_
    fn whole(&mut self, name: &WString, lay: &Lay, w: i32, h: i32, scale96: i32, side: bool, t: f64) -> bool {
        let key = name + ws!("|{}|{}|{}{}{}|{}|{}", lay.fit, lay.at, scale96, if side { "|" } else { "-" }, lay.blur, lay.dark, lay.tint);
        if key != self.key_ || w != self.w_ || h != self.h_ || self.pic_.is_none() {
            self.key_ = key;
            self.w_ = w;
            self.h_ = h;
            self.shown_ = -1;
            self.frames_.clear();
            self.pic_ = openPicture(name);
            if let Some(p) = &self.pic_ { self.frames_.resize(p.frames() as usize, Vec::new()); }
            self.out_.clear();
        }
        let Some(pic) = self.pic_.clone() else { return false };
        if w <= 0 || h <= 0 { return false; }
        let n = pic.frameAt(t);
        self.drift_ = if lay.fit == 1 || lay.fit == 2 { lay.drift } else { 0.0 };
        if n == self.shown_ && self.offset(t) == self.off_ { return true; }

        // The size of one copy, and which part of the picture it shows
        let (pw, ph) = (pic.w as f64, pic.h as f64);
        let (mut sx, mut sy, mut sw, mut sh) = (0.0, 0.0, pw, ph);
        let (mut cw, mut ch) = (w, h);
        let repeat = lay.fit == 1 || lay.fit == 2;
        if lay.fit == 0 {
            let f = max(w as f64 / pw, h as f64 / ph);
            sw = w as f64 / f;
            sh = h as f64 / f;
            sx = (pw - sw) * lay.at as f64 / 100.0;
            sy = (ph - sh) * lay.at as f64 / 100.0;
        } else if lay.fit == 1 { cw = max(1, lround(pw * scale96 as f64 / 96.0)); ch = max(1, lround(ph * scale96 as f64 / 96.0)); }
        else if lay.fit == 2 || lay.fit == 3 {
            let f = if side { w as f64 / pw } else { h as f64 / ph };
            cw = if side { w } else { max(1, lround(pw * f)) };
            ch = if side { max(1, lround(ph * f)) } else { h };
        }
        if repeat || lay.fit == 3 { // no more of it than fits
            let slides = self.drift_ != 0.0 && max(cw, ch) <= 8192; // all of it comes by
            let at = if lay.fit == 3 { lay.at as f64 / 100.0 } else { 0.0 };
            if cw > w && (side || !slides) { let k = w as f64 / cw as f64; sx = (pw - pw * k) * at; sw = pw * k; cw = w; }
            if ch > h && (!side || !slides) { let k = h as f64 / ch as f64; sy = (ph - ph * k) * at; sh = ph * k; ch = h; }
        }
        static ONCE: G<Vec<u32>> = G::new(Vec::new());
        let mut once = ONCE.get();
        let keep = (pic.frames() > 1 || self.drift_ != 0.0) && cw as usize * ch as usize * 4 * pic.frames() as usize <= self.most;
        let now: &mut Vec<u32> = if keep { &mut self.frames_[n as usize] } else { &mut once };
        if !keep || now.is_empty() {
            if !scaled(&pic, n, sx, sy, sw, sh, cw, ch, now) { return false; }
            if lay.blur != 0 { blurred(now, cw, ch, max(1, mulDiv(lay.blur, scale96, 96)), repeat); }
            if lay.dark != 0 || lay.tint != 0 { coloured(now, lay.dark, lay.tint); }
        }
        self.shown_ = n;
        self.every_ = if side { ch } else { cw };
        self.off_ = self.offset(t);
        let now: &[u32] = if keep { &self.frames_[n as usize] } else { &once };
        let out = &mut self.out_;
        let off = self.off_;
        out.clear();
        if cw == w && ch == h && off == 0 { out.extend_from_slice(now); return true; }
        out.resize(w as usize * h as usize, 0);
        let (x0, y0) = if repeat { (0, 0) } else { (lround(((w - cw) * lay.at) as f64 / 100.0), lround(((h - ch) * lay.at) as f64 / 100.0)) };
        let mut copy = |to: usize, from: usize, n: usize| out[to..to + n].copy_from_slice(&now[from..from + n]);
        if off != 0 { // starts with a part of one
            for y in 0..h {
                let line = ((y + if side { off } else { 0 }) % ch) as usize * cw as usize;
                let (mut x, mut from) = (0, if side { 0 } else { off });
                while x < w { copy(y as usize * w as usize + x as usize, line + from as usize, min(cw - from, w - x) as usize); x += cw - from; from = 0; }
            }
            return true;
        }
        for y in y0..h {
            let mut q = y - y0;
            if q >= ch { if !repeat { break; } q %= ch; }
            let mut x = x0;
            while x < w {
                copy(y as usize * w as usize + x as usize, q as usize * cw as usize, min(cw, w - x) as usize);
                if !repeat { break; }
                x += cw;
            }
        }
        true
    }
}
