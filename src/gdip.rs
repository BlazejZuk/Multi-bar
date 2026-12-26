//! GDI+ with the class and method names of the C++ headers, over its flat API.
//! Overloads that take whole numbers and those that take REAL are one method here (see `N`): GDI+ turns both into REAL itself.
#![allow(non_snake_case, non_upper_case_globals, dead_code, clippy::all)]
use std::cell::Cell;
use std::ffi::c_void;
use std::ptr::null_mut;
use windows::core::GUID;
use windows::Win32::Graphics::Gdi::{HBITMAP, HDC};
use windows::Win32::UI::WindowsAndMessaging::HICON;

type P = *mut c_void;
pub type Status = i32;
pub const Ok_: Status = 0; // Gdiplus::Ok

/// Any plain number, as an argument of GDI+.
pub trait N: Copy { fn f(self) -> f32; }
impl N for f32 { #[inline] fn f(self) -> f32 { self } }
impl N for f64 { #[inline] fn f(self) -> f32 { self as f32 } }
impl N for i32 { #[inline] fn f(self) -> f32 { self as f32 } }
impl N for u32 { #[inline] fn f(self) -> f32 { self as f32 } }

#[repr(C)] #[derive(Clone, Copy, Default, Debug, PartialEq)] pub struct PointF { pub X: f32, pub Y: f32 }
impl PointF { pub fn new(x: impl N, y: impl N) -> Self { Self { X: x.f(), Y: y.f() } } }
#[repr(C)] #[derive(Clone, Copy, Default, Debug, PartialEq)] pub struct SizeF { pub Width: f32, pub Height: f32 }
impl SizeF { pub fn new(w: impl N, h: impl N) -> Self { Self { Width: w.f(), Height: h.f() } } }
#[repr(C)] #[derive(Clone, Copy, Default, Debug, PartialEq)] pub struct RectF { pub X: f32, pub Y: f32, pub Width: f32, pub Height: f32 }
impl RectF {
    pub fn new(x: impl N, y: impl N, w: impl N, h: impl N) -> Self { Self { X: x.f(), Y: y.f(), Width: w.f(), Height: h.f() } }
    pub fn GetRight(&self) -> f32 { self.X + self.Width }
    pub fn GetBottom(&self) -> f32 { self.Y + self.Height }
    pub fn Inflate(&mut self, dx: f32, dy: f32) { self.X -= dx; self.Y -= dy; self.Width += 2.0 * dx; self.Height += 2.0 * dy; }
}
/// Gdiplus::Rect: x, y, width, height in whole pixels
#[repr(C)] #[derive(Clone, Copy, Default, Debug, PartialEq)] pub struct Rect { pub X: i32, pub Y: i32, pub Width: i32, pub Height: i32 }
impl Rect { pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self { Self { X: x, Y: y, Width: w, Height: h } } }

/// 0xAARRGGBB. `Color::default()` is opaque black, as in GDI+.
#[repr(transparent)] #[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct Color(pub u32);
impl Default for Color { fn default() -> Self { Color(0xFF000000) } }
impl Color {
    /// Color(a, r, g, b)
    pub const fn argb(a: i32, r: i32, g: i32, b: i32) -> Self { Color(((a as u32 & 255) << 24) | ((r as u32 & 255) << 16) | ((g as u32 & 255) << 8) | (b as u32 & 255)) }
    /// Color(r, g, b)
    pub const fn rgb(r: i32, g: i32, b: i32) -> Self { Self::argb(255, r, g, b) }
    pub const fn GetA(self) -> i32 { (self.0 >> 24) as i32 }
    pub const fn GetR(self) -> i32 { (self.0 >> 16 & 255) as i32 }
    pub const fn GetG(self) -> i32 { (self.0 >> 8 & 255) as i32 }
    pub const fn GetB(self) -> i32 { (self.0 & 255) as i32 }
    pub const fn GetValue(self) -> u32 { self.0 }
    pub const fn GetAlpha(self) -> i32 { self.GetA() }
}

pub const PixelFormat32bppPARGB: i32 = 0xE200B;
pub const PixelFormat32bppARGB: i32 = 0x26200A;
pub const PixelFormat32bppRGB: i32 = 0x22009;
pub const SmoothingModeNone: i32 = 3;
pub const SmoothingModeAntiAlias: i32 = 4;
pub const PixelOffsetModeNone: i32 = 3;
pub const PixelOffsetModeHalf: i32 = 4;
pub const InterpolationModeNearestNeighbor: i32 = 5;
pub const InterpolationModeHighQualityBilinear: i32 = 6;
pub const InterpolationModeHighQualityBicubic: i32 = 7;
pub const TextRenderingHintAntiAliasGridFit: i32 = 3;
pub const TextRenderingHintAntiAlias: i32 = 4;
pub const TextRenderingHintClearTypeGridFit: i32 = 5;
pub const CompositingModeSourceOver: i32 = 0;
pub const CompositingModeSourceCopy: i32 = 1;
pub const LineCapFlat: i32 = 0;
pub const LineCapRound: i32 = 2;
pub const DashCapFlat: i32 = 0;
pub const DashCapRound: i32 = 2;
pub const LineJoinMiter: i32 = 0;
pub const LineJoinRound: i32 = 2;
pub const WrapModeTile: i32 = 0;
pub const WrapModeTileFlipXY: i32 = 3;
pub const WrapModeClamp: i32 = 4;
pub const UnitPixel: i32 = 2;
pub const CombineModeReplace: i32 = 0;
pub const CombineModeIntersect: i32 = 1;
pub const FontStyleRegular: i32 = 0;
pub const FontStyleBold: i32 = 1;
pub const StringAlignmentNear: i32 = 0;
pub const StringAlignmentCenter: i32 = 1;
pub const StringAlignmentFar: i32 = 2;
pub const StringTrimmingEllipsisCharacter: i32 = 3;
pub const StringFormatFlagsNoFitBlackBox: i32 = 0x4;
pub const StringFormatFlagsMeasureTrailingSpaces: i32 = 0x800;
pub const StringFormatFlagsNoWrap: i32 = 0x1000;
pub const StringFormatFlagsLineLimit: i32 = 0x2000;
pub const ImageLockModeRead: u32 = 1;
pub const ImageLockModeWrite: u32 = 2;
pub const FlushIntentionSync: i32 = 1;
pub const PropertyTagOrientation: u32 = 0x0112;
pub const PropertyTagFrameDelay: u32 = 0x5100;
pub const FrameDimensionTime: GUID = GUID::from_u128(0x6aedbd6d_3fb5_418a_83a6_7f45229dc872);

#[repr(C)] pub struct BitmapData { pub Width: u32, pub Height: u32, pub Stride: i32, pub PixelFormat: i32, pub Scan0: P, pub Reserved: usize }
impl Default for BitmapData { fn default() -> Self { Self { Width: 0, Height: 0, Stride: 0, PixelFormat: 0, Scan0: null_mut(), Reserved: 0 } } }
#[repr(C)] pub struct PropertyItem { pub id: u32, pub length: u32, pub type_: u16, pub value: P }
#[repr(C)] #[derive(Clone, Copy)] pub struct ColorMatrix { pub m: [[f32; 5]; 5] }
#[repr(C)] struct StartupInput { version: u32, callback: P, no_thread: i32, no_codecs: i32 }

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const StartupInput, out: P) -> Status;
    fn GdipCreateFromHDC(dc: P, g: *mut P) -> Status;
    fn GdipGetImageGraphicsContext(i: P, g: *mut P) -> Status;
    fn GdipDeleteGraphics(g: P) -> Status;
    fn GdipSetSmoothingMode(g: P, m: i32) -> Status;
    fn GdipSetPixelOffsetMode(g: P, m: i32) -> Status;
    fn GdipSetInterpolationMode(g: P, m: i32) -> Status;
    fn GdipSetTextRenderingHint(g: P, m: i32) -> Status;
    fn GdipSetCompositingMode(g: P, m: i32) -> Status;
    fn GdipGraphicsClear(g: P, c: u32) -> Status;
    fn GdipFlush(g: P, i: i32) -> Status;
    fn GdipSaveGraphics(g: P, s: *mut u32) -> Status;
    fn GdipRestoreGraphics(g: P, s: u32) -> Status;
    fn GdipTranslateWorldTransform(g: P, x: f32, y: f32, o: i32) -> Status;
    fn GdipScaleWorldTransform(g: P, x: f32, y: f32, o: i32) -> Status;
    fn GdipRotateWorldTransform(g: P, a: f32, o: i32) -> Status;
    fn GdipResetWorldTransform(g: P) -> Status;
    fn GdipGetWorldTransform(g: P, m: P) -> Status;
    fn GdipCreateMatrix(m: *mut P) -> Status;
    fn GdipDeleteMatrix(m: P) -> Status;
    fn GdipGetMatrixElements(m: P, e: *mut f32) -> Status;
    fn GdipCreateRegion(r: *mut P) -> Status;
    fn GdipDeleteRegion(r: P) -> Status;
    fn GdipGetClip(g: P, r: P) -> Status;
    fn GdipSetClipRegion(g: P, r: P, m: i32) -> Status;
    fn GdipSetClipPath(g: P, p: P, m: i32) -> Status;
    fn GdipSetClipRectI(g: P, x: i32, y: i32, w: i32, h: i32, m: i32) -> Status;
    fn GdipFillRectangle(g: P, b: P, x: f32, y: f32, w: f32, h: f32) -> Status;
    fn GdipFillEllipse(g: P, b: P, x: f32, y: f32, w: f32, h: f32) -> Status;
    fn GdipFillPolygon(g: P, b: P, p: *const PointF, n: i32, mode: i32) -> Status;
    fn GdipFillPath(g: P, b: P, p: P) -> Status;
    fn GdipDrawPath(g: P, pen: P, p: P) -> Status;
    fn GdipDrawLine(g: P, pen: P, x1: f32, y1: f32, x2: f32, y2: f32) -> Status;
    fn GdipDrawLines(g: P, pen: P, p: *const PointF, n: i32) -> Status;
    fn GdipDrawRectangle(g: P, pen: P, x: f32, y: f32, w: f32, h: f32) -> Status;
    fn GdipDrawEllipse(g: P, pen: P, x: f32, y: f32, w: f32, h: f32) -> Status;
    fn GdipDrawArc(g: P, pen: P, x: f32, y: f32, w: f32, h: f32, a: f32, s: f32) -> Status;
    fn GdipDrawImage(g: P, i: P, x: f32, y: f32) -> Status;
    fn GdipDrawImageRect(g: P, i: P, x: f32, y: f32, w: f32, h: f32) -> Status;
    fn GdipDrawImageRectRect(g: P, i: P, dx: f32, dy: f32, dw: f32, dh: f32, sx: f32, sy: f32, sw: f32, sh: f32, unit: i32, a: P, cb: P, data: P) -> Status;
    fn GdipDrawString(g: P, s: *const u16, n: i32, f: P, r: *const RectF, fmt: P, b: P) -> Status;
    fn GdipMeasureString(g: P, s: *const u16, n: i32, f: P, r: *const RectF, fmt: P, out: *mut RectF, cp: *mut i32, lines: *mut i32) -> Status;
    fn GdipCreateSolidFill(c: u32, b: *mut P) -> Status;
    fn GdipDeleteBrush(b: P) -> Status;
    fn GdipCreateLineBrush(a: *const PointF, b: *const PointF, c1: u32, c2: u32, wrap: i32, out: *mut P) -> Status;
    fn GdipCreateTexture(i: P, wrap: i32, out: *mut P) -> Status;
    fn GdipCreateTextureIA(i: P, a: P, x: f32, y: f32, w: f32, h: f32, out: *mut P) -> Status;
    fn GdipTranslateTextureTransform(b: P, x: f32, y: f32, o: i32) -> Status;
    fn GdipScaleTextureTransform(b: P, x: f32, y: f32, o: i32) -> Status;
    fn GdipCreatePathGradientFromPath(p: P, out: *mut P) -> Status;
    fn GdipSetPathGradientCenterColor(b: P, c: u32) -> Status;
    fn GdipSetPathGradientSurroundColorsWithCount(b: P, c: *const u32, n: *mut i32) -> Status;
    fn GdipSetPathGradientFocusScales(b: P, x: f32, y: f32) -> Status;
    fn GdipCreatePen1(c: u32, w: f32, unit: i32, out: *mut P) -> Status;
    fn GdipCreatePen2(b: P, w: f32, unit: i32, out: *mut P) -> Status;
    fn GdipDeletePen(p: P) -> Status;
    fn GdipSetPenLineCap197819(p: P, a: i32, b: i32, d: i32) -> Status;
    fn GdipSetPenStartCap(p: P, a: i32) -> Status;
    fn GdipSetPenEndCap(p: P, a: i32) -> Status;
    fn GdipSetPenLineJoin(p: P, a: i32) -> Status;
    fn GdipCreatePath(mode: i32, out: *mut P) -> Status;
    fn GdipDeletePath(p: P) -> Status;
    fn GdipResetPath(p: P) -> Status;
    fn GdipStartPathFigure(p: P) -> Status;
    fn GdipClosePathFigure(p: P) -> Status;
    fn GdipAddPathArc(p: P, x: f32, y: f32, w: f32, h: f32, a: f32, s: f32) -> Status;
    fn GdipAddPathLine(p: P, x1: f32, y1: f32, x2: f32, y2: f32) -> Status;
    fn GdipAddPathBezier(p: P, x1: f32, y1: f32, x2: f32, y2: f32, x3: f32, y3: f32, x4: f32, y4: f32) -> Status;
    fn GdipAddPathPolygon(p: P, pts: *const PointF, n: i32) -> Status;
    fn GdipAddPathRectangle(p: P, x: f32, y: f32, w: f32, h: f32) -> Status;
    fn GdipAddPathEllipse(p: P, x: f32, y: f32, w: f32, h: f32) -> Status;
    fn GdipGetPointCount(p: P, n: *mut i32) -> Status;
    fn GdipGetPathPoints(p: P, pts: *mut PointF, n: i32) -> Status;
    fn GdipCreateFontFamilyFromName(name: *const u16, coll: P, out: *mut P) -> Status;
    fn GdipDeleteFontFamily(f: P) -> Status;
    fn GdipCreateFont(f: P, size: f32, style: i32, unit: i32, out: *mut P) -> Status;
    fn GdipDeleteFont(f: P) -> Status;
    fn GdipStringFormatGetGenericTypographic(out: *mut P) -> Status;
    fn GdipCloneStringFormat(f: P, out: *mut P) -> Status;
    fn GdipDeleteStringFormat(f: P) -> Status;
    fn GdipGetStringFormatFlags(f: P, v: *mut i32) -> Status;
    fn GdipSetStringFormatFlags(f: P, v: i32) -> Status;
    fn GdipSetStringFormatAlign(f: P, v: i32) -> Status;
    fn GdipSetStringFormatLineAlign(f: P, v: i32) -> Status;
    fn GdipSetStringFormatTrimming(f: P, v: i32) -> Status;
    fn GdipCreateImageAttributes(out: *mut P) -> Status;
    fn GdipDisposeImageAttributes(a: P) -> Status;
    fn GdipSetImageAttributesColorMatrix(a: P, ty: i32, on: i32, m: *const ColorMatrix, gray: *const ColorMatrix, flags: i32) -> Status;
    fn GdipSetImageAttributesWrapMode(a: P, wrap: i32, c: u32, clamp: i32) -> Status;
    fn GdipCreateBitmapFromScan0(w: i32, h: i32, stride: i32, fmt: i32, px: *mut u8, out: *mut P) -> Status;
    fn GdipCreateBitmapFromFile(name: *const u16, out: *mut P) -> Status;
    fn GdipCreateBitmapFromStream(s: P, out: *mut P) -> Status;
    fn GdipCreateBitmapFromHBITMAP(b: P, pal: P, out: *mut P) -> Status;
    fn GdipCreateBitmapFromHICON(i: P, out: *mut P) -> Status;
    fn GdipDisposeImage(i: P) -> Status;
    fn GdipGetImageWidth(i: P, v: *mut u32) -> Status;
    fn GdipGetImageHeight(i: P, v: *mut u32) -> Status;
    fn GdipBitmapLockBits(b: P, r: *const Rect, flags: u32, fmt: i32, d: *mut BitmapData) -> Status;
    fn GdipBitmapUnlockBits(b: P, d: *mut BitmapData) -> Status;
    fn GdipBitmapGetPixel(b: P, x: i32, y: i32, c: *mut u32) -> Status;
    fn GdipImageGetFrameCount(i: P, dim: *const GUID, n: *mut u32) -> Status;
    fn GdipImageSelectActiveFrame(i: P, dim: *const GUID, n: u32) -> Status;
    fn GdipGetPropertyItemSize(i: P, id: u32, n: *mut u32) -> Status;
    fn GdipGetPropertyItem(i: P, id: u32, n: u32, out: *mut PropertyItem) -> Status;
    fn GdipImageRotateFlip(i: P, t: i32) -> Status;
    fn GdipSaveImageToFile(i: P, name: *const u16, clsid: *const GUID, params: P) -> Status;
}

/// GdiplusStartup with a default GdiplusStartupInput
pub fn startup() -> usize {
    let mut token = 0usize;
    unsafe { GdiplusStartup(&mut token, &StartupInput { version: 1, callback: null_mut(), no_thread: 0, no_codecs: 0 }, null_mut()); }
    token
}
fn z(t: &[u16]) -> Vec<u16> { let mut v = Vec::with_capacity(t.len() + 1); v.extend_from_slice(t); v.push(0); v }

/// The class every picture is: only Bitmap is used in this program.
pub struct Bitmap { pub(crate) p: P, last: Cell<Status> }
unsafe impl Send for Bitmap {}
unsafe impl Sync for Bitmap {}
impl Drop for Bitmap { fn drop(&mut self) { unsafe { if !self.p.is_null() { GdipDisposeImage(self.p); } } } }
impl Bitmap {
    fn made(f: impl FnOnce(*mut P) -> Status) -> Self { let mut p = null_mut(); let s = f(&mut p); Bitmap { p, last: Cell::new(s) } }
    fn set(&self, s: Status) -> Status { if s != 0 { self.last.set(s); } s }
    /// Bitmap(w, h, format)
    pub fn new(w: i32, h: i32, format: i32) -> Self { Self::made(|o| unsafe { GdipCreateBitmapFromScan0(w, h, 0, format, null_mut(), o) }) }
    /// Bitmap(w, h, stride in BYTES, format, (BYTE*)pixels). The pixels must outlive the bitmap; nothing checks that.
    pub fn over(w: i32, h: i32, stride: i32, format: i32, px: *mut u32) -> Self { Self::made(|o| unsafe { GdipCreateBitmapFromScan0(w, h, stride, format, px as *mut u8, o) }) }
    pub fn fromFile(name: &[u16]) -> Self { let n = z(name); Self::made(|o| unsafe { GdipCreateBitmapFromFile(n.as_ptr(), o) }) }
    pub fn fromStream(s: &windows::Win32::System::Com::IStream) -> Self { Self::made(|o| unsafe { GdipCreateBitmapFromStream(windows::core::Interface::as_raw(s), o) }) }
    pub fn fromHBITMAP(b: HBITMAP) -> Self { Self::made(|o| unsafe { GdipCreateBitmapFromHBITMAP(b.0 as P, null_mut(), o) }) }
    pub fn fromHICON(i: HICON) -> Self { Self::made(|o| unsafe { GdipCreateBitmapFromHICON(i.0 as P, o) }) }
    /// The last thing that went wrong, or Ok; asking resets it
    pub fn GetLastStatus(&self) -> Status { self.last.replace(0) }
    pub fn GetWidth(&self) -> i32 { let mut v = 0; unsafe { self.set(GdipGetImageWidth(self.p, &mut v)); } v as i32 }
    pub fn GetHeight(&self) -> i32 { let mut v = 0; unsafe { self.set(GdipGetImageHeight(self.p, &mut v)); } v as i32 }
    pub fn LockBits(&self, r: &Rect, flags: u32, format: i32, d: &mut BitmapData) -> Status { unsafe { self.set(GdipBitmapLockBits(self.p, r, flags, format, d)) } }
    pub fn UnlockBits(&self, d: &mut BitmapData) -> Status { unsafe { self.set(GdipBitmapUnlockBits(self.p, d)) } }
    pub fn GetPixel(&self, x: i32, y: i32, c: &mut Color) -> Status { unsafe { self.set(GdipBitmapGetPixel(self.p, x, y, &mut c.0)) } }
    pub fn GetFrameCount(&self, dim: &GUID) -> u32 { let mut n = 0; unsafe { self.set(GdipImageGetFrameCount(self.p, dim, &mut n)); } n }
    pub fn SelectActiveFrame(&self, dim: &GUID, n: u32) -> Status { unsafe { self.set(GdipImageSelectActiveFrame(self.p, dim, n)) } }
    pub fn GetPropertyItemSize(&self, id: u32) -> u32 { let mut n = 0; unsafe { self.set(GdipGetPropertyItemSize(self.p, id, &mut n)); } n }
    /// The buffer has to be as large as GetPropertyItemSize says, and aligned for a pointer
    pub fn GetPropertyItem(&self, id: u32, size: u32, out: *mut PropertyItem) -> Status { unsafe { self.set(GdipGetPropertyItem(self.p, id, size, out)) } }
    pub fn RotateFlip(&self, t: i32) -> Status { unsafe { self.set(GdipImageRotateFlip(self.p, t)) } }
    pub fn Save(&self, file: &[u16], encoder: &GUID) -> Status { let n = z(file); unsafe { self.set(GdipSaveImageToFile(self.p, n.as_ptr(), encoder, null_mut())) } }
}

macro_rules! owned { ($t:ident, $del:ident) => { impl Drop for $t { fn drop(&mut self) { unsafe { if !self.p.is_null() { $del(self.p); } } } } unsafe impl Send for $t {} unsafe impl Sync for $t {} } }

/// Every kind of brush
pub trait Brush { fn raw(&self) -> P; }
macro_rules! brush { ($t:ident) => { owned!($t, GdipDeleteBrush); impl Brush for $t { fn raw(&self) -> P { self.p } } } }
pub struct SolidBrush { pub(crate) p: P } brush!(SolidBrush);
impl SolidBrush { pub fn new(c: Color) -> Self { let mut p = null_mut(); unsafe { GdipCreateSolidFill(c.0, &mut p); } Self { p } } }
pub struct LinearGradientBrush { pub(crate) p: P } brush!(LinearGradientBrush);
impl LinearGradientBrush { pub fn new(a: PointF, b: PointF, c1: Color, c2: Color) -> Self { let mut p = null_mut(); unsafe { GdipCreateLineBrush(&a, &b, c1.0, c2.0, WrapModeTile, &mut p); } Self { p } } }
pub struct TextureBrush { pub(crate) p: P } brush!(TextureBrush);
impl TextureBrush {
    pub fn new(i: &Bitmap, wrap: i32) -> Self { let mut p = null_mut(); unsafe { GdipCreateTexture(i.p, wrap, &mut p); } Self { p } }
    pub fn withAttributes(i: &Bitmap, r: RectF, a: Option<&ImageAttributes>) -> Self { let mut p = null_mut(); unsafe { GdipCreateTextureIA(i.p, a.map_or(null_mut(), |a| a.p), r.X, r.Y, r.Width, r.Height, &mut p); } Self { p } }
    pub fn TranslateTransform(&self, x: impl N, y: impl N) -> Status { unsafe { GdipTranslateTextureTransform(self.p, x.f(), y.f(), 0) } }
    pub fn ScaleTransform(&self, x: impl N, y: impl N) -> Status { unsafe { GdipScaleTextureTransform(self.p, x.f(), y.f(), 0) } }
}
pub struct PathGradientBrush { pub(crate) p: P } brush!(PathGradientBrush);
impl PathGradientBrush {
    pub fn new(path: &GraphicsPath) -> Self { let mut p = null_mut(); unsafe { GdipCreatePathGradientFromPath(path.p, &mut p); } Self { p } }
    pub fn SetCenterColor(&self, c: Color) -> Status { unsafe { GdipSetPathGradientCenterColor(self.p, c.0) } }
    pub fn SetSurroundColors(&self, c: &[Color], n: &mut i32) -> Status { unsafe { GdipSetPathGradientSurroundColorsWithCount(self.p, c.as_ptr() as *const u32, n) } }
    pub fn SetFocusScales(&self, x: f32, y: f32) -> Status { unsafe { GdipSetPathGradientFocusScales(self.p, x, y) } }
}
pub struct Pen { pub(crate) p: P } owned!(Pen, GdipDeletePen);
impl Pen {
    pub fn new(c: Color, w: impl N) -> Self { let mut p = null_mut(); unsafe { GdipCreatePen1(c.0, w.f(), 0, &mut p); } Self { p } }
    pub fn fromBrush(b: &dyn Brush, w: impl N) -> Self { let mut p = null_mut(); unsafe { GdipCreatePen2(b.raw(), w.f(), 0, &mut p); } Self { p } }
    pub fn SetLineCap(&self, a: i32, b: i32, dash: i32) -> Status { unsafe { GdipSetPenLineCap197819(self.p, a, b, dash) } }
    pub fn SetStartCap(&self, a: i32) -> Status { unsafe { GdipSetPenStartCap(self.p, a) } }
    pub fn SetEndCap(&self, a: i32) -> Status { unsafe { GdipSetPenEndCap(self.p, a) } }
    pub fn SetLineJoin(&self, a: i32) -> Status { unsafe { GdipSetPenLineJoin(self.p, a) } }
}
pub struct GraphicsPath { pub(crate) p: P } owned!(GraphicsPath, GdipDeletePath);
impl Default for GraphicsPath { fn default() -> Self { Self::new() } }
impl GraphicsPath {
    pub fn new() -> Self { let mut p = null_mut(); unsafe { GdipCreatePath(0, &mut p); } Self { p } }
    pub fn Reset(&self) -> Status { unsafe { GdipResetPath(self.p) } }
    pub fn StartFigure(&self) -> Status { unsafe { GdipStartPathFigure(self.p) } }
    pub fn CloseFigure(&self) -> Status { unsafe { GdipClosePathFigure(self.p) } }
    pub fn AddArc(&self, x: impl N, y: impl N, w: impl N, h: impl N, a: impl N, s: impl N) -> Status { unsafe { GdipAddPathArc(self.p, x.f(), y.f(), w.f(), h.f(), a.f(), s.f()) } }
    pub fn AddLine(&self, x1: impl N, y1: impl N, x2: impl N, y2: impl N) -> Status { unsafe { GdipAddPathLine(self.p, x1.f(), y1.f(), x2.f(), y2.f()) } }
    pub fn AddBezier(&self, x1: impl N, y1: impl N, x2: impl N, y2: impl N, x3: impl N, y3: impl N, x4: impl N, y4: impl N) -> Status { unsafe { GdipAddPathBezier(self.p, x1.f(), y1.f(), x2.f(), y2.f(), x3.f(), y3.f(), x4.f(), y4.f()) } }
    pub fn AddPolygon(&self, p: &[PointF]) -> Status { unsafe { GdipAddPathPolygon(self.p, p.as_ptr(), p.len() as i32) } }
    pub fn AddRectangle(&self, r: RectF) -> Status { unsafe { GdipAddPathRectangle(self.p, r.X, r.Y, r.Width, r.Height) } }
    pub fn AddEllipse(&self, x: impl N, y: impl N, w: impl N, h: impl N) -> Status { unsafe { GdipAddPathEllipse(self.p, x.f(), y.f(), w.f(), h.f()) } }
    pub fn GetPointCount(&self) -> i32 { let mut n = 0; unsafe { GdipGetPointCount(self.p, &mut n); } n }
    pub fn GetPathPoints(&self, v: &mut [PointF]) -> Status { unsafe { GdipGetPathPoints(self.p, v.as_mut_ptr(), v.len() as i32) } }
}
pub struct Matrix { pub(crate) p: P } owned!(Matrix, GdipDeleteMatrix);
impl Matrix {
    pub fn new() -> Self { let mut p = null_mut(); unsafe { GdipCreateMatrix(&mut p); } Self { p } }
    pub fn GetElements(&self, e: &mut [f32; 6]) -> Status { unsafe { GdipGetMatrixElements(self.p, e.as_mut_ptr()) } }
}
pub struct Region { pub(crate) p: P } owned!(Region, GdipDeleteRegion);
impl Region { pub fn new() -> Self { let mut p = null_mut(); unsafe { GdipCreateRegion(&mut p); } Self { p } } }
pub struct FontFamily { pub(crate) p: P } owned!(FontFamily, GdipDeleteFontFamily);
impl FontFamily {
    pub fn new(name: &[u16]) -> Self { let n = z(name); let mut p = null_mut(); unsafe { if GdipCreateFontFamilyFromName(n.as_ptr(), null_mut(), &mut p) != 0 { p = null_mut(); } } Self { p } }
    pub fn IsAvailable(&self) -> bool { !self.p.is_null() }
}
pub struct Font { pub(crate) p: P } owned!(Font, GdipDeleteFont);
impl Font { pub fn new(f: &FontFamily, size: f32, style: i32, unit: i32) -> Self { let mut p = null_mut(); unsafe { if GdipCreateFont(f.p, size, style, unit, &mut p) != 0 { p = null_mut(); } } Self { p } }
    pub fn IsAvailable(&self) -> bool { !self.p.is_null() } }
pub struct StringFormat { pub(crate) p: P } owned!(StringFormat, GdipDeleteStringFormat);
impl StringFormat {
    /// StringFormat f(StringFormat::GenericTypographic())
    pub fn GenericTypographic() -> Self { let (mut g, mut p) = (null_mut(), null_mut()); unsafe { GdipStringFormatGetGenericTypographic(&mut g); GdipCloneStringFormat(g, &mut p); } Self { p } }
    pub fn GetFormatFlags(&self) -> i32 { let mut v = 0; unsafe { GdipGetStringFormatFlags(self.p, &mut v); } v }
    pub fn SetFormatFlags(&self, v: i32) -> Status { unsafe { GdipSetStringFormatFlags(self.p, v) } }
    pub fn SetAlignment(&self, v: i32) -> Status { unsafe { GdipSetStringFormatAlign(self.p, v) } }
    pub fn SetLineAlignment(&self, v: i32) -> Status { unsafe { GdipSetStringFormatLineAlign(self.p, v) } }
    pub fn SetTrimming(&self, v: i32) -> Status { unsafe { GdipSetStringFormatTrimming(self.p, v) } }
}
pub struct ImageAttributes { pub(crate) p: P } owned!(ImageAttributes, GdipDisposeImageAttributes);
impl ImageAttributes {
    pub fn new() -> Self { let mut p = null_mut(); unsafe { GdipCreateImageAttributes(&mut p); } Self { p } }
    pub fn SetColorMatrix(&self, m: &ColorMatrix) -> Status { unsafe { GdipSetImageAttributesColorMatrix(self.p, 0, 1, m, std::ptr::null(), 0) } }
    pub fn SetWrapMode(&self, wrap: i32) -> Status { unsafe { GdipSetImageAttributesWrapMode(self.p, wrap, 0xFF000000, 0) } }
}

pub struct Graphics { pub(crate) p: P, last: Cell<Status> }
impl Drop for Graphics { fn drop(&mut self) { unsafe { if !self.p.is_null() { GdipDeleteGraphics(self.p); } } } }
impl Graphics {
    fn set(&self, s: Status) -> Status { if s != 0 { self.last.set(s); } s }
    pub fn fromHDC(dc: HDC) -> Self { let mut p = null_mut(); let s = unsafe { GdipCreateFromHDC(dc.0 as P, &mut p) }; Self { p, last: Cell::new(s) } }
    pub fn fromImage(b: &Bitmap) -> Self { let mut p = null_mut(); let s = unsafe { if b.p.is_null() { 2 } else { GdipGetImageGraphicsContext(b.p, &mut p) } }; Self { p, last: Cell::new(s) } }
    pub fn GetLastStatus(&self) -> Status { self.last.replace(0) }
    pub fn SetSmoothingMode(&self, m: i32) -> Status { unsafe { self.set(GdipSetSmoothingMode(self.p, m)) } }
    pub fn SetPixelOffsetMode(&self, m: i32) -> Status { unsafe { self.set(GdipSetPixelOffsetMode(self.p, m)) } }
    pub fn SetInterpolationMode(&self, m: i32) -> Status { unsafe { self.set(GdipSetInterpolationMode(self.p, m)) } }
    pub fn SetTextRenderingHint(&self, m: i32) -> Status { unsafe { self.set(GdipSetTextRenderingHint(self.p, m)) } }
    pub fn SetCompositingMode(&self, m: i32) -> Status { unsafe { self.set(GdipSetCompositingMode(self.p, m)) } }
    pub fn Clear(&self, c: Color) -> Status { unsafe { self.set(GdipGraphicsClear(self.p, c.0)) } }
    pub fn Flush(&self, i: i32) { unsafe { GdipFlush(self.p, i); } }
    pub fn Save(&self) -> u32 { let mut s = 0; unsafe { self.set(GdipSaveGraphics(self.p, &mut s)); } s }
    pub fn Restore(&self, s: u32) -> Status { unsafe { self.set(GdipRestoreGraphics(self.p, s)) } }
    pub fn TranslateTransform(&self, x: impl N, y: impl N) -> Status { unsafe { self.set(GdipTranslateWorldTransform(self.p, x.f(), y.f(), 0)) } }
    pub fn ScaleTransform(&self, x: impl N, y: impl N) -> Status { unsafe { self.set(GdipScaleWorldTransform(self.p, x.f(), y.f(), 0)) } }
    pub fn RotateTransform(&self, a: impl N) -> Status { unsafe { self.set(GdipRotateWorldTransform(self.p, a.f(), 0)) } }
    pub fn ResetTransform(&self) -> Status { unsafe { self.set(GdipResetWorldTransform(self.p)) } }
    pub fn GetTransform(&self, m: &Matrix) -> Status { unsafe { self.set(GdipGetWorldTransform(self.p, m.p)) } }
    pub fn GetClip(&self, r: &Region) -> Status { unsafe { self.set(GdipGetClip(self.p, r.p)) } }
    /// SetClip(&region)
    pub fn SetClipRegion(&self, r: &Region) -> Status { unsafe { self.set(GdipSetClipRegion(self.p, r.p, CombineModeReplace)) } }
    /// SetClip(Rect) or SetClip(Rect, mode)
    pub fn SetClipRect(&self, r: Rect, mode: i32) -> Status { unsafe { self.set(GdipSetClipRectI(self.p, r.X, r.Y, r.Width, r.Height, mode)) } }
    /// SetClip(&path, mode)
    pub fn SetClipPath(&self, p: &GraphicsPath, mode: i32) -> Status { unsafe { self.set(GdipSetClipPath(self.p, p.p, mode)) } }
    pub fn IntersectClip(&self, r: Rect) -> Status { self.SetClipRect(r, CombineModeIntersect) }
    pub fn FillRectangle(&self, b: &dyn Brush, x: impl N, y: impl N, w: impl N, h: impl N) -> Status { unsafe { self.set(GdipFillRectangle(self.p, b.raw(), x.f(), y.f(), w.f(), h.f())) } }
    /// FillRectangle(brush, RectF)
    pub fn FillRectangleF(&self, b: &dyn Brush, r: RectF) -> Status { self.FillRectangle(b, r.X, r.Y, r.Width, r.Height) }
    pub fn FillEllipse(&self, b: &dyn Brush, x: impl N, y: impl N, w: impl N, h: impl N) -> Status { unsafe { self.set(GdipFillEllipse(self.p, b.raw(), x.f(), y.f(), w.f(), h.f())) } }
    pub fn FillEllipseF(&self, b: &dyn Brush, r: RectF) -> Status { self.FillEllipse(b, r.X, r.Y, r.Width, r.Height) }
    pub fn FillPolygon(&self, b: &dyn Brush, p: &[PointF]) -> Status { unsafe { self.set(GdipFillPolygon(self.p, b.raw(), p.as_ptr(), p.len() as i32, 0)) } }
    pub fn FillPath(&self, b: &dyn Brush, p: &GraphicsPath) -> Status { unsafe { self.set(GdipFillPath(self.p, b.raw(), p.p)) } }
    pub fn DrawPath(&self, pen: &Pen, p: &GraphicsPath) -> Status { unsafe { self.set(GdipDrawPath(self.p, pen.p, p.p)) } }
    pub fn DrawLine(&self, pen: &Pen, x1: impl N, y1: impl N, x2: impl N, y2: impl N) -> Status { unsafe { self.set(GdipDrawLine(self.p, pen.p, x1.f(), y1.f(), x2.f(), y2.f())) } }
    /// DrawLine(pen, PointF, PointF)
    pub fn DrawLineP(&self, pen: &Pen, a: PointF, b: PointF) -> Status { self.DrawLine(pen, a.X, a.Y, b.X, b.Y) }
    pub fn DrawLines(&self, pen: &Pen, p: &[PointF]) -> Status { unsafe { self.set(GdipDrawLines(self.p, pen.p, p.as_ptr(), p.len() as i32)) } }
    pub fn DrawRectangle(&self, pen: &Pen, x: impl N, y: impl N, w: impl N, h: impl N) -> Status { unsafe { self.set(GdipDrawRectangle(self.p, pen.p, x.f(), y.f(), w.f(), h.f())) } }
    pub fn DrawEllipse(&self, pen: &Pen, x: impl N, y: impl N, w: impl N, h: impl N) -> Status { unsafe { self.set(GdipDrawEllipse(self.p, pen.p, x.f(), y.f(), w.f(), h.f())) } }
    pub fn DrawArc(&self, pen: &Pen, x: impl N, y: impl N, w: impl N, h: impl N, a: impl N, s: impl N) -> Status { unsafe { self.set(GdipDrawArc(self.p, pen.p, x.f(), y.f(), w.f(), h.f(), a.f(), s.f())) } }
    /// DrawImage(image, x, y): in its own size and resolution
    pub fn DrawImageAt(&self, i: &Bitmap, x: impl N, y: impl N) -> Status { unsafe { self.set(GdipDrawImage(self.p, i.p, x.f(), y.f())) } }
    /// DrawImage(image, x, y, w, h)
    pub fn DrawImage(&self, i: &Bitmap, x: impl N, y: impl N, w: impl N, h: impl N) -> Status { unsafe { self.set(GdipDrawImageRect(self.p, i.p, x.f(), y.f(), w.f(), h.f())) } }
    /// DrawImage(image, RectF)
    pub fn DrawImageF(&self, i: &Bitmap, r: RectF) -> Status { self.DrawImage(i, r.X, r.Y, r.Width, r.Height) }
    /// DrawImage(image, RectF, sx, sy, sw, sh, UnitPixel, &attributes)
    pub fn DrawImagePart(&self, i: &Bitmap, r: RectF, sx: impl N, sy: impl N, sw: impl N, sh: impl N, a: Option<&ImageAttributes>) -> Status {
        unsafe { self.set(GdipDrawImageRectRect(self.p, i.p, r.X, r.Y, r.Width, r.Height, sx.f(), sy.f(), sw.f(), sh.f(), UnitPixel, a.map_or(null_mut(), |a| a.p), null_mut(), null_mut())) }
    }
    pub fn DrawString(&self, t: &[u16], f: &Font, r: RectF, fmt: &StringFormat, b: &dyn Brush) -> Status { unsafe { self.set(GdipDrawString(self.p, t.as_ptr(), t.len() as i32, f.p, &r, fmt.p, b.raw())) } }
    /// MeasureString(text, -1, font, PointF, &format, &out)
    pub fn MeasureString(&self, t: &[u16], f: &Font, at: PointF, fmt: &StringFormat, out: &mut RectF) -> Status {
        let r = RectF { X: at.X, Y: at.Y, Width: 0.0, Height: 0.0 };
        unsafe { self.set(GdipMeasureString(self.p, t.as_ptr(), t.len() as i32, f.p, &r, fmt.p, out, null_mut(), null_mut())) }
    }
}
