//! Port of src/jumplist.cpp
//! The recent files and tasks that apps publish for their taskbar button ("jump lists").
//! Recent files come from a documented Windows interface. Tasks and custom groups are read
//! from the files Windows keeps in Recent\CustomDestinations; the format is not documented,
//! so everything read there is checked and an unexpected file simply gives no tasks.
use crate::common::*;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_AppUserModel_IsDestListSeparator, PKEY_Title};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FindClose, FindFirstFileW, FindNextFileW, GetFileSize, ReadFile, FILE_ATTRIBUTE_DIRECTORY, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING, WIN32_FIND_DATAW,
};
use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistStream, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Environment::GetEnvironmentVariableW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Variant::{VT_BOOL, VT_LPWSTR};
use windows::Win32::UI::Shell::Common::IObjectArray;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    ApplicationDocumentLists, BHID_EnumItems, IApplicationDocumentLists, IEnumShellItems, IShellItem, IShellItem2, IShellLinkW, SHCreateItemFromParsingName, SHGetFolderPathW, SHLoadIndirectString,
    ShellLink, ADLT_FREQUENT, ADLT_RECENT, CSIDL_COMMON_PROGRAMS, CSIDL_PROGRAMS, CSIDL_RECENT, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
};

fn upper(s: impl Ws) -> WString {
    let mut s = s.ws();
    if !s.empty() { unsafe { CharUpperBuffW(&mut s); } }
    s
}

// Windows names the files after a CRC-64 of the app ID.
pub fn jumpListFileId(appId: &WString) -> WString {
    let mut crc = !0u64;
    for &c in upper(appId).iter() {
        for b in 0..2 {
            crc ^= if b != 0 { c >> 8 } else { c & 0xFF } as u64;
            for _ in 0..8 { crc = if crc & 1 != 0 { crc >> 1 ^ 0x92C64265D32139A4 } else { crc >> 1 }; }
        }
    }
    ws!("{:x}", crc)
}

fn prop(o: &IShellLinkW, k: &PROPERTYKEY) -> WString {
    unsafe {
        let Ok(ps) = o.cast::<IPropertyStore>() else { return WString::new() };
        if let Ok(v) = ps.GetValue(k) { // clears itself
            let i = &v.Anonymous.Anonymous;
            if i.vt == VT_LPWSTR && !i.Anonymous.pwszVal.0.is_null() { return WString::fromPtr(i.Anonymous.pwszVal.0); }
            else if i.vt == VT_BOOL && i.Anonymous.boolVal.0 != 0 { return w("1"); }
        }
    }
    WString::new()
}

fn readable(s: &WString) -> WString { // "@file.dll,-123" names a translated text
    if s.empty() || s[0] != b'@' as u16 { return s.clone(); }
    let mut b = [0u16; 512];
    if unsafe { SHLoadIndirectString(&s.h(), &mut b, None) }.is_ok() { WString::upTo0(&b) } else { WString::new() }
}

/// A text of the shell, whose memory is freed. None: it failed or gave nothing
unsafe fn given(r: windows::core::Result<PWSTR>) -> Option<WString> {
    let t = r.ok()?;
    if t.0.is_null() { return None; }
    let s = WString::fromPtr(t.0);
    CoTaskMemFree(Some(t.0 as *const c_void));
    Some(s)
}

fn fromLink(l: &IShellLinkW, out: &mut JumpItem) -> bool {
    if !prop(l, &PKEY_AppUserModel_IsDestListSeparator).empty() { out.kind = JumpKind::Separator; return true; }
    let mut b = [0u16; 2048];
    unsafe {
        // Through the table, because GetPath says S_FALSE when there is no path
        if (l.vtable().GetPath)(l.as_raw(), PWSTR(b.as_mut_ptr()), 2048, std::ptr::null_mut(), 0) != S_OK || b[0] == 0 { return false; } // store app actions have no program to run
        out.run.target = WString::upTo0(&b);
        b[0] = 0;
        if l.GetArguments(&mut b).is_ok() { out.run.args = WString::upTo0(&b); }
        b[0] = 0;
        if l.GetWorkingDirectory(&mut b).is_ok() { out.run.dir = WString::upTo0(&b); }
        out.title = readable(&prop(l, &PKEY_Title));
        b[0] = 0;
        if out.title.empty() && l.GetDescription(&mut b).is_ok() { out.title = readable(&WString::upTo0(&b)); }
    }
    if out.title.empty() { out.title = baseName(&out.run.target); }
    true
}

