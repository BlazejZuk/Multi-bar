// Effects that follow the mouse along the bar. Most of them grow from one thing: the warmth that the mouse leaves
// behind where it passes, which fades by itself. When nothing changes any more, no more pictures are drawn.
#include "brush.h"

enum { kNone, kLight, kComet, kWater, kSparks, kGrass, kDots, kColumns, kLightning, kFire, kBubbles, kColours, kCat };
static const float kCell = 4;          // units between two points of warmth
static const size_t kMostBits = 220;

static bool restless(int kind) { return kind == kLightning || kind == kFire; }   // moves also under a resting mouse, but not for ever
static bool warms(int kind) { return kind != kComet && kind != kSparks && kind != kLightning && kind != kBubbles && kind != kCat && kind != kColours; }
static float thickOf(const BarView& b) { return (b.side() ? b.size.cx : b.size.cy) * 96.0f / b.dpi; }

// ---- one step -----------------------------------------------------------------------
static bool stepWarmth(Follow& f, float from, float to, float reach, float fades, double dt, float length, bool in) {
    f.heat.resize((size_t)(length / kCell) + 2);
    float lo = min(from, to), hi = max(from, to), quick = 1 - std::exp((float)-dt / 0.05f), slow = 1 - std::exp((float)-dt / fades);
    bool moving = false;
    for (size_t i = 0; i < f.heat.size(); i++) {
        float x = i * kCell, d = x < lo ? lo - x : x > hi ? x - hi : 0, &v = f.heat[i], goal = in ? smooth(1 - d / reach) : 0;
        if (v == goal) continue;
        v += (goal - v) * (goal > v ? quick : slow);
        if (std::fabs(goal - v) < 0.006f) v = goal; else moving = true;
    }
    return moving;
}
static bool stepWater(Follow& f, float to, float moved, double dt, float thick, bool in) {   // a row of points that pull at their neighbours
    size_t n = f.heat.size();
    f.high.resize(n);
    f.pace.resize(n);
    int times = max(1, (int)std::ceil(dt / 0.006));
    float h = (float)dt / times, most = 0, push = in ? min(26.0f, std::fabs(moved) / (float)dt * 0.035f) : 0;
    for (int k = 0; k < times; k++) {
        for (size_t i = 0; i < n; i++) {
            float l = f.high[i ? i - 1 : i], r = f.high[i + 1 < n ? i + 1 : i], d = (i * kCell - to) / 26;
            float a = (l + r - 2 * f.high[i]) * 4200 - f.high[i] * 14 - f.pace[i] * 2.4f;
            if (push && d > -1 && d < 1) a += push * 480 * d * (1 - d * d) * (moved < 0 ? -1 : 1);   // up before it, down behind it
            f.pace[i] += a * h;
        }
        for (size_t i = 0; i < n; i++) f.high[i] = max(-thick * 0.35f, min(thick * 0.45f, f.high[i] + f.pace[i] * h));
    }
    for (size_t i = 0; i < n; i++) most = max(most, max(std::fabs(f.high[i]), std::fabs(f.pace[i]) * 0.06f));
    if (most > 0.12f) return true;
    std::fill(f.high.begin(), f.high.end(), 0.0f);
    std::fill(f.pace.begin(), f.pace.end(), 0.0f);
    return false;
}
static void stepCat(Follow& f, float to, double dt, bool in, float size) {
    float far_ = to - f.x, side = far_ < 0 ? -1.0f : 1.0f, gap = 13 * size, goal = 0;
    if (in && std::fabs(far_) > gap) goal = side * min(620.0f, 40 + (std::fabs(far_) - gap) * 5);
    f.speed += (goal - f.speed) * (1 - std::exp((float)-dt / 0.09f));
    if (!goal && std::fabs(f.speed) < 6) f.speed = 0;
    f.x += f.speed * (float)dt;
    f.way += std::fabs(f.speed) * (float)dt;
    if (std::fabs(f.speed) > 12) { f.debt = f.speed < 0 ? -1.0f : 1.0f; f.still = 0; }   // debt: the way it looks
}

