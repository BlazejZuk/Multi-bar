// What can move behind the buttons, and the light along the edge of a bar. Everything is worked out
// from the time alone, so nothing has to be remembered between two pictures. Soft things are worked
// out for every few pixels and stretched; small things are drawn one by one.
#include "brush.h"
#include <atomic>
#include <cmath>
#include <cstring>
#include <immintrin.h>
#include <mmdeviceapi.h>
#include <thread>
using Gdiplus::Color;

// ---- the sound of the PC -------------------------------------------------------
// Only how loud it is, which Windows measures anyway; no sound is recorded.
static const int kHeard = 256, kHearEvery = 16;   // ms
static std::atomic<float> g_heard[kHeard];
static std::atomic<unsigned> g_heardAt{0};
static std::atomic<ULONGLONG> g_listenUntil{0};
bool g_pretendSound = false;

// Written out here because mingw's headers have only its name.
struct Meter : IUnknown {
    virtual HRESULT STDMETHODCALLTYPE GetPeakValue(float*) = 0;
};
static const GUID IID_Meter = {0xC02216F6, 0x8C67, 0x4B5B, {0x9D, 0x00, 0xD0, 0x08, 0xE7, 0x3E, 0x00, 0x64}};

static void listen() {
    CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    IMMDeviceEnumerator* all = nullptr;
    CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL, __uuidof(IMMDeviceEnumerator), (void**)&all);
    Meter* meter = nullptr;
    ULONGLONG looked = 0;
    while (GetTickCount64() < g_listenUntil) {
        if (all && GetTickCount64() - looked > 2000) {   // the speakers can change
            looked = GetTickCount64();
            if (meter) meter->Release();
            meter = nullptr;
            IMMDevice* out = nullptr;
            if (SUCCEEDED(all->GetDefaultAudioEndpoint(eRender, eMultimedia, &out)) && out) {
                out->Activate(IID_Meter, CLSCTX_ALL, nullptr, (void**)&meter);
                out->Release();
            }
        }
        float v = 0;
        if (!meter || FAILED(meter->GetPeakValue(&v))) v = 0;
        unsigned n = g_heardAt + 1;
        g_heard[n % kHeard] = v;
        g_heardAt = n;
        Sleep(kHearEvery - 1);
    }
    if (meter) meter->Release();
    if (all) all->Release();
    CoUninitialize();
}
double soundLevel(double ago) {
    static std::atomic<bool> on{false};
    ULONGLONG now = GetTickCount64();
    g_listenUntil = now + 1500;
    if (!on.exchange(true)) std::thread([] { listen(); on = false; }).detach();
    static ULONGLONG quietSince = 0;
    unsigned n = g_heardAt;
    if (g_heard[n % kHeard] > 0.004f) quietSince = now;
    if (g_pretendSound && now - quietSince > 1500) {   // the designer shows what it would look like
        double t = seconds() - ago, beat = std::fmod(t, 0.5);
        return (0.25 + 0.6 * std::exp(-beat * 7)) * (0.7 + 0.3 * std::sin(t * 1.3)) + 0.12 * std::fabs(std::sin(t * 9.1));
    }
    unsigned back = (unsigned)(ago * 1000 / kHearEvery);
    return back >= kHeard - 2 ? 0 : std::sqrt((double)g_heard[(n - back) % kHeard]);
}

