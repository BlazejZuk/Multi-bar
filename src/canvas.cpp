// The picture of one bar. It has three layers: the background, what moves on it, and the buttons.
// Each is drawn only when it changes, and only where it changes, so that a button under the mouse
// costs next to nothing even on a bar that is 4000 pixels long.
#include "design.h"
#include <cmath>
#include <cstring>
#include <immintrin.h>
using namespace Gdiplus;

bool wideSteps() {
    static const bool can = IsProcessorFeaturePresent(40 /* PF_AVX2_INSTRUCTIONS_AVAILABLE */) && !GetEnvironmentVariableW(L"MULTIBAR_NARROW", nullptr, 0);   // for tests
    return can;
}
WIDE static int blendWide(unsigned* to, const unsigned* below, const unsigned* above, int n) {
    const __m256i full = _mm256_set1_epi16(255), one = _mm256_set1_epi16(128), zero = _mm256_setzero_si256();
    int i = 0;
    for (; i + 8 <= n; i += 8) {
        __m256i a = _mm256_loadu_si256((const __m256i*)(above + i)), b = _mm256_loadu_si256((const __m256i*)(below + i));
        if (!_mm256_testz_si256(a, a)) {
            __m256i al = _mm256_unpacklo_epi8(a, zero), ah = _mm256_unpackhi_epi8(a, zero);
            __m256i kl = _mm256_sub_epi16(full, _mm256_shufflehi_epi16(_mm256_shufflelo_epi16(al, 0xFF), 0xFF)), kh = _mm256_sub_epi16(full, _mm256_shufflehi_epi16(_mm256_shufflelo_epi16(ah, 0xFF), 0xFF));
            __m256i l = _mm256_add_epi16(_mm256_mullo_epi16(_mm256_unpacklo_epi8(b, zero), kl), one), h = _mm256_add_epi16(_mm256_mullo_epi16(_mm256_unpackhi_epi8(b, zero), kh), one);
            l = _mm256_add_epi16(al, _mm256_srli_epi16(_mm256_add_epi16(l, _mm256_srli_epi16(l, 8)), 8));
            h = _mm256_add_epi16(ah, _mm256_srli_epi16(_mm256_add_epi16(h, _mm256_srli_epi16(h, 8)), 8));
            b = _mm256_packus_epi16(l, h);
        }
        _mm256_storeu_si256((__m256i*)(to + i), b);
    }
    return i;
}
void blendOver(unsigned* to, const unsigned* below, const unsigned* above, int n) {
    const __m128i zero = _mm_setzero_si128(), full = _mm_set1_epi16(255), one = _mm_set1_epi16(128);
    int i = n >= 8 && wideSteps() ? blendWide(to, below, above, n) : 0;
    for (; i + 4 <= n; i += 4) {
        __m128i a = _mm_loadu_si128((const __m128i*)(above + i));
        if (_mm_movemask_epi8(_mm_cmpeq_epi32(a, zero)) == 0xFFFF) {   // nothing there, as in most places
            _mm_storeu_si128((__m128i*)(to + i), _mm_loadu_si128((const __m128i*)(below + i)));
            continue;
        }
        __m128i b = _mm_loadu_si128((const __m128i*)(below + i));
        auto half = [&](__m128i a16, __m128i b16) {
            __m128i k = _mm_shufflehi_epi16(_mm_shufflelo_epi16(a16, 0xFF), 0xFF);
            __m128i m = _mm_add_epi16(_mm_mullo_epi16(b16, _mm_sub_epi16(full, k)), one);
            return _mm_add_epi16(a16, _mm_srli_epi16(_mm_add_epi16(m, _mm_srli_epi16(m, 8)), 8));
        };
        _mm_storeu_si128((__m128i*)(to + i), _mm_packus_epi16(half(_mm_unpacklo_epi8(a, zero), _mm_unpacklo_epi8(b, zero)),
                                                             half(_mm_unpackhi_epi8(a, zero), _mm_unpackhi_epi8(b, zero))));
    }
    for (; i < n; i++) {
        unsigned a = above[i], b = below[i], k = 255 - (a >> 24), r = 0;
        for (int s = 0; s < 32; s += 8) { unsigned m = (b >> s & 255) * k + 128; r |= min(255u, (a >> s & 255) + ((m + (m >> 8)) >> 8)) << s; }
        to[i] = r;
    }
}

