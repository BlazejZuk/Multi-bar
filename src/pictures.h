// Pictures people bring along: still ones, animations, and what they draw themselves.
// A file from outside is read once, by a helper process that may do very little, and kept in a
// simple format of our own. The bars and the designer only ever read that.
#pragma once
#include "common.h"

// The value of a setting that names a picture: ":" and the name of a kept picture. Settings made
// before 0.13 can also hold the path of a file; those are read as they were.
bool isKept(const std::wstring& name);
std::wstring pictureTitle(const std::wstring& name);   // to show to people

struct Picture {
    int w = 0, h = 0;
    std::vector<int> delays;                            // ms, one for each frame
    double length = 0;                                  // of the animation, in seconds
    int frames() const { return (int)delays.size(); }
    int frameAt(double t) const;                        // t: in seconds, any
    bool rows(int frame, int from, int to, std::vector<unsigned>& out);   // premultiplied; to: exclusive
    ~Picture();
    HANDLE file = INVALID_HANDLE_VALUE;
    struct Band { unsigned at, size; bool packed, film; };
    std::vector<Band> bands;
};
std::shared_ptr<Picture> openPicture(const std::wstring& name);   // null: gone or damaged
int pictureDelay(const std::wstring& name);                       // the shortest of its frames in ms, 0 if it stands still
inline bool pictureMoves(const std::wstring& name) { return pictureDelay(name) > 0; }
BitmapPtr firstFrame(const std::wstring& name, int most, int frame = 0);         // not larger than that, for icons

int pictureLight(const std::wstring& name);                       // how bright it is, 0 to 255; -1: gone, or mostly see-through

// Keeps a picture and returns its name, or nothing. Frames are premultiplied, all of the same size.
struct Frame { std::vector<unsigned> px; int delay; };
std::wstring keepPicture(const std::wstring& title, int w, int h, const std::vector<Frame>& frames);
// Brings in a file from outside. Takes a moment, so not from the thread of a window.
std::wstring importPicture(const std::wstring& path, std::wstring& problem);
int runPictureHelper(HANDLE in, HANDLE out);            // what the helper process does
// A design in one file together with its pictures, for somebody else or another PC
bool savePackage(const std::wstring& path, const std::wstring& text, const std::vector<std::wstring>& names);
bool openPackage(const std::wstring& path, std::wstring& text);   // the names in the text are those the pictures have here
struct KeptPicture { std::wstring name; long long size; unsigned long long when; };
std::vector<KeptPicture> keptPictures();                // the newest first
bool isDrawing(const std::wstring& name);
void deletePicture(const std::wstring& name);
void tidyPictures(const std::vector<std::wstring>& needed);   // over 500 MB the oldest go that nothing uses, but never a drawing

// How a picture lies on a bar
struct Lay {
    int fit = 0, at = 50;                               // fit: see Design::imageFit; at: percent, which part shows or where it is
    int real = 0;                                       // the length of the bar this stands for, when it is longer than what is drawn; 0: the same
    bool middle = false;                                // then the middle of it shows too, not only its ends
    float drift = 0;                                    // a repeated one slides along: pixels in a second of its time
    int blur = 0, dark = 0;                             // pixels; percent
    unsigned tint = 0;                                  // 0xFFrrggbb: all in this colour
};
// Draws one frame, scaled, w by h pixels. Kept between calls while it stays affordable.
class PictureLayer {
public:
    size_t most = 24u << 20;                            // bytes of scaled frames it may keep; past that they are made anew each time
    // Returns null when there is nothing to draw
    const unsigned* paint(const std::wstring& name, const Lay& lay, int w, int h, int scale96, bool side, double t);
    bool changes(double t) const { return pic_ && (pic_->frameAt(t) != shown_ || offset(t) != off_); }   // it would be another frame now
private:
    std::shared_ptr<Picture> pic_;
    std::wstring key_;
    int w_ = 0, h_ = 0, shown_ = -1;
    std::vector<unsigned> out_;
    const unsigned* whole(const std::wstring& name, const Lay& lay, int w, int h, int scale96, bool side, double t);
    int offset(double t) const;                         // how far a sliding one is now
    float drift_ = 0;
    int off_ = 0, every_ = 1, cutFrom_ = 0;
    bool cutMiddle_ = false;
    std::vector<unsigned> cut_;                         // the parts of a longer bar, side by side
    std::vector<std::vector<unsigned>> frames_;         // scaled, before they are laid out
};
void fadePixels(unsigned* px, size_t n, int percent);