fn fromItem(si: &IShellItem, out: &mut JumpItem) -> bool {
    unsafe {
        let Some(s) = given(si.GetDisplayName(SIGDN_FILESYSPATH)) else { return false };
        out.run.target = s;
        out.document = true;
        out.title = baseName(&out.run.target);
        if let Some(s) = given(si.GetDisplayName(SIGDN_NORMALDISPLAY)) { out.title = s; }
    }
    true
}

fn addRecent(id: &WString, frequent: bool, out: &mut Vec<JumpItem>) {
    unsafe {
        let Ok(lists) = CoCreateInstance::<_, IApplicationDocumentLists>(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER) else { return };
        if lists.SetAppID(&id.h()).is_err() { return; }
        let Ok(arr) = lists.GetList::<IObjectArray>(if frequent { ADLT_FREQUENT } else { ADLT_RECENT }, 10) else { return };
        let n = arr.GetCount().unwrap_or(0);
        let mut v: Vec<JumpItem> = vec![];
        for i in 0..n {
            if v.len() >= 10 { break; }
            let mut j = JumpItem::default();
            if let Ok(si) = arr.GetAt::<IShellItem>(i) { if fromItem(&si, &mut j) { v.push(j); } }
            else if let Ok(sl) = arr.GetAt::<IShellLinkW>(i) { if fromLink(&sl, &mut j) { v.push(j); } }
        }
        if !v.is_empty() {
            out.push(JumpItem { kind: JumpKind::Header, title: tr(if frequent { "Frequent" } else { "Recent" }), ..Default::default() });
            out.append(&mut v);
        }
    }
}

// Returns false if the file is missing or not understood.
pub fn readCustomJumpList(file: &WString, id: &WString, out: &mut Vec<JumpItem>) -> bool {
    unsafe {
        let Ok(f) = CreateFileW(&file.h(), GENERIC_READ.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return false };
        let (size, mut got) = (GetFileSize(f, None), 0u32);
        let mem = if size >= 12 && size < 4 * 1024 * 1024 { GlobalAlloc(GMEM_MOVEABLE, size as usize).ok() } else { None };
        if let Some(mem) = mem {
            let p = GlobalLock(mem) as *mut u8;
            if !p.is_null() { let _ = ReadFile(f, Some(std::slice::from_raw_parts_mut(p, size as usize)), Some(&mut got), None); }
            let _ = GlobalUnlock(mem);
        }
        let _ = CloseHandle(f);
        let Some(mem) = mem else { return false };
        if got != size { let _ = GlobalFree(Some(mem)); return false; }
        let Ok(s) = CreateStreamOnHGlobal(mem, true) else { let _ = GlobalFree(Some(mem)); return false };
        let _ = s.SetSize(size as u64);
        let read = |p: *mut c_void, n: u32| { let mut r = 0u32; s.Read(p, n, Some(&mut r)).is_ok() && r == n };
        let read4 = |v: &mut u32| read(v as *mut u32 as *mut c_void, 4);
        let mut head = [0u32; 3]; // version, number of groups, reserved
        let mut ok = read(head.as_mut_ptr() as *mut c_void, 12) && head[0] == 2 && head[1] <= 64;
        for _ in 0..head[1] {
            if !ok { break; }
            let (mut type_, mut count, mut tail) = (0u32, 0u32, 0u32);
            ok = read4(&mut type_) && type_ <= 2;
            if !ok { break; }
            let mut items: Vec<JumpItem> = vec![];
            let mut h = JumpItem { kind: JumpKind::Header, ..Default::default() };
            if type_ == 1 { // "put the frequent (1) or recent (2) files here"
                let mut which = 0u32;
                ok = read4(&mut which) && read4(&mut tail) && tail == 0xBABFFBAB;
                if ok { addRecent(id, which == 1, out); }
                continue;
            }
            if type_ == 0 {
                let mut len = 0u16;
                ok = read(&mut len as *mut u16 as *mut c_void, 2) && len < 1024;
                let mut name = vec![0u16; if ok { len as usize } else { 0 }];
                if ok && len != 0 { ok = read(name.as_mut_ptr() as *mut c_void, len as u32 * 2); }
                h.title = readable(&WString::upTo0(&name));
            } else { h.title = tr("Tasks"); }
            ok = ok && read4(&mut count) && count <= 512;
            for _ in 0..count {
                if !ok { break; }
                let mut c = GUID::zeroed();
                ok = read(&mut c as *mut GUID as *mut c_void, 16) && c == ShellLink; // nothing but shortcuts is ever created
                if !ok { break; }
                let l = CoCreateInstance::<_, IShellLinkW>(&c, None, CLSCTX_INPROC_SERVER).ok();
                ok = l.is_some();
                if let Some(l) = &l {
                    ok = l.cast::<IPersistStream>().is_ok_and(|ps| ps.Load(&s).is_ok());
                    let mut j = JumpItem::default();
                    if ok && fromLink(l, &mut j) { items.push(j); }
                }
            }
            ok = ok && read4(&mut tail) && tail == 0xBABFFBAB;
            if type_ == 0 && items.len() > 10 { items.truncate(10); }
            if !items.is_empty() {
                out.push(h);
                out.append(&mut items);
            }
        }
        ok
    }
}

