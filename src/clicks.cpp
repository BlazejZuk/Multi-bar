// Effects that a click on an empty spot of the bar starts. Every click is only a place, a number and an
// age: where each spark or ball is follows from those, so nothing is remembered between two pictures,
// and a click is forgotten when its time is over.
#include "brush.h"

enum { kRipple = 1, kSparks, kConfetti, kWave, kLightning, kSplash, kBalls, kPixels, kHearts, kInk, kWhirl, kAnother };
// How long each takes, and how far it reaches along a bar and, on a bar at the side, up and down; in 1/96 inch
static const struct { double time; float along, up, down; } kPlays[] = {
    {0, 0, 0, 0}, {1.15, 340, 340, 340}, {1.15, 210, 210, 420}, {2.3, 230, 170, 640}, {0, 0, 0, 0}, {0.6, 290, 290, 290}, {1.7, 300, 300, 760},
    {2.5, 340, 130, 1500}, {1.1, 260, 260, 260}, {1.7, 110, 150, 110}, {1.7, 150, 150, 150}, {1.45, 190, 190, 190}};
static const float kRush = 1250, kTail = 230;   // of the wave along the bar: its speed, and what it draws behind it

using Click = Clicks::One;
static float sizeOf(const BarView& b, const Click& c) { return b.dpi / 96.0f * b.d.clickSize / 100 * c.strong; }
static double timeOf(const BarView& b, const Click& c) {
    if (c.kind != kWave) return kPlays[c.kind].time;
    float far_ = max(c.at - b.at, b.at + b.len - c.at) * 96 / b.dpi;   // to the farther end of the bar
    return far_ / kRush + 0.42;
}

void clickOn(BarView& b, POINT p) {
    static int count = (int)(GetTickCount() & 0xFFFF);
    static int last = 0;
    if (!b.d.clickShow || !moves(b.d)) return;
    Clicks& all = b.clicks;
    double now = seconds();
    // Quick clicks add up: each is a little larger than the one before
    all.row = now - all.when < 0.6 ? min(all.row + 1, 5) : 0;
    all.when = now;
    if (all.n == Clicks::kMost) {
        std::copy(all.one + 1, all.one + all.n, all.one);
        all.n--;
    }
    Click& c = all.one[all.n++];
    c = Click();
    c.at = (float)(b.from + (b.side() ? p.y : p.x));
    c.across = (float)(b.side() ? p.x : p.y);
    c.strong = 1 + all.row * 0.12f;
    c.seed = ++count * 64;
    c.kind = b.d.clickShow;
    if (c.kind == kAnother) {
        c.kind = 1 + (int)(chance(c.seed, 99) * (kAnother - 1));
        if (c.kind == last) c.kind = c.kind % (kAnother - 1) + 1;
        last = c.kind;
    }
    if (!b.fxLive) b.fxAt = now;
    b.fxLive = true;
    b.fxWait = 0;
}

bool stepClicks(BarView& b, double dt) {
    Clicks& all = b.clicks;
    if (!all.n) return false;
    dt *= b.d.clickSpeed / 100.0;
    int k = 0;
    for (int i = 0; i < all.n; i++) {
        all.one[i].age += dt;
        if (all.one[i].age < timeOf(b, all.one[i])) all.one[k++] = all.one[i];
    }
    all.n = k;
    return k > 0;
}

bool clicksSpan(const BarView& b, int& lo, int& hi) {
    float l = 1e9f, h = -1e9f;
    for (int i = 0; i < b.clicks.n; i++) {
        const Click& c = b.clicks.one[i];
        float u = sizeOf(b, c), before = kPlays[c.kind].along * u, after = before;
        if (b.side()) { before = kPlays[c.kind].up * u; after = kPlays[c.kind].down * u; }
        if (c.kind == kWave) before = after = max((float)c.age * kRush * b.dpi / 96, 62 * u);
        l = min(l, c.at - before);
        h = max(h, c.at + after);
    }
    if (l >= h) return false;
    lo = (int)std::floor(max(l, -1e6f)) - 1;
    hi = (int)std::ceil(min(h, 1e6f)) + 1;
    return true;
}

