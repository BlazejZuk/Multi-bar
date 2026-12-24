// Drawing by hand: tools that work on a small stack of frames. Knows nothing about windows.
#pragma once
#include "pictures.h"

enum class Tool { Pen, Soft, Neon, Spray, Eraser, Line, Box, Round, Fill, Stamp, Text };
enum class Life { Wave, Pulse, Bounce, Twinkle, Colours };   // what a drawing can do by itself
struct Ink {
    Tool tool = Tool::Pen;
    unsigned colour = 0xFFFFFF;       // without its opacity
    bool rainbow = false;             // the colour changes along the bar
    bool mirror = false;              // the same on the other half of the bar
    bool filled = false;              // Box and Round
    float size = 6;                   // in pixels
    int opacity = 100;                // percent
};
struct Point2 { float x, y; };

class Paper {
public:
    int w = 0, h = 0, at = 0;         // at: the frame on top
    std::vector<Frame> frames;
    std::vector<unsigned> stamp;      // what the stamp prints
    int stampW = 0, stampH = 0;
    bool animate(Life how);           // makes the frames from the one on top; false when that is empty
    void clear(int width, int height);
    bool load(const std::wstring& name, int width, int height);   // scaled if it was made for another bar
    std::wstring keep() const;        // returns its name; nothing when the paper is empty
    bool empty() const;
    void down(const Ink& ink, Point2 p);
    void move(Point2 p, bool straight = false);   // straight: level, upright, square or round
    void up();
    void cancel();
    bool busy() const { return busy_; }
    void addFrame(bool copy);         // after this one
    void dropFrame();
    unsigned* px() { return frames[at].px.data(); }
private:
    void cover(Point2 a, Point2 b);   // a stroke from here to there
    void outline(Point2 a, Point2 b);
    void stroke(Point2 a, Point2 b);  // the two above without the other half
    void spray(Point2 a, Point2 b);
    void shape(Point2 a, Point2 b);
    Point2 other(Point2 p) const { return w >= h ? Point2{w - p.x, p.y} : Point2{p.x, h - p.y}; }
    void fill(Point2 p);
    void print(Point2 p);
    void printOne(Point2 p);
    bool prints() const { return ink_.tool == Tool::Stamp || ink_.tool == Tool::Text; }
    float printScale() const { return ink_.size / (ink_.tool == Tool::Text ? stampH : max(stampW, stampH)); }
    unsigned dice_ = 1;               // for the spray
    void lay(RECT r);                 // the stroke over the picture as it was
    unsigned inkAt(int x, int y, float in) const;
    Ink ink_;
    bool busy_ = false;
    Point2 from_ = {}, last_ = {};
    std::vector<unsigned> was_;       // the frame before this stroke
    std::vector<BYTE> mask_;          // how much of each pixel the stroke covers
    RECT touched_ = {};
};
