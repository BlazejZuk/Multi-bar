//! Port of src/canvas.cpp
// The picture of one bar. It has three layers: the background, what moves on it, and the buttons.
// Each is drawn only when it changes, and only where it changes, so that a button under the mouse
// costs next to nothing even on a bar that is 4000 pixels long.
use crate::common::*;
use std::arch::x86_64::*;
use std::sync::OnceLock;
use windows::Win32::System::Environment::GetEnvironmentVariableW;
use windows::Win32::System::Threading::{IsProcessorFeaturePresent, PROCESSOR_FEATURE_ID};

pub fn wideSteps() -> bool {
    static can: OnceLock<bool> = OnceLock::new();
    *can.get_or_init(|| unsafe { IsProcessorFeaturePresent(PROCESSOR_FEATURE_ID(40) /* PF_AVX2_INSTRUCTIONS_AVAILABLE */).as_bool() && GetEnvironmentVariableW(windows::core::w!("RUSTYBAR_NARROW"), None) == 0 }) // for tests
}
#[target_feature(enable = "avx2")]
unsafe fn blendWide(to: *mut u32, below: *const u32, above: *const u32, n: i32) -> i32 {
    let (full, one, zero) = (_mm256_set1_epi16(255), _mm256_set1_epi16(128), _mm256_setzero_si256());
    let mut i = 0;
    while i + 8 <= n {
        let a = _mm256_loadu_si256(above.offset(i as isize) as *const __m256i);
        let mut b = _mm256_loadu_si256(below.offset(i as isize) as *const __m256i);
        if _mm256_testz_si256(a, a) == 0 {
            let (al, ah) = (_mm256_unpacklo_epi8(a, zero), _mm256_unpackhi_epi8(a, zero));
            let kl = _mm256_sub_epi16(full, _mm256_shufflehi_epi16::<0xFF>(_mm256_shufflelo_epi16::<0xFF>(al)));
            let kh = _mm256_sub_epi16(full, _mm256_shufflehi_epi16::<0xFF>(_mm256_shufflelo_epi16::<0xFF>(ah)));
            let mut l = _mm256_add_epi16(_mm256_mullo_epi16(_mm256_unpacklo_epi8(b, zero), kl), one);
            let mut h = _mm256_add_epi16(_mm256_mullo_epi16(_mm256_unpackhi_epi8(b, zero), kh), one);
            l = _mm256_add_epi16(al, _mm256_srli_epi16::<8>(_mm256_add_epi16(l, _mm256_srli_epi16::<8>(l))));
            h = _mm256_add_epi16(ah, _mm256_srli_epi16::<8>(_mm256_add_epi16(h, _mm256_srli_epi16::<8>(h))));
            b = _mm256_packus_epi16(l, h);
        }
        _mm256_storeu_si256(to.offset(i as isize) as *mut __m256i, b);
        i += 8;
    }
    i
}
#[inline(always)]
unsafe fn half(a16: __m128i, b16: __m128i, full: __m128i, one: __m128i) -> __m128i {
    let k = _mm_shufflehi_epi16::<0xFF>(_mm_shufflelo_epi16::<0xFF>(a16));
    let m = _mm_add_epi16(_mm_mullo_epi16(b16, _mm_sub_epi16(full, k)), one);
    _mm_add_epi16(a16, _mm_srli_epi16::<8>(_mm_add_epi16(m, _mm_srli_epi16::<8>(m))))
}
/// to = above over below; to may be below
pub unsafe fn blendOver(to: *mut u32, below: *const u32, above: *const u32, n: i32) {
    let (zero, full, one) = (_mm_setzero_si128(), _mm_set1_epi16(255), _mm_set1_epi16(128));
    let mut i = if n >= 8 && wideSteps() { blendWide(to, below, above, n) } else { 0 };
    while i + 4 <= n {
        let (t, u, o) = (to.offset(i as isize) as *mut __m128i, below.offset(i as isize) as *const __m128i, above.offset(i as isize) as *const __m128i);
        i += 4;
        let a = _mm_loadu_si128(o);
        if _mm_movemask_epi8(_mm_cmpeq_epi32(a, zero)) == 0xFFFF { // nothing there, as in most places
            _mm_storeu_si128(t, _mm_loadu_si128(u));
            continue;
        }
        let b = _mm_loadu_si128(u);
        _mm_storeu_si128(t, _mm_packus_epi16(half(_mm_unpacklo_epi8(a, zero), _mm_unpacklo_epi8(b, zero), full, one),
                                             half(_mm_unpackhi_epi8(a, zero), _mm_unpackhi_epi8(b, zero), full, one)));
    }
    while i < n {
        let (a, b) = (*above.offset(i as isize), *below.offset(i as isize));
        let (k, mut r) = (255 - (a >> 24), 0u32);
        for s in [0, 8, 16, 24] { let m = (b >> s & 255) * k + 128; r |= min(255u32, (a >> s & 255) + ((m + (m >> 8)) >> 8)) << s; }
        *to.offset(i as isize) = r;
        i += 1;
    }
}