BarCanvas::~BarCanvas() { resize(0, 0); }
void BarCanvas::resize(int w, int h) {
    if (dc_) {
        SelectObject(dc_, old_);
        DeleteObject(bmp_);
        DeleteDC(dc_);
        dc_ = nullptr;
        out_ = nullptr;
    }
    w_ = h_ = 0;
    if (w <= 0 || h <= 0) return;
    BITMAPINFO bi = {};
    bi.bmiHeader = {sizeof(BITMAPINFOHEADER), w, -h, 1, 32, BI_RGB, 0, 0, 0, 0, 0};
    void* bits = nullptr;
    dc_ = CreateCompatibleDC(nullptr);
    bmp_ = CreateDIBSection(dc_, &bi, DIB_RGB_COLORS, &bits, nullptr, 0);
    if (!bmp_) { DeleteDC(dc_); dc_ = nullptr; return; }
    old_ = SelectObject(dc_, bmp_);
    out_ = (unsigned*)bits;
    w_ = w;
    h_ = h;
    back_.assign((size_t)w * h, 0);
    front_.assign((size_t)w * h, 0);
    memset(out_, 0, (size_t)w * h * 4);
}

static bool sameTheme(const Theme& a, const Theme& b) {
    const Color *x[] = {&a.bg, &a.bg2, &a.hover, &a.active, &a.text, &a.dim, &a.accent, &a.flash, &a.border, &a.badge};
    const Color *y[] = {&b.bg, &b.bg2, &b.hover, &b.active, &b.text, &b.dim, &b.accent, &b.flash, &b.border, &b.badge};
    for (int i = 0; i < 10; i++) if (x[i]->GetValue() != y[i]->GetValue()) return false;
    return a.light == b.light;
}