// ---- which app ID a program goes by ---------------------------------------
// Programs that never chose an ID get one from their path, with well-known folders as GUIDs.
fn idFromPath(path: &WString) -> WString {
    const dirs: [(&str, &str, &str); 5] = [
        ("ProgramW6432", "", "{6D809377-6AF0-444B-8957-A3773F02200E}"),
        ("ProgramFiles(x86)", "", "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}"),
        ("SystemRoot", "\\System32", "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}"),
        ("SystemRoot", "\\SysWOW64", "{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}"),
        ("SystemRoot", "", "{F38BF404-1D43-42F2-9305-67DE0B28FC23}"),
    ];
    for (var, sub, guid) in dirs {
        let mut b = [0u16; MAX_PATH as usize];
        if unsafe { GetEnvironmentVariableW(&w(var).h(), Some(&mut b)) } == 0 { continue; }
        let p = WString::upTo0(&b) + sub + "\\";
        if path.size() > p.size() && lower(path.substrn(0, p.size())) == lower(&p) { return w(guid) + path.substr(p.size() - 1); }
    }
    path.clone()
}

// The Start menu knows the ID that a running program does not reveal. Several entries can
// start one program (a web app in Firefox, say), so the plainest one wins.
struct KnownId { id: WString, score: i32 }
type KnownIds = BTreeMap<WString, KnownId>;
struct Ids { ids: KnownIds, at: u64 }
static g_ids: Mutex<Ids> = Mutex::new(Ids { ids: BTreeMap::new(), at: 0 });
fn idsLock() -> MutexGuard<'static, Ids> { g_ids.lock().unwrap_or_else(|e| e.into_inner()) }

