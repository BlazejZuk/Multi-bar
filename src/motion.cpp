// How the buttons of a bar move. The layout says where everything belongs; the pictures follow it.
// Everything depends on the time that passed, so it looks the same on every monitor.
#include "design.h"
#include <cmath>

static bool windowsAnimates() {
    static ULONGLONG looked = 0;
    static BOOL on = TRUE;
    if (!looked || GetTickCount64() - looked > 2000) {
        looked = GetTickCount64();
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &on, 0);
    }
    return on;
}
bool moves(const Design& d) { return d.motion == 0 ? windowsAnimates() : d.motion != 4; }
static float pace(const Design& d) { return d.motion == 2 ? 2.1f : d.motion == 3 ? 1.3f : 1; }

// ---- small movements ---------------------------------------------------------
static bool follow(float& v, float to, double dt, float tau, float close) {   // fast at first, then slower
    if (v == to) return false;
    v += (to - v) * (1 - std::exp((float)-dt / tau));
    if (std::fabs(to - v) < close) v = to;
    return true;
}
static bool swing(float& v, float& speed, float to, double dt) {   // overshoots a little, as on a spring
    if (v == to && speed == 0) return false;
    const float pull = 21, damp = 0.52f;
    int n = max(1, (int)std::ceil(dt / 0.004));
    float h = (float)dt / n;
    while (n--) { speed += (pull * pull * (to - v) - 2 * damp * pull * speed) * h; v += speed * h; }
    if (std::fabs(to - v) < 0.4f && std::fabs(speed) < 12) { v = to; speed = 0; }
    return true;
}
static bool line(float& v, float to, double dt, float up, float down) {   // evenly; up and down: seconds for all of it
    if (v == to) return false;
    v = to > v ? min(to, v + (float)dt / up) : max(to, v - (float)dt / down);
    return true;
}

// ---- finding out what changed ---------------------------------------------------
static std::wstring keyOf(const Item& i) {
    wchar_t n[60];
    _snwprintf(n, 60, L"%d %p %u ", (int)i.kind, i.all.empty() ? (void*)i.hwnd : (void*)i.all[0], i.id);
    bool own = i.kind != Kind::Pin && i.kind != Kind::Window && i.kind != Kind::Icon;
    return n + (i.kind == Kind::Pin ? i.app.target + i.app.aumid + i.app.args : own ? std::to_wstring(i.zone) + L"." + std::to_wstring(i.kind == Kind::Space || i.kind == Kind::Line ? i.part : 0) : L"");
}
static bool comesAndGoes(Kind k) { return k == Kind::Pin || k == Kind::Window || k == Kind::Icon; }

static void leave(BarView& b, const Act& a) { if (a.drawn) b.left.push_back({a.lo, a.hi}); }

