// What everything that moves on a bar is drawn with: colours, dots, streaks, soft fields and hills.
// It writes premultiplied pixels straight into a picture. Used by show.cpp, follow.cpp and clicks.cpp.
#pragma once
#include "design.h"
#include <cmath>
#include <cstring>
#include <immintrin.h>

struct Tone { float r, g, b; };   // 0 to 1
inline Tone tone(const Gdiplus::Color& c) { return {c.GetR() / 255.0f, c.GetG() / 255.0f, c.GetB() / 255.0f}; }
inline Tone mix(const Tone& a, const Tone& b, float k) { return {a.r + (b.r - a.r) * k, a.g + (b.g - a.g) * k, a.b + (b.b - a.b) * k}; }
inline float wave(float x) {   // a sine, near enough and fast
    x *= 0.15915494f;
    x -= (float)(int)x;
    if (x < 0) x += 1;
    float s = x < 0.5f ? 1.0f : -1.0f;
    if (x >= 0.5f) x -= 0.5f;
    x = x * 4 - 1;             // -1 to 1 over half a turn
    float y = 1 - x * x;
    return s * (0.775f * y + 0.225f * y * y);
}
inline float half(float x) { return 0.5f + 0.5f * wave(x); }
inline float clamp01(float x) { return x < 0 ? 0 : x > 1 ? 1 : x; }
inline float smooth(float x) { x = clamp01(x); return x * x * (3 - 2 * x); }
inline float chance(int i, int k) {   // always the same number from 0 to 1 for the same i and k
    unsigned h = (unsigned)i * 374761393u + (unsigned)k * 668265263u;
    h = (h ^ (h >> 13)) * 1274126177u;
    return ((h ^ (h >> 16)) & 0xFFFFFF) / 16777216.0f;
}
inline Tone rainbow(float h) {
    h -= std::floor(h);
    auto part = [&](float o) { float x = h * 6 + o; x -= std::floor(x / 6) * 6; return clamp01(std::fabs(x - 3) - 1); };
    return {part(0), part(4), part(2)};
}
inline Tone turned(const Tone& c, float by) {   // the same brightness, another hue
    float hi = max(c.r, max(c.g, c.b)), lo = min(c.r, min(c.g, c.b)), d = hi - lo, h = 0;
    if (d < 0.05f) return {c.r * 0.55f, c.g * 0.75f, c.b};
    if (hi == c.r) h = (c.g - c.b) / d / 6; else if (hi == c.g) h = (c.b - c.r) / d / 6 + 1 / 3.0f; else h = (c.r - c.g) / d / 6 + 2 / 3.0f;
    Tone n = rainbow(h + by);
    return {lo + n.r * d, lo + n.g * d, lo + n.b * d};
}