fn sameTheme(a: &Theme, b: &Theme) -> bool {
    let x = [a.bg, a.bg2, a.hover, a.active, a.text, a.dim, a.accent, a.flash, a.border, a.badge];
    let y = [b.bg, b.bg2, b.hover, b.active, b.text, b.dim, b.accent, b.flash, b.border, b.badge];
    for i in 0..10 { if x[i].GetValue() != y[i].GetValue() { return false; } }
    a.light == b.light
}

/// std::vector::assign(n, 0): keeps the memory it has
fn zeros(v: &mut Vec<u32>, n: usize) { v.clear(); v.resize(n, 0); }
fn add(spans: &mut Vec<(i32, i32)>, length: i32, lo: i32, hi: i32) { let lo = max(lo, 0); let hi = min(hi, length); if lo < hi { spans.push((lo, hi)); } }
/// One picture over what is in the area: the lambda `add` inside of "What moves behind them"
fn addPicture(l: &mut PictureLayer, layer: &mut Vec<u32>, b: &BarView, a: &ShowArea, name: &WString, lay: &Lay, opacity: i32, t: f64) {
    if name.empty() { return; }
    let Some(p) = l.paint(name, lay, a.w, a.h, b.dpi as i32, b.side(), t) else { return };
    let mut p = p.as_ptr();
    unsafe {
        if opacity < 100 || b.d.corner != 0 || b.d.border != 0 {
            layer.clear();
            layer.extend_from_slice(std::slice::from_raw_parts(p, a.w as usize * a.h as usize));
            fadePixels(&mut layer[..], opacity);
            clipToBar(b, layer.as_mut_ptr(), a.w, a.h);
            p = layer.as_ptr();
        }
        for y in 0..a.h as usize { let to = a.px.add(y * a.stride as usize); blendOver(to, to, p.add(y * a.w as usize), a.w); }
    }
}

