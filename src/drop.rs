//! Port of src/drop.cpp
// Files and apps dragged onto a bar from other programs. Works out what is being dragged;
// bar.rs decides what happens with it.
use crate::common::*;
use std::cell::RefCell;
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, IDataObject, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Ole::{IDropTarget, IDropTarget_Impl, RegisterDragDrop, RevokeDragDrop, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{CLSID_DragDropHelper, IDropTargetHelper, IShellItem, IShellItem2, IShellItemArray, SHCreateShellItemArrayFromDataObject, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY};

fn take(s: PWSTR) -> WString {
    unsafe {
        let r = WString::fromPtr(s.0);
        CoTaskMemFree(Some(s.0 as *const _));
        r
    }
}
fn endsWith(s: &WString, e: &str) -> bool {
    let n = e.len(); // they are all ASCII
    s.size() > n && lower(s.substr(s.size() - n)) == e
}

// A program, a shortcut to one, or an entry from the Start menu's list of apps can be pinned.
fn appFrom(si: &IShellItem, path: &WString, out: &mut App) -> bool {
    if endsWith(path, ".lnk") {
        *out = resolveShortcut(path);
        return endsWith(&out.target, ".exe") || !out.aumid.empty();
    }
    if !path.empty() {
        if !endsWith(path, ".exe") { return false; }
        out.target = path.clone();
        out.dir = dirName(path);
    } else {
        let Ok(i2) = si.cast::<IShellItem2>() else { return false };
        if let Ok(s) = unsafe { i2.GetString(&PKEY_AppUserModel_ID) } { out.aumid = take(s); }
        if out.aumid.empty() { return false; }
    }
    if let Ok(s) = unsafe { si.GetDisplayName(SIGDN_NORMALDISPLAY) } { out.name = take(s); }
    if endsWith(&out.name, ".exe") { let n = out.name.size() - 4; out.name.resize(n); }
    true
}

fn read(data: Option<&IDataObject>) -> Dragged {
    let mut d = Dragged::default();
    let Ok(arr) = (unsafe { SHCreateShellItemArrayFromDataObject::<_, IShellItemArray>(data) }) else { return d };
    let n = unsafe { arr.GetCount() }.unwrap_or(0);
    for i in 0..n {
        let Ok(si) = (unsafe { arr.GetItemAt(i) }) else { continue };
        let mut path = WString::new();
        if let Ok(s) = unsafe { si.GetDisplayName(SIGDN_FILESYSPATH) } { path = take(s); }
        if n == 1 { d.isApp = appFrom(&si, &path, &mut d.app); }
        if !path.empty() { d.files.push(path); }
    }
    d
}

// Not agile: like the C++ object it knows only IDropTarget, and belongs to the thread of the windows.
#[windows_core::implement(IDropTarget, Agile = false)]
struct Target {
    bar: HWND,
    site: &'static dyn DropSite,
    what: RefCell<Rc<Dragged>>, // in an Rc, so that nothing is borrowed while the bar answers
    helper: Option<IDropTargetHelper>, // keeps the picture of the dragged file visible
}
impl Target {
    fn new(bar: HWND, site: &'static dyn DropSite) -> Self {
        Target { bar, site, what: RefCell::new(Rc::new(Dragged::default())), helper: unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) }.ok() }
    }
    fn what(&self) -> Rc<Dragged> { self.what.borrow().clone() }
}
// Never "move": the program that owns the file would delete it.
fn allowed(want: u32, can: DROPEFFECT) -> DROPEFFECT { if want == 0 { DROPEFFECT(0) } else if can.0 & DROPEFFECT_LINK.0 != 0 { DROPEFFECT_LINK } else { DROPEFFECT(can.0 & DROPEFFECT_COPY.0) } }
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, data: windows_core::Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> windows_core::Result<()> {
        let s = pt(p.x, p.y);
        let what = Rc::new(read(data.as_ref()));
        *self.what.borrow_mut() = what.clone();
        unsafe {
            *e = allowed(self.site.over(self.bar, s, &what), *e);
            if let Some(helper) = &self.helper { let _ = helper.DragEnter(self.bar, data.as_ref(), &s, *e); }
        }
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> windows_core::Result<()> {
        let s = pt(p.x, p.y);
        unsafe {
            *e = allowed(self.site.over(self.bar, s, &self.what()), *e);
            if let Some(helper) = &self.helper { let _ = helper.DragOver(&s, *e); }
        }
        Ok(())
    }
    fn DragLeave(&self) -> windows_core::Result<()> {
        self.site.leave(self.bar);
        if let Some(helper) = &self.helper { let _ = unsafe { helper.DragLeave() }; }
        Ok(())
    }
    fn Drop(&self, data: windows_core::Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> windows_core::Result<()> {
        let s = pt(p.x, p.y);
        unsafe {
            *e = allowed(self.site.over(self.bar, s, &self.what()), *e);
            if let Some(helper) = &self.helper { let _ = helper.Drop(data.as_ref(), &s, *e); }
            self.site.leave(self.bar);
            if (*e).0 != 0 { self.site.drop(self.bar, s, &self.what()); }
        }
        Ok(())
    }
}

pub fn acceptDrops(bar: HWND, site: &'static dyn DropSite) {
    let t: IDropTarget = Target::new(bar, site).into();
    if let Err(e) = unsafe { RegisterDragDrop(bar, &t) } { logf!("dropping on the bar is off: 0x{:08x}", e.code().0 as u32); }
}
pub fn refuseDrops(bar: HWND) { let _ = unsafe { RevokeDragDrop(bar) }; }