// ---- the shows -------------------------------------------------------------------------
static void flow(const Stage& s) {
    float t = s.t, last = -1e9f, p = 0, q = 0, m = 0;
    field(s, 8, [&](float x, float up, Tone& c) {
        if (x != last) {   // the same all the way up
            last = x;
            p = x * 0.0042f + t * 0.42f + 1.3f * wave(x * 0.0019f - t * 0.23f);
            q = x * 0.0031f - t * 0.31f + 1.7f * wave(x * 0.0013f + t * 0.17f);
            m = 0.5f * s.touch(x, 150);
        }
        c = mix(s.one, s.two, half(p + up * 0.9f));
        return s.power * min(1.0f, 0.25f + 0.75f * half(q - up * 0.7f) + m);
    });
}
// Eight at a time
WIDE static __m256 waveWide(__m256 x) {
    const __m256 one = _mm256_set1_ps(1), half_ = _mm256_set1_ps(0.5f);
    x = _mm256_mul_ps(x, _mm256_set1_ps(0.15915494f));
    x = _mm256_sub_ps(x, _mm256_floor_ps(x));
    __m256 second = _mm256_cmp_ps(x, half_, _CMP_GE_OQ);
    x = _mm256_sub_ps(_mm256_mul_ps(_mm256_sub_ps(x, _mm256_and_ps(second, half_)), _mm256_set1_ps(4)), one);
    __m256 y = _mm256_sub_ps(one, _mm256_mul_ps(x, x));
    y = _mm256_mul_ps(y, _mm256_add_ps(_mm256_set1_ps(0.775f), _mm256_mul_ps(_mm256_set1_ps(0.225f), y)));
    return _mm256_xor_ps(y, _mm256_and_ps(second, _mm256_set1_ps(-0.0f)));
}
namespace eight {
WIDE static inline __m256 num(float v) { return _mm256_set1_ps(v); }
WIDE static inline __m256 mul(__m256 a, __m256 b) { return _mm256_mul_ps(a, b); }
WIDE static inline __m256 add(__m256 a, __m256 b) { return _mm256_add_ps(a, b); }
WIDE static inline __m256 sub(__m256 a, __m256 b) { return _mm256_sub_ps(a, b); }
}
WIDE static void auroraWide(const Stage& s, const Net& net, float t) {   // the same as below
    using namespace eight;
    const int sheets = 3, along = s.side ? net.h : net.w, across = net.across(s);
    const __m256 zero = _mm256_setzero_ps(), one = _mm256_set1_ps(1), h = _mm256_set1_ps(0.5f);
    auto unit = [&](__m256 v) WIDE { return _mm256_max_ps(zero, _mm256_min_ps(one, v)); };
    auto part = [&](__m256 v) WIDE { return add(h, mul(h, waveWide(v))); };
    for (int n = 0; n < along; n += 8) {
        __m256 x = mul(add(num((float)n), _mm256_setr_ps(0, 1, 2, 3, 4, 5, 6, 7)), num(net.cell / s.u)), foot[sheets], bright[sheets], high[sheets];
        __m256 m = mul(sub(x, num(s.mouse)), num(1 / 120.0f));
        m = _mm256_max_ps(zero, sub(one, mul(m, m)));
        m = mul(num(max(0.0f, s.near_)), mul(m, m));
        for (int k = 0; k < sheets; k++) {
            __m256 bend = add(x, mul(num(46), waveWide(add(mul(x, num(0.0061f)), num(t * (0.21f - 0.13f * k) + k * 2.3f)))));
            __m256 fine = part(add(add(mul(bend, num(0.071f + 0.017f * k)), mul(num(2.4f), waveWide(sub(mul(bend, num(0.013f)), num(t * 0.33f))))), num(t * (0.6f - 0.4f * k))));
            __m256 finer = part(sub(add(mul(bend, num(0.31f - 0.05f * k)), mul(num(3), waveWide(add(mul(bend, num(0.021f)), num(t * 0.4f))))), num(t * 0.9f)));
            __m256 rays = add(mul(num(0.66f), fine), mul(num(0.34f), finer)), i = part(add(mul(bend, num(0.0068f + 0.0017f * k)), num(t * (0.19f - 0.15f * k) + k * 1.9f)));
            foot[k] = add(num(0.02f + 0.11f * k), mul(num(0.17f), part(add(mul(bend, num(0.0127f)), num(t * 0.24f + k * 4)))));
            bright[k] = add(mul(mul(mul(i, i), add(num(0.42f), mul(num(0.58f), rays))), num(k ? 0.75f : 1)), mul(mul(num(0.55f), m), add(num(0.3f), mul(num(0.7f), rays))));
            high[k] = _mm256_div_ps(num(0.62f), add(add(mul(num(0.35f), m), num(0.30f + 0.08f * k)), mul(mul(num(0.62f), rays), add(num(0.35f), mul(num(0.65f), i)))));
        }
        __m256 hue = sub(mul(num(0.16f), waveWide(sub(mul(x, num(0.0043f)), num(t * 0.17f)))), num(0.12f));
        for (int j = 0; j < across; j++) {
            __m256 up = num(Net::up(s, (float)j * net.cell)), all = zero, over = zero;
            for (int k = 0; k < sheets; k++) {
                __m256 d = sub(up, foot[k]), low = unit(add(one, mul(d, num(7)))), v = unit(sub(one, mul(d, high[k])));
                v = _mm256_blendv_ps(mul(v, v), mul(mul(low, low), sub(num(3), add(low, low))), _mm256_cmp_ps(d, zero, _CMP_LT_OQ));
                v = mul(v, bright[k]);
                all = add(all, v);
                over = add(over, mul(v, _mm256_max_ps(zero, d)));
            }
            __m256 k = unit(add(_mm256_div_ps(mul(num(1.9f), over), _mm256_max_ps(all, num(0.001f))), hue));
            __m256 a = mul(unit(mul(num(s.power), _mm256_min_ps(one, mul(all, num(1.5f))))), num(255 * 64));
            float out[4][8];
            const float from[] = {s.one.b, s.one.g, s.one.r}, to[] = {s.two.b, s.two.g, s.two.r};
            for (int c = 0; c < 3; c++) _mm256_storeu_ps(out[c], mul(unit(add(num(from[c]), mul(num(to[c] - from[c]), k))), a));
            _mm256_storeu_ps(out[3], a);
            for (int q = 0; q < 8 && n + q < along; q++) {
                short* g = &net.points[(s.side ? (size_t)(n + q) * net.w + j : (size_t)j * net.w + n + q) * 4];
                for (int c = 0; c < 4; c++) g[c] = (short)out[c][q];
            }
        }
    }
}
static void aurora(const Stage& s) {
    const float t = s.t * 0.8f;
    if (wideSteps()) {
        Net net(s, 4.4f);
        auroraWide(s, net, t);
        spread(s, net);
        return;
    }
    const int sheets = 3;
    float last = -1e9f, foot[sheets], bright[sheets], high[sheets], hue = 0;
    field(s, 4.4f, [&](float x, float up, Tone& c) {
        if (x != last) {   // the same all the way up
            last = x;
            float m = s.touch(x, 120);
            for (int k = 0; k < sheets; k++) {   // hanging curtains, each with folds and rays of its own
                float bend = x + 46 * wave(x * 0.0061f + t * (0.21f - 0.13f * k) + k * 2.3f);
                float rays = 0.66f * half(bend * (0.071f + 0.017f * k) + 2.4f * wave(bend * 0.013f - t * 0.33f) + t * (0.6f - 0.4f * k)) + 0.34f * half(bend * (0.31f - 0.05f * k) + 3 * wave(bend * 0.021f + t * 0.4f) - t * 0.9f), i = half(bend * (0.0068f + 0.0017f * k) + t * (0.19f - 0.15f * k) + k * 1.9f);
                foot[k] = 0.02f + 0.11f * k + 0.17f * half(bend * 0.0127f + t * 0.24f + k * 4);
                bright[k] = i * i * (0.42f + 0.58f * rays) * (k ? 0.75f : 1);
                bright[k] += 0.55f * m * (0.3f + 0.7f * rays);
                high[k] = 1 / (0.35f * m + 0.30f + 0.62f * rays * (0.35f + 0.65f * i) + 0.08f * k);
            }
            hue = 0.16f * wave(x * 0.0043f - t * 0.17f);
        }
        float all = 0, over = 0;
        for (int k = 0; k < sheets; k++) {
            float d = up - foot[k], v;
            if (d < 0) v = smooth(1 + d * 7); else { v = clamp01(1 - d * high[k] * 0.62f); v *= v; }
            v *= bright[k];
            all += v;
            over += v * max(0.0f, d);
        }
        c = mix(s.one, s.two, clamp01(1.9f * over / max(all, 0.001f) - 0.12f + hue));
        return s.power * min(1.0f, all * 1.5f);
    });
}
static void sea(const Stage& s) {
    float t = s.t, T = s.thick() / s.u;
    for (int k = 0; k < 3; k++) {
        float f = 0.011f + 0.004f * k, v = (0.9f + 0.35f * k) * (k == 1 ? -1 : 1), base = T * (0.62f - 0.17f * k), high = T * (0.13f - 0.02f * k);
        hills(s, mix(s.two, s.one, k / 2.0f), s.power * (0.32f + 0.1f * k), 0.9f, [&](float x) {
            float m = s.touch(x, 110);
            return base + high * (wave(x * f + t * v + k * 2) + 0.6f * wave(x * f * 1.9f - t * v * 0.7f + k)) + (m > 0 ? T * m * (0.13f + 0.05f * wave(std::fabs(x - s.mouse) * 0.16f - t * 7 - k)) : 0);
        });
    }
}
static void stars(const Stage& s) {
    float t = s.t, L = s.length() / s.u, T = s.thick() / s.u;
    field(s, 10, [&](float x, float up, Tone& c) {   // a faint cloud of light
        float a = half(x * 0.0037f + t * 0.06f + 2 * wave(x * 0.0011f + 1) + up * 1.4f);
        c = mix(s.one, s.two, half(x * 0.0023f - t * 0.05f));
        return s.power * (0.38f * a * a + 0.35f * s.touch(x, 130));
    });
    Tone white = s.light ? mix(s.one, {0, 0, 0}, 0.3f) : Tone{1, 1, 1};
    int n = (int)(L * T / 420);
    for (int i = 0; i < n; i++) {
        float x = std::fmod(chance(i, 1) * L + t * (0.6f + 1.8f * chance(i, 3)), L), y = chance(i, 2) * T, r = 0.5f + 1.1f * chance(i, 4) * chance(i, 5);
        float light = 0.35f + 0.65f * half(t * (0.7f + 2.4f * chance(i, 6)) + i);
        float m = s.touch(x);
        light = min(1.0f, light + m);
        r += 0.7f * m;
        float px = (s.side ? y : x) * s.u, py = (s.side ? x : y) * s.u;
        Tone c = mix(white, i & 1 ? s.one : s.two, 0.35f * chance(i, 7));
        if (r > 1.05f) dot(s, px, py, r * 3.2f * s.u, c, s.power * 0.35f * light, true);
        dot(s, px, py, max(0.9f, r * s.u), c, min(1.0f, s.power * 1.2f) * light, false);
    }
    int turn = (int)(t / 6.5f);   // a shooting star now and then
    float in = t - turn * 6.5f;
    if (in < 1.1f) {
        float x = L * (0.1f + 0.7f * chance(turn, 11)) + in * 420, y = T * (0.15f + 0.3f * chance(turn, 12)) + in * T * 0.45f, a = s.power * std::sin(in / 1.1f * 3.14f);
        if (s.side) streak(s, y * s.u, (x - 70) * s.u, (y + 5) * s.u, x * s.u, 1.6f * s.u, white, 0, a);
        else streak(s, (x - 70) * s.u, (y - 6) * s.u, x * s.u, y * s.u, 1.6f * s.u, white, 0, a);
    }
}
// Things that fall or rise on the screen, wherever the bar is. f(i, x, y, turn): x, y in units; y runs through the height and starts again.
template <class F> static void fall(const Stage& s, int n, float speed, float spread, bool rise, F f) {
    float W = s.w / s.u, H = s.h / s.u + 24;
    for (int i = 0; i < n; i++) {
        float way = chance(i, 21) * H + s.t * speed * (1 - spread + 2 * spread * chance(i, 22));
        int turn = (int)(way / H);
        float y = way - turn * H - 12;
        f(i, chance(i, turn + 40) * (W + 40) - 20, rise ? H - 24 - y : y, turn);
    }
}
// Moves something out of the way of the mouse, by at most that much
static void away(const Stage& s, float& x, float& y, float most) {
    float& a = s.side ? y : x;
    float d = a - s.mouse;
    a += (d < 0 ? -1 : 1) * most * s.touch(a, 70) * min(1.0f, 0.4f + std::fabs(d) / 20);
}
static int amount(const Stage& s, float each) { return max(4, min(900, (int)(s.w / s.u * s.h / s.u / each))); }
static void snow(const Stage& s) {
    Tone c = s.one;
    float H = s.h / s.u;
    fall(s, amount(s, s.side ? 330.0f : 230.0f), 17, 0.45f, false, [&](int i, float x, float y, int turn) {
        float z = chance(i, 25), r = 0.8f + 1.7f * z * z;
        x += 6 * wave(s.t * (0.6f + chance(i, 26)) + i) + s.t * 3;
        x = std::fmod(x + 20, s.w / s.u + 40) - 20;
        away(s, x, y, 30);
        float a = s.power * (0.45f + 0.55f * z);
        dot(s, x * s.u, y * s.u, (r + 0.6f) * s.u, c, a, r > 1.6f);
        if (r > 1.6f) dot(s, x * s.u, y * s.u, r * 0.75f * s.u, c, a, false);
    });
    if (!s.side)   // some of it stays on the ground
        for (int x = 0; x < s.w; x++) {
            float p = x / s.u, h = (1.6f + 1.4f * half(p * 0.021f) + 0.9f * half(p * 0.083f + 1)) * min(1.0f, H / 40) * s.u;
            for (int up = 0; up < (int)std::ceil(h); up++) put(s.px[(size_t)(s.h - 1 - up) * s.stride + x], c, s.power * 0.85f * clamp01(h - up));
        }
}
static void rain(const Stage& s) {
    float H = s.h / s.u;
    fall(s, amount(s, 260), 150, 0.25f, false, [&](int i, float x, float y, int) {
        float z = chance(i, 25), len = 7 + 9 * z;
        float dry = s.side ? 0 : min(1.0f, 1.6f * s.touch(x, 46));   // the mouse has an umbrella
        streak(s, (x - len * 0.16f) * s.u, (y - len) * s.u, x * s.u, y * s.u, (0.7f + 0.6f * z) * s.u, mix(s.one, s.two, chance(i, 27)), 0, s.power * (0.3f + 0.6f * z) * (1 - dry));
        float down = y - H;
        if (down > 0 && down < 9 && !s.side && dry < 0.5f)   // it splashes
            for (int k = -1; k <= 1; k += 2) dot(s, (x + k * down * 0.55f) * s.u, (H - 1 - down * 0.7f * (1 - down / 12)) * s.u, 0.9f * s.u, s.one, s.power * 0.8f * (1 - down / 9), false);
    });
}
static void fireflies(const Stage& s) {
    float t = s.t, W = s.w / s.u, H = s.h / s.u;
    int n = amount(s, 1500);
    for (int i = 0; i < n; i++) {
        float v = 0.25f + 0.4f * chance(i, 1), x = chance(i, 2) * W + 34 * wave(t * v + i) + 15 * wave(t * v * 2.3f + i * 2), y = H * (0.5f + 0.42f * wave(t * v * 1.4f + i * 3.7f));
        float light = smooth(half(t * (0.9f + chance(i, 3)) + i * 1.9f) * 1.3f - 0.15f);
        float& along = s.side ? y : x;   // they are curious
        float m = s.touch(along, 260);
        along += (s.mouse - along) * 0.62f * m;
        light = min(1.0f, light + 0.6f * m);
        Tone c = mix(s.one, s.two, chance(i, 4));
        dot(s, x * s.u, y * s.u, (7 + 6 * chance(i, 5)) * s.u, c, s.power * 0.6f * light, true);
        dot(s, x * s.u, y * s.u, 1.7f * s.u, mix(c, s.light ? c : Tone{1, 1, 1}, 0.6f), min(1.0f, s.power * 1.3f) * light, false);
    }
}
static void lava(const Stage& s) {
    float t = s.t * 0.55f, L = s.length() / s.u, T = s.thick() / s.u;
    static std::vector<float> bx, by, br;
    int n = max(3, (int)(L / 62));
    bx.resize(n); by.resize(n); br.resize(n);
    for (int i = 0; i < n; i++) {
        bx[i] = (i + 0.5f) * L / n + 26 * wave(t * (0.4f + 0.3f * chance(i, 1)) + i);
        by[i] = T * (0.5f + 0.62f * wave(t * (0.5f + 0.5f * chance(i, 2)) + i * 2.6f));
        br[i] = T * (0.2f + 0.2f * chance(i, 3));
    }
    const Stage& z = s;
    contour(s, 4, 0.72f, 3.2f, [&](float x, float y) {
        float sum = 0;
        y /= z.u;
        int at = (int)(x * n / L);
        for (int i = max(0, at - 2); i <= min(n - 1, at + 2); i++) {
            float dx = (x - bx[i]) * 0.72f, dy = y - by[i];
            sum += br[i] * br[i] / (dx * dx + dy * dy + 1);
        }
        if (z.near_ > 0) {   // one more, that follows the mouse
            float r = T * 0.44f * z.near_, dx = (x - z.mouse) * 0.72f, dy = y - T * 0.45f;
            sum += r * r / (dx * dx + dy * dy + 1);
        }
        return sum + 0.0045f * T * T / ((y + 2) * (y + 2));   // some of it always lies on the ground
    }, [&](float v, Tone& c) {
        c = mix(z.one, z.two, smooth(v * 1.5f));
        return z.power * clamp01(v * 14) * (0.8f + 0.2f * smooth(v * 3));
    });
}
static void grid(const Stage& s) {   // a floor of light that runs towards you, under a glowing horizon
    float t = s.t, L = (float)s.length(), T = (float)s.thick(), sky = std::floor(T * 0.66f), u = s.u;
    int W = (int)L;
    static std::vector<BYTE> line, glow;
    line.resize(W);
    glow.resize(W);
    for (int x = 0; x < W; x++) { float mid = 1 - std::fabs(x - L / 2) / (L * 0.5f); glow[x] = (BYTE)(255 * min(1.0f, 0.4f + 0.6f * mid * mid + 0.6f * s.touch(x / u, 170))); }
    auto lay = [&](int up, const Tone& c, float a) {
        int k = (int)(clamp01(a) * 256);
        for (int x = 0; x < W; x++) line[x] = (BYTE)(glow[x] * k >> 8);
        row(s, up, line.data(), c);
    };
    for (int up = 0; up < (int)T; up++) lay(up, s.two, up >= sky ? s.power * smooth(1 - (up - sky) / (T - sky)) * 0.75f : s.power * (0.05f + 0.3f * smooth(1 - (sky - up) / (T * 0.3f))));
    float run = t * 0.9f - std::floor(t * 0.9f);
    for (int k = 0; k < 8; k++) {
        float z = 1 + (k + 1 - run) * 0.55f, y = sky * (1 - 1 / z), a = s.power * clamp01(1.15f - k * 0.13f) * (k ? 1 : 1 - run * 0.3f);
        int y0 = (int)y;
        lay(y0, s.one, a * (1 - (y - y0)));
        lay(y0 + 1, s.one, a * (y - y0));
    }
    int lines = (int)(L / (30 * u)) / 2 + 3;
    for (int i = -lines; i <= lines; i++)
        for (int up = 0; up < (int)sky; up++) {
            float far_ = i * 30 * u, near_ = 1 - up / sky, x = L / 2 + far_ + 60 * u * near_ * std::tanh(far_ / (320 * u));
            int x0 = (int)std::floor(x);
            for (int q = 0; q < 2; q++) if (x0 + q >= 0 && x0 + q < W) put(s.at(x0 + q, up), s.one, s.power * (0.12f + 0.68f * near_) * (q ? x - x0 : 1 - (x - x0)) * glow[x0 + q] / 255);
        }
    lay((int)sky, mix(s.two, {1, 1, 1}, 0.35f), s.power * 1.4f);
}
static void code(const Stage& s) {   // falling signs
    static std::vector<BYTE> signs;
    static int size = 0;
    static const wchar_t text[] = L"0123456789ABCDEFHKLNPRTXYZ+*<>=#";
    const int kinds = 32;
    int z = max(6, (int)(10 * s.u));
    if (size != z) {   // drawn once
        size = z;
        Gdiplus::Bitmap b(z, z * kinds, PixelFormat32bppPARGB);
        {
            Gdiplus::Graphics g(&b);
            for (int i = 0; i < kinds; i++) drawText(g, std::wstring(1, text[i]), {0, i * z, z, i * z + z}, L"Consolas", z * 0.95f, true, Color(255, 255, 255), 1);
        }
        signs.assign((size_t)z * z * kinds, 0);
        Gdiplus::BitmapData d;
        Gdiplus::Rect r(0, 0, z, z * kinds);
        if (b.LockBits(&r, Gdiplus::ImageLockModeRead, PixelFormat32bppPARGB, &d) == Gdiplus::Ok) {
            for (int y = 0; y < z * kinds; y++) for (int x = 0; x < z; x++) signs[(size_t)y * z + x] = ((BYTE*)d.Scan0)[y * d.Stride + x * 4 + 3];
            b.UnlockBits(&d);
        }
    }
    int cols = s.w / z + 1, rows = s.h / z + 1, tail = max(4, min(12, rows));
    for (int i = 0; i < cols; i++) {
        float round = (float)(rows + tail + 6), pos = s.t * (3.2f + 4 * chance(i, 1)) + chance(i, 2) * round, head = pos - std::floor(pos / round) * round;
        float m = s.side ? 0 : s.touch((i + 0.5f) * z / s.u, 80);
        if (chance(i, 3) < 0.25f && m <= 0) continue;
        for (int j = max(0, (int)head - tail); j <= min(rows - 1, (int)head); j++) {
            float a = 1 - (head - j) / (tail + 1);
            bool first = j == (int)head;
            int sign = (int)(chance(i * 131 + j, (int)(s.t * (first ? 9 : 1.2f) + chance(i, j))) * kinds) % kinds;
            a = min(1.0f, a + 0.5f * m);
            Tone c = first ? mix(s.one, s.light ? s.two : Tone{1, 1, 1}, 0.75f) : mix(s.two, s.one, a);
            for (int y = 0; y < z; y++) {
                int Y = j * z + y;
                if (Y >= s.h) break;
                for (int x = 0; x < z && i * z + x < s.w; x++)
                    if (BYTE v = signs[(size_t)(sign * z + y) * z + x]) put(s.px[(size_t)Y * s.stride + i * z + x], c, s.power * a * a * v / 255);
            }
        }
    }
}
static void sound(const Stage& s) {   // from the middle outwards: now, and a moment ago
    int L = s.length(), T = s.thick(), step = max(3, (int)(7 * s.u)), wide = max(2, step * 2 / 3), n = L / 2 / step + 1;
    for (int k = 0; k < n; k++) {
        float far_ = (float)k / n, v = (float)soundLevel(far_ * 1.6f);
        float shape = 0.55f + 0.45f * wave(k * 1.7f + s.t * 5) * wave(k * 0.61f - s.t * 2.3f), h = (0.06f + 0.94f * clamp01(v * 1.15f * shape) * (1 - 0.55f * far_)) * T;
        Tone low = mix(s.one, s.two, far_), high = mix(low, s.light ? low : Tone{1, 1, 1}, 0.35f);
        float plain = h;
        for (int side = 0; side < (k ? 2 : 1); side++) {
            int x0 = L / 2 + (side ? -k : k) * step - wide / 2;
            h = max(plain, T * 0.8f * s.touch((x0 + wide / 2) / s.u, 75) * (0.75f + 0.25f * wave(k * 2.1f + s.t * 6)));
            for (int up = 0; up < min(T, (int)std::ceil(h)); up++)
                for (int x = max(0, x0); x < min(L, x0 + wide); x++) put(s.at(x, up), mix(low, high, up / (float)T), s.power * clamp01(h - up) * (0.45f + 0.55f * up / max(1.0f, h)));
        }
    }
}
static void embers(const Stage& s) {
    float t = s.t, last = -1e9f, f = 0;
    field(s, 8, [&](float x, float up, Tone& c) {   // the glow of the fire below
        if (x != last) f = half(x * 0.021f + t * 1.3f + 2 * wave(x * 0.009f - t * 0.7f)) * 0.6f + half(x * 0.053f - t * 2.1f) * 0.4f, f = min(1.6f, f + 0.75f * s.touch(x, 100)), last = x;   // the same all the way up
        c = mix(s.one, s.two, smooth(1 - up * 1.8f));
        return s.power * f * smooth(1 - up * (1.7f - 0.6f * f));
    });
    fall(s, amount(s, 420), 24, 0.5f, true, [&](int i, float x, float y, int) {
        float z = chance(i, 25), left = clamp01(y / (s.h / s.u));
        x += 7 * wave(t * (1 + chance(i, 26)) + i * 1.3f);
        Tone c = mix(s.one, s.two, chance(i, 27) * 0.7f + 0.3f * left);
        float a = s.power * left * (0.6f + 0.4f * half(t * 9 + i));
        dot(s, x * s.u, y * s.u, (2 + 3 * z) * s.u, c, a * 0.6f, true);
        dot(s, x * s.u, y * s.u, (0.8f + 0.8f * z) * s.u, mix(c, {1, 1, 0.8f}, 0.5f), a, false);
    });
}
static void bubbles(const Stage& s) {
    float t = s.t;
    field(s, 8, [&](float x, float up, Tone& c) {
        c = mix(s.two, s.one, up);
        return s.power * (0.25f + 0.3f * half(x * 0.013f + t * 0.6f + 3 * up + 1.5f * wave(x * 0.006f - t * 0.4f)));
    });
    fall(s, amount(s, 900), 13, 0.5f, true, [&](int i, float x, float y, int) {
        away(s, x, y, 26);
        float z = chance(i, 25), r = (1.6f + 5 * z * z) * s.u, X = (x + 4 * wave(t * (0.8f + chance(i, 26)) + i)) * s.u, Y = y * s.u;
        Tone c = s.light ? mix(s.one, {0, 0, 0}, 0.2f) : mix(s.one, {1, 1, 1}, 0.65f);
        int x0 = max(0, (int)(X - r - 1)), x1 = min(s.w - 1, (int)(X + r + 1)), y0 = max(0, (int)(Y - r - 1)), y1 = min(s.h - 1, (int)(Y + r + 1));
        for (int j = y0; j <= y1; j++)
            for (int k = x0; k <= x1; k++) {
                float d = std::sqrt((k + 0.5f - X) * (k + 0.5f - X) + (j + 0.5f - Y) * (j + 0.5f - Y)), ring = clamp01(1.3f - std::fabs(d - r + 0.8f)), in = d < r ? 0.12f + 0.25f * d / r : 0;
                put(s.px[(size_t)j * s.stride + k], c, s.power * max(ring * 0.75f, in));
            }
        dot(s, X - r * 0.35f, Y - r * 0.35f, max(1.0f, r * 0.25f), {1, 1, 1}, s.power * 0.8f, false);
    });
}