float clickHop(const BarView& b, const Act& a) {
    if (!b.d.clickHop) return 0;
    float up = 0;
    for (int i = 0; i < b.clicks.n; i++) {
        const Click& c = b.clicks.one[i];
        if (c.kind == kConfetti || (c.kind >= kBalls && c.kind <= kInk)) continue;   // these have no force
        bool all = c.kind == kWave;   // it goes to both ends of the bar and lifts every button
        float d = std::fabs(a.at + a.len / 2 - c.at) * 96 / b.dpi, t = (float)c.age - (c.kind == kWhirl ? 0.75f : 0) - d / (all ? kRush : 900);
        if (t <= 0 || t >= 0.42f || (!all && d > 330)) continue;
        float h = t < 0.28f ? 1 - std::fabs(t / 0.14f - 1) * std::fabs(t / 0.14f - 1) : 0.25f * (1 - std::fabs((t - 0.28f) / 0.07f - 1) * std::fabs((t - 0.28f) / 0.07f - 1));   // two hops, the second a small one
        up += h * 8 * sizeOf(b, c) * (all ? 0.8f : 1 - d / 330);
    }
    return std::round(up);
}

// ---- drawing ------------------------------------------------------------------------
namespace {
struct Play {   // one click on its way
    const Stage& s;
    float x, y, u, t, k;     // where, in pixels; the size of 1/96 inch; its age in seconds, and from 0 to 1
    int seed, hue;
    Tone one, two, core;     // core: the brightest part
    float rnd(int i, int n) const { return chance(seed + i * 7, n); }
    float rnd(int i, int n, float lo, float hi) const { return lo + (hi - lo) * rnd(i, n); }
    Tone tint(int i, bool party = false) const {
        if (hue == 2 || (party && !hue)) return mix(rainbow(rnd(i, 40)), {1, 1, 1}, 0.12f);
        return mix(one, two, rnd(i, 40));
    }
    float floor() const { return s.side ? 1e9f : (float)s.h; }   // a bar at the side has none
};
struct Flight { float x, y; };
}
// Thrown, slowed down by the air and pulled down
static Flight fly(float vx, float vy, float drag, float g, float t) {
    float e = (1 - std::exp(-drag * t)) / drag;
    return {vx * e, (vy - g / drag) * e + g / drag * t};
}
static void square(const Stage& s, float x, float y, float w, float h, const Tone& c, float a) {
    int l = max((int)s.clip.left, (int)x), r = min((int)s.clip.right, (int)(x + w)), t = max((int)s.clip.top, (int)y), b = min((int)s.clip.bottom, (int)(y + h));
    for (int j = t; j < b; j++) for (int i = l; i < r; i++) put(s.px[(size_t)j * s.stride + i], c, a);
}