RECT BarCanvas::paint(BarView& b, const Scene& s, bool show) {
    bool side = b.side();
    int head = headroom(b), thick = side ? b.size.cx : b.size.cy, W = side ? thick + head : b.space, H = side ? b.space : thick + head;
    bool all = false;
    if (W != w_ || H != h_) { resize(W, H); all = true; }
    if (!out_) return {};
    int at = (int)std::lround(b.at), end = max(at + 1, (int)std::lround(b.at + b.len)), off = b.d.edge == 0 || b.d.edge == 3 ? head : 0;
    RECT bar = side ? RECT{off, at, off + thick, end} : RECT{at, off, end, off + thick};
    bool moving = movesBehind(b.d);
    all |= dpi_ != b.dpi || real_ != b.realLength || !same(design_, b.d) || !sameTheme(theme_, b.theme);
    if (all || !sameRect(bar, bar_)) {   // the background
        std::fill(back_.begin(), back_.end(), 0);
        Bitmap canvas(W, H, W * 4, PixelFormat32bppPARGB, (BYTE*)back_.data());
        Graphics g(&canvas);
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
        g.SetPixelOffsetMode(PixelOffsetModeHalf);
        g.TranslateTransform((float)bar.left, (float)bar.top);
        drawBack(g, b, {bar.right - bar.left, bar.bottom - bar.top}, !moving);
        bar_ = bar;
        design_ = b.d;
        if (!moving) { mix_ = std::vector<unsigned>(); image_ = PictureLayer(); drawing_ = PictureLayer(); layer_ = std::vector<unsigned>(); }
        theme_ = b.theme;
        dpi_ = b.dpi;
        real_ = b.realLength;
        for (auto& a : b.acts) a.drawn = 0;
        all = true;
    }

    // Which parts of the bar show something else than before
    int length = side ? H : W;
    std::vector<std::pair<int, int>> spans;
    auto add = [&](int lo, int hi) { lo = max(lo, 0); hi = min(hi, length); if (lo < hi) spans.push_back({lo, hi}); };
    if (all || dropTarget_ != b.dropTarget) add(0, length);
    dropTarget_ = b.dropTarget;
    for (size_t i = 0; i < b.acts.size(); i++) {
        Act& a = b.acts[i];
        int lo, hi;
        unsigned long long now = pictureOf(b, a, (int)i, lo, hi);
        if (now == a.drawn) continue;
        if (a.drawn) add(a.lo, a.hi);
        add(lo, hi);
        a.drawn = now;
        a.lo = lo;
        a.hi = hi;
    }
    for (auto& r : b.left) add(r.first, r.second);   // where a button was that is gone now
    b.left.clear();
    float mark[3] = {b.markAt, b.markLen, b.markIn};
    if (memcmp(mark, mark_, sizeof mark)) {
        for (auto m : {mark_, mark}) if (m[2] > 0) add((int)m[0] - 2, (int)(m[0] + m[1]) + 3);
        memcpy(mark_, mark, sizeof mark);
    }
    std::sort(spans.begin(), spans.end());
    size_t n = 0;
    for (size_t i = 1; i < spans.size(); i++) {
        if (spans[i].first <= spans[n].second + 8) spans[n].second = max(spans[n].second, spans[i].second);
        else spans[++n] = spans[i];
    }
    if (!spans.empty()) spans.resize(n + 1);

    if (!spans.empty()) {   // the buttons
        Bitmap canvas(W, H, W * 4, PixelFormat32bppPARGB, (BYTE*)front_.data());
        Graphics g(&canvas);
        for (auto& r : spans) {
            for (int y = side ? r.first : 0; y < (side ? r.second : H); y++) memset(&front_[(size_t)y * W + (side ? 0 : r.first)], 0, (side ? W : r.second - r.first) * 4);
            g.ResetTransform();
            g.SetClip(side ? Rect(0, r.first, W, r.second - r.first) : Rect(r.first, 0, r.second - r.first, H));
            g.TranslateTransform(side ? (float)off : 0, side ? 0 : (float)off);
            drawInto({front_.data(), W, side ? RECT{0, r.first, W, r.second} : RECT{r.first, 0, r.second, H}});
            drawItems(g, b, s, r.first, r.second);
        }
        drawInto({});
    }

    // What answers to the mouse
    RECT fxDirty = {};
    if (b.fxDue || all) {
        int lo = 0, hi = 0;
        RECT now = {}, whole = {0, 0, W, H};
        if (effectsSpan(b, lo, hi)) {
            now = side ? RECT{bar.left, max(lo, at), bar.right, min(hi, end)} : RECT{max(lo, at), bar.top, min(hi, end), bar.bottom};
            if (!IntersectRect(&now, &now, &whole)) now = {};
        }
        UnionRect(&fxDirty, &fxAt_, &now);
        fxAt_ = now;
        int w = now.right - now.left, h = now.bottom - now.top;
        if (w > 0 && h > 0) {
            fx_.assign((size_t)w * h, 0);
            RECT part = now;
            OffsetRect(&part, -bar.left, -bar.top);
            unsigned* zero = fx_.data() - (ptrdiff_t)part.top * w - part.left;
            paintEffects(b, zero, w, bar.right - bar.left, bar.bottom - bar.top, part);
            clipToBar(b, zero, w, bar.right - bar.left, bar.bottom - bar.top, part);
        } else fx_ = std::vector<unsigned>();
        b.fxDue = false;
    }
    // One piece of a line of the finished picture
    static std::vector<unsigned> line;
    auto lay = [&](const unsigned* under, int y, int x0, int x1) {
        size_t row = (size_t)y * W;
        int l = max(x0, (int)fxAt_.left), r = min(x1, (int)fxAt_.right);
        if (l >= r || y < fxAt_.top || y >= fxAt_.bottom) { blendOver(out_ + row + x0, under + row + x0, &front_[row] + x0, x1 - x0); return; }
        if (x0 < l) blendOver(out_ + row + x0, under + row + x0, &front_[row] + x0, l - x0);
        line.resize(max(line.size(), (size_t)(r - l)));
        blendOver(line.data(), under + row + l, &fx_[(size_t)(y - fxAt_.top) * (fxAt_.right - fxAt_.left) + l - fxAt_.left], r - l);
        blendOver(out_ + row + l, line.data(), &front_[row] + l, r - l);
        if (r < x1) blendOver(out_ + row + r, under + row + r, &front_[row] + r, x1 - r);
    };

    // What moves behind them
    const unsigned* below = back_.data();
    RECT dirty = {};
    double played = b.now * b.d.imageSpeed / 100;
    bool same_ = !b.d.show && !b.d.rim && !image_.changes(played) && !drawing_.changes(b.now);   // still the same frames
    if (moving && (all || !shown_ || (show && !same_))) {
        RECT in = {}, whole = {0, 0, W, H};
        IntersectRect(&in, &bar, &whole);   // part of the bar can be outside while it changes its length
        RECT area = in;
        bool edge = !b.d.show && b.d.rim && !all && shown_ && b.d.image.empty() && b.d.drawing.empty() && mix_.size() == back_.size();
        if (edge) {   // only the light along the edge moves
            RECT r = rimArea(b, in.right - in.left, in.bottom - in.top);
            OffsetRect(&r, in.left, in.top);
            in = r;
        }
        if (all || mix_.size() != back_.size()) mix_ = back_;
        else for (int y = in.top; y < in.bottom; y++) memcpy(&mix_[(size_t)y * W + in.left], &back_[(size_t)y * W + in.left], (in.right - in.left) * 4);
        ShowArea a = {&mix_[(size_t)area.top * W + area.left], W, (int)(area.right - area.left), (int)(area.bottom - area.top)};
        if (a.w > 0 && a.h > 0) {
            auto add = [&](PictureLayer& l, const std::wstring& name, const Lay& lay, int opacity, double t) {
                const unsigned* p = name.empty() ? nullptr : l.paint(name, lay, a.w, a.h, b.dpi, side, t);
                if (!p) return;
                if (opacity < 100 || b.d.corner || b.d.border) {
                    layer_.assign(p, p + (size_t)a.w * a.h);
                    fadePixels(layer_.data(), layer_.size(), opacity);
                    clipToBar(b, layer_.data(), a.w, a.h);
                    p = layer_.data();
                }
                for (int y = 0; y < a.h; y++) blendOver(a.px + (size_t)y * W, a.px + (size_t)y * W, p + (size_t)y * a.w, a.w);
            };
            add(image_, b.d.image, layOf(b), b.d.imageOpacity, played);
            if (b.d.show) paintShow(b, a, b.now);
            add(drawing_, b.d.drawing, layOfDrawing(b), b.d.drawingOpacity, b.now);
            if (b.d.rim) paintRim(b, a, b.now);
        }
        for (int y = in.top; y < in.bottom; y++) lay(mix_.data(), y, in.left, in.right);
        dirty = in;
        shown_ = true;
    }
    if (moving) below = mix_.data();
    const RECT ready = dirty;
    for (auto& r : spans) {
        RECT part = side ? RECT{0, r.first, W, r.second} : RECT{r.first, 0, r.second, H};
        RECT both;
        bool inside = IntersectRect(&both, &part, &ready) && (side ? both.top == part.top && both.bottom == part.bottom : both.left == part.left && both.right == part.right);
        for (int y = part.top; y < part.bottom; y++) {
            if (inside && !side && y >= ready.top && y < ready.bottom) continue;   // just done together with what moves
            lay(below, y, part.left, part.right);
        }
        RECT sum;
        UnionRect(&sum, &dirty, &part);
        dirty = sum;
    }
    RECT rest;
    if (SubtractRect(&rest, &fxDirty, &ready)) {   // unless it was just done together with what moves
        for (int y = rest.top; y < rest.bottom; y++) lay(below, y, rest.left, rest.right);
        RECT sum;
        UnionRect(&sum, &dirty, &rest);
        dirty = sum;
    }
    return dirty;
}