// ---- on the bar ---------------------------------------------------------------------------
static int buttonDelay(const Design& d) {   // of animations on buttons, in ms; 0: there are none
    int least = d.startStyle == 5 ? pictureDelay(d.startImage) : 0;
    if (least && !hasPart(d, Kind::Start)) least = 0;
    if (int v = d.buttonPicture.empty() ? 0 : pictureDelay(d.buttonPicture)) if (!least || v < least) least = v;
    for (Kind k : {Kind::Own1, Kind::Own2, Kind::Own3}) {
        int v = (d.*ownPart(ownIndex(k)).picture).empty() || !hasPart(d, k) ? 0 : pictureDelay(d.*ownPart(ownIndex(k)).picture);
        if (v && (!least || v < least)) least = v;
    }
    return least;
}
static bool drifts(const Design& d) { return d.imageDrift && !d.image.empty() && (d.imageFit == 1 || d.imageFit == 2); }
double showPause(const Design& d, bool mouse) {
    int picture = 0;   // ms
    for (int v : {pictureDelay(d.image) * 100 / max(1, d.imageSpeed), pictureDelay(d.drawing), buttonDelay(d)}) if (v && (!picture || v < picture)) picture = v;
    if (drifts(d)) { int each = max(33, 1000 / std::abs(d.imageDrift)); picture = picture ? min(picture, each) : each; }
    if (!d.show && !d.rim) return max(picture, picture ? 33 : 0) / 1000.0;
    // The slower and softer it is, the fewer pictures are enough. They cost most of the processor time.
    // Of the first two, a picture differs from the one before by three steps of 255 at most, even at 20 a second.
    const int calm = max(12, min(32, d.showSpeed / 5));
    const int each[] = {0, calm, calm, 41, 41, 48, 62, 41, 32, 48, 41, 62, 41, 41};
    int n = max(each[max(0, min(d.show, 13))], d.rim == 1 ? 62 : d.rim ? 32 : 0);
    if (mouse && d.touch && d.show) n = max(n, 62);
    return picture ? min(1.0 / n, max(picture, 33) / 1000.0) : 1.0 / n;
}
bool movesBehind(const Design& d) { return d.show || d.rim || drifts(d) || pictureMoves(d.image) || pictureMoves(d.drawing) || buttonDelay(d); }

