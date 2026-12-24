#include "paint.h"
#include <algorithm>
#include <cmath>
#include <cstring>

static const int kMostDrawn = 24;     // frames
static float unit(float v) { return v < 0 ? 0 : v > 1 ? 1 : v; }

void Paper::clear(int width, int height) {
    w = max(1, width);
    h = max(1, height);
    at = 0;
    busy_ = false;
    frames.assign(1, {std::vector<unsigned>((size_t)w * h), 200});
}
bool Paper::load(const std::wstring& name, int width, int height) {
    clear(width, height);
    auto p = openPicture(name);
    if (!p) return false;
    PictureLayer l;
    double t = 0;
    frames.clear();
    for (int i = 0; i < min(p->frames(), kMostDrawn); i++) {
        const unsigned* px = l.paint(name, {p->w == w && p->h == h ? 4 : 3, 50}, w, h, 96, h > w, t + 0.001);
        if (!px) { clear(width, height); return false; }
        frames.push_back({std::vector<unsigned>(px, px + (size_t)w * h), p->delays[i]});
        t += p->delays[i] / 1000.0;
    }
    return true;
}
bool Paper::empty() const {
    for (auto& f : frames) for (unsigned v : f.px) if (v) return false;
    return true;
}
std::wstring Paper::keep() const { return empty() ? L"" : keepPicture(L"Drawing", w, h, frames); }
void Paper::addFrame(bool copy) {
    if ((int)frames.size() >= kMostDrawn || busy_) return;
    Frame f = frames[at];
    if (!copy) std::fill(f.px.begin(), f.px.end(), 0);
    frames.insert(frames.begin() + ++at, f);
}
void Paper::dropFrame() {
    if (frames.size() < 2 || busy_) return;
    frames.erase(frames.begin() + at);
    at = min(at, (int)frames.size() - 1);
}

// ---- a stroke --------------------------------------------------------------------------
// While the mouse is down the whole stroke is collected in a mask, so that it does not get darker
// where it crosses itself.
void Paper::down(const Ink& ink, Point2 p) {
    if (busy_ || frames.empty()) return;
    ink_ = ink;
    ink_.size = max(1.0f, min(400.0f, ink.size));
    from_ = last_ = p;
    was_ = frames[at].px;
    if (ink_.tool == Tool::Fill) { fill(p); return; }
    mask_.assign((size_t)w * h, 0);
    touched_ = {};
    busy_ = true;
    if (prints()) print(p);
    else if (ink_.tool <= Tool::Eraser) cover(p, p);
}
void Paper::move(Point2 p, bool straight) {
    if (!busy_) return;
    if (prints()) {
        if (stampW > 0 && stampH > 0 && std::hypot(p.x - last_.x, p.y - last_.y) >= max(stampW, stampH) * printScale() * 1.1f) { last_ = p; print(p); }   // a row of them
        return;
    }
    if (ink_.tool <= Tool::Eraser) {
        if (straight) { if (std::fabs(p.x - from_.x) > std::fabs(p.y - from_.y)) p.y = from_.y; else p.x = from_.x; }
        cover(last_, p);
        last_ = p;
        return;
    }
    if (straight) {
        float dx = p.x - from_.x, dy = p.y - from_.y, m = max(std::fabs(dx), std::fabs(dy));
        if (ink_.tool == Tool::Line) { if (std::fabs(dx) > 2 * std::fabs(dy)) p.y = from_.y; else if (std::fabs(dy) > 2 * std::fabs(dx)) p.x = from_.x; else p = {from_.x + std::copysign(m, dx), from_.y + std::copysign(m, dy)}; }
        else p = {from_.x + std::copysign(m, dx), from_.y + std::copysign(m, dy)};
    }
    // A shape follows the mouse, so it is drawn anew each time
    RECT old = touched_;
    for (int y = old.top; y < old.bottom; y++) memset(&mask_[(size_t)y * w + old.left], 0, old.right - old.left);
    touched_ = {};
    if (ink_.tool == Tool::Line) cover(from_, p); else outline(from_, p);
    lay(old);
}
void Paper::up() { busy_ = false; }
void Paper::cancel() { if (busy_) { frames[at].px = was_; busy_ = false; } }

static RECT clipped(float x0, float y0, float x1, float y1, int w, int h) {
    auto in = [](float v, int most) { return (LONG)max(0.0f, min((float)most, v)); };
    RECT r = {in(std::floor(x0), w), in(std::floor(y0), h), in(std::ceil(x1), w), in(std::ceil(y1), h)};
    if (r.right <= r.left || r.bottom <= r.top) return {};
    return r;
}
static void join(RECT& a, const RECT& b) { RECT s; if (UnionRect(&s, &a, &b)) a = s; }