bool followStirs(const BarView& b) {
    const Follow& f = b.follow;
    bool here = b.mouseAcross >= 0;
    return here != f.in || (here && std::fabs(b.mouse * 96 / b.dpi - f.seenX) > 0.05f);
}
bool stepFollow(BarView& b, double dt) {
    const Design& d = b.d;
    Follow& f = b.follow;
    if (f.kind != d.follow) { f = Follow(); f.kind = d.follow; }
    if (!d.follow) return false;
    const float u = b.dpi / 96.0f, thick = thickOf(b), length = b.space / u, size = d.followSize / 100.0f, stay = d.followStay / 100.0f, step = (float)dt;
    bool here = b.mouseAcross >= 0;
    float x = b.mouse / u, up = b.mouseAcross / u;
    if (d.edge == 0 || d.edge == 3) up = thick - up;
    if (!here) { x = f.seenX; up = f.seenUp; }
    bool first = here && !f.in;
    if (first) {   // it comes in where the mouse does
        if (d.follow != kCat || f.fade <= 0) { f.x = x; f.up = up; }
        f.seenX = x;
        f.seenUp = up;
    }
    f.in = here;
    float dx = x - f.seenX, dy = up - f.seenUp, moved = std::sqrt(dx * dx + dy * dy), wasX = f.x;
    f.still = d.follow != kCat && (moved > 0.05f || first) ? 0 : f.still + step;   // a cat minds only its own steps
    f.seenX = x;
    f.seenUp = up;
    f.t += step;
    bool on = here && !(restless(d.follow) && f.still > 20), moving = false;
    float fade = on ? 1.0f : 0.0f;
    if (d.follow != kCat && f.fade != fade) { f.fade = on ? min(1.0f, f.fade + step / 0.12f) : max(0.0f, f.fade - step / (0.25f * max(1.0f, stay))); moving = true; }
    if (d.follow == kCat) {
        if (here) f.fade = 1; else if (f.fade > 0) f.fade = 1;   // once there, it stays
        if (f.fade <= 0) return false;
        stepCat(f, x, min(dt, 0.05), here, size);
        const float sleep = 7, beat = std::fmod(f.still, 2.6f);
        f.wait = f.speed ? 0 : min(sleep - f.still, beat < 2.4f ? 2.401f - beat : 2.601f - beat);   // to the next time it blinks
        return f.still < sleep;
    }
    f.way += moved;
    float quick = 1 - std::exp(-step / 0.035f);
    f.x += (x - f.x) * quick;
    f.up += (up - f.up) * quick;
    if (std::fabs(x - f.x) + std::fabs(up - f.up) < 0.15f) { f.x = x; f.up = up; } else moving = true;
    float speed = dx / step;
    f.speed += (speed - f.speed) * (1 - std::exp(-step / 0.09f));
    if (std::fabs(f.speed) < 4 && !speed) f.speed = 0; else moving = true;

    if (warms(d.follow)) {
        float reach = (d.follow == kLight ? 130 : d.follow == kWater ? 120 : d.follow == kGrass ? 105 : d.follow == kFire ? 62 : 95) * size;
        moving |= stepWarmth(f, wasX, f.x, reach, (d.follow == kWater ? 0.55f : d.follow == kFire ? 0.3f : 0.38f) * stay, dt, length, on);
    }
    if (d.follow == kWater) moving |= stepWater(f, x, dx, dt, thick, here);

    // Bits that live on their own
    auto add = [&](float bx, float by, float vx, float vy, float life, float s) {
        if (f.bits.size() >= kMostBits) f.bits.erase(f.bits.begin());
        static int seed;
        f.bits.push_back({bx, by, vx, vy, 0, life, s, ++seed & 0xFFFF});
    };
    static int n;
    auto any = [&] { return chance(++n & 0xFFFFF, 77); };
    if (d.follow == kComet && on && (first || f.still < 0.3f) && (f.bits.empty() || std::fabs(f.bits.back().x - f.x) + std::fabs(f.bits.back().y - f.up) > 1.5f)) add(f.x, f.up, 0, 0, 0.5f * stay, 1);
    if (d.follow == kSparks) {
        f.debt = min(40.0f, f.debt + moved / 5);
        for (; f.debt >= 1; f.debt--) {
            float k = any();
            add(x - dx * k, up - dy * k, speed * 0.1f * any() + 110 * (any() - 0.5f), 25 + 95 * any(), (0.45f + 0.75f * any()) * stay, 0.7f + 0.9f * any());
        }
    }
    if (d.follow == kBubbles) {
        f.debt = min(20.0f, f.debt + moved / 13 + (on && f.still < 6 ? step * 5 : 0));
        for (; f.debt >= 1; f.debt--) { float k = any(); add(x - dx * k + 26 * size * (any() - 0.5f), up - dy * k - 4, 10 * (any() - 0.5f), 14 + 30 * any(), 3 * stay, 1.6f + 4.6f * k * any()); }
        moving |= on && f.still < 6;
    }
    if (d.follow == kFire && on) {
        f.debt = min(8.0f, f.debt + step * 16 + moved / 30);
        for (; f.debt >= 1; f.debt--) add(f.x + 70 * size * (any() - 0.5f), 3 + 5 * any(), f.speed * 0.08f + 20 * (any() - 0.5f), 25 + 45 * any(), 0.4f + 0.6f * any(), 0.6f + 0.6f * any());
    }
    for (auto& p : f.bits) {
        p.age += step;
        if (d.follow == kSparks) {
            p.vy -= 260 * step;
            if (p.y < 1 && p.vy < 0) { p.y = 1; p.vy *= -0.45f; p.vx *= 0.7f; }   // they bounce on the ground
        }
        p.x += p.vx * step;
        p.y += p.vy * step;
        if (d.follow == kBubbles && p.y > thick + 6) p.age = p.life;
    }
    f.bits.erase(std::remove_if(f.bits.begin(), f.bits.end(), [](const Follow::Bit& p) { return p.age >= p.life; }), f.bits.end());
    return moving || !f.bits.empty() || (restless(d.follow) && on);
}