void settleBar(BarView& b, const Scene& s) {
    bool first = b.acts.empty(), on = !first && moves(b.d);
    std::vector<Act> next(b.items.size()), old = std::move(b.acts);
    std::vector<bool> used(old.size());
    std::vector<int> open;
    for (size_t i = 0; i < next.size(); i++) {
        next[i].key = keyOf(b.items[i]);
        bool found = false;
        for (size_t k = 0; k < old.size() && !found; k++)
            if (!used[k] && old[k].key == next[i].key) { next[i] = std::move(old[k]); used[k] = found = true; }
        if (!found) open.push_back((int)i);
    }
    for (int i : open) {   // a window takes the place of its pin, and gives it back
        const std::wstring key = next[i].key, &slot = b.items[i].slot;
        bool found = false;
        for (size_t k = 0; k < old.size() && !found && !slot.empty(); k++)
            if (!used[k] && old[k].item.slot == slot) { next[i] = std::move(old[k]); next[i].key = key; used[k] = found = true; }
        if (!found) next[i].in = on && comesAndGoes(b.items[i].kind) && b.d.arrive != 4 ? 0.0f : 1.0f;
        next[i].drawn = found ? next[i].drawn : 0;
    }
    for (size_t i = 0; i < next.size(); i++) {
        Act& a = next[i];
        const Item& it = b.items[i];
        bool fresh = a.toLen == 0;
        a.gone = false;
        a.item = it;
        bool app = it.kind == Kind::Pin || it.kind == Kind::Window;
        if (app || it.kind == Kind::Icon) a.look = s.look(it, app ? (int)(b.px(b.d.icon) * (b.d.hoverStyle == 1 || b.d.hoverStyle == 4 ? 1 + b.d.grow / 100.0f : 1)) : b.px(b.d.trayIcon));
        a.toAt = (float)(b.from + (b.side() ? it.rc.top : it.rc.left));
        a.toLen = (float)(b.side() ? it.rc.bottom - it.rc.top : it.rc.right - it.rc.left);
        if (fresh || !on) { a.at = a.toAt; a.len = a.toLen; a.vAt = a.vLen = 0; }
        if (it.kind == Kind::Clock) {
            std::wstring t = clockText(b.d, s.now);
            if (t != a.text) {
                a.was = a.text;
                a.text = t;
                a.roll = on && b.d.roll && a.was.size() == t.size() ? 0.0f : 1.0f;
            }
        }
        if (a.look.starting && a.busy < 0 && on) a.busy = 0;
        if (!a.look.flash) a.wants = -1;
        else if (a.wants < 0) a.wants = 0;
        if (first) a.on = a.look.active ? 1.0f : 0.0f;
        a.content = contentOf(b, s, it, a.look);
    }
    for (size_t k = 0; k < old.size(); k++) {
        if (used[k]) continue;
        if (on && b.d.arrive != 4 && comesAndGoes(old[k].item.kind) && old[k].in > 0) {
            old[k].gone = true;
            old[k].glow = 0;
            next.push_back(std::move(old[k]));
        } else leave(b, old[k]);
    }
    b.acts = std::move(next);
    int length = b.side() ? b.size.cy : b.size.cx;
    if (!on || b.bodyLen == 0) { b.at = b.bodyAt = (float)b.from; b.len = b.bodyLen = (float)length; b.vAt = b.vLen = 0; }
}

MarkPlace markOf(const BarView& b, const Act& a, bool active) {
    const Design& d = b.d;
    float u = b.dpi / 96.0f, thick = d.markSize * u, whole = a.len + (d.fit ? (a.size - 1) * a.toLen : 0), c = a.at + a.push + whole / 2;
    if (d.mark == 2 || d.mark == 3) return {a.at + a.push, whole};
    float len = d.mark == 1 ? thick : min(a.len, (active ? d.markLong : max(4.0f, d.markLong * 0.38f)) * u);
    float shift = a.item.all.size() > 1 ? ((d.mark == 1 ? thick : 4 * u) + 2 * u) / 2 : 0;
    return {c - len / 2 - shift, len};
}

// ---- one step -----------------------------------------------------------------------
static bool isButton(Kind k) {
    return k == Kind::Start || k == Kind::Search || k == Kind::TaskView || k == Kind::Widgets || k == Kind::Pin || k == Kind::Window;
}
static bool magnify(BarView& b, double dt) {   // icons grow the more the nearer the mouse, and make room for each other
    if (b.d.hoverStyle != 4) {
        for (auto& a : b.acts) { a.size = 1; a.push = 0; }
        return false;
    }
    bool moving = false;
    float reach = 2.6f * b.px(max(b.d.button, b.d.icon)), all = 0, held = 0;
    for (auto& a : b.acts) {
        float to = 1;
        if (isButton(a.item.kind) && b.near_ > 0) {
            float far_ = std::fabs(b.mouse - (a.toAt + a.toLen / 2)) / reach;
            if (far_ < 1) to = 1 + b.d.grow / 100.0f * b.near_ * (0.5f + 0.5f * std::cos(3.14159f * far_));
        }
        moving |= follow(a.size, to, dt, 0.022f, 0.004f);
    }
    if (!b.d.fit) return moving;   // no room to give on a bar with a fixed length
    for (size_t i = 0; i < b.items.size(); i++) {   // what is under the mouse stays under the mouse
        Act& a = b.acts[i];
        float more = (a.size - 1) * a.toLen;
        a.push = all;
        if (b.mouse > a.toAt) held = all + more * min(1.0f, (b.mouse - a.toAt) / max(1.0f, a.toLen));
        all += more;
    }
    for (size_t i = 0; i < b.acts.size(); i++) b.acts[i].push = i < b.items.size() ? b.acts[i].push - held : 0;
    b.at -= held;
    b.len += all;
    return moving;
}