void Paper::cover(Point2 a, Point2 b) {
    for (int i = 0; i <= (int)ink_.mirror; i++) {
        if (i) { a = other(a); b = other(b); }
        if (ink_.tool == Tool::Spray) spray(a, b); else stroke(a, b);
    }
}
void Paper::outline(Point2 a, Point2 b) {
    shape(a, b);
    if (ink_.mirror) shape(other(a), other(b));
}
void Paper::spray(Point2 a, Point2 b) {   // small dots, closer together in the middle
    float r = ink_.size, way = std::hypot(b.x - a.x, b.y - a.y);
    int n = max(1, min(4000, (int)((way + 2) * max(1.0f, r / 6))));
    auto dice = [&] { dice_ = dice_ * 1664525u + 1013904223u; return (dice_ >> 8) / 16777216.0f; };
    for (int i = 0; i < n; i++) {
        float k = dice(), turn = dice() * 6.2831853f, far_ = r * dice() * (0.4f + 0.6f * dice()), dot = 0.5f + dice() * max(0.4f, r / 24);
        float cx = a.x + (b.x - a.x) * k + far_ * std::cos(turn), cy = a.y + (b.y - a.y) * k + far_ * std::sin(turn);
        RECT q = clipped(cx - dot - 1, cy - dot - 1, cx + dot + 1, cy + dot + 1, w, h);
        for (int y = q.top; y < q.bottom; y++)
            for (int x = q.left; x < q.right; x++) {
                BYTE& m = mask_[(size_t)y * w + x];
                m = max(m, (BYTE)(unit(dot + 0.5f - std::hypot(x + 0.5f - cx, y + 0.5f - cy)) * 255 + 0.5f));
            }
    }
    RECT all = clipped(min(a.x, b.x) - r * 1.1f - 3, min(a.y, b.y) - r * 1.1f - 3, max(a.x, b.x) + r * 1.1f + 3, max(a.y, b.y) + r * 1.1f + 3, w, h);
    join(touched_, all);
    lay(all);
}
void Paper::stroke(Point2 a, Point2 b) {
    bool soft = ink_.tool == Tool::Soft || ink_.tool == Tool::Neon;
    float r = ink_.size / 2, reach = ink_.tool == Tool::Neon ? r * 2.2f + 2 : r + 1;
    RECT q = clipped(min(a.x, b.x) - reach, min(a.y, b.y) - reach, max(a.x, b.x) + reach, max(a.y, b.y) + reach, w, h);
    float dx = b.x - a.x, dy = b.y - a.y, len2 = max(1e-6f, dx * dx + dy * dy);
    for (int y = q.top; y < q.bottom; y++)
        for (int x = q.left; x < q.right; x++) {
            float X = x + 0.5f - a.x, Y = y + 0.5f - a.y, k = unit((X * dx + Y * dy) / len2), d = std::hypot(X - k * dx, Y - k * dy);
            float v = soft ? unit(1 - d / reach) : unit(r + 0.5f - d);
            if (soft) v = v * v * (3 - 2 * v);
            BYTE& m = mask_[(size_t)y * w + x];
            m = max(m, (BYTE)(v * 255 + 0.5f));
        }
    join(touched_, q);
    lay(q);
}
void Paper::shape(Point2 a, Point2 b) {
    float cx = (a.x + b.x) / 2, cy = (a.y + b.y) / 2, rx = std::fabs(b.x - a.x) / 2, ry = std::fabs(b.y - a.y) / 2, t = ink_.size / 2;
    RECT q = clipped(cx - rx - t - 1, cy - ry - t - 1, cx + rx + t + 1, cy + ry + t + 1, w, h);
    for (int y = q.top; y < q.bottom; y++)
        for (int x = q.left; x < q.right; x++) {
            float X = std::fabs(x + 0.5f - cx), Y = std::fabs(y + 0.5f - cy), d;   // d: outside is above 0
            if (ink_.tool == Tool::Box) {
                float ox = X - rx, oy = Y - ry;
                d = ox > 0 && oy > 0 ? std::hypot(ox, oy) : max(ox, oy);
            } else {   // close to the distance from an ellipse
                float ex = max(rx, 0.5f), ey = max(ry, 0.5f), k = std::hypot(X / ex, Y / ey), g = std::hypot(X / (ex * ex), Y / (ey * ey));
                d = g > 1e-6f ? k * (k - 1) / g : -min(ex, ey);
            }
            float v = unit(t + 0.5f - (ink_.filled ? d : std::fabs(d)));
            BYTE& m = mask_[(size_t)y * w + x];
            m = max(m, (BYTE)(v * 255 + 0.5f));
        }
    join(touched_, q);
    lay(q);
}
static unsigned rainbow(float h) {
    auto part = [&](float o) { float x = h * 6 + o; x -= std::floor(x / 6) * 6; return (unsigned)(unit(std::fabs(x - 3) - 1) * 255 + 0.5f); };
    return part(0) << 16 | part(4) << 8 | part(2);
}
unsigned Paper::inkAt(int x, int y, float in) const {
    unsigned c = ink_.rainbow ? rainbow((w >= h ? x : y) / (max(8, min(w, h)) * 5.0f) + (w >= h ? y : x) / (max(8, min(w, h)) * 12.0f)) : ink_.colour & 0xFFFFFF;
    if (ink_.tool != Tool::Neon) return c;
    float k = unit((in - 0.62f) / 0.3f);   // white in the middle
    unsigned out = 0;
    for (int s = 0; s < 24; s += 8) { float v = (float)(c >> s & 255); out |= (unsigned)(v + (255 - v) * k * 0.9f) << s; }
    return out;
}
void Paper::lay(RECT q) {
    std::vector<unsigned>& to = frames[at].px;
    float all = max(0, min(100, ink_.opacity)) / 100.0f;
    for (int y = q.top; y < q.bottom; y++)
        for (int x = q.left; x < q.right; x++) {
            size_t i = (size_t)y * w + x;
            unsigned v = was_[i];
            if (BYTE m = mask_[i]) {
                float in = m / 255.0f;
                unsigned a = (unsigned)(in * all * 255 + 0.5f), c = ink_.tool == Tool::Eraser ? 0 : inkAt(x, y, in) | 0xFF000000, o = 0;
                for (int s = 0; s < 32; s += 8) o |= ((c >> s & 255) * a + (v >> s & 255) * (255 - a) + 127) / 255 << s;
                v = o;
            }
            to[i] = v;
        }
}
void Paper::print(Point2 p) {
    if (stamp.empty() || stampW <= 0 || stampH <= 0) return;
    printOne(p);
    if (ink_.mirror) printOne(other(p));
}
void Paper::printOne(Point2 p) {
    float f = printScale(), W = stampW * f, H = stampH * f, x0 = p.x - W / 2, y0 = p.y - H / 2;
    RECT q = clipped(x0, y0, x0 + W, y0 + H, w, h);
    std::vector<unsigned>& to = frames[at].px;
    for (int y = q.top; y < q.bottom; y++)
        for (int x = q.left; x < q.right; x++) {
            // The average of what lies under this pixel, or the four nearest when it is made larger
            float u = (x + 0.5f - x0) / f - 0.5f, v = (y + 0.5f - y0) / f - 0.5f, sum[4] = {}, n = 0;
            int steps = max(2, min(8, (int)std::ceil(1 / f)));
            for (int j = 0; j < steps; j++)
                for (int i = 0; i < steps; i++) {
                    float gap = 1 / f / steps;
                    int X = (int)std::lround(u + (i - (steps - 1) / 2.0f) * gap), Y = (int)std::lround(v + (j - (steps - 1) / 2.0f) * gap);
                    n++;
                    if (X < 0 || Y < 0 || X >= stampW || Y >= stampH) continue;
                    unsigned c = stamp[(size_t)Y * stampW + X];
                    for (int s = 0; s < 4; s++) sum[s] += c >> s * 8 & 255;
                }
            unsigned& t = to[(size_t)y * w + x], o = 0;
            float all = max(0, min(100, ink_.opacity)) / 100.0f, a = sum[3] / n * all;
            for (int s = 0; s < 4; s++) o |= (unsigned)min(255.0f, sum[s] / n * all + (t >> s * 8 & 255) * (255 - a) / 255 + 0.5f) << s * 8;
            t = o;
        }
}
void Paper::fill(Point2 p) {   // everything that is connected and nearly the same
    int X = (int)std::floor(p.x), Y = (int)std::floor(p.y);
    if (X < 0 || Y < 0 || X >= w || Y >= h) return;
    unsigned is = was_[(size_t)Y * w + X];
    auto like = [&](unsigned v) { for (int s = 0; s < 32; s += 8) if (std::abs((int)(v >> s & 255) - (int)(is >> s & 255)) > 40) return false; return true; };
    mask_.assign((size_t)w * h, 0);
    std::vector<POINT> todo = {{X, Y}};
    while (!todo.empty()) {   // row by row, so that the list stays short
        POINT q = todo.back();
        todo.pop_back();
        size_t row = (size_t)q.y * w;
        if (mask_[row + q.x] || !like(was_[row + q.x])) continue;
        int a = q.x, b = q.x;
        while (a > 0 && !mask_[row + a - 1] && like(was_[row + a - 1])) a--;
        while (b + 1 < w && !mask_[row + b + 1] && like(was_[row + b + 1])) b++;
        memset(&mask_[row + a], 255, b - a + 1);
        for (int y = q.y - 1; y <= q.y + 1; y += 2) {
            if (y < 0 || y >= h) continue;
            bool in = false;
            for (int x = a; x <= b; x++) {
                bool now = !mask_[(size_t)y * w + x] && like(was_[(size_t)y * w + x]);
                if (now && !in) todo.push_back({x, y});
                in = now;
            }
        }
    }
    // One pixel further at half strength closes the seam along soft edges
    std::vector<BYTE> hard = mask_;
    for (int y = 0; y < h; y++)
        for (int x = 0; x < w; x++) {
            size_t i = (size_t)y * w + x;
            if (hard[i]) continue;
            if ((x && hard[i - 1]) || (x + 1 < w && hard[i + 1]) || (y && hard[i - w]) || (y + 1 < h && hard[i + w])) mask_[i] = 128;
        }
    lay({0, 0, w, h});
}