// Left on automatic, everything has the colours one expects of it.
static void coloursOf(const Design& d, const Theme& t, Tone& one, Tone& two) {
    struct Pair { Tone a, b; };
    static const Pair usual[] = {{}, {}, {{0.16f, 0.95f, 0.62f}, {0.50f, 0.25f, 0.95f}}, {}, {{0.35f, 0.55f, 1}, {0.75f, 0.40f, 1}}, {{1, 1, 1}, {0.8f, 0.9f, 1}},
                                 {{0.55f, 0.78f, 1}, {0.35f, 0.55f, 0.95f}}, {{1, 0.86f, 0.35f}, {0.62f, 1, 0.45f}}, {{0.95f, 0.17f, 0.10f}, {0.98f, 0.45f, 0.08f}}, {{0.10f, 0.90f, 1}, {1, 0.20f, 0.75f}},
                                 {{0.35f, 1, 0.50f}, {0.05f, 0.62f, 0.25f}}, {}, {{1, 0.36f, 0.08f}, {1, 0.80f, 0.25f}}, {{0.25f, 0.80f, 0.95f}, {0.08f, 0.25f, 0.70f}}};
    const Pair& p = usual[d.show];
    bool own = p.a.r + p.a.g + p.a.b > 0;
    one = d.show1 ? tone(colourOf(d.show1)) : own ? p.a : tone(t.accent);
    two = d.show2 ? tone(colourOf(d.show2)) : own && !d.show1 ? p.b : turned(one, 0.16f);
    if (d.show == 5 && !d.show1 && t.light) one = {0.45f, 0.62f, 0.9f};   // white snow does not show on a light bar
}
Color showColour(const Design& d, const Theme& t, int which) {
    Tone c[2] = {};
    if (d.show) coloursOf(d, t, c[0], c[1]);
    return Color((BYTE)(c[which].r * 255 + 0.5f), (BYTE)(c[which].g * 255 + 0.5f), (BYTE)(c[which].b * 255 + 0.5f));
}