bool stepBar(BarView& b, double dt) {
    const Design& d = b.d;
    if (b.acts.size() < b.items.size()) return false;
    b.now = seconds();
    if (!moves(d)) {
        restBar(b);
        b.gentle = true;
        for (auto& a : b.acts) if (a.look.progressState & 1) return true;
        return false;
    }
    float slow = pace(d), tau = 0.045f * slow;
    bool springy = d.motion == 3, moving = false, gentle = false;
    auto go = [&](float& v, float& speed, float to) {
        if (springy) return swing(v, speed, to, dt);
        speed = 0;
        return follow(v, to, dt, tau, 0.4f);
    };
    moving |= line(b.near_, b.mouseAcross >= 0 ? 1.0f : 0.0f, dt, 0.09f * slow, 0.16f * slow);

    float step = (float)b.px(d.gap);
    for (size_t i = 0; i < b.acts.size(); i++) {
        Act& a = b.acts[i];
        bool there = i < b.items.size() && !a.gone, app = a.item.kind == Kind::Pin || a.item.kind == Kind::Window;
        float to = a.toAt;
        if (there && b.carriedOver >= 0 && b.down >= 0 && b.down < (int)b.items.size()) {
            // Others make room for the button that is being dragged.
            const Act& c = b.acts[b.down];
            int n = (int)i;
            if (n == b.down) to = b.carried - a.toLen / 2;
            else if (app && n > b.down && n <= b.carriedOver) to -= c.toLen + step;
            else if (app && n < b.down && n >= b.carriedOver) to += c.toLen + step;
        }
        if (there && (int)i == b.down && b.carriedOver >= 0) { a.at = to; a.vAt = 0; moving = true; }
        else moving |= go(a.at, a.vAt, to);
        moving |= go(a.len, a.vLen, a.toLen);
        moving |= line(a.in, there ? 1.0f : 0.0f, dt, (d.arrive == 3 ? 0.32f : 0.2f) * slow, 0.15f * slow);
        bool hot = there && ((int)i == b.hot || (int)i == b.over);
        if (!d.smooth) a.glow = hot;
        else moving |= line(a.glow, hot ? 1.0f : 0.0f, dt, (d.hoverStyle == 1 || d.hoverStyle == 2 ? 0.11f : 0.07f) * slow, 0.17f * slow);
        moving |= follow(a.press, there && (int)i == b.down && b.carriedOver < 0 ? 1.0f : 0.0f, dt, a.press > 0 && (int)i != b.down ? 0.06f * slow : 0.03f, 0.01f);
        moving |= line(a.on, a.look.active ? 1.0f : 0.0f, dt, 0.12f * slow, 0.16f * slow);
        if (a.roll < 1) gentle |= line(a.roll, 1, dt, 0.28f * slow, 1);
        if (a.tap >= 0) { a.tap += dt; moving = true; if (a.tap > 0.5) a.tap = -1; }
        if (a.busy >= 0) {   // to the end of the bounce it is in, so that nothing stops in the air
            const double hop = 0.62;
            bool ends = !a.look.starting && std::floor(a.busy / hop) != std::floor((a.busy + dt) / hop);
            a.busy = ends || d.starting == 3 ? -1 : a.busy + dt;
            moving = true;
        }
        if (a.wants >= 0 && d.attention && a.wants < 12) { a.wants += dt; gentle = true; }
        gentle |= (a.look.progressState & 1) != 0;
    }
    b.acts.erase(std::remove_if(b.acts.begin() + b.items.size(), b.acts.end(), [&](const Act& a) {
        if (a.in > 0) return false;
        leave(b, a);
        return true;
    }), b.acts.end());

    // The bar itself, if it is only as long as its contents
    int length = b.side() ? b.size.cy : b.size.cx;
    moving |= go(b.bodyAt, b.vAt, (float)b.from);
    moving |= go(b.bodyLen, b.vLen, (float)length);
    b.at = b.bodyAt;
    b.len = b.bodyLen;
    moving |= magnify(b, dt);

    const Act* front = nullptr;
    if (d.glide && d.mark != 4)
        for (size_t i = 0; i < b.items.size(); i++) if (b.acts[i].look.active && !b.acts[i].look.progressState && b.acts[i].item.kind == Kind::Window) front = &b.acts[i];
    if (front) {
        MarkPlace m = markOf(b, *front, true);
        if (b.markIn <= 0) { b.markAt = m.at + m.len / 2; b.markLen = 0; }
        float glide = 0.05f * slow;
        moving |= follow(b.markAt, m.at, dt, glide, 0.4f);
        moving |= follow(b.markLen, m.len, dt, glide, 0.4f);
    }
    moving |= line(b.markIn, front ? 1.0f : 0.0f, dt, 0.08f * slow, 0.12f * slow);
    b.gentle = gentle && !moving;
    return moving || gentle;
}