// ---- a drawing that moves by itself -------------------------------------------------------
bool Paper::animate(Life how) {
    if (busy_ || frames.empty()) return false;
    const std::vector<unsigned> from = frames[at].px;
    if (std::none_of(from.begin(), from.end(), [](unsigned v) { return v != 0; })) return false;
    const int n = 16, across = min(w, h), along = max(w, h);
    const float round = 6.2831853f;
    const bool lies = w >= h;
    std::vector<Frame> out(n);
    std::vector<float> each(along);   // for each place along the bar: how far it moves, or how strong it is
    for (int i = 0; i < n; i++) {
        float t = round * i / n;
        std::vector<unsigned>& to = out[i].px;
        out[i].delay = how == Life::Wave || how == Life::Bounce ? 60 : 100;
        to.assign(from.size(), 0);
        if (how == Life::Colours) {   // the colours go round, the brightness stays
            float c = std::cos(t), s = std::sin(t), m[9] = {0.299f + 0.701f * c + 0.168f * s, 0.587f - 0.587f * c + 0.330f * s, 0.114f - 0.114f * c - 0.497f * s, 0.299f - 0.299f * c - 0.328f * s,
                                                            0.587f + 0.413f * c + 0.035f * s, 0.114f - 0.114f * c + 0.292f * s, 0.299f - 0.300f * c + 1.250f * s, 0.587f - 0.588f * c - 1.050f * s, 0.114f + 0.886f * c - 0.203f * s};
            for (size_t k = 0; k < from.size(); k++) if (unsigned v = from[k]) {
                float r = (float)(v >> 16 & 255), g = (float)(v >> 8 & 255), b = (float)(v & 255), a = (float)(v >> 24);
                auto part = [&](int q) { return (unsigned)max(0.0f, min(a, m[q] * r + m[q + 1] * g + m[q + 2] * b + 0.5f)); };
                to[k] = (v & 0xFF000000) | part(0) << 16 | part(3) << 8 | part(6);
            }
            continue;
        }
        for (int a = 0; a < along; a++) {
            if (how == Life::Wave) each[a] = 0.13f * across * std::sin(round * a / (across * 5.0f) - t);
            else if (how == Life::Bounce) each[a] = -0.2f * across * std::fabs(std::sin(t));
            else if (how == Life::Pulse) each[a] = 0.65f + 0.35f * std::cos(t);
            else {   // each stretch of the bar has its own moment
                float cell = a / (across * 0.6f), part = cell - std::floor(cell);
                auto light = [&](unsigned c) { c = (c + 7) * 2654435761u; return 0.6f + 0.4f * std::cos(t + round * (c >> 16 & 255) / 256); };
                part = part * part * (3 - 2 * part);
                each[a] = light((unsigned)cell) * (1 - part) + light((unsigned)cell + 1) * part;
            }
        }
        bool moves_ = how == Life::Wave || how == Life::Bounce;
        for (int y = 0; y < h; y++)
            for (int x = 0; x < w; x++) {
                float e = each[lies ? x : y];
                unsigned one, two = 0;
                float k;   // how much of the second
                if (moves_) {
                    float b = (lies ? y : x) - e, f = std::floor(b);
                    int p = (int)f;
                    auto at_ = [&](int q) { return q < 0 || q >= across ? 0u : lies ? from[(size_t)q * w + x] : from[(size_t)y * w + q]; };
                    one = at_(p);
                    two = at_(p + 1);
                    k = b - f;
                } else { one = from[(size_t)y * w + x]; k = 1 - e; }
                if (!one && !two) continue;
                unsigned q = (unsigned)(256 * unit(k)), v = 0;
                v = (((one & 0xFF00FF) * (256 - q) + (two & 0xFF00FF) * q) >> 8 & 0xFF00FF) | (((one >> 8 & 0xFF00FF) * (256 - q) + (two >> 8 & 0xFF00FF) * q) & 0xFF00FF00);
                to[(size_t)y * w + x] = v;
            }
    }
    frames = std::move(out);
    at = 0;
    return true;
}