static void ripple(const Play& p) {
    const Stage& s = p.s;
    float out = 1 - (1 - p.k) * (1 - p.k), fade = (1 - p.k) * (1 - p.k), reach = 318 * p.u, wide = (9 + 14 * p.k) * p.u;
    float ring[3], much[3] = {0.85f, 0.5f, 0.28f};
    for (int n = 0; n < 3; n++) ring[n] = reach * out * (1 - n * 0.27f);
    float most = ring[0] + wide;
    int l = max((int)s.clip.left, (int)(p.x - most)), r = min((int)s.clip.right, (int)(p.x + most) + 1), top = max((int)s.clip.top, (int)(p.y - most)), end = min((int)s.clip.bottom, (int)(p.y + most) + 1);
    for (int j = top; j < end; j++) {
        unsigned* px = s.px + (ptrdiff_t)j * s.stride;
        float dy = j + 0.5f - p.y;
        for (int i = l; i < r; i++) {
            float dx = i + 0.5f - p.x, d = std::sqrt(dx * dx + dy * dy), a = 0;
            if (d > most) continue;
            for (int n = 0; n < 3; n++) {
                float q = 1 - std::fabs(d - ring[n]) / wide;
                if (q > 0) a += q * q * much[n];
            }
            if (a > 0) put(px[i], p.hue == 2 ? rainbow(d / reach + p.seed * 0.013f) : mix(p.one, p.two, min(1.0f, d / reach)), min(1.0f, a * fade));
        }
    }
    dot(s, p.x, p.y, (10 + 40 * out) * p.u, p.core, 0.8f * fade * fade, true);
}
static void sparks(const Play& p, float from = 0, int many = 46) {
    float t = p.t - from, k = clamp01(t / (1.1f - from));
    if (t < 0) return;
    if (t < 0.18f) dot(p.s, p.x, p.y, 46 * p.u, p.core, 0.9f * (1 - t / 0.18f), true);
    for (int i = 0; i < many; i++) {
        float turn = 6.2832f * (i + p.rnd(i, 1)) / many, v = p.rnd(i, 2, 120, 640), end = p.rnd(i, 3, 0.7f, 1);
        float left = 1 - k / end;
        if (left <= 0) continue;
        float flat = 0.3f, vx = std::cos(turn) * v * (p.s.side ? flat : 1), vy = std::sin(turn) * v * (p.s.side ? 1 : flat) - 45;
        Flight a = fly(vx, vy, 3.4f, 150, t), z = fly(vx, vy, 3.4f, 150, max(0.0f, t - 0.05f));
        float blink = left < 0.5f ? 0.55f + 0.45f * wave(t * 60 + i) : 1;
        Tone c = p.tint(i);
        streak(p.s, p.x + z.x * p.u, p.y + z.y * p.u, p.x + a.x * p.u, p.y + a.y * p.u, 2.2f * p.u, c, 0, std::sqrt(left) * blink);
        dot(p.s, p.x + a.x * p.u, p.y + a.y * p.u, 2.1f * p.u, mix(c, p.core, 0.6f), std::sqrt(left) * blink, false);
    }
}
static void confetti(const Play& p) {
    float fade = clamp01((1 - p.k) * 3.5f);
    for (int i = 0; i < 64; i++) {
        float vx = p.rnd(i, 1, -1, 1), big = p.rnd(i, 3, 3.2f, 6.2f) * p.u;
        Flight f = fly(vx * std::fabs(vx) * 380 + p.rnd(i, 4, -60, 60), p.rnd(i, 2, -520, -90), 2.2f, 620, p.t);
        float spin = p.t * p.rnd(i, 5, 5, 13) + i, x = p.x + (f.x + 3 * wave(spin * 0.7f)) * p.u, y = p.y + f.y * p.u, rest = p.floor() - big * 0.35f;
        bool lies = y > rest;   // it stays where it fell
        if (lies) y = rest;
        float turn = lies ? 0.12f * (i % 3 - 1) : spin * 0.6f, flat = lies ? 0.55f : 0.25f + 0.75f * std::fabs(wave(spin));
        float cx = std::cos(turn) * big / 2, cy = std::sin(turn) * big / 2;
        Tone c = p.tint(i, true);
        if (!lies) c = mix(c, {1, 1, 1}, 0.35f * (1 - flat));   // it catches the light when it turns
        streak(p.s, x - cx, y - cy, x + cx, y + cy, max(1.0f, big * 0.62f * flat), c, fade, fade);
    }
}
static void rush(const Play& p) {
    const Stage& s = p.s;
    float at = p.s.side ? p.y : p.x, front = p.t * kRush * p.s.u, tail = kTail * p.s.u;
    int lo = s.side ? s.clip.top : s.clip.left, hi = s.side ? s.clip.bottom : s.clip.right, T = s.thick();
    for (int way = -1; way <= 1; way += 2) {
        int a = (int)(way < 0 ? at - front : max(at, at + front - tail)), z = (int)(way < 0 ? min(at, at - front + tail) : at + front);
        for (int i = max(lo, a); i < min(hi, z); i++) {
            float d = std::fabs(i + 0.5f - at), q = 1 - (front - d) / tail;   // 1 at the front, 0 where the tail ends
            if (q <= 0 || q > 1) continue;
            float edge = min(1.0f, (front - d) / (3 * s.u)), swing = 0.5f + 0.32f * wave(d / (26 * s.u)) * q, body = 0.42f * q * q;
            Tone c = p.hue == 2 ? rainbow(d / (900 * s.u)) : mix(p.two, p.one, q);
            for (int up = 0; up < T; up++) {
                float line = 1 - std::fabs((up + 0.5f) / T - swing) * T / (5 * s.u);
                float a2 = body * edge + (line > 0 ? line * line * q * edge * 0.9f : 0);
                put(s.at(i, up), line > 0 ? mix(c, p.core, line * q) : c, min(1.0f, a2));
            }
        }
    }
    float flash = 1 - p.t / 0.35f;
    if (flash > 0) dot(s, p.x, p.y, 60 * p.u, p.core, flash * 0.7f, true);
}
static void lightning(const Play& p) {
    const Stage& s = p.s;
    int again = (int)(p.t / 0.055f);   // it jumps to another path that often
    float grown = min(1.0f, p.t / 0.07f), fade = (1 - p.k) * (0.65f + 0.35f * chance(p.seed + again, 5)), T = (float)s.thick();
    float at = s.side ? p.y : p.x, mid = s.side ? p.x : p.y;
    auto bolt = [&](float a0, float c0, float a1, float c1, float thick, float a) {
        float x0 = s.side ? c0 : a0, y0 = s.side ? a0 : c0, x1 = s.side ? c1 : a1, y1 = s.side ? a1 : c1;
        float dx = x1 - x0, dy = y1 - y0, per = 1 / max(0.01f, dx * dx + dy * dy), R = thick * 2.75f + 0.5f;
        int l = max((int)s.clip.left, (int)(min(x0, x1) - R)), e = min((int)s.clip.right - 1, (int)(max(x0, x1) + R)), t = max((int)s.clip.top, (int)(min(y0, y1) - R)), b = min((int)s.clip.bottom - 1, (int)(max(y0, y1) + R));
        for (int j = t; j <= b; j++)
            for (int i = l; i <= e; i++) {   // a bright line and the glow around it, in one go
                float px = i + 0.5f - x0, py = j + 0.5f - y0, k = clamp01((px * dx + py * dy) * per), qx = px - k * dx, qy = py - k * dy, d2 = qx * qx + qy * qy;
                if (d2 >= R * R) continue;
                float d = std::sqrt(d2), line = clamp01(thick / 2 + 0.5f - d), glow = 1 - d / R;
                put(s.px[(ptrdiff_t)j * s.stride + i], line > 0 ? mix(p.one, p.core, line) : p.one, a * max(line, 0.6f * glow * glow));
            }
    };
    for (int way = -1; way <= 1; way += 2)
        for (int arm = 0; arm < 2; arm++) {
            float a0 = at, c0 = mid, step = 13 * p.u;
            int n = (int)((arm ? 12 : 21) * grown);
            for (int i = 0; i < n; i++) {
                float r = chance(p.seed + again * 31 + i * 5 + arm * 400, way + 8), a1 = a0 + way * step * (0.6f + 0.8f * chance(p.seed + again * 17 + i, 3 + arm)), c1 = T * (0.1f + 0.8f * r), a = fade * (1 - 0.75f * i / 21);
                if (i < 2) c1 = mid + (c1 - mid) * 0.5f;
                if (std::fabs(a1 - at) > 275 * p.u) break;
                bolt(a0, c0, a1, c1, (arm ? 1.1f : 1.9f) * p.u, a * (arm ? 0.6f : 1));
                if (!arm && chance(p.seed + again * 13 + i, 9) < 0.28f) bolt(a1, c1, a1 + way * 9 * p.u, c1 + (c1 < T / 2 ? 1 : -1) * 13 * p.u, 0.9f * p.u, a * 0.6f);
                a0 = a1;
                c0 = c1;
            }
        }
    dot(s, p.x, p.y, 62 * p.u, p.one, 0.55f * fade, true);
    dot(s, p.x, p.y, 20 * p.u, p.core, fade, true);
}
static void splash(const Play& p) {
    const Stage& s = p.s;
    float at = s.side ? p.y : p.x, drain = 1 - smooth((p.k - 0.45f) / 0.55f), spread = (40 + 250 * smooth(p.t / 0.8f)) * p.u;
    int lo = max((int)(s.side ? s.clip.top : s.clip.left), (int)(at - spread)), hi = min((int)(s.side ? s.clip.bottom : s.clip.right), (int)(at + spread) + 1), T = s.thick();
    for (int i = lo; i < hi; i++) {   // the water that is left, with waves running outwards
        float d = std::fabs(i + 0.5f - at), in = smooth((1 - d / spread) * 2.2f), x = d / p.u;
        float high = (9 + 13 * std::exp(-p.t * 1.7f) * wave(x * 0.085f - p.t * 13 + 1.2f) + 26 * std::exp(-p.t * 6 - x * x / 900)) * in * drain * p.u;
        for (int up = 0; up < T && up < high; up++) {
            unsigned& to = s.side ? s.at(i, up) : s.px[(ptrdiff_t)(s.h - 1 - up) * s.stride + i];
            float left = high - up, crest = clamp01(1 - left / (3.5f * p.u));
            put(to, mix(mix(mix(p.two, p.one, 0.45f), p.one, up / (float)T * 1.6f > 1 ? 1 : up / (float)T * 1.6f), p.core, crest * 0.75f), clamp01(left) * (0.55f + 0.35f * crest));
        }
    }
    for (int i = 0; i < 26; i++) {
        float vx = p.rnd(i, 1, -1, 1) * 260;
        Flight f = fly(vx, p.rnd(i, 2, -400, -140), 1.1f, 900, p.t);
        float y = p.y + f.y * p.u, r = p.rnd(i, 3, 1.6f, 3.6f) * p.u;
        if (y > p.floor() - r || p.k > 0.9f) continue;
        Tone c = p.tint(i);
        dot(s, p.x + f.x * p.u, y, r, c, 0.9f * drain, false);
        dot(s, p.x + f.x * p.u - r * 0.3f, y - r * 0.3f, r * 0.5f, p.core, 0.8f * drain, true);
    }
}
static float bounced(float h, float v, float g, float t) {   // the height of a ball that starts at h with the speed v upwards
    for (int n = 0; n < 14; n++) {
        float land = std::sqrt(v * v + 2 * g * h), lasts = (v + land) / g;
        if (t < lasts) return h + v * t - g * t * t / 2;
        t -= lasts;
        h = 0;
        v = land * 0.76f;
    }
    return 0;
}
static void balls(const Play& p) {
    float fade = clamp01((1 - p.k) * 5), g = 950;
    for (int i = 0; i < 12; i++) {
        float r = p.rnd(i, 1, 3.6f, 7) * p.u, vx = p.rnd(i, 2, -1, 1), e = (1 - std::exp(-0.9f * p.t)) / 0.9f;
        float x = p.x + vx * 330 * e * p.u, y, v = p.rnd(i, 3, 60, 270);
        if (p.s.side) {   // it falls along the bar and bounces off its sides
            y = p.y + fly(0, -v, 0.7f, 560, p.t).y * p.u;
            float room = max(1.0f, p.s.w - 2 * r), q = std::fmod(std::fabs(x - r), 2 * room);
            x = r + (q > room ? 2 * room - q : q);
        } else y = p.floor() - r - bounced(max(0.0f, (p.floor() - r - p.y) / p.u), v, g, p.t) * p.u;
        Tone c = p.tint(i, true);
        dot(p.s, x, y, r + 0.5f, mix(c, {0, 0, 0}, 0.18f), fade, false);
        dot(p.s, x - r * 0.1f, y - r * 0.12f, r * 0.85f, c, fade, false);
        dot(p.s, x - r * 0.32f, y - r * 0.36f, r * 0.55f, {1, 1, 1}, 0.75f * fade, true);
    }
}
static void pixels(const Play& p) {
    const Stage& s = p.s;
    float cell = max(3.0f, std::round(7 * p.u)), front = 330 * p.u * (1 - (1 - p.k) * (1 - p.k)), reach = 250 * p.u;
    int i0 = (int)std::floor(max((float)s.clip.left, p.x - reach) / cell), i1 = (int)(min((float)s.clip.right, p.x + reach) / cell), j0 = (int)std::floor(max((float)s.clip.top, p.y - reach) / cell), j1 = (int)(min((float)s.clip.bottom, p.y + reach) / cell);
    for (int j = j0; j <= j1; j++)
        for (int i = i0; i <= i1; i++) {
            float dx = (i + 0.5f) * cell - p.x, dy = (j + 0.5f) * cell - p.y, d = std::sqrt(dx * dx + dy * dy), r = chance(p.seed + i * 131, j + 77);
            float q = (front - d) / p.u - r * 46;   // how long ago the ring came by, in its own measure
            if (q < 0 || d > reach) continue;
            float a = (1 - q / (34 + 60 * r)) * clamp01((1 - d / reach) * 3);
            if (a <= 0) continue;
            float in = cell * 0.5f * (1 - min(1.0f, a * 1.25f)) + 0.5f;
            Tone c = p.hue == 2 ? rainbow(d / reach + r * 0.2f) : mix(p.one, p.two, r);
            square(s, i * cell + in, j * cell + in, cell - 2 * in + 0.5f, cell - 2 * in + 0.5f, q < 9 ? mix(c, p.core, 1 - q / 9) : c, min(1.0f, a * 1.2f));
        }
}
static void heart(const Stage& s, float x, float y, float r, const Tone& c, float a) {
    float reach = r * 1.25f;
    for (int j = max((int)s.clip.top, (int)(y - reach)); j <= min((int)s.clip.bottom - 1, (int)(y + reach)); j++)
        for (int i = max((int)s.clip.left, (int)(x - reach)); i <= min((int)s.clip.right - 1, (int)(x + reach)); i++) {
            int in = 0;
            for (int n = 0; n < 9; n++) {   // nine points in every pixel make a soft outline
                float hx = (i + (n % 3 + 0.5f) / 3 - x) / r, hy = -(j + (n / 3 + 0.5f) / 3 - y) / r + 0.1f, q = hx * hx + hy * hy - 1;
                in += q * q * q - hx * hx * hy * hy * hy <= 0;
            }
            if (in) put(s.px[(ptrdiff_t)j * s.stride + i], c, a * in / 9);
        }
}
static void hearts(const Play& p) {
    for (int i = 0; i < 13; i++) {
        float late = p.rnd(i, 1) * 0.55f * (i > 0), t = p.t - late, lasts = 1.1f;
        if (t < 0 || t > lasts) continue;
        float q = t / lasts, pop = q < 0.15f ? q / 0.15f * 1.15f : 1.15f - 0.15f * smooth((q - 0.15f) / 0.1f), side = i ? p.rnd(i, 2, -1, 1) * 78 : 0;
        float x = p.x + ((p.s.side ? side * 0.2f : side) + 5 * wave(t * 5 + i)) * p.u, y = p.y + ((p.s.side ? side : 0) + p.rnd(i, 3, -3, 13) - p.rnd(i, 4, 20, 38) * t) * p.u, r = (i ? p.rnd(i, 5, 4, 8.5f) : 11) * p.u * pop;
        Tone c = p.hue ? p.tint(i) : mix({1, 0.18f, 0.36f}, {1, 0.5f, 0.68f}, p.rnd(i, 40));
        heart(p.s, x, y, r, c, clamp01((1 - q) * 2.6f));
    }
}
static void ink(const Play& p) {
    float out = 1 - std::exp(-p.t * 4), fade = clamp01((1 - p.k) * 1.6f);
    for (int i = 0; i < 20; i++) {
        float turn = 6.2832f * p.rnd(i, 1) + p.t * p.rnd(i, 2, -0.8f, 0.8f), far_ = (i % 2 ? 100 : 45) * p.rnd(i, 3, 0.1f, 1) * out, r = p.rnd(i, 4, 14, 34) * (0.25f + 0.75f * out) * (1 - 0.35f * p.k);
        dot(p.s, p.x + std::cos(turn) * far_ * (p.s.side ? 0.4f : 1) * p.u, p.y + std::sin(turn) * far_ * (p.s.side ? 1 : 0.4f) * p.u, r * p.u, p.tint(i), 0.62f * fade, true);
    }
}
static void whirl(const Play& p) {
    const float turnIn = 0.75f;   // seconds until everything is in the middle; then it bursts
    float T = p.s.thick() * 0.44f, k = p.t / turnIn;
    if (k < 1) {
        auto at = [&](int i, float k) {
            float r = p.rnd(i, 1, 60, 175) * p.u * (1 - k * k), a = 6.2832f * p.rnd(i, 2) + 9 * k * k + 3 * k, flat = min(r, T);
            return Flight{p.x + std::cos(a) * (p.s.side ? flat : r), p.y + std::sin(a) * (p.s.side ? r : flat)};
        };
        for (int i = 0; i < 44; i++) {
            float a = min(1.0f, k * 4);
            Flight was = {};
            for (int n = 0; n < 4; n++) {   // its trail is bent, so it is four short pieces
                Flight now = at(i, max(0.0f, k - (3 - n) * 0.035f));
                if (n) streak(p.s, was.x, was.y, now.x, now.y, 2.2f * p.u, p.tint(i), a * (n - 1) / 3, a * n / 3);
                was = now;
            }
        }
        dot(p.s, p.x, p.y, (6 + 26 * k * k) * p.u, p.core, 0.8f * k, true);
        return;
    }
    sparks(p, turnIn, 40);
}