static float depth(float i, float n, float r) { return i < r ? r - i : i > n - r ? i - (n - r) : 0; }
// How much of a pixel is inside the round corners
static float insideCorner(float x, float y, float w, float h, float r) {
    float dx = depth(x, w, r), dy = depth(y, h, r);
    return dx > 0 && dy > 0 ? clamp01(r + 0.5f - std::sqrt(dx * dx + dy * dy)) : 1;
}

void clipToBar(const BarView& b, unsigned* px, int w, int h) { clipToBar(b, px, w, w, h, {0, 0, w, h}); }
void clipToBar(const BarView& b, unsigned* px, int stride, int w, int h, const RECT& part) {
    int line = b.px(b.d.border), r = min(b.px(b.d.corner), min(w, h) / 2), band = max(line, r);
    for (int y = part.top; band && y < part.bottom; y++)
        for (int x = part.left; x < part.right; x++) {
            if (x >= band && x < w - band && y >= band && y < h - band) x = w - band;   // nothing to cut in the middle
            if (x >= part.right) break;
            unsigned& v = px[(ptrdiff_t)y * stride + x];
            if (!v) continue;
            bool in = x >= line && x < w - line && y >= line && y < h - line;
            float k = in ? insideCorner(x + 0.5f - line, y + 0.5f - line, (float)w - 2 * line, (float)h - 2 * line, (float)max(0, r - line)) : 0;
            if (k < 1) { unsigned q = (unsigned)(k * 256); v = ((v & 0xFF00FF) * q >> 8 & 0xFF00FF) | ((v >> 8 & 0xFF00FF) * q & 0xFF00FF00); }
        }
}