bool followSpan(const BarView& b, int& lo, int& hi) {
    const Follow& f = b.follow;
    if (!f.kind || (f.fade <= 0 && f.bits.empty() && f.heat.empty())) return false;
    float u = b.dpi / 96.0f, size = b.d.followSize / 100.0f, l = 1e9f, h = -1e9f;
    auto add = [&](float x, float r) { l = min(l, x - r); h = max(h, x + r); };
    if (f.kind == kColours) { lo = 0; hi = b.space; return f.fade > 0; }
    if (f.kind == kCat) add(f.x, 26 * size + 14);
    if (f.fade > 0 && f.kind == kComet) add(f.x, 30 * size);
    if (f.fade > 0 && f.kind == kLightning) add(f.x, 190 * size);
    float air = f.kind == kGrass ? 16.0f : f.kind == kDots ? 14.0f : f.kind == kWater ? 24.0f : kCell * 2;
    for (size_t i = 0; i < f.heat.size(); i++) if (f.heat[i] > 0.01f || (i < f.high.size() && std::fabs(f.high[i]) > 0.25f)) add(i * kCell, air);
    for (auto& p : f.bits) add(p.x, 12 * max(1.0f, size));
    if (h < l) return false;
    lo = (int)std::floor(l * u);
    hi = (int)std::ceil(h * u);
    return true;
}

// ---- pictures ------------------------------------------------------------------------
static const char* const kCats[] = {   // looking right: two steps, sitting, sleeping. # fur, + light fur, o eye, = stripe
    "................"
    ".#..........#.#."
    "#...........###."
    "#..........##o##"
    ".#=##=##=######+"
    "..#############."
    "..###########+.."
    "..###+++++###..."
    ".##.##....#.##.."
    "##...........##.",
    "................"
    "............#.#."
    "............###."
    "##.........##o##"
    "..#=##=##=#####+"
    "..#############."
    "..###########+.."
    "..###+++++###..."
    "...##.#..##.#..."
    "....###...##....",
    "........#.#....."
    "........###....."
    ".......##o##...."
    ".......#####+..."
    "......#####....."
    ".....#=###+....."
    "....#=####+....."
    "#...######+....."
    "#..#=#####+....."
    ".#########.##...",
    "................"
    "................"
    "................"
    "................"
    "................"
    "....#####..#.#.."
    "..##=##=####=##."
    ".#############+."
    ".##############."
    "..###########++."};
