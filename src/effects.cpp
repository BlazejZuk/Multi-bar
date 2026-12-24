// What answers to the mouse on the bar: effects that follow it (follow.cpp) and that a click starts (clicks.cpp).
// They have a layer of their own between the background and the buttons, only as large as they are. Nothing
// here runs, and no memory is held, while no effect is chosen or the last one has faded.
#include "brush.h"

static const double kPause = 1 / 125.0, kEarly = 0.002;   // early enough for the picture of the monitor that is meant; smooth to the eye, and half the work on a monitor with 240 pictures a second

bool answers(const Design& d) { return d.follow || d.clickShow; }

double stepEffects(BarView& b, bool may) {
    const double never = 1e9, now = b.now;
    if (!may || !moves(b.d)) {   // it ends at once
        int lo, hi;
        b.fxDue = b.fxLive || effectsSpan(b, lo, hi);
        b.fxLive = false;
        b.follow = Follow();
        b.clicks = Clicks();
        return never;
    }
    double since = now - b.fxAt;
    if (b.fxLive && since >= 0 && since < kPause - kEarly) return kPause - kEarly - since;
    if (b.fxLive && since >= 0 && since < b.fxWait - kEarly && !followStirs(b)) return b.fxWait - kEarly - since;
    double dt = b.fxLive ? max(0.001, min(max(0.05, b.fxWait), since)) : 1 / 120.0;
    b.fxAt = now;
    bool follows = stepFollow(b, dt), plays = stepClicks(b, dt);
    b.fxDue |= b.fxLive || follows || plays;   // also once more at the end
    b.fxLive = follows || plays;
    b.fxWait = plays ? kPause : max(kPause, (double)b.follow.wait);
    return b.fxLive ? b.fxWait - kEarly : never;
}
bool effectsSpan(const BarView& b, int& lo, int& hi) {
    int l = 0, h = 0;
    bool any = followSpan(b, lo, hi);
    if (!clicksSpan(b, l, h)) return any;
    lo = any ? min(lo, l) : l;
    hi = any ? max(hi, h) : h;
    return true;
}
void paintEffects(const BarView& b, unsigned* px, int stride, int w, int h, const RECT& part) {
    Stage s = {px, stride, w, h, b.side(), b.d.edge, b.dpi / 96.0f, 0, 1};
    s.light = b.theme.light;
    s.near_ = b.near_;
    s.mouse = (b.mouse - b.at) / s.u;
    s.one = s.two = tone(b.theme.accent);
    s.clip = part;
    paintFollow(b, s);
    paintClicks(b, s);
}
