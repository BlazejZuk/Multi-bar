//! For people who can't use a mouse or don't see the screen well: what a screen reader gets to know about our windows, and the colours of
//! Windows' high contrast. Our windows have no controls that Windows could describe, so each kind of window says itself what is in it.
use crate::common::*;
use std::ffi::c_void;
use windows::core::{BSTR, HRESULT};
use windows::Win32::System::Com::{IDispatch, IDispatch_Impl, ITypeInfo, DISPATCH_FLAGS, DISPPARAMS, EXCEPINFO};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::*;

/// One button, field or text in a window
#[derive(Clone, Default)]
pub struct Told {
    pub rc: RECT, // on the screen
    pub role: u32, pub state: u32, // ROLE_SYSTEM_, STATE_SYSTEM_
    pub name: WString, pub value: WString, pub about: WString,
    pub does: &'static str, // what Enter does to it; empty: nothing
}
/// What one kind of window says about itself. The parts are counted from 0, and -1 is none.
pub struct Teller {
    pub name: fn(HWND) -> WString,
    pub count: fn(HWND) -> i32,
    pub part: fn(HWND, i32) -> Option<Told>,
    pub on: fn(HWND) -> i32,     // where the keyboard is
    pub press: fn(HWND, i32),
    pub take: fn(HWND, i32),     // brings the keyboard there
}
pub const ABLE: u32 = 0x100000; // STATE_SYSTEM_FOCUSABLE; the crate has these three as another type
pub const HIDDEN: u32 = 0x10000; // STATE_SYSTEM_OFFSCREEN
pub const RESTS: u32 = 1; // STATE_SYSTEM_UNAVAILABLE

const NOTHING: HRESULT = S_FALSE;
/// The number in it, or None. (The crate's own way asks propsys.dll, which a taskbar has no other use for.)
pub fn wholeOf(v: &VARIANT) -> Option<i32> { unsafe { let v = &v.Anonymous.Anonymous; if v.vt == VT_I4 { Some(v.Anonymous.lVal) } else { None } } }
fn no<T>(why: HRESULT) -> windows::core::Result<T> { Err(why.into()) }