static void cat(const BarView& b, const Stage& s, const Tone& fur) {
    const Follow& f = b.follow;
    const int W = 16, H = 10;
    float T = s.thick() / s.u;
    int q = max(1, (int)std::lround(T * 0.62f * b.d.followSize / 100 / H * s.u));   // one of its squares, in pixels
    q = min(q, max(1, s.thick() / (H + 1)));
    bool runs = std::fabs(f.speed) > 12, sleeps = !runs && f.still >= 6.99f, left = f.debt < 0;
    const char* p = kCats[runs ? (int)(f.way / 15) & 1 : sleeps ? 3 : 2];
    int x0 = (int)(f.x * s.u - b.at) - W * q / 2, jump = runs && ((int)(f.way / 15) & 1) ? q : 0;
    bool blinks = !runs && std::fmod(f.still, 2.6f) > 2.4f;
    Tone light = mix(fur, {1, 1, 1}, 0.6f), dark = mix(fur, {0, 0, 0}, 0.4f), eye = {0.08f, 0.1f, 0.08f};
    float a = b.d.followPower / 100.0f;
    auto square = [&](int i, int j, const Tone& c, float much) {
        for (int k = 0; k < q * q; k++) {
            int along = x0 + i * q + k % q, up = jump + j * q + k / q;
            if (up < 0 || up >= s.thick() || along < (s.side ? s.clip.top : s.clip.left) || along >= (s.side ? s.clip.bottom : s.clip.right)) continue;
            put(s.at(along, up), c, much);
        }
    };
    for (int j = 0; j < H; j++)
        for (int i = 0; i < W; i++) {
            char c = p[j * W + (left ? W - 1 - i : i)];
            if (c != '.') square(i, H - 1 - j, c == '+' ? light : c == '=' || (c == 'o' && blinks) ? dark : c == 'o' ? eye : fur, a);
        }
    if (sleeps) for (int k = 0; k < 7; k++) { square((left ? 1 : 12) + (k < 3 ? k : k == 3 ? 1 : k - 4), 9 - (k < 3 ? 0 : k == 3 ? 1 : 2) + 1, light, a * 0.8f); }
}