struct Stage {
    unsigned* px;
    int stride, w, h;
    bool side;
    int edge;
    float u, t, power;
    Tone one, two;
    bool light;
    float mouse, near_;   // along the bar, and 0 to 1 for how much it counts
    RECT clip;            // the pixels that dots and streaks may touch
    float touch(float x, float reach = 90) const {   // 1 at the mouse, 0 at that distance from it
        float d = (x - mouse) / reach;
        d = 1 - d * d;
        return near_ > 0 && d > 0 ? near_ * d * d : 0;
    }
    int length() const { return side ? h : w; }
    int thick() const { return side ? w : h; }
    // along the bar, and away from the screen edge
    unsigned& at(int along, int up) const {
        int x = side ? edge == 2 ? up : w - 1 - up : along, y = side ? along : edge == 0 ? h - 1 - up : up;
        return px[(size_t)y * stride + x];
    }
};
inline void put(unsigned& d, const Tone& c, float a) {
    if (a <= 0.002f) return;
    int A = (int)(a * 255 + 0.5f), k = 255 - A;
    unsigned v = d;
    auto part = [&](int s, float c) { return (unsigned)(((v >> s & 255) * k + (int)(c * 255) * A + 127) / 255) << s; };
    d = part(0, c.b) | part(8, c.g) | part(16, c.r) | (((v >> 24) * k + 255 * A + 127) / 255) << 24;
}
// Eight points of a line at a time. a: how much of the colour, as for put; in: which of them there are.
WIDE inline __m256i eightOf(int left) { return left >= 8 ? _mm256_set1_epi32(-1) : _mm256_cmpgt_epi32(_mm256_set1_epi32(left), _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7)); }
WIDE inline __m256i eightTimes(const Tone& c) { return _mm256_unpacklo_epi8(_mm256_set1_epi32((int)(255u << 24 | (unsigned)(int)(c.r * 255) << 16 | (unsigned)(int)(c.g * 255) << 8 | (unsigned)(int)(c.b * 255))), _mm256_setzero_si256()); }
WIDE inline void putEight(unsigned* p, __m256i in, __m256i colour, __m256 a) {
    const __m256i none = _mm256_setzero_si256(), full = _mm256_set1_epi16(255), half_ = _mm256_set1_epi16(127), one = _mm256_set1_epi16(1);
    a = _mm256_and_ps(a, _mm256_cmp_ps(a, _mm256_set1_ps(0.002f), _CMP_GT_OQ));
    __m256i k = _mm256_and_si256(in, _mm256_mullo_epi32(_mm256_cvttps_epi32(_mm256_add_ps(_mm256_mul_ps(a, _mm256_set1_ps(255)), _mm256_set1_ps(0.5f))), _mm256_set1_epi32(0x01010101)));
    if (_mm256_testz_si256(k, k)) return;
    __m256i u = _mm256_maskload_epi32((const int*)p, in), kl = _mm256_unpacklo_epi8(k, none), kh = _mm256_unpackhi_epi8(k, none);
    __m256i l = _mm256_add_epi16(_mm256_add_epi16(_mm256_mullo_epi16(colour, kl), _mm256_mullo_epi16(_mm256_unpacklo_epi8(u, none), _mm256_sub_epi16(full, kl))), half_);
    __m256i h = _mm256_add_epi16(_mm256_add_epi16(_mm256_mullo_epi16(colour, kh), _mm256_mullo_epi16(_mm256_unpackhi_epi8(u, none), _mm256_sub_epi16(full, kh))), half_);
    l = _mm256_srli_epi16(_mm256_add_epi16(_mm256_add_epi16(l, one), _mm256_srli_epi16(l, 8)), 8);   // divided by 255, exactly
    h = _mm256_srli_epi16(_mm256_add_epi16(_mm256_add_epi16(h, one), _mm256_srli_epi16(h, 8)), 8);
    _mm256_maskstore_epi32((int*)p, in, _mm256_packus_epi16(l, h));
}
WIDE inline void dotWide(const Stage& s, float x, float y, float r, const Tone& c, float a, bool soft, int x0, int x1, int y0, int y1) {   // the same as below
    const __m256 zero = _mm256_setzero_ps(), one = _mm256_set1_ps(1), all = _mm256_set1_ps(a), R = _mm256_set1_ps(r), by = _mm256_set1_ps(1 / (r * r));
    const __m256i colour = eightTimes(c);
    for (int j = y0; j <= y1; j++) {
        float dy = j + 0.5f - y;
        unsigned* p = s.px + (ptrdiff_t)j * s.stride;
        for (int i = x0; i <= x1; i += 8) {
            __m256 dx = _mm256_add_ps(_mm256_set1_ps(i + 0.5f - x), _mm256_setr_ps(0, 1, 2, 3, 4, 5, 6, 7)), d2 = _mm256_add_ps(_mm256_mul_ps(dx, dx), _mm256_set1_ps(dy * dy)), k;
            if (soft) { k = _mm256_max_ps(zero, _mm256_sub_ps(one, _mm256_mul_ps(d2, by))); k = _mm256_mul_ps(k, k); }
            else k = _mm256_min_ps(one, _mm256_max_ps(zero, _mm256_sub_ps(R, _mm256_sqrt_ps(d2))));
            putEight(p + i, eightOf(x1 + 1 - i), colour, _mm256_mul_ps(all, k));
        }
    }
}
WIDE inline void streakWide(const Stage& s, float x0, float y0, float dx, float dy, float len2, float r, const Tone& c, float a0, float a1, bool ends, int l, int e, int t, int b) {
    const __m256 zero = _mm256_setzero_ps(), one = _mm256_set1_ps(1), R = _mm256_set1_ps(r), X = _mm256_set1_ps(dx), Y = _mm256_set1_ps(dy), from = _mm256_set1_ps(a0), more = _mm256_set1_ps(a1 - a0), by = _mm256_set1_ps(1 / len2);
    const __m256i colour = eightTimes(c);
    for (int j = t; j <= b; j++) {
        __m256 py = _mm256_set1_ps(j + 0.5f - y0);
        unsigned* p = s.px + (ptrdiff_t)j * s.stride;
        for (int i = l; i <= e; i += 8) {
            __m256 px = _mm256_add_ps(_mm256_set1_ps(i + 0.5f - x0), _mm256_setr_ps(0, 1, 2, 3, 4, 5, 6, 7));
            __m256 along = _mm256_mul_ps(_mm256_add_ps(_mm256_mul_ps(px, X), _mm256_mul_ps(py, Y)), by), k = _mm256_min_ps(one, _mm256_max_ps(zero, along));
            __m256 qx = _mm256_sub_ps(px, _mm256_mul_ps(k, X)), qy = _mm256_sub_ps(py, _mm256_mul_ps(k, Y)), d = _mm256_sqrt_ps(_mm256_add_ps(_mm256_mul_ps(qx, qx), _mm256_mul_ps(qy, qy)));
            __m256 a = _mm256_mul_ps(_mm256_add_ps(from, _mm256_mul_ps(more, k)), _mm256_min_ps(one, _mm256_max_ps(zero, _mm256_sub_ps(R, d))));
            if (!ends) a = _mm256_and_ps(a, _mm256_and_ps(_mm256_cmp_ps(along, _mm256_set1_ps(-0.02f), _CMP_GE_OQ), _mm256_cmp_ps(along, one, _CMP_LT_OQ)));
            putEight(p + i, eightOf(e + 1 - i), colour, a);
        }
    }
}
inline void dot(const Stage& s, float x, float y, float r, const Tone& c, float a, bool soft) {   // x, y in pixels
    int x0 = max((int)s.clip.left, (int)std::floor(x - r)), x1 = min((int)s.clip.right - 1, (int)std::ceil(x + r)), y0 = max((int)s.clip.top, (int)std::floor(y - r)), y1 = min((int)s.clip.bottom - 1, (int)std::ceil(y + r));
    if (x0 > x1 || y0 > y1) return;
    if (wideSteps() && r > 0) { dotWide(s, x, y, r, c, a, soft, x0, x1, y0, y1); return; }
    for (int j = y0; j <= y1; j++)
        for (int i = x0; i <= x1; i++) {
            float dx = i + 0.5f - x, dy = j + 0.5f - y, d2 = dx * dx + dy * dy;
            if (soft) { float k = 1 - d2 / (r * r); if (k > 0) put(s.px[(size_t)j * s.stride + i], c, a * k * k); }
            else { float k = clamp01(r - std::sqrt(d2)); put(s.px[(size_t)j * s.stride + i], c, a * k); }
        }
}
inline void streak(const Stage& s, float x0, float y0, float x1, float y1, float thick, const Tone& c, float a0, float a1, bool ends = true) {   // ends: round; without them the next piece can go on where this one stops
    float dx = x1 - x0, dy = y1 - y0, len2 = max(0.01f, dx * dx + dy * dy), r = thick / 2 + 0.5f;
    int l = max((int)s.clip.left, (int)(min(x0, x1) - r)), e = min((int)s.clip.right - 1, (int)(max(x0, x1) + r)), t = max((int)s.clip.top, (int)(min(y0, y1) - r)), b = min((int)s.clip.bottom - 1, (int)(max(y0, y1) + r));
    if (l > e || t > b) return;
    if (wideSteps()) { streakWide(s, x0, y0, dx, dy, len2, r, c, a0, a1, ends, l, e, t, b); return; }
    for (int j = t; j <= b; j++)
        for (int i = l; i <= e; i++) {
            float px = i + 0.5f - x0, py = j + 0.5f - y0, along = (px * dx + py * dy) / len2, k = clamp01(along), qx = px - k * dx, qy = py - k * dy;
            if (ends || (along >= -0.02f && along < 1)) put(s.px[(size_t)j * s.stride + i], c, (a0 + (a1 - a0) * k) * clamp01(r - std::sqrt(qx * qx + qy * qy)));
        }
}