impl Drop for BarCanvas { fn drop(&mut self) { self.resize(0, 0); } }
impl BarCanvas {
fn resize(&mut self, w: i32, h: i32) {
    unsafe {
        if !self.dc_.is_invalid() {
            SelectObject(self.dc_, self.old_);
            let _ = DeleteObject(self.bmp_.into());
            let _ = DeleteDC(self.dc_);
            self.dc_ = HDC::default();
            self.out_ = std::ptr::null_mut();
        }
        self.w_ = 0;
        self.h_ = 0;
        if w <= 0 || h <= 0 { return; }
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        self.dc_ = CreateCompatibleDC(None);
        self.bmp_ = CreateDIBSection(Some(self.dc_), &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap_or_default();
        if self.bmp_.is_invalid() { let _ = DeleteDC(self.dc_); self.dc_ = HDC::default(); return; }
        self.old_ = SelectObject(self.dc_, self.bmp_.into());
        self.out_ = bits as *mut u32;
        self.w_ = w;
        self.h_ = h;
        zeros(&mut self.back_, w as usize * h as usize);
        zeros(&mut self.front_, w as usize * h as usize);
        std::ptr::write_bytes(self.out_, 0, w as usize * h as usize);
    }
}

pub fn paint(&mut self, b: &mut BarView, s: &Scene, show: bool) -> RECT {
    let side = b.side();
    let head = headroom(b);
    let thick = if side { b.size.cx } else { b.size.cy };
    let W = if side { thick + head } else { b.space };
    let H = if side { b.space } else { thick + head };
    let mut all = false;
    if W != self.w_ || H != self.h_ { self.resize(W, H); all = true; }
    if self.out_.is_null() { return RECT::default(); }
    let at = lround(b.at as f64);
    let end = max(at + 1, lround((b.at + b.len) as f64));
    let off = if b.d.edge == 0 || b.d.edge == 3 { head } else { 0 };
    let bar = if side { rc(off, at, off + thick, end) } else { rc(at, off, end, off + thick) };
    let moving = movesBehind(&b.d);
    all |= self.dpi_ != b.dpi || self.real_ != b.realLength || !same(&self.design_, &b.d) || !sameTheme(&self.theme_, &b.theme);
    if all || !sameRect(&bar, &self.bar_) { // the background
        self.back_.fill(0);
        let canvas = Bitmap::over(W, H, W * 4, PixelFormat32bppPARGB, self.back_.as_mut_ptr());
        let g = Graphics::fromImage(&canvas);
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
        g.SetPixelOffsetMode(PixelOffsetModeHalf);
        g.TranslateTransform(bar.left as f32, bar.top as f32);
        drawBack(&g, b, sz(bar.right - bar.left, bar.bottom - bar.top), !moving);
        self.bar_ = bar;
        self.design_ = b.d.clone();
        if !moving { self.mix_ = Vec::new(); self.image_ = PictureLayer::new(); self.drawing_ = PictureLayer::new(); self.layer_ = Vec::new(); }
        self.theme_ = b.theme;
        self.dpi_ = b.dpi;
        self.real_ = b.realLength;
        for a in b.acts.iter_mut() { a.drawn = 0; }
        all = true;
    }

    // Which parts of the bar show something else than before
    let length = if side { H } else { W };
    let mut spans: Vec<(i32, i32)> = Vec::new();
    if all || self.dropTarget_ != b.dropTarget { add(&mut spans, length, 0, length); }
    self.dropTarget_ = b.dropTarget;
    for i in 0..b.acts.len() {
        let (mut lo, mut hi) = (0, 0);
        let now = pictureOf(b, &b.acts[i], i as i32, &mut lo, &mut hi);
        let a = &mut b.acts[i];
        if now == a.drawn { continue; }
        if a.drawn != 0 { add(&mut spans, length, a.lo, a.hi); }
        add(&mut spans, length, lo, hi);
        a.drawn = now;
        a.lo = lo;
        a.hi = hi;
    }
    for r in &b.left { add(&mut spans, length, r.0, r.1); } // where a button was that is gone now
    b.left.clear();
    let mark = [b.markAt, b.markLen, b.markIn];
    if mark.map(f32::to_bits) != self.mark_.map(f32::to_bits) {
        for m in [self.mark_, mark] { if m[2] > 0.0 { add(&mut spans, length, m[0] as i32 - 2, (m[0] + m[1]) as i32 + 3); } }
        self.mark_ = mark;
    }
    spans.sort();
    let mut n = 0;
    for i in 1..spans.len() {
        if spans[i].0 <= spans[n].1 + 8 { spans[n].1 = max(spans[n].1, spans[i].1); }
        else { n += 1; spans[n] = spans[i]; }
    }
    if !spans.is_empty() { spans.truncate(n + 1); }

    let front = self.front_.as_mut_ptr();
    if !spans.is_empty() { // the buttons
        let canvas = Bitmap::over(W, H, W * 4, PixelFormat32bppPARGB, front);
        let g = Graphics::fromImage(&canvas);
        for r in &spans {
            for y in (if side { r.0 } else { 0 })..(if side { r.1 } else { H }) {
                unsafe { std::ptr::write_bytes(front.add(y as usize * W as usize + if side { 0 } else { r.0 as usize }), 0, (if side { W } else { r.1 - r.0 }) as usize); }
            }
            g.ResetTransform();
            g.SetClipRect(if side { Rect::new(0, r.0, W, r.1 - r.0) } else { Rect::new(r.0, 0, r.1 - r.0, H) }, CombineModeReplace);
            g.TranslateTransform(if side { off as f32 } else { 0.0 }, if side { 0.0 } else { off as f32 });
            drawInto(&DrawTarget { px: front, stride: W, clip: if side { rc(0, r.0, W, r.1) } else { rc(r.0, 0, r.1, H) } });
            drawItems(&g, b, s, r.0, r.1);
        }
        drawInto(&DrawTarget::default());
    }

    // What answers to the mouse
    let mut fxDirty = RECT::default();
    if b.fxDue || all {
        let (mut lo, mut hi) = (0, 0);
        let (mut now, whole) = (RECT::default(), rc(0, 0, W, H));
        if effectsSpan(b, &mut lo, &mut hi) {
            now = if side { rc(bar.left, max(lo, at), bar.right, min(hi, end)) } else { rc(max(lo, at), bar.top, min(hi, end), bar.bottom) };
            now = intersect(&now, &whole).unwrap_or_default();
        }
        fxDirty = union(&self.fxAt_, &now);
        self.fxAt_ = now;
        let (w, h) = (now.right - now.left, now.bottom - now.top);
        if w > 0 && h > 0 {
            zeros(&mut self.fx_, w as usize * h as usize);
            let part = rc(now.left - bar.left, now.top - bar.top, now.right - bar.left, now.bottom - bar.top);
            let zero = self.fx_.as_mut_ptr().wrapping_offset(-(part.top as isize * w as isize) - part.left as isize);
            paintEffects(b, zero, w, bar.right - bar.left, bar.bottom - bar.top, &part);
            clipToBarPart(b, zero, w, bar.right - bar.left, bar.bottom - bar.top, &part);
        } else { self.fx_ = Vec::new(); }
        b.fxDue = false;
    }
    // One piece of a line of the finished picture
    static line: G<Vec<u32>> = G::new(Vec::new());
    let (out, front, fx, fxAt) = (self.out_, front as *const u32, self.fx_.as_ptr(), self.fxAt_);
    let lay = |under: *const u32, y: i32, x0: i32, x1: i32| unsafe {
        let row = y as isize * W as isize;
        let (out, under, front) = (out.offset(row), under.offset(row), front.offset(row));
        let (l, r) = (max(x0, fxAt.left), min(x1, fxAt.right));
        if l >= r || y < fxAt.top || y >= fxAt.bottom { blendOver(out.offset(x0 as isize), under.offset(x0 as isize), front.offset(x0 as isize), x1 - x0); return; }
        if x0 < l { blendOver(out.offset(x0 as isize), under.offset(x0 as isize), front.offset(x0 as isize), l - x0); }
        let mut line_ = line.get();
        if line_.len() < (r - l) as usize { line_.resize((r - l) as usize, 0); }
        blendOver(line_.as_mut_ptr(), under.offset(l as isize), fx.offset((y - fxAt.top) as isize * (fxAt.right - fxAt.left) as isize + (l - fxAt.left) as isize), r - l);
        blendOver(out.offset(l as isize), line_.as_ptr(), front.offset(l as isize), r - l);
        if r < x1 { blendOver(out.offset(r as isize), under.offset(r as isize), front.offset(r as isize), x1 - r); }
    };

    // What moves behind them
    let mut below = self.back_.as_ptr();
    let (mut dirty, mut ready) = (RECT::default(), RECT::default()); // ready: all of it was just drawn
    let played = b.now * b.d.imageSpeed as f64 / 100.0;
    let same_ = b.d.show == 0 && b.d.rim == 0 && !self.image_.changes(played) && !self.drawing_.changes(b.now); // still the same frames
    if moving && (all || !self.shown_ || (show && !same_)) {
        let whole = rc(0, 0, W, H);
        let area = intersect(&bar, &whole).unwrap_or_default(); // part of the bar can be outside while it changes its length
        let edge = b.d.show == 0 && b.d.rim != 0 && !all && self.shown_ && b.d.image.empty() && b.d.drawing.empty() && self.mix_.len() == self.back_.len();
        let mut pieces = vec![area];
        if b.d.rim != 0 {
            let mut lit = Vec::new();
            for r in rimAreas(b, area.right - area.left, area.bottom - area.top, b.now) {
                if let Some(r) = intersect(&rc(r.left + area.left, r.top + area.top, r.right + area.left, r.bottom + area.top), &area) { lit.push(r); }
            }
            if edge { // only the light along the edge moves: where it was and where it is
                pieces = std::mem::take(&mut self.rim_.lit);
                for r in &lit { joinRect(&mut pieces, *r); }
            }
            self.rim_.lit = lit;
        }
        if all || self.mix_.len() != self.back_.len() { self.mix_.clone_from(&self.back_); }
        else {
            for r in &pieces { for y in r.top..r.bottom {
                let from = y as usize * W as usize + r.left as usize;
                unsafe { std::ptr::copy_nonoverlapping(self.back_.as_ptr().add(from), self.mix_.as_mut_ptr().add(from), (r.right - r.left) as usize); }
            } }
        }
        let a = ShowArea { px: self.mix_.as_mut_ptr().wrapping_add(area.top as usize * W as usize + area.left as usize), stride: W, w: area.right - area.left, h: area.bottom - area.top };
        if a.w > 0 && a.h > 0 {
            addPicture(&mut self.image_, &mut self.layer_, b, &a, &b.d.image, &layOf(b), b.d.imageOpacity, played);
            if b.d.show != 0 { paintShow(b, &a, b.now); }
            addPicture(&mut self.drawing_, &mut self.layer_, b, &a, &b.d.drawing, &layOfDrawing(b), b.d.drawingOpacity, b.now);
            if b.d.rim != 0 { paintRim(b, &a, b.now, &mut self.rim_); }
        }
        for r in &pieces { for y in r.top..r.bottom { lay(self.mix_.as_ptr(), y, r.left, r.right); } dirty = union(&dirty, r); }
        if pieces.len() == 1 { ready = dirty; }
        self.shown_ = true;
    }
    if moving { below = self.mix_.as_ptr(); }
    for r in &spans {
        let part = if side { rc(0, r.0, W, r.1) } else { rc(r.0, 0, r.1, H) };
        let inside = intersect(&part, &ready).map_or(false, |both| if side { both.top == part.top && both.bottom == part.bottom } else { both.left == part.left && both.right == part.right });
        for y in part.top..part.bottom {
            if inside && !side && y >= ready.top && y < ready.bottom { continue; } // just done together with what moves
            lay(below, y, part.left, part.right);
        }
        dirty = union(&dirty, &part);
    }
    let mut rest = RECT::default();
    if unsafe { SubtractRect(&mut rest, &fxDirty, &ready) }.as_bool() { // unless it was just done together with what moves
        // The effect may have been drawn on a larger picture than this one. C++ writes past the end of its pixels then; here only what exists is drawn.
        for y in rest.top..min(rest.bottom, H) { lay(below, y, rest.left, min(rest.right, W)); }
        dirty = union(&dirty, &rest);
    }
    dirty
}
}