// Not agile: it belongs to the thread of the windows, like them.
#[windows_core::implement(IAccessible, IDispatch, Agile = false)]
struct Speaker { h: HWND, t: &'static Teller }
impl Speaker {
    /// The part that is asked about; None is the window itself
    fn which(&self, v: &VARIANT) -> windows::core::Result<Option<i32>> {
        if !unsafe { IsWindow(Some(self.h)) }.as_bool() { return no(RPC_E_DISCONNECTED); }
        let Some(n) = wholeOf(v) else { return no(E_INVALIDARG) };
        if n == 0 { Ok(None) } else if n > 0 && n <= (self.t.count)(self.h) { Ok(Some(n - 1)) } else { no(E_INVALIDARG) }
    }
    fn part(&self, v: &VARIANT) -> windows::core::Result<Option<Told>> { match self.which(v)? { None => Ok(None), Some(i) => (self.t.part)(self.h, i).map(Some).ok_or_else(|| E_INVALIDARG.into()) } }
}
fn text(t: &WString) -> windows::core::Result<BSTR> { if t.empty() { no(NOTHING) } else { Ok(BSTR::from_wide(t)) } }
impl IDispatch_Impl for Speaker_Impl { // only for scripts, and none of them reads a taskbar
    fn GetTypeInfoCount(&self) -> windows::core::Result<u32> { Ok(0) }
    fn GetTypeInfo(&self, _: u32, _: u32) -> windows::core::Result<ITypeInfo> { no(E_NOTIMPL) }
    fn GetIDsOfNames(&self, _: *const GUID, _: *const PCWSTR, _: u32, _: u32, _: *mut i32) -> windows::core::Result<()> { no(E_NOTIMPL) }
    fn Invoke(&self, _: i32, _: *const GUID, _: u32, _: DISPATCH_FLAGS, _: *const DISPPARAMS, _: *mut VARIANT, _: *mut EXCEPINFO, _: *mut u32) -> windows::core::Result<()> { no(E_NOTIMPL) }
}
impl IAccessible_Impl for Speaker_Impl {
    fn accParent(&self) -> windows::core::Result<IDispatch> {
        let mut p: *mut c_void = std::ptr::null_mut();
        unsafe {
            AccessibleObjectFromWindow(self.h, OBJID_WINDOW.0 as u32, &IDispatch::IID, &mut p)?;
            if p.is_null() { no(NOTHING) } else { Ok(IDispatch::from_raw(p)) }
        }
    }
    fn accChildCount(&self) -> windows::core::Result<i32> { Ok((self.t.count)(self.h)) }
    fn get_accChild(&self, v: &VARIANT) -> windows::core::Result<IDispatch> { self.which(v)?; no(NOTHING) } // the parts are no objects of their own
    fn get_accName(&self, v: &VARIANT) -> windows::core::Result<BSTR> { match self.part(v)? { None => text(&(self.t.name)(self.h)), Some(p) => text(&p.name) } }
    fn get_accValue(&self, v: &VARIANT) -> windows::core::Result<BSTR> { match self.part(v)? { None => no(NOTHING), Some(p) => text(&p.value) } }
    fn get_accDescription(&self, v: &VARIANT) -> windows::core::Result<BSTR> { match self.part(v)? { None => no(NOTHING), Some(p) => text(&p.about) } }
    fn get_accRole(&self, v: &VARIANT) -> windows::core::Result<VARIANT> { Ok(VARIANT::from(self.part(v)?.map_or(ROLE_SYSTEM_CLIENT, |p| p.role) as i32)) }
    fn get_accState(&self, v: &VARIANT) -> windows::core::Result<VARIANT> {
        let Some(i) = self.which(v)? else { return Ok(VARIANT::from(ABLE as i32)) };
        let Some(p) = (self.t.part)(self.h, i) else { return no(E_INVALIDARG) };
        Ok(VARIANT::from((p.state | if (self.t.on)(self.h) == i { STATE_SYSTEM_FOCUSED } else { 0 }) as i32))
    }
    fn get_accHelp(&self, _: &VARIANT) -> windows::core::Result<BSTR> { no(NOTHING) }
    fn get_accHelpTopic(&self, _: *mut BSTR, _: &VARIANT) -> windows::core::Result<i32> { no(NOTHING) }
    fn get_accKeyboardShortcut(&self, _: &VARIANT) -> windows::core::Result<BSTR> { no(NOTHING) }
    fn accFocus(&self) -> windows::core::Result<VARIANT> { let i = (self.t.on)(self.h); Ok(if i < 0 { VARIANT::default() } else { VARIANT::from(i + 1) }) }
    fn accSelection(&self) -> windows::core::Result<VARIANT> { Ok(VARIANT::default()) }
    fn get_accDefaultAction(&self, v: &VARIANT) -> windows::core::Result<BSTR> { match self.part(v)? { Some(p) if !p.does.is_empty() => text(&tr(p.does)), _ => no(NOTHING) } }
    fn accSelect(&self, flags: i32, v: &VARIANT) -> windows::core::Result<()> {
        let Some(i) = self.which(v)? else { return Ok(()) };
        if flags & SELFLAG_TAKEFOCUS as i32 == 0 { return no(E_INVALIDARG); }
        later(self.h, self.t, i, false);
        Ok(())
    }
    fn accLocation(&self, x: *mut i32, y: *mut i32, w: *mut i32, h: *mut i32, v: &VARIANT) -> windows::core::Result<()> {
        let mut r = RECT::default();
        match self.part(v)? { None => unsafe { GetWindowRect(self.h, &mut r)? }, Some(p) => r = p.rc }
        if x.is_null() || y.is_null() || w.is_null() || h.is_null() { return no(E_POINTER); }
        unsafe { *x = r.left; *y = r.top; *w = r.right - r.left; *h = r.bottom - r.top; }
        Ok(())
    }
    fn accNavigate(&self, _: i32, _: &VARIANT) -> windows::core::Result<VARIANT> { no(NOTHING) }
    fn accHitTest(&self, x: i32, y: i32) -> windows::core::Result<VARIANT> {
        let p = pt(x, y);
        for i in (0..(self.t.count)(self.h)).rev() { if (self.t.part)(self.h, i).is_some_and(|t| t.state & HIDDEN == 0 && ptIn(&t.rc, p)) { return Ok(VARIANT::from(i + 1)); } }
        let mut r = RECT::default();
        unsafe { GetWindowRect(self.h, &mut r)?; }
        Ok(if ptIn(&r, p) { VARIANT::from(0) } else { VARIANT::default() })
    }
    fn accDoDefaultAction(&self, v: &VARIANT) -> windows::core::Result<()> {
        let Some(i) = self.which(v)? else { return no(E_INVALIDARG) };
        if !(self.t.part)(self.h, i).is_some_and(|p| !p.does.is_empty()) { return no(E_INVALIDARG); }
        later(self.h, self.t, i, true);
        Ok(())
    }
    fn put_accName(&self, _: &VARIANT, _: &BSTR) -> windows::core::Result<()> { no(E_NOTIMPL) }
    fn put_accValue(&self, _: &VARIANT, _: &BSTR) -> windows::core::Result<()> { no(E_NOTIMPL) }
}

// A button can open a dialog, and the screen reader must not wait for its end. So what it asks for happens after its call.
const kLater: usize = 0x5B0A;
struct Wish { h: HWND, t: &'static Teller, i: i32, name: WString, press: bool }
static g_wish: G<Option<Wish>> = G::new(None);
fn later(h: HWND, t: &'static Teller, i: i32, press: bool) {
    unsafe extern "system" fn now(h: HWND, _: u32, id: usize, _: u32) {
        let _ = KillTimer(Some(h), id);
        let Some(w) = g_wish.get().take() else { return };
        // Something else can stand in that place by now.
        if w.h != h || !(w.t.part)(h, w.i).is_some_and(|p| p.name == w.name) { return; }
        if w.press { (w.t.press)(h, w.i); } else { (w.t.take)(h, w.i); }
    }
    let Some(p) = (t.part)(h, i) else { return };
    g_wish.set(Some(Wish { h, t, i, name: p.name, press }));
    unsafe { SetTimer(Some(h), kLater, 1, Some(now)); }
}

/// The answer to WM_GETOBJECT, or None when something else is wanted that Windows answers itself
pub fn accessAnswer(h: HWND, wp: WPARAM, lp: LPARAM, t: &'static Teller) -> Option<LRESULT> {
    if lp.0 as i32 != OBJID_CLIENT.0 { return None; }
    let s: IAccessible = Speaker { h, t }.into();
    Some(unsafe { LresultFromObject(&IAccessible::IID, wp, &s) })
}
/// Tells screen readers that the keyboard is at that part now
pub fn accessMoved(h: HWND, i: i32) { if i >= 0 && !h.0.is_null() { unsafe { NotifyWinEvent(EVENT_OBJECT_FOCUS, h, OBJID_CLIENT.0, i + 1); } } }
/// It has another state or value
pub fn accessChanged(h: HWND, i: i32, state: bool) { if i >= 0 && !h.0.is_null() { unsafe { NotifyWinEvent(if state { EVENT_OBJECT_STATECHANGE } else { EVENT_OBJECT_VALUECHANGE }, h, OBJID_CLIENT.0, i + 1); } } }
/// A message has appeared that is worth reading out
pub fn accessAlert(h: HWND, i: i32) { if i >= 0 && !h.0.is_null() { unsafe { NotifyWinEvent(EVENT_SYSTEM_ALERT, h, OBJID_CLIENT.0, i + 1); } } }

// ---- high contrast ------------------------------------------------------------------------
/// The colours somebody has chosen for Windows' high contrast
#[derive(Clone, Copy)]
pub struct Contrast { pub back: Color, pub text: Color, pub dim: Color, pub mark: Color, pub onMark: Color }
/// How well one can be read on the other, 1 to 21, as the guidelines for the web define it
pub fn contrastOf(a: Color, b: Color) -> f64 {
    let light = |c: Color| {
        let part = |v: i32| { let v = v as f64 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
        0.2126 * part(c.GetR()) + 0.7152 * part(c.GetG()) + 0.0722 * part(c.GetB())
    };
    let (a, b) = (light(a), light(b));
    (max(a, b) + 0.05) / (min(a, b) + 0.05)
}
impl Contrast {
    /// The background with as much of the mark's colour as the text on it allows
    pub fn tint(&self) -> Color {
        for part in [60, 45, 30, 20, 12] {
            let mix = |a: i32, b: i32| (a * (100 - part) + b * part) / 100;
            let c = Color::rgb(mix(self.back.GetR(), self.mark.GetR()), mix(self.back.GetG(), self.mark.GetG()), mix(self.back.GetB(), self.mark.GetB()));
            if contrastOf(c, self.text) >= 7.0 { return c; }
        }
        self.back
    }
}
/// None while high contrast is off
pub fn contrastNow() -> Option<Contrast> {
    #[cfg(RUSTYBAR_TEST)] // Wine has no high contrast
    if std::env::var("RUSTYBAR_FAKE_CONTRAST").is_ok_and(|v| v == "1") {
        return Some(Contrast { back: Color::rgb(0, 0, 0), text: Color::rgb(255, 255, 255), dim: Color::rgb(0, 255, 0), mark: Color::rgb(0, 255, 255), onMark: Color::rgb(0, 0, 0) });
    }
    unsafe {
        let mut c = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
        SystemParametersInfoW(SPI_GETHIGHCONTRAST, c.cbSize, Some(&mut c as *mut _ as *mut c_void), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).ok()?;
        if !c.dwFlags.contains(HCF_HIGHCONTRASTON) { return None; }
        let of = |i| { let c = GetSysColor(i); Color::rgb((c & 255) as i32, (c >> 8 & 255) as i32, (c >> 16 & 255) as i32) };
        Some(Contrast { back: of(COLOR_WINDOW), text: of(COLOR_WINDOWTEXT), dim: of(COLOR_GRAYTEXT), mark: of(COLOR_HIGHLIGHT), onMark: of(COLOR_HIGHLIGHTTEXT) })
    }
}
/// A design as high contrast needs it: place, size and buttons stay, and nothing lies behind or on the text
pub fn plainDesign(d: &mut Design) {
    for f in designFields() { if f.type_ == FieldType::Colour { if let Some(n) = f.num { *d.numMut(n) = 0; } } }
    for p in [txt!(image), txt!(drawing), txt!(buttonPicture)] { d.txtMut(p).clear(); } // those of the own parts are buttons and stay
    for n in [num!(gradient), num!(blur), num!(show), num!(rim), num!(follow), num!(clickShow), num!(plates), num!(ownPlates), num!(appBox), num!(textEdge), num!(iconStyle)] { *d.numMut(n) = 0; }
    if d.startStyle == 5 { d.startStyle = 0; }
    d.opacity = 100;
    d.faint = 100;
    d.border = max(1, d.border); // the bar can have the colour of what is behind it
    if d.mark == 4 { d.mark = 0; }
}