// One line along the bar in one colour; a: how much of it at each point
inline void row(const Stage& s, int up, const BYTE* a, const Tone& c) {
    int n = s.length();
    if (up < 0 || up >= s.thick()) return;
    if (s.side) { for (int i = 0; i < n; i++) if (a[i]) put(s.at(i, up), c, a[i] / 255.0f); return; }
    unsigned* p = &s.at(0, up);
    const __m128i zero = _mm_setzero_si128(), full = _mm_set1_epi16(255), half_ = _mm_set1_epi16(128), by = _mm_set1_epi16(257);
    short b = (short)(c.b * 255 + 0.5f), g = (short)(c.g * 255 + 0.5f), r = (short)(c.r * 255 + 0.5f);
    const __m128i colour = _mm_setr_epi16(b, g, r, 255, b, g, r, 255);
    int i = 0;
    for (; i + 4 <= n; i += 4) {
        int four;
        memcpy(&four, a + i, 4);
        if (!four) continue;
        __m128i k = _mm_unpacklo_epi8(_mm_cvtsi32_si128(four), zero), d = _mm_loadu_si128((const __m128i*)(p + i));
        k = _mm_unpacklo_epi16(k, k);
        auto two = [&](__m128i a2, __m128i d2) {
            __m128i x = _mm_add_epi16(_mm_mullo_epi16(colour, a2), _mm_mullo_epi16(d2, _mm_sub_epi16(full, a2)));
            return _mm_mulhi_epu16(_mm_add_epi16(x, half_), by);
        };
        _mm_storeu_si128((__m128i*)(p + i), _mm_packus_epi16(two(_mm_unpacklo_epi32(k, k), _mm_unpacklo_epi8(d, zero)), two(_mm_unpackhi_epi32(k, k), _mm_unpackhi_epi8(d, zero))));
    }
    for (; i < n; i++) if (a[i]) put(p[i], c, a[i] / 255.0f);
}