fn offer(ids: &mut KnownIds, target: &WString, id: &WString, args: &WString, name: &WString) {
    if target.empty() || id.empty() { return; }
    let t = lower(target);
    let mut stem = baseName(&t);
    if stem.size() > 4 { let n = stem.size() - 4; stem.resize(n); }
    let name = lower(name);
    // An ID that is only the path again says nothing new.
    let score = 1 + (if args.empty() { 4 } else { 0 }) + (if name.find(&stem, 0) != NPOS { 2 } else { 0 }) - (if id[0] == b'{' as u16 { 8 } else { 0 });
    if ids.get(&t).map_or(true, |k| score > k.score) { ids.insert(t, KnownId { id: id.clone(), score }); }
}
fn scanShortcuts(dir: &WString, ids: &mut KnownIds, depth: i32) {
    let mut fd = WIN32_FIND_DATAW::default();
    unsafe {
        let Ok(f) = FindFirstFileW(&(dir + "\\*").h(), &mut fd) else { return };
        loop {
            let n = WString::upTo0(&fd.cFileName);
            if fd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
                if n != "." && n != ".." && depth < 4 { scanShortcuts(&(dir + "\\" + &n), ids, depth + 1); }
            } else if n.size() > 4 && lower(n.substr(n.size() - 4)) == ".lnk" {
                let a = resolveShortcut(&(dir + "\\" + &n));
                offer(ids, &a.target, &a.aumid, &a.args, &a.name);
            }
            if FindNextFileW(f, &mut fd).is_err() { break; }
        }
        let _ = FindClose(f);
    }
}
fn scanStartApps(ids: &mut KnownIds) { // the list behind Start > All apps
    const target: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_values(0xb9b4b3fc, 0x2b51, 0x4a42, [0xb5, 0xd8, 0x32, 0x41, 0x46, 0xaf, 0xcf, 0x25]), pid: 2 };
    const arguments: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_values(0x436f2667, 0x14e2, 0x4feb, [0xb3, 0x0a, 0x14, 0x6c, 0x53, 0xb5, 0xb6, 0x74]), pid: 100 };
    unsafe {
        let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(&w("shell:AppsFolder").h(), None) else { return };
        let Ok(all) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return };
        loop {
            let mut one: [Option<IShellItem>; 1] = [None];
            if all.Next(&mut one, None).is_err() { break; }
            let Some(si) = one[0].take() else { break }; // S_FALSE: that was the last one
            if let Ok(i2) = si.cast::<IShellItem2>() {
                let get = |k: &PROPERTYKEY| given(i2.GetString(k)).unwrap_or_default();
                let name = given(si.GetDisplayName(SIGDN_NORMALDISPLAY)).unwrap_or_default();
                offer(ids, &get(&target), &get(&PKEY_AppUserModel_ID), &get(&arguments), &name);
            }
        }
    }
}
fn collectIds() {
    let mut ids = KnownIds::new();
    scanStartApps(&mut ids);
    for folder in [CSIDL_PROGRAMS, CSIDL_COMMON_PROGRAMS] {
        let mut b = [0u16; MAX_PATH as usize];
        if unsafe { SHGetFolderPathW(None, folder as i32, None, 0, &mut b) }.is_ok() { scanShortcuts(&WString::upTo0(&b), &mut ids, 0); }
    }
    let mut g = idsLock();
    g.ids = ids;
    g.at = unsafe { GetTickCount64() };
}
pub fn jumpListPrepare() { // ahead of the first right-click, off the UI thread
    static busy: AtomicBool = AtomicBool::new(false);
    if busy.swap(true, Ordering::SeqCst) { return; }
    std::thread::spawn(|| {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        collectIds();
        unsafe { CoUninitialize(); }
        busy.store(false, Ordering::SeqCst);
    });
}

pub fn appIdOf(a: &App) -> WString {
    if !a.aumid.empty() { return a.aumid.clone(); }
    let t = lower(&a.target);
    let exe = baseName(&t);
    if exe == "explorer.exe" { return w("Microsoft.Windows.Explorer"); }
    if exe == "steam.exe" { return w("Valve.Steam.Client"); } // set by the program itself, recorded nowhere
    let at = idsLock().at;
    if at == 0 { collectIds(); }
    else if unsafe { GetTickCount64() }.wrapping_sub(at) > 10 * 60 * 1000 { jumpListPrepare(); }
    let g = idsLock();
    if let Some(k) = g.ids.get(&t) { if k.id[0] != b'{' as u16 { return k.id.clone(); } }
    for (path, k) in &g.ids {
        let start = App { target: path.clone(), ..Default::default() };
        if *path != t && sameApp(&start, a) { return k.id.clone(); } // Discord: its starter is one folder up
    }
    idFromPath(&a.target)
}

pub fn jumpList(a: &App) -> Vec<JumpItem> {
    let mut out: Vec<JumpItem> = vec![];
    let id = appIdOf(a);
    if id.empty() { return out; }
    let mut b = [0u16; MAX_PATH as usize];
    unsafe { let _ = SHGetFolderPathW(None, CSIDL_RECENT as i32, None, 0, &mut b); }
    let file = WString::upTo0(&b) + "\\CustomDestinations\\" + jumpListFileId(&id) + ".customDestinations-ms";
    let custom = readCustomJumpList(&file, &id, &mut out);
    if !custom { out.clear(); addRecent(&id, false, &mut out); }
    logf!("jump list for {}: {} lines{}", baseName(&a.target), out.len() as u32, if custom { ", custom" } else { "" });
    out
}