void restBar(BarView& b) {
    for (size_t i = b.items.size(); i < b.acts.size(); i++) leave(b, b.acts[i]);
    if (b.acts.size() > b.items.size()) b.acts.erase(b.acts.begin() + b.items.size(), b.acts.end());
    for (size_t i = 0; i < b.acts.size(); i++) {
        Act& a = b.acts[i];
        a.at = a.toAt;
        a.len = a.toLen;
        a.vAt = a.vLen = a.press = a.push = 0;
        a.in = a.size = a.roll = 1;
        a.busy = a.tap = -1;
        a.glow = (int)i == b.hot || (int)i == b.over ? 1.0f : 0.0f;
        a.on = a.look.active ? 1.0f : 0.0f;
    }
    b.near_ = b.mouseAcross >= 0 ? 1.0f : 0.0f;
    b.vAt = b.vLen = 0;
    b.at = b.bodyAt = (float)b.from;
    b.len = b.bodyLen = (float)(b.side() ? b.size.cy : b.size.cx);
    magnify(b, 1);
    b.markIn = 0;
    for (auto& a : b.acts)
        if (b.d.glide && b.d.mark != 4 && a.look.active && !a.look.progressState && a.item.kind == Kind::Window) {
            MarkPlace m = markOf(b, a, true);
            b.markAt = m.at;
            b.markLen = m.len;
            b.markIn = 1;
        }
}

int mouseOn(BarView& b, POINT p, bool in) {
    float across = in ? (float)max(0L, b.side() ? p.x : p.y) : -1.0f, along = in ? (float)(b.from + (b.side() ? p.y : p.x)) : b.mouse;
    if (across != b.mouseAcross || along != b.mouse) b.stirredAt = seconds();
    b.mouseAcross = across;
    b.mouse = along;
    return in ? hitItem(b, p) : -1;
}

int headroom(const BarView& b) {
    const Design& d = b.d;
    if (blurs(d)) return 0;   // Windows blurs all of the window, also where nothing is drawn
    float icon = (float)b.px(d.icon), most = 0;
    float inside = max(0.0f, ((b.side() ? b.size.cx : b.size.cy) - icon) / 2);
    if (d.hoverStyle == 1) most = icon * d.grow / 200;
    if (d.hoverStyle == 2) most = (float)b.px(4);
    if (d.hoverStyle == 4) most = icon * d.grow / 100;
    if (d.starting == 0 || d.attention == 2) most = max(most, icon * 0.55f);
    return most - inside > b.px(3) ? (int)std::ceil(most - inside) + b.px(2) : 0;
}