// Lays a line of colours, in 64ths and premultiplied, over the picture, and moves them on by a step for the next line
static const short kGrain[2][16] = {{8, 8, 8, 8, 40, 40, 40, 40, 8, 8, 8, 8, 40, 40, 40, 40}, {56, 56, 56, 56, 24, 24, 24, 24, 56, 56, 56, 56, 24, 24, 24, 24}};   // hides the steps between nearly equal colours
WIDE inline int layLineWide(unsigned* p, short* now, const short* step, int n, int odd) {
    const __m256i dots = _mm256_loadu_si256((const __m256i*)kGrain[odd]), full = _mm256_set1_epi16(255), rest = _mm256_set1_epi16(128);
    int i = 0;
    for (; i + 4 <= n; i += 4) {
        __m256i v = _mm256_loadu_si256((const __m256i*)(now + i * 4)), c = _mm256_srli_epi16(_mm256_max_epi16(_mm256_add_epi16(v, dots), _mm256_setzero_si256()), 6);   // rounding can take it a little below nothing
        _mm256_storeu_si256((__m256i*)(now + i * 4), _mm256_add_epi16(v, _mm256_loadu_si256((const __m256i*)(step + i * 4))));
        __m256i k = _mm256_sub_epi16(full, _mm256_shufflehi_epi16(_mm256_shufflelo_epi16(c, 0xFF), 0xFF));
        __m256i m = _mm256_add_epi16(_mm256_mullo_epi16(_mm256_cvtepu8_epi16(_mm_loadu_si128((const __m128i*)(p + i))), k), rest);
        c = _mm256_add_epi16(c, _mm256_srli_epi16(_mm256_add_epi16(m, _mm256_srli_epi16(m, 8)), 8));
        _mm_storeu_si128((__m128i*)(p + i), _mm_packus_epi16(_mm256_castsi256_si128(c), _mm256_extracti128_si256(c, 1)));
    }
    return i;
}
inline void layLine(unsigned* p, short* now, const short* step, int n, int odd) {
    int i = wideSteps() ? layLineWide(p, now, step, n, odd) : 0;
    const __m128i dots = _mm_loadu_si128((const __m128i*)kGrain[odd]), full = _mm_set1_epi16(255), rest = _mm_set1_epi16(128), zero = _mm_setzero_si128();
    for (; i < n; i += 2) {
        bool two = i + 1 < n;
        __m128i v = _mm_loadu_si128((const __m128i*)(now + i * 4)), c = _mm_srli_epi16(_mm_max_epi16(_mm_add_epi16(v, dots), zero), 6);
        _mm_storeu_si128((__m128i*)(now + i * 4), _mm_add_epi16(v, _mm_loadu_si128((const __m128i*)(step + i * 4))));
        __m128i k = _mm_sub_epi16(full, _mm_shufflehi_epi16(_mm_shufflelo_epi16(c, 0xFF), 0xFF)), under = two ? _mm_loadl_epi64((const __m128i*)(p + i)) : _mm_cvtsi32_si128((int)p[i]);
        __m128i m = _mm_add_epi16(_mm_mullo_epi16(_mm_unpacklo_epi8(under, zero), k), rest);
        c = _mm_packus_epi16(_mm_add_epi16(c, _mm_srli_epi16(_mm_add_epi16(m, _mm_srli_epi16(m, 8)), 8)), zero);
        if (two) _mm_storel_epi64((__m128i*)(p + i), c); else p[i] = (unsigned)_mm_cvtsi128_si32(c);
    }
}