void paintShow(const BarView& b, const ShowArea& a, double now) {
    const Design& d = b.d;
    static void (*const shows[])(const Stage&) = {nullptr, flow, aurora, sea, stars, snow, rain, fireflies, lava, grid, code, sound, embers, bubbles};
    if (d.show < 1 || d.show >= (int)(sizeof shows / sizeof *shows)) return;
    Stage s = {a.px, a.stride, a.w, a.h, b.side(), d.edge, b.dpi / 96.0f, (float)std::fmod(now * d.showSpeed / 100, 86400.0), d.showPower / 100.0f};
    s.light = b.theme.light;
    s.near_ = d.touch ? b.near_ : 0;
    s.mouse = (b.mouse - b.at) / s.u;
    s.clip = {0, 0, a.w, a.h};
    coloursOf(d, b.theme, s.one, s.two);

    // Corners and the outline stay as they are: they are put back afterwards.
    int line = b.px(d.border), r = min(b.px(d.corner), min(a.w, a.h) / 2);
    static std::vector<unsigned> kept;
    int band = max(line, r);
    auto keep = [&](bool back) {
        size_t n = 0;
        auto rows = [&](int from, int to, bool ends) {
            for (int y = from; y < to; y++) {
                unsigned* p = a.px + (size_t)y * a.stride;
                auto piece = [&](int x, int w) {
                    if (!back) { kept.insert(kept.end(), p + x, p + x + w); return; }
                    for (int i = 0; i < w; i++, n++) {
                        float in = line ? (x + i >= line && x + i < a.w - line && y >= line && y < a.h - line ? insideCorner(x + i + 0.5f - line, y + 0.5f - line, (float)a.w - 2 * line, (float)a.h - 2 * line, (float)max(0, r - line)) : 0)
                                        : insideCorner(x + i + 0.5f, y + 0.5f, (float)a.w, (float)a.h, (float)r);
                        if (in >= 1) continue;
                        unsigned o = kept[n], v = p[x + i], m = 0;
                        for (int q = 0; q < 32; q += 8) m |= (unsigned)((o >> q & 255) + (int)(((int)(v >> q & 255) - (int)(o >> q & 255)) * in)) << q;
                        p[x + i] = m;
                    }
                };
                if (ends && band * 2 < a.w) { piece(0, band); piece(a.w - band, band); } else piece(0, a.w);
            }
        };
        if (!band) return;
        if (!back) kept.clear();
        int whole = min(line, a.h / 2);
        rows(0, whole, false);
        rows(whole, a.h - whole, true);
        rows(a.h - whole, a.h, false);
    };
    keep(false);
    shows[d.show](s);
    keep(true);
}