void paintFollow(const BarView& b, const Stage& whole) {
    const Follow& f = b.follow;
    const Design& d = b.d;
    if (!f.kind) return;
    // Only the piece of the bar that is drawn: x on it is x + from on the whole space, in units
    Stage s = whole;
    s.px = whole.px + (ptrdiff_t)whole.clip.top * whole.stride + whole.clip.left;
    s.w = whole.clip.right - whole.clip.left;
    s.h = whole.clip.bottom - whole.clip.top;
    s.clip = {0, 0, s.w, s.h};
    const float u = s.u, from = (b.at + (s.side ? whole.clip.top : whole.clip.left)) / u, T = s.thick() / u, L = s.length() / u, size = d.followSize / 100.0f, t = f.t;
    const float whole_ = max(1.0f, b.len / u), start = b.at / u, power = d.followPower / 100.0f;
    const bool ownLook = (d.followHue == 0 || f.kind == kCat) && !d.followColour;
    Tone one = d.followColour ? tone(colourOf(d.followColour)) : tone(b.theme.accent);
    if (ownLook) {
        if (f.kind == kGrass) one = {0.36f, 0.80f, 0.30f};
        if (f.kind == kFire) one = {1, 0.36f, 0.08f};
        if (f.kind == kWater) one = {0.20f, 0.60f, 1};
        if (f.kind == kLightning) one = {0.55f, 0.65f, 1};
        if (f.kind == kCat) one = {0.96f, 0.60f, 0.25f};
    }
    auto shade = [&](float x) -> Tone {   // of a place on the bar
        if (d.followHue == 0) return one;
        Tone c = rainbow(d.followHue == 1 ? 0.53f + 0.86f * (x - start) / whole_ : f.way / 900);
        return s.light ? mix(c, {0, 0, 0}, 0.12f) : mix(c, {1, 1, 1}, 0.14f);
    };
    auto warmth = [&](float x) {
        float i = x / kCell;
        int n = (int)i;
        return n < 0 || n + 1 >= (int)f.heat.size() ? 0 : f.heat[n] + (f.heat[n + 1] - f.heat[n]) * (i - n);
    };
    const Tone white = s.light ? Tone{0.15f, 0.15f, 0.2f} : Tone{1, 1, 1};
    auto spot = [&](float x, float up, float r, const Tone& c, float a, bool soft) {
        float along = (x - from) * u, y = up * u;
        if (s.side) dot(s, d.edge == 2 ? y : s.w - y, along, r * u, c, a, soft); else dot(s, along, d.edge == 0 ? s.h - y : y, r * u, c, a, soft);
    };
    auto thread = [&](float x0, float y0, float x1, float y1, float thick, const Tone& c, float a0, float a1, bool ends = true) {
        auto X = [&](float x, float y) { return s.side ? (d.edge == 2 ? y * u : s.w - y * u) : (x - from) * u; };
        auto Y = [&](float x, float y) { return s.side ? (x - from) * u : d.edge == 0 ? s.h - y * u : y * u; };
        streak(s, X(x0, y0), Y(x0, y0), X(x1, y1), Y(x1, y1), thick * u, c, a0, a1, ends);
    };

    switch (f.kind) {
    case kLight:
        field(s, 7, [&](float x, float up, Tone& c) {
            x += from;
            float v = warmth(x), dy = (up * T - f.up) / (T * 1.15f);
            c = shade(x);
            return power * v * (0.35f + 0.65f * v) * max(0.0f, 1 - dy * dy) * 0.9f;
        });
        spot(f.x, f.up, T * 0.55f, white, 0.38f * power * f.fade, true);
        break;
    case kComet: {
        const Follow::Bit* last = nullptr;
        for (auto& p : f.bits) {
            float k = 1 - p.age / p.life;
            if (last) {
                Tone c = shade(p.x);
                thread(last->x, last->y, p.x, p.y, (1 + 11 * k) * size, c, 0.22f * power * k, 0.22f * power * k, false);
                thread(last->x, last->y, p.x, p.y, (0.6f + 4 * k) * size, mix(c, white, 0.35f * k), 0.75f * power * k, 0.75f * power * k, false);
            }
            last = &p;
        }
        spot(f.x, f.up, 21 * size, shade(f.x), 0.6f * power * f.fade, true);
        spot(f.x, f.up, 3.6f * size, mix(shade(f.x), white, 0.8f), power * f.fade, false);
        break;
    }
    case kWater: {
        auto level = [&](float x) {   // how high it stands
            float i = x / kCell;
            int n = (int)i;
            if (i < 0 || n + 1 >= (int)f.high.size()) return 0.0f;
            float h = f.high[n] + (f.high[n + 1] - f.high[n]) * (i - n), there = max(warmth(x), min(1.0f, std::fabs(h) / 5));
            return max(0.0f, T * 0.44f * smooth(there) + h * min(1.0f, there * 3));
        };
        if (d.followHue == 1) {   // a colour of its own at every place
            float last = -1, h = 0;
            field(s, 3, [&](float x, float up, Tone& c) {
                if (x != last) { last = x; h = level(x + from); }
                float in = h - up * T;
                if (in <= -1.5f) return 0.0f;
                c = mix(shade(x + from), white, 0.45f * max(0.0f, 1 - in / 5));
                return power * clamp01((in + 1.5f) / 3) * (0.45f + 0.4f * max(0.0f, 1 - in / 8));
            });
        } else {
            Tone c = shade(f.x);
            hills(s, mix(c, {0, 0, 0}, 0.25f), power * 0.4f, 0.3f, [&](float x) { return level(x + from + 9) * 0.85f; });
            hills(s, c, power * 0.5f, 0.9f, [&](float x) { return level(x + from); });
        }
        break;
    }
    case kSparks:
        for (auto& p : f.bits) {
            float k = 1 - p.age / p.life;
            Tone c = shade(p.x);
            spot(p.x, p.y, 5.5f * p.size * size, c, 0.55f * power * k, true);
            thread(p.x - p.vx * 0.022f, p.y - p.vy * 0.022f, p.x, p.y, 1.5f * p.size * size, mix(c, white, 0.6f), 0, power * min(1.0f, k * 2));
        }
        break;
    case kGrass: {
        const float each = 4.2f;
        for (int i = max(0, (int)((from - 14) / each)); i * each < from + L + 14; i++) {
            float x = i * each + 3 * chance(i, 1), v = warmth(x);
            if (v < 0.03f) continue;
            float away = x - f.x, near_ = f.fade * max(0.0f, 1 - std::fabs(away) / 44), h = T * (0.3f + 0.42f * chance(i, 2)) * v * (1 - 0.45f * near_ * near_);
            float lean = (away < 0 ? -1 : 1) * 15 * near_ * (1 - near_ * 0.4f) + max(-13.0f, min(13.0f, f.speed * 0.022f)) * v + 3 * (chance(i, 3) - 0.5f);
            Tone c = mix(shade(x), {0, 0, 0}, 0.45f * chance(i, 4));
            float mx = x + lean * 0.35f, my = h * 0.55f, w = 1.5f + chance(i, 5);
            thread(x, 0, mx, my, w, mix(c, {0, 0, 0}, 0.3f), power, power);
            thread(mx, my, x + lean, h, w * 0.7f, c, power, power * 0.8f);
            if (chance(i, 6) < 0.16f && v > 0.35f) {   // some of them flower
                Tone petal = rainbow(chance(i, 7));
                float r = 2.1f * smooth((v - 0.35f) * 2);
                for (int q = 0; q < 5; q++) spot(x + lean + r * 1.05f * std::sin(q * 1.2566f), h + r * 1.05f * std::cos(q * 1.2566f), r * 0.85f, mix(petal, {1, 1, 1}, 0.45f), power, false);
                spot(x + lean, h, r * 0.8f, {1, 0.85f, 0.3f}, power, false);
            }
        }
        break;
    }
    case kDots: {
        const float each = 9;
        int rows = max(1, (int)(T / each));
        for (int i = max(0, (int)((from - 14) / each)); i * each < from + L + 14; i++) {
            float x = (i + 0.5f) * each, v = warmth(x);
            if (v < 0.02f) continue;
            for (int j = 0; j < rows; j++) {
                float y = T / 2 + (j - (rows - 1) / 2.0f) * each, ax = x - f.x, ay = y - f.up, far_ = std::sqrt(ax * ax + ay * ay) + 0.01f;
                float near_ = f.fade * smooth(1 - far_ / (62 * size)), push = 9 * near_ * (1 - near_) * 2;
                spot(x + ax / far_ * push, y + ay / far_ * push, 0.9f + 2.3f * near_ + 0.5f * v, mix(shade(x), white, 0.4f * near_), power * (0.4f * v + 0.6f * near_), false);
            }
        }
        break;
    }
    case kColumns: {
        const float each = 8;
        for (int i = max(0, (int)(from / each) - 1); i * each < from + L; i++) {
            float x = (i + 0.5f) * each, v = warmth(x);
            if (v < 0.02f) continue;
            float h = T * 0.92f * v * v * (0.72f + 0.28f * chance(i, 9)) * u;
            Tone low = shade(x), high = mix(low, white, 0.4f);
            int x0 = (int)((i * each + 1 - from) * u), x1 = (int)((i * each + each - 1 - from) * u);
            for (int up = 0; up < min(s.thick(), (int)std::ceil(h)); up++) {
                float k = up / h;
                Tone c = mix(low, high, k * k);
                float a = power * clamp01(h - up) * (0.3f + 0.6f * k);
                for (int q = max(0, x0); q < min(s.length(), x1); q++) put(s.at(q, up), c, a);
            }
        }
        break;
    }
    case kLightning: {
        float x = f.x, y = f.up;
        Tone c = shade(x);
        int turn = (int)(t * 17);
        float age = t * 17 - turn;
        for (int k = 0; k < 4; k++) {
            int seed = turn * 7 + k * 131;
            float way = (k & 1 ? 1 : -1) * (45 + 125 * chance(seed, 1)) * size, px = x, py = y, ty = chance(seed, 2) < 0.5f ? 1.0f : T - 1, bright = power * f.fade * (1 - 0.45f * age) * (0.45f + 0.55f * chance(seed, 3));
            int n = max(3, (int)(std::fabs(way) / 9));
            for (int i = 1; i <= n; i++) {
                float q = (float)i / n, nx = x + way * q + 5 * (chance(seed + i, 4) - 0.5f), ny = i == n ? ty : max(1.0f, min(T - 1, y + (ty - y) * q * q + 17 * (chance(seed + i, 5) - 0.5f) * min(1.0f, 3 * (1 - q))));
                thread(px, py, nx, ny, 6, c, 0.24f * bright, 0.24f * bright, false);
                thread(px, py, nx, ny, 1.3f, mix(c, white, 0.75f), bright * (1 - 0.6f * (q - 1.0f / n)), bright * (1 - 0.6f * q));
                px = nx;
                py = ny;
            }
        }
        spot(x, y, 26 * size, c, (0.4f + 0.2f * chance(turn, 8)) * power * f.fade, true);
        spot(x, y, 2.6f, white, power * f.fade, false);
        break;
    }
    case kFire: {
        float last = -1, v = 0, high = 0;
        Tone hot, cool;
        field(s, 4, [&](float x, float up, Tone& c) {
            if (x != last) {
                last = x;
                float q = x + from - f.speed * 0.02f;
                v = warmth(x + from);
                high = v * (0.42f + 0.38f * half(q * 0.16f + t * 7 + 2 * wave(q * 0.05f - t * 3)) + 0.22f * half(q * 0.37f - t * 11));
                cool = shade(x + from);
                hot = ownLook ? Tone{1, 0.85f, 0.3f} : mix(cool, white, 0.55f);
            }
            if (high < 0.02f) return 0.0f;
            float k = up / high;
            c = mix(hot, cool, smooth(k * 1.3f - 0.1f));
            return power * smooth(1.15f - k) * min(1.0f, v * 2.2f);
        });
        for (auto& p : f.bits) {
            float k = 1 - p.age / p.life;
            Tone c = ownLook ? Tone{1, 0.62f, 0.2f} : shade(p.x);
            spot(p.x + 3 * wave(t * 6 + p.seed), p.y, 3.4f * p.size, c, 0.5f * power * k, true);
            spot(p.x + 3 * wave(t * 6 + p.seed), p.y, 1.1f * p.size, mix(c, white, 0.5f), power * k, false);
        }
        break;
    }
    case kBubbles:
        for (auto& p : f.bits) {
            float r = p.size * size * min(1.0f, p.age * 5), x = p.x + 3 * wave(f.t * 2.4f + p.seed), k = min(1.0f, (p.life - p.age) * 3) * power;
            if (r < 0.4f) continue;
            Tone c = shade(p.x);
            float X = (x - from) * u, Y = p.y * u, R = r * u;
            for (int a = max(0, (int)(X - R - 1)); a <= min(s.length() - 1, (int)(X + R + 1)); a++)
                for (int y = max(0, (int)(Y - R - 1)); y <= min(s.thick() - 1, (int)(Y + R + 1)); y++) {
                    float q = std::sqrt((a + 0.5f - X) * (a + 0.5f - X) + (y + 0.5f - Y) * (y + 0.5f - Y)), ring = clamp01(1.4f - std::fabs(q - R + 0.8f));
                    if (q < R + 1) put(s.at(a, y), mix(c, white, 0.35f * ring), k * max(ring * 0.9f, q < R ? 0.12f + 0.25f * q / R : 0));
                }
            spot(x - r * 0.35f, p.y + r * 0.35f, max(0.7f, r * 0.24f), {1, 1, 1}, k * 0.9f, false);
        }
        break;
    case kColours: {
        Tone here = rainbow(0.53f + 0.86f * (f.x - start) / whole_);
        if (d.followHue == 0) here = one;
        if (d.followHue == 2) here = rainbow(f.way / 900);
        Tone there = turned(here, 0.2f);
        field(s, 24, [&](float x, float up, Tone& c) {
            float q = clamp01(1 - std::fabs(x + from - f.x) / (whole_ * 0.55f));
            c = mix(there, here, q);
            return power * f.fade * (0.22f + 0.6f * q * q) * (1 - 0.25f * up);
        });
        break;
    }
    case kCat: cat(b, whole, one); break;
    }
}