// A picture worked out for one point in every `cell` pixels, then stretched.
struct Net {
    int cell, w, h;               // points
    std::vector<short>& points;   // blue, green, red and how much, each up to 255 * 64
    Net(const Stage& s, float cellSize) : cell(max(2, (int)(cellSize * s.u + 0.5f))), w(s.w / cell + 2), h(s.h / cell + 2), points(kept()) { points.resize((size_t)w * h * 4); }
    static std::vector<short>& kept() { static std::vector<short> v; return v; }   // drawing happens in one thread only
    int across(const Stage& s) const { return s.side ? w : h; }                    // points away from the edge
    static float up(const Stage& s, float v) { return clamp01(s.edge == 0 ? 1 - v / s.h : s.edge == 1 ? v / s.h : s.edge == 2 ? v / s.w : 1 - v / s.w); }
};
inline void spread(const Stage& s, const Net& net) {
    const int cell = net.cell, gw = net.w, gh = net.h;
    const std::vector<short>& grid = net.points;
    // First every line of points is stretched along x. Then a line of the picture is the one above it plus a small step.
    int most = gw * cell;
    static std::vector<short> wide[2], step;
    static std::vector<char> any;
    any.assign(gh, 0);
    for (int j = 0; j < gh; j++) for (int i = 0; i < gw && !any[j]; i++) any[j] = grid[((size_t)j * gw + i) * 4 + 3] != 0;
    for (auto& v : wide) v.resize((size_t)most * 4);
    step.resize((size_t)most * 4);
    auto stretch = [&](int j, std::vector<short>& to) {
        const short* g = &grid[(size_t)j * gw * 4];
        for (int i = 0; i + 1 < gw; i++, g += 4) {
            __m128i now = _mm_loadl_epi64((const __m128i*)g), by = _mm_sub_epi16(_mm_loadl_epi64((const __m128i*)(g + 4)), now);
            by = _mm_mulhi_epi16(_mm_slli_epi16(by, 1), _mm_set1_epi16((short)(32768 / cell)));
            short* out = &to[(size_t)i * cell * 4];
            for (int x = 0; x < cell; x++) { _mm_storel_epi64((__m128i*)(out + x * 4), now); now = _mm_add_epi16(now, by); }
        }
    };
    int have = -1;   // the line of points that wide[1] holds
    for (int j = 0; j * cell < s.h; j++) {
        if (!any[j] && !any[j + 1]) continue;
        if (have == j) wide[0].swap(wide[1]); else stretch(j, wide[0]);
        stretch(j + 1, wide[1]);
        have = j + 1;
        const short *a = wide[0].data(), *b = wide[1].data();
        const __m128i part = _mm_set1_epi16((short)(32768 / cell));
        for (int i = 0; i < s.w * 4; i += 8) _mm_storeu_si128((__m128i*)&step[i], _mm_mulhi_epi16(_mm_slli_epi16(_mm_sub_epi16(_mm_loadu_si128((const __m128i*)(b + i)), _mm_loadu_si128((const __m128i*)(a + i))), 1), part));
        for (int y = j * cell; y < min(s.h, (j + 1) * cell); y++) layLine(s.px + (size_t)y * s.stride, wide[0].data(), step.data(), s.w, y & 1);
    }
}
// f(along, up, colour) returns how much; up: 0 at the screen edge, 1 at the desktop.
template <class F> void field(const Stage& s, float cellSize, F f) {
    Net net(s, cellSize);
    for (int n = 0, m = net.across(s); n < net.w * net.h; n++) {   // away from the edge first, so that f can keep what depends on the place along the bar
        int i = s.side ? n % m : n / m, j = s.side ? n / m : n % m;
        Tone c = s.one;
        float a = clamp01(f((float)(s.side ? j : i) * net.cell / s.u, Net::up(s, (float)(s.side ? i : j) * net.cell), c)) * 255 * 64;
        short* g = &net.points[((size_t)j * net.w + i) * 4];
        g[0] = (short)(clamp01(c.b) * a);
        g[1] = (short)(clamp01(c.g) * a);
        g[2] = (short)(clamp01(c.r) * a);
        g[3] = (short)a;
    }
    spread(s, net);
}
WIDE inline void hillLine(unsigned* p, const float* h, int n, float up, float slope, float much, float crest, const Tone& c) {   // the wide form of the loop in hills(), and of row()
    const __m256 zero = _mm256_setzero_ps(), one = _mm256_set1_ps(1), at = _mm256_set1_ps(up), sl = _mm256_set1_ps(slope), mu = _mm256_set1_ps(much), more = _mm256_set1_ps(crest), top = _mm256_set1_ps(255);
    const __m256i none = _mm256_setzero_si256(), full = _mm256_set1_epi16(255), half_ = _mm256_set1_epi16(128), by = _mm256_set1_epi16(257), every = _mm256_set1_epi32(0x01010101);
    const __m256i colour = _mm256_unpacklo_epi8(_mm256_set1_epi32((int)(255u << 24 | (unsigned)(c.r * 255 + 0.5f) << 16 | (unsigned)(c.g * 255 + 0.5f) << 8 | (unsigned)(c.b * 255 + 0.5f))), none);
    for (int i = 0; i < n; i += 8) {
        int left = n - i;
        __m256i in = left >= 8 ? _mm256_set1_epi32(-1) : _mm256_cmpgt_epi32(_mm256_set1_epi32(left), _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7));
        __m256 d = _mm256_sub_ps(_mm256_maskload_ps(h + i, in), at), edge = _mm256_max_ps(zero, _mm256_sub_ps(one, _mm256_mul_ps(d, sl)));
        __m256 v = _mm256_mul_ps(_mm256_mul_ps(_mm256_max_ps(zero, _mm256_min_ps(one, d)), mu), _mm256_add_ps(one, _mm256_mul_ps(more, _mm256_mul_ps(edge, edge))));
        __m256i k = _mm256_and_si256(in, _mm256_mullo_epi32(_mm256_cvtps_epi32(_mm256_min_ps(v, top)), every));   // how much, in all four bytes of its pixel
        if (_mm256_testz_si256(k, k)) continue;
        __m256i u = _mm256_maskload_epi32((const int*)p + i, in);
        __m256i kl = _mm256_unpacklo_epi8(k, none), kh = _mm256_unpackhi_epi8(k, none);
        __m256i l = _mm256_add_epi16(_mm256_mullo_epi16(colour, kl), _mm256_mullo_epi16(_mm256_unpacklo_epi8(u, none), _mm256_sub_epi16(full, kl)));
        __m256i g = _mm256_add_epi16(_mm256_mullo_epi16(colour, kh), _mm256_mullo_epi16(_mm256_unpackhi_epi8(u, none), _mm256_sub_epi16(full, kh)));
        l = _mm256_mulhi_epu16(_mm256_add_epi16(l, half_), by);
        g = _mm256_mulhi_epu16(_mm256_add_epi16(g, half_), by);
        _mm256_maskstore_epi32((int*)p + i, in, _mm256_packus_epi16(l, g));
    }
}
// Everything up to a height that changes along the bar, with a brighter crest
template <class F> void hills(const Stage& s, const Tone& c, float a, float crest, F height) {
    int L = s.length(), T = s.thick();
    static std::vector<float> h;
    static std::vector<BYTE> line;
    h.resize(L + 4);
    line.resize(L + 4);
    for (int i = 0; i < L; i += 4) {   // four at a time: straight pieces, too short to see
        float x = height(i / s.u) * s.u, y = height((i + 4) / s.u) * s.u;
        for (int k = 0; k < 4; k++) h[i + k] = x + (y - x) * k / 4;
    }
    float high = *std::max_element(h.begin(), h.begin() + L);
    T = min(T, max(0, (int)std::ceil(high)));   // nothing is above its highest point
    if (!s.side && wideSteps()) {
        for (int up = 0; up < T; up++) hillLine(&s.at(0, up), h.data(), L, (float)up, 1 / (5 * s.u), a * 255, crest, c);
        return;
    }
    const __m128 zero = _mm_setzero_ps(), one = _mm_set1_ps(1), slope = _mm_set1_ps(1 / (5 * s.u)), much = _mm_set1_ps(a * 255), more = _mm_set1_ps(crest), top = _mm_set1_ps(255);
    for (int up = 0; up < T; up++) {
        const __m128 at = _mm_set1_ps((float)up);
        for (int i = 0; i < L; i += 4) {
            __m128 d = _mm_sub_ps(_mm_loadu_ps(&h[i]), at), edge = _mm_max_ps(zero, _mm_sub_ps(one, _mm_mul_ps(d, slope)));
            __m128 v = _mm_mul_ps(_mm_mul_ps(_mm_max_ps(zero, _mm_min_ps(one, d)), much), _mm_add_ps(one, _mm_mul_ps(more, _mm_mul_ps(edge, edge))));
            __m128i w = _mm_cvtps_epi32(_mm_min_ps(v, top));
            int four = _mm_cvtsi128_si32(_mm_packus_epi16(_mm_packs_epi32(w, w), w));
            memcpy(&line[i], &four, 4);
        }
        row(s, up, line.data(), c);
    }
}
WIDE inline void lookUp(unsigned* out, const float* a, const float* b, float k, const unsigned* table, int n) {   // rounds n up to eight
    const __m256 by = _mm256_set1_ps(k), zero = _mm256_setzero_ps(), top = _mm256_set1_ps(255);
    for (int i = 0; i < n; i += 8) {
        __m256 x = _mm256_loadu_ps(a + i), v = _mm256_add_ps(x, _mm256_mul_ps(_mm256_sub_ps(_mm256_loadu_ps(b + i), x), by));
        __m256i some = _mm256_castps_si256(_mm256_cmp_ps(v, zero, _CMP_GT_OQ));
        __m256i at = _mm256_cvttps_epi32(_mm256_max_ps(zero, _mm256_min_ps(top, v)));
        _mm256_storeu_si256((__m256i*)(out + i), _mm256_testz_si256(some, some) ? _mm256_setzero_si256() : _mm256_and_si256(some, _mm256_i32gather_epi32((const int*)table, at, 4)));
    }
}
// Like field(), but sharp: f(along, up) is stretched first and only then turned into a colour, from `from` to `to`
template <class F, class C> void contour(const Stage& s, float cellSize, float from, float to, F f, C colour) {
    int cell = max(2, (int)(cellSize * s.u + 0.5f)), gw = s.w / cell + 2, gh = s.h / cell + 2;
    static std::vector<float> grid;
    grid.resize((size_t)gw * gh);
    for (int j = 0; j < gh; j++)
        for (int i = 0; i < gw; i++) {
            float x = (float)i * cell, y = (float)j * cell;
            grid[(size_t)j * gw + i] = (min(to, f((s.side ? y : x) / s.u, s.edge == 0 ? s.h - y : s.edge == 1 ? y : s.edge == 2 ? x : s.w - x)) - from) * 255 / (to - from);
        }
    unsigned table[256];
    for (int i = 0; i < 256; i++) { table[i] = 0; Tone c = s.one; float a = colour(i / 255.0f, c); put(table[i], c, a); }
    // First every line of points is stretched along x, as in field()
    static std::vector<unsigned> out;
    static std::vector<float> wide[2];
    int most = (gw * cell + 7) / 8 * 8;
    out.resize(most);
    for (auto& v : wide) v.resize(most);
    auto stretch = [&](int j, std::vector<float>& to) {
        const float* g = &grid[(size_t)j * gw];
        for (int i = 0; i + 1 < gw; i++) for (int x = 0; x < cell; x++) to[(size_t)i * cell + x] = g[i] + (g[i + 1] - g[i]) * x / cell;
    };
    stretch(0, wide[1]);
    for (int j = 0; j * cell < s.h; j++) {
        wide[0].swap(wide[1]);
        stretch(j + 1, wide[1]);
        for (int y = j * cell; y < min(s.h, (j + 1) * cell); y++) {
            float k = (float)(y - j * cell) / cell;
            const float *a = wide[0].data(), *b = wide[1].data();
            if (wideSteps()) lookUp(out.data(), a, b, k, table, s.w);
            else for (int x = 0; x < s.w; x++) { float v = a[x] + (b[x] - a[x]) * k; out[x] = v <= 0 ? 0 : table[v >= 255 ? 255 : (int)v]; }
            unsigned* p = s.px + (size_t)y * s.stride;
            blendOver(p, p, out.data(), s.w);
        }
    }
}