static bool openRim(const Design& d) { return !d.corner && !d.away && !d.fit && d.length == 100; }   // from one end of the monitor to the other: only the edge towards the desktop
static int rimBand(float u) { return (int)std::ceil(max(1.0f, 1.6f * u) + 9 * u); }
RECT rimArea(const BarView& b, int w, int h) {
    int band = rimBand(b.dpi / 96.0f);
    if (!openRim(b.d) || band >= min(w, h)) return {0, 0, w, h};
    switch (b.d.edge) {
    case 0: return {0, 0, w, band};
    case 1: return {0, h - band, w, h};
    case 2: return {w - band, 0, w, h};
    default: return {0, 0, band, h};
    }
}
void paintRim(const BarView& b, const ShowArea& a, double now) {
    const Design& d = b.d;
    float u = b.dpi / 96.0f, r = (float)min(b.px(d.corner), min(a.w, a.h) / 2), w = (float)a.w, h = (float)a.h;
    bool open = openRim(d);
    float corner = 1.5707963f * r, round = open ? (b.side() ? h : w) : 2 * (w - 2 * r) + 2 * (h - 2 * r) + 4 * corner;
    Tone one = tone(d.rimColour ? colourOf(d.rimColour) : b.theme.accent), two = d.rimColour ? mix(one, {1, 1, 1}, 0.4f) : turned(one, 0.18f);
    double t = now * d.showSpeed / 100;
    int n = max(1, (int)round);
    static std::vector<Tone> colour;
    static std::vector<float> light;
    colour.resize(n + 1);
    light.resize(n + 1);
    float where = (float)std::fmod(t * 460 * u / round, 1.0), beat = 0.3f + 0.7f * (0.5f + 0.5f * (float)std::sin(t * 1.7));
    float turns = max(1.0f, round / (1400 * u));   // how often all colours come
    if (!open) turns = std::floor(turns + 0.5f);     // the end of the way round is its start
    int lights = max(1, (int)(round / (1900 * u)));   // a long bar gets several
    auto spotAt = [&](int i) {
        float x = (float)i / n;
        if (d.rim == 1) {
            float behind = where * lights - x * lights;
            behind = (behind - std::floor(behind)) * round / lights / u;   // in units
            float k = max(0.0f, 1 - behind / 420);
            float ahead = round / lights / u - behind;   // its front is short, but not cut off
            light[i] = ahead < 26 ? smooth(1 - ahead / 26) : k * k;
            colour[i] = mix(two, mix(one, {1, 1, 1}, k * k * k * 0.5f), k);
        } else if (d.rim == 2) { light[i] = beat; colour[i] = mix(one, two, 0.5f + 0.5f * (float)std::sin(x * 6.2831853 + t * 0.6)); }
        else { light[i] = 0.9f; colour[i] = rainbow((float)(x * turns - std::fmod(t * 0.16, 1.0))); }
    };
    for (int i = 0; i <= n; i += 4) {   // four at a time: straight pieces, too short to see
        spotAt(i);
        bool jump = i && std::fabs(colour[i].r - colour[i - 4].r) + std::fabs(colour[i].g - colour[i - 4].g) + std::fabs(colour[i].b - colour[i - 4].b) > 0.15f;   // the front of a light
        for (int k = 1; i && k < 4; k++) {
            if (jump) { spotAt(i - 4 + k); continue; }
            colour[i - 4 + k] = mix(colour[i - 4], colour[i], k / 4.0f);
            light[i - 4 + k] = light[i - 4] + (light[i] - light[i - 4]) * k / 4;
        }
    }
    for (int i = n / 4 * 4 + 1; i <= n; i++) spotAt(i);
    float sharp = max(1.0f, 1.6f * u), wide = 9 * u;
    auto spot = [&](int x, int y, float in, float along) {
        if (in < 0) return;
        int i = max(0, min(n, (int)along));
        if (light[i] <= 0.004f) return;
        float k = in < sharp ? 1 : max(0.0f, 1 - (in - sharp) / wide);
        put(a.px[(size_t)y * a.stride + x], colour[i], light[i] * (in < sharp ? 1 : 0.5f * k * k));
    };
    int band = min(rimBand(u), min(a.w, a.h));
    if (open) {
        int L = b.side() ? a.h : a.w;
        static std::vector<unsigned> full, soft;
        full.resize(L);
        soft.resize(L);
        for (int i = 0; i < L; i++) { full[i] = 0; put(full[i], colour[min(i, n)], light[min(i, n)]); }
        for (int k = 0; k < band; k++) {
            float in = (float)k, f = max(0.0f, 1 - (in - sharp) / wide);
            const unsigned* line = full.data();
            if (in >= sharp) {
                unsigned q = (unsigned)(128 * f * f + 0.5f);
                if (!q) continue;
                for (int i = 0; i < L; i++) soft[i] = ((full[i] & 0xFF00FF) * q >> 8 & 0xFF00FF) | ((full[i] >> 8 & 0xFF00FF) * q & 0xFF00FF00);
                line = soft.data();
            }
            if (!b.side()) {
                unsigned* p = a.px + (size_t)(d.edge == 0 ? k : a.h - 1 - k) * a.stride;
                blendOver(p, p, line, L);
            } else {
                unsigned* p = a.px + (d.edge == 2 ? a.w - 1 - k : k);
                for (int i = 0; i < L; i++) blendOver(p + (size_t)i * a.stride, p + (size_t)i * a.stride, line + i, 1);
            }
        }
        return;
    }
    int R = max(band, (int)std::ceil(r));
    for (int y = 0; y < a.h; y++) {
        bool ends = y >= R && y < a.h - R && 2 * R < a.w;
        for (int x = 0; x < a.w; x++) {
            if (ends && x == band) x = a.w - band;
            float X = x + 0.5f, Y = y + 0.5f, dx = depth(X, w, r), dy = depth(Y, h, r);
            if (dx > 0 && dy > 0) {   // a corner; the way round starts at the top left, after its curve
                float in = r - std::sqrt(dx * dx + dy * dy), turn = std::atan2(dy, dx) / 1.5707963f;   // 0 at the side, 1 at the top or bottom
                bool left = X < w / 2, top = Y < h / 2;
                float at = top ? left ? round - corner * (1 - turn) : w - 2 * r + corner * (1 - turn)
                               : left ? round - corner - (h - 2 * r) - corner * turn : w - 2 * r + corner + h - 2 * r + corner * turn;
                if (in > -1) spot(x, y, max(0.0f, in), at);
                continue;
            }
            float up = Y, down = h - Y, l = X, e = w - X, least = min(min(up, down), min(l, e));
            if (least > band) { if (y >= band && y < a.h - band && x < a.w - band) x = max(x, a.w - band - 1); continue; }
            float at = least == up ? X - r : least == e ? w - 2 * r + corner + Y - r : least == down ? w - 2 * r + corner + h - 2 * r + corner + (w - r - X) : round - corner - (Y - r);
            spot(x, y, least, at);
        }
    }
}