void paintClicks(const BarView& b, const Stage& s) {
    static void (*const how[])(const Play&) = {nullptr, ripple, [](const Play& p) { sparks(p); }, confetti, rush, lightning, splash, balls, pixels, hearts, ink, whirl};
    if (!b.clicks.n) return;
    const Design& d = b.d;
    Tone one = d.clickHue == 1 && d.click1 ? tone(colourOf(d.click1)) : tone(b.theme.accent), two = d.clickHue == 1 && d.click2 ? tone(colourOf(d.click2)) : turned(one, 0.14f);
    for (int i = 0; i < b.clicks.n; i++) {
        const Click& c = b.clicks.one[i];
        float along = c.at - b.at;
        Play p = {s, s.side ? c.across : along, s.side ? along : c.across, sizeOf(b, c), (float)c.age, clamp01((float)(c.age / timeOf(b, c))), c.seed, d.clickHue, one, two, s.light ? mix(one, {1, 1, 1}, 0.25f) : mix(one, {1, 1, 1}, 0.75f)};
        if (d.clickHue == 2) { p.one = rainbow(c.seed * 0.0137f); p.two = rainbow(c.seed * 0.0137f + 0.2f); p.core = mix(p.one, {1, 1, 1}, s.light ? 0.25f : 0.75f); }
        how[c.kind](p);
    }
}
