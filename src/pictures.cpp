#include "pictures.h"
#include <atomic>
#include <cmath>
#include <cstring>
#include <emmintrin.h>
#include <map>
#include <mfapi.h>
#include <mfidl.h>
#include <mfreadwrite.h>
#include <wincodec.h>
using namespace Gdiplus;

// ---- limits ------------------------------------------------------------------------
// What a picture may cost, whatever somebody brings along.
static const int kMostSide = 3840, kMostFrames = 600;
static const long long kMostPixels = 20000000;            // of all frames together: 80 MB on disk at worst
static const long long kMostFilm = 52000000;              // the same for videos, whose pixels take less room
static const long long kMostFrame = 9500000;             // of one frame of a video, a little more than 4K: decoders keep many of them, and need 1.4 GB for 4500 x 3000
static const int kFilmEach = 50, kFilmLength = 20000;     // ms between two pictures of a video, and how much of it is taken
static const long long kMostStored = 500ll << 20;         // of all kept pictures, before unused ones go
static const long long kMostFile = 200ll << 20;           // of a file from outside
static const size_t kMostHelper = 1536ull << 20;          // memory of the helper process
static const DWORD kHelperTime = 60000;                   // ms
static const int kShortest = 33;                          // ms of a frame, 30 a second
static const int kBand = 16;                              // rows that are stored together

// ---- our format -----------------------------------------------------------------------
// Head, then the time of each frame, then where each band of rows is, then the bands. A band is plain
// pixels or packed: a count with the top bit set and one pixel that repeats, or a count and that many pixels.
// Bands of a video hold the brightness of every pixel and the colour of every four, as videos themselves do.
struct Head { char magic[8]; unsigned w, h, frames, band; };
static const char kMagic[8] = {'M', 'B', 'P', 'I', 'C', 1, 0, 0};
static const unsigned kTop = 0x80000000u, kFilm = 0x40000000u;

static std::vector<unsigned> pack(const unsigned* p, size_t n) {
    std::vector<unsigned> v;
    size_t i = 0;
    while (i < n) {
        size_t run = 1;
        while (i + run < n && p[i + run] == p[i]) run++;
        if (run >= 3) { v.push_back(kTop | (unsigned)run); v.push_back(p[i]); i += run; continue; }
        size_t from = i;
        while (i < n && !(i + 2 < n && p[i] == p[i + 1] && p[i] == p[i + 2])) i++;
        v.push_back((unsigned)(i - from));
        v.insert(v.end(), p + from, p + i);
    }
    return v;
}
static bool unpack(const unsigned* p, size_t n, unsigned* to, size_t want) {
    size_t i = 0, o = 0;
    while (i < n) {
        size_t count = p[i] & ~kTop;
        bool run = p[i++] & kTop;
        if (!count || count > want - o || (run ? 1 : count) > n - i) return false;
        if (run) std::fill(to + o, to + o + count, p[i++]);
        else { memcpy(to + o, p + i, count * 4); i += count; }
        o += count;
    }
    return o == want;
}
static size_t filmSize(int w, int rows) { return ((size_t)w * rows + (size_t)((w + 1) / 2) * ((rows + 1) / 2) * 2 + 3) & ~(size_t)3; }
static BYTE byteOf(int v) { return (BYTE)(v < 0 ? 0 : v > 255 ? 255 : v); }
static void toFilm(const unsigned* p, int w, int rows, std::vector<BYTE>& out) {
    out.assign(filmSize(w, rows), 0);
    int hw = (w + 1) / 2, hh = (rows + 1) / 2;
    BYTE *Y = out.data(), *U = Y + (size_t)w * rows, *V = U + (size_t)hw * hh;
    for (int i = 0; i < w * rows; i++) { int r = p[i] >> 16 & 255, g = p[i] >> 8 & 255, b = p[i] & 255; Y[i] = (BYTE)((77 * r + 150 * g + 29 * b + 128) >> 8); }
    for (int y = 0; y < hh; y++)
        for (int x = 0; x < hw; x++) {
            int r = 0, g = 0, b = 0;
            for (int k = 0; k < 4; k++) { unsigned c = p[(size_t)min(rows - 1, y * 2 + (k >> 1)) * w + min(w - 1, x * 2 + (k & 1))]; r += c >> 16 & 255; g += c >> 8 & 255; b += c & 255; }
            U[y * hw + x] = byteOf(((-43 * r - 85 * g + 128 * b + 512) >> 10) + 128);
            V[y * hw + x] = byteOf(((128 * r - 107 * g - 21 * b + 512) >> 10) + 128);
        }
}
static void fromFilm(const BYTE* in, int w, int rows, unsigned* out) {
    int hw = (w + 1) / 2, hh = (rows + 1) / 2;
    const BYTE *U = in + (size_t)w * rows, *V = U + (size_t)hw * hh;
    for (int y = 0; y < rows; y++)
        for (int x = 0; x < w; x++) {
            int l = in[(size_t)y * w + x], u = U[(size_t)(y / 2) * hw + x / 2] - 128, v = V[(size_t)(y / 2) * hw + x / 2] - 128;
            out[(size_t)y * w + x] = 0xFF000000u | byteOf(l + ((359 * v + 128) >> 8)) << 16 | byteOf(l - ((88 * u + 183 * v + 128) >> 8)) << 8 | byteOf(l + ((454 * u + 128) >> 8));
        }
}
static bool writeAll(HANDLE f, const void* p, size_t n) {
    DWORD did = 0;
    return !n || (WriteFile(f, p, (DWORD)n, &did, nullptr) && did == n);
}
static bool readAt(HANDLE f, unsigned at, void* p, size_t n) {
    OVERLAPPED o = {};
    o.Offset = at;
    DWORD got = 0;
    return !n || (ReadFile(f, p, (DWORD)n, &got, &o) && got == n);
}
static int bandsOf(int h) { return (h + kBand - 1) / kBand; }
static bool goodSize(long long w, long long h, long long n) {
    return w > 0 && h > 0 && n > 0 && w <= kMostSide && h <= kMostSide && n <= kMostFrames && w * h * n <= kMostFilm;
}

class Writer {   // frame by frame, so that a long animation never has to be in memory
public:
    Writer(HANDLE f, int w, int h, int frames, bool film = false) : f_(f), w_(w), h_(h), n_(frames), film_(film) {
        at_ = (unsigned)(sizeof(Head) + n_ * 4 + (size_t)n_ * bandsOf(h_) * 8);
        ok = goodSize(w, h, n_) && (film || (long long)w * h * n_ <= kMostPixels) && SetFilePointer(f_, at_, nullptr, FILE_BEGIN) != INVALID_SET_FILE_POINTER;
    }
    void add(const unsigned* px, int delay) {
        delays_.push_back((unsigned)max(kShortest, min(60000, delay)));
        for (int y = 0; ok && y < h_; y += kBand) {
            size_t n = (size_t)min(kBand, h_ - y) * w_;
            const unsigned* p = px + (size_t)y * w_;
            auto small_ = pack(p, n);
            bool packed = small_.size() < n * 9 / 10;
            size_t size = (packed ? small_.size() : n) * 4;
            bool film = film_ && size > filmSize(w_, (int)(n / w_));
            if (film) { toFilm(p, w_, (int)(n / w_), bytes_); size = bytes_.size(); }
            ok = writeAll(f_, film ? (const void*)bytes_.data() : packed ? small_.data() : p, size);
            table_.push_back(at_);
            table_.push_back((unsigned)size | (film ? kFilm : packed ? kTop : 0));
            at_ += (unsigned)size;
        }
    }
    void last(int delay) { if (!delays_.empty()) delays_.back() = (unsigned)max(kShortest, min(60000, delay)); }   // known only now
    int count() const { return (int)delays_.size(); }
    bool finish() {   // can hold fewer frames than announced
        if (!ok || delays_.empty()) return false;
        Head h = {{}, (unsigned)w_, (unsigned)h_, (unsigned)delays_.size(), (unsigned)kBand};
        memcpy(h.magic, kMagic, 8);
        SetFilePointer(f_, 0, nullptr, FILE_BEGIN);
        return ok = writeAll(f_, &h, sizeof h) && writeAll(f_, delays_.data(), delays_.size() * 4) && writeAll(f_, table_.data(), table_.size() * 4);
    }
    bool ok;
private:
    HANDLE f_;
    int w_, h_, n_;
    bool film_;
    unsigned at_;
    std::vector<BYTE> bytes_;
    std::vector<unsigned> delays_, table_;
};

Picture::~Picture() { if (file != INVALID_HANDLE_VALUE) CloseHandle(file); }
// Believes nothing the file says about itself.
static std::shared_ptr<Picture> readPicture(const std::wstring& path) {
    auto p = std::make_shared<Picture>();
    p->file = CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_DELETE, nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
    LARGE_INTEGER size;
    Head h;
    if (p->file == INVALID_HANDLE_VALUE || !GetFileSizeEx(p->file, &size) || size.QuadPart > 0x7FFFFFFF || !readAt(p->file, 0, &h, sizeof h)) return nullptr;
    if (memcmp(h.magic, kMagic, 8) || h.band != (unsigned)kBand || !goodSize(h.w, h.h, h.frames)) return nullptr;
    p->w = (int)h.w;
    p->h = (int)h.h;
    int bands = bandsOf(p->h);
    std::vector<unsigned> t(h.frames), b((size_t)h.frames * bands * 2);
    if (!readAt(p->file, sizeof h, t.data(), t.size() * 4) || !readAt(p->file, (unsigned)(sizeof h + t.size() * 4), b.data(), b.size() * 4)) return nullptr;
    for (unsigned d : t) {
        if (d < (unsigned)kShortest || d > 60000) return nullptr;
        p->delays.push_back((int)d);
        p->length += d / 1000.0;
    }
    for (size_t i = 0; i < b.size(); i += 2) {
        Picture::Band k = {b[i], b[i + 1] & ~(kTop | kFilm), (b[i + 1] & kTop) != 0, (b[i + 1] & kFilm) != 0};
        int rows = min(kBand, p->h - (int)(i / 2 % bands) * kBand);
        size_t full = k.film ? filmSize(p->w, rows) : (size_t)rows * p->w * 4;
        if (k.size % 4 || (k.film && k.packed) || (unsigned long long)k.at + k.size > (unsigned long long)size.QuadPart || (k.packed ? k.size > full : k.size != full)) return nullptr;
        p->bands.push_back(k);
    }
    return p;
}
bool Picture::rows(int frame, int from, int to, std::vector<unsigned>& out) {
    from = max(0, from);
    to = min(h, to);
    if (frame < 0 || frame >= frames() || from >= to) return false;
    out.resize((size_t)(to - from) * w);
    static thread_local std::vector<unsigned> raw, band;
    for (int k = from / kBand; k * kBand < to; k++) {
        const Band& b = bands[(size_t)frame * bandsOf(h) + k];
        int top = k * kBand, rows = min(kBand, h - top), a = max(from, top), e = min(to, top + rows);
        band.resize((size_t)rows * w);
        raw.resize(b.size / 4);
        if (!readAt(file, b.at, b.packed || b.film ? raw.data() : band.data(), b.size)) return false;
        if (b.film) fromFilm((const BYTE*)raw.data(), w, rows, band.data());
        if (b.packed && !unpack(raw.data(), raw.size(), band.data(), band.size())) return false;
        memcpy(&out[(size_t)(a - from) * w], &band[(size_t)(a - top) * w], (size_t)(e - a) * w * 4);
    }
    return true;
}
int Picture::frameAt(double t) const {
    if (frames() < 2) return 0;
    t = std::fmod(t, length);
    if (t < 0) t += length;
    for (int i = 0; i < frames(); i++) if ((t -= delays[i] / 1000.0) < 0) return i;
    return frames() - 1;
}

// ---- the kept ones ---------------------------------------------------------------------
static std::wstring dir() {
    static std::wstring d;
    if (d.empty()) { d = dataDir() + L"\\pictures"; CreateDirectoryW(d.c_str(), nullptr); d += L"\\"; }
    return d;
}
static const wchar_t kExt[] = L".mbpic";
bool isKept(const std::wstring& n) {   // a plain file name, never a way into another folder
    return n.size() > 1 && n.size() < 100 && n[0] == L':' && n.find_first_of(L"\\/:*?\"<>|", 1) == std::wstring::npos && n[1] != L'.';
}
static std::wstring pathOf(const std::wstring& name) { return dir() + name.substr(1) + kExt; }
std::wstring pictureTitle(const std::wstring& n) {
    if (!isKept(n)) return baseName(n);
    size_t e = n.rfind(L' ');
    return n.substr(1, e == std::wstring::npos ? e : e - 1);
}
std::shared_ptr<Picture> openPicture(const std::wstring& name) {
    static std::map<std::wstring, std::pair<std::weak_ptr<Picture>, ULONGLONG>> open;   // second: when it was found missing
    if (!isKept(name)) return nullptr;
    auto& o = open[name];
    if (auto p = o.first.lock()) return p;
    if (o.second && GetTickCount64() - o.second < 3000) return nullptr;
    auto p = readPicture(pathOf(name));
    o = {p, p ? 0 : GetTickCount64()};
    return p;
}
int pictureDelay(const std::wstring& name) {   // asked very often
    static std::map<std::wstring, int> known;   // a name always means the same picture
    if (name.empty() || name[0] != L':') return 0;
    auto it = known.find(name);
    if (it != known.end()) return it->second;
    auto p = openPicture(name);
    if (!p) return 0;
    return known[name] = p->frames() > 1 ? *std::min_element(p->delays.begin(), p->delays.end()) : 0;
}

static std::wstring cleanTitle(std::wstring t) {
    for (auto& c : t) if (c < 32 || wcschr(L"\\/:*?\"<>|=", c)) c = L'_';
    while (!t.empty() && (t[0] == L'.' || t[0] == L' ')) t.erase(0, 1);
    t = t.substr(0, 40);
    while (!t.empty() && (t.back() == L' ' || t.back() == L'.')) t.pop_back();
    return t.empty() ? L"Picture" : t;
}
struct Side {   // a file on the side that gets its name when it is complete
    std::wstring path;
    HANDLE f;
    Side() {
        static std::atomic<unsigned> count{0};
        path = dir() + L"new" + std::to_wstring(GetCurrentProcessId()) + L"-" + std::to_wstring(++count) + L".tmp";
        SECURITY_ATTRIBUTES pass = {sizeof pass, nullptr, TRUE};
        f = CreateFileW(path.c_str(), GENERIC_READ | GENERIC_WRITE, 0, &pass, CREATE_ALWAYS, FILE_ATTRIBUTE_TEMPORARY, nullptr);
    }
    ~Side() { shut(); if (!path.empty()) DeleteFileW(path.c_str()); }
    void shut() { if (f != INVALID_HANDLE_VALUE) CloseHandle(f); f = INVALID_HANDLE_VALUE; }
    std::wstring keep(const std::wstring& title) {   // named after what is in it, so that the same picture is kept once
        unsigned long long hash = 1469598103934665603ull;
        std::vector<BYTE> buf(1 << 20);
        DWORD got = 0;
        SetFilePointer(f, 0, nullptr, FILE_BEGIN);
        while (ReadFile(f, buf.data(), (DWORD)buf.size(), &got, nullptr) && got)
            for (DWORD i = 0; i < got; i++) hash = (hash ^ buf[i]) * 1099511628211ull;
        shut();
        if (!readPicture(path)) return L"";
        wchar_t id[24];
        _snwprintf(id, 24, L" %016llx", hash);
        std::wstring name = L":" + cleanTitle(title) + id;
        if (!MoveFileExW(path.c_str(), pathOf(name).c_str(), MOVEFILE_REPLACE_EXISTING)) {   // in use, so it is there already
            if (!readPicture(pathOf(name))) return L"";
            DeleteFileW(path.c_str());
        }
        SetFileAttributesW(pathOf(name).c_str(), FILE_ATTRIBUTE_NORMAL);
        path.clear();
        return name;
    }
};
static bool roomLeft() {   // a full disk troubles all of Windows, so large files are not brought in on the last of it
    ULARGE_INTEGER free_;
    return !GetDiskFreeSpaceExW(dir().c_str(), &free_, nullptr, nullptr) || free_.QuadPart > (ULONGLONG)kMostStored;
}
std::wstring keepPicture(const std::wstring& title, int w, int h, const std::vector<Frame>& frames) {
    Side s;
    if (s.f == INVALID_HANDLE_VALUE) return L"";
    Writer out(s.f, w, h, (int)frames.size());
    for (auto& f : frames) if (out.ok && f.px.size() == (size_t)w * h) out.add(f.px.data(), f.delay);
    return out.finish() ? s.keep(title) : L"";
}

// First the text, as before 0.13, then for each picture a line with its size and name, and its file as it is.
static const char kPicture[] = "\r\n#picture ";
static std::string narrow(const std::wstring& t) {
    std::string s(t.size() * 3 + 1, 0);
    s.resize(WideCharToMultiByte(CP_UTF8, 0, t.data(), (int)t.size(), &s[0], (int)s.size(), nullptr, nullptr));
    return s;
}
static std::wstring wide(const std::string& s) {
    std::wstring t(s.size() + 1, 0);
    t.resize(MultiByteToWideChar(CP_UTF8, 0, s.data(), (int)s.size(), &t[0], (int)t.size()));
    return t;
}
static bool copyBytes(HANDLE from, HANDLE to, long long n) {
    std::vector<BYTE> buf(1 << 20);
    DWORD got = 0;
    for (; n > 0; n -= got) if (!ReadFile(from, buf.data(), (DWORD)min(n, (long long)buf.size()), &got, nullptr) || !got || !writeAll(to, buf.data(), got)) return false;
    return true;
}
bool savePackage(const std::wstring& path, const std::wstring& text, const std::vector<std::wstring>& names) {
    std::wstring side = path + L".new";
    HANDLE f = CreateFileW(side.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, 0, nullptr);
    if (f == INVALID_HANDLE_VALUE) return false;
    std::string t = narrow(text);
    bool ok = writeAll(f, t.data(), t.size());
    for (auto& n : names) {
        if (!isKept(n)) continue;
        HANDLE p = CreateFileW(pathOf(n).c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING, 0, nullptr);
        if (p == INVALID_HANDLE_VALUE) continue;
        LARGE_INTEGER size = {};
        GetFileSizeEx(p, &size);
        std::string head = kPicture + std::to_string(size.QuadPart) + " " + narrow(n) + "\r\n";
        ok = ok && writeAll(f, head.data(), head.size()) && copyBytes(p, f, size.QuadPart);
        CloseHandle(p);
    }
    CloseHandle(f);
    if (!ok || !MoveFileExW(side.c_str(), path.c_str(), MOVEFILE_REPLACE_EXISTING)) { DeleteFileW(side.c_str()); return false; }
    return true;
}
bool openPackage(const std::wstring& path, std::wstring& text) {
    HANDLE f = CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING, 0, nullptr);
    if (f == INVALID_HANDLE_VALUE) return false;
    LARGE_INTEGER size = {}, to;
    GetFileSizeEx(f, &size);
    std::string head(65536, 0);
    DWORD got = 0;
    ReadFile(f, &head[0], (DWORD)head.size(), &got, nullptr);
    head.resize(got);
    size_t at = head.find(kPicture);
    text = wide(head.substr(0, at));
    long long sum = 0;   // without room, or past what we keep, the design comes without its pictures
    long long next = at == std::string::npos || !roomLeft() ? size.QuadPart : (long long)at;
    for (int i = 0; i < 40 && next < size.QuadPart; i++) {   // a design has five places for pictures, a copy of all settings several designs
        to.QuadPart = next;
        std::string line(400, 0);
        if (!SetFilePointerEx(f, to, nullptr, FILE_BEGIN) || !ReadFile(f, &line[0], (DWORD)line.size(), &got, nullptr)) break;
        line.resize(got);
        const size_t skip = sizeof kPicture - 1;
        size_t end = line.find("\r\n", skip), gap = line.find(' ', skip);
        if (line.compare(0, skip, kPicture) || end == std::string::npos || gap == std::string::npos || gap > end) break;
        long long n = _strtoi64(line.c_str() + skip, nullptr, 10);
        std::wstring name = wide(line.substr(gap + 1, end - gap - 1)), here;
        to.QuadPart = next + (long long)end + 2;
        if (n <= 0 || n > kMostPixels * 5 || to.QuadPart + n > size.QuadPart || (sum += n) > kMostStored || !isKept(name)) break;
        next = to.QuadPart + n;
        Side s;
        if (s.f == INVALID_HANDLE_VALUE || !SetFilePointerEx(f, to, nullptr, FILE_BEGIN) || !copyBytes(f, s.f, n)) break;
        here = s.keep(pictureTitle(name));   // checks it, and names it after what is really in it
        for (size_t a = 0; (a = text.find(L"=" + name, a)) != std::wstring::npos;) {
            size_t e = a + 1 + name.size();
            if (e < text.size() && text[e] != L'\r' && text[e] != L'\n') { a = e; continue; }
            text.replace(a + 1, name.size(), here);
            a += 1 + here.size();
        }
    }
    CloseHandle(f);
    return true;
}
std::vector<KeptPicture> keptPictures() {
    std::vector<KeptPicture> v;
    WIN32_FIND_DATAW fd;
    std::wstring ext = kExt;
    HANDLE f = FindFirstFileW((dir() + L"*" + ext).c_str(), &fd);
    if (f == INVALID_HANDLE_VALUE) return v;
    do {
        std::wstring n = fd.cFileName;
        if (n.size() <= ext.size() || n.compare(n.size() - ext.size(), ext.size(), ext)) continue;
        n = L":" + n.substr(0, n.size() - ext.size());
        if (isKept(n)) v.push_back({n, (long long)fd.nFileSizeHigh << 32 | fd.nFileSizeLow, (unsigned long long)fd.ftLastWriteTime.dwHighDateTime << 32 | fd.ftLastWriteTime.dwLowDateTime});
    } while (FindNextFileW(f, &fd));
    FindClose(f);
    std::sort(v.begin(), v.end(), [](auto& a, auto& b) { return a.when > b.when; });
    return v;
}
bool isDrawing(const std::wstring& name) { return !name.compare(0, 9, L":Drawing "); }
void deletePicture(const std::wstring& name) { if (isKept(name)) DeleteFileW(pathOf(name).c_str()); }
void tidyPictures(const std::vector<std::wstring>& needed) {
    auto all = keptPictures();
    long long sum = 0;
    for (auto& k : all) sum += k.size;
    for (size_t i = all.size(); i-- > 0 && sum > kMostStored;) {
        if (isDrawing(all[i].name) || std::find(needed.begin(), needed.end(), all[i].name) != needed.end()) continue;
        deletePicture(all[i].name);
        sum -= all[i].size;
    }
    WIN32_FIND_DATAW fd;   // what a crash left half done
    FILETIME ft;
    GetSystemTimeAsFileTime(&ft);
    auto when = [](const FILETIME& t) { return (unsigned long long)t.dwHighDateTime << 32 | t.dwLowDateTime; };
    HANDLE f = FindFirstFileW((dir() + L"new*.tmp").c_str(), &fd);
    if (f == INVALID_HANDLE_VALUE) return;
    do if (when(ft) - when(fd.ftLastWriteTime) > 36000000000ull) DeleteFileW((dir() + fd.cFileName).c_str()); while (FindNextFileW(f, &fd));
    FindClose(f);
}

// ---- the helper process: turns any picture into ours ---------------------------------------
enum { kFine = 0, kBroken = 10, kUnknown = 11, kNoRoom = 12, kLargeFilm = 13 };
struct Fitted { int w, h; };
static Fitted fitted(double w, double h, int frames, long long most = kMostPixels) {   // within the limits, never larger than it was
    double f = min(1.0, kMostSide / max(w, h));
    f = min(f, std::sqrt(most * 0.98 / (w * h * max(1, frames))));
    return {max(1, (int)(w * f)), max(1, (int)(h * f))};
}
static int readWithGdi(IStream* in, HANDLE out) {
    Bitmap raw(in);
    int w = raw.GetWidth(), h = raw.GetHeight();
    if (raw.GetLastStatus() != Ok || w <= 0 || h <= 0) return kUnknown;
    if ((long long)w * h > 120000000) return kNoRoom;
    // How it was held while the photo was taken
    if (UINT n = raw.GetPropertyItemSize(PropertyTagOrientation)) {
        std::vector<BYTE> b(n);
        auto* p = (PropertyItem*)b.data();
        static const RotateFlipType turn[] = {RotateNoneFlipNone, RotateNoneFlipNone, RotateNoneFlipX, Rotate180FlipNone, Rotate180FlipX, Rotate90FlipX, Rotate90FlipNone, Rotate270FlipX, Rotate270FlipNone};
        if (raw.GetPropertyItem(PropertyTagOrientation, n, p) == Ok && p->length >= 2 && *(USHORT*)p->value <= 8 && *(USHORT*)p->value > 1) {
            raw.RotateFlip(turn[*(USHORT*)p->value]);
            w = raw.GetWidth();
            h = raw.GetHeight();
        }
    }
    GUID time = FrameDimensionTime;
    int n = max(1, (int)raw.GetFrameCount(&time));
    std::vector<int> delay(n, 100);
    if (UINT size = n > 1 ? raw.GetPropertyItemSize(PropertyTagFrameDelay) : 0) {
        std::vector<BYTE> b(size);
        auto* p = (PropertyItem*)b.data();
        if (raw.GetPropertyItem(PropertyTagFrameDelay, size, p) == Ok)
            for (int i = 0; i < n && (i + 1) * 4 <= (int)p->length; i++) { int d = (int)min(6000u, ((UINT*)p->value)[i]) * 10; delay[i] = d <= 10 ? 100 : d; }   // too short means 100 ms everywhere
    }
    // Frames that come faster than we show them are left out, and their time goes to the one before.
    struct Shown { int frame, delay; };
    std::vector<Shown> show;
    int most = min(n, 20000);
    double owed = 0;
    for (int i = 0; i < most; i++) {
        if (!show.empty() && owed + 1 < kShortest) { owed += delay[i]; show.back().delay += delay[i]; continue; }
        if ((int)show.size() == kMostFrames) break;
        show.push_back({i, delay[i]});
        owed = delay[i];
    }
    Fitted z = fitted(w, h, (int)show.size());
    if (show.size() > 1 && z.h < 40 && h >= 40) {   // very long: rather its beginning than a blur
        double keep = max(2.0, kMostPixels * 0.98 / (w * 40.0 / h * 40.0));
        if (show.size() > keep) show.resize((size_t)keep);
        z = fitted(w, h, (int)show.size());
    }
    Writer to(out, z.w, z.h, (int)show.size());
    std::vector<unsigned> px((size_t)z.w * z.h);
    ImageAttributes edge;
    edge.SetWrapMode(WrapModeTileFlipXY);
    for (auto& s : show) {
        if (n > 1 && raw.SelectActiveFrame(&time, s.frame) != Ok) break;
        std::fill(px.begin(), px.end(), 0);
        {
            Bitmap b(z.w, z.h, z.w * 4, PixelFormat32bppPARGB, (BYTE*)px.data());
            Graphics g(&b);
            g.SetInterpolationMode(z.w == w ? InterpolationModeNearestNeighbor : InterpolationModeHighQualityBicubic);
            g.SetPixelOffsetMode(PixelOffsetModeHalf);
            if (g.DrawImage(&raw, RectF(0, 0, (float)z.w, (float)z.h), 0, 0, (float)w, (float)h, UnitPixel, &edge) != Ok) break;
        }
        to.add(px.data(), s.delay);
        if (!to.ok) return kNoRoom;
    }
    return to.finish() ? kFine : kBroken;
}
// What GDI+ does not know, Windows' newer decoders may: WebP, AVIF, HEIC
template <class T> struct Held {   // releases what it holds
    T* p = nullptr;
    ~Held() { if (p) p->Release(); }
    T** operator&() { return &p; }
    T* operator->() const { return p; }
};
static int readWithWic(IStream* in, HANDLE out) {
    Held<IWICImagingFactory> make;
    Held<IWICBitmapDecoder> file;
    UINT n = 0, w = 0, h = 0;
    if (FAILED(CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER, IID_IWICImagingFactory, (void**)&make)) ||
        FAILED(make->CreateDecoderFromStream(in, nullptr, WICDecodeMetadataCacheOnDemand, &file)) || FAILED(file->GetFrameCount(&n)) || !n) return kUnknown;
    struct Shown { std::vector<unsigned> px; int delay; };
    n = min(n, (UINT)kMostFrames);
    std::unique_ptr<Writer> to;
    Fitted z = {};
    for (UINT i = 0; i < n; i++) {
        Held<IWICBitmapFrameDecode> frame;
        Held<IWICFormatConverter> plain;
        Held<IWICBitmapScaler> small_;
        UINT fw = 0, fh = 0;
        if (FAILED(file->GetFrame(i, &frame)) || FAILED(frame->GetSize(&fw, &fh)) || !fw || !fh) break;
        if (!i) {
            w = fw;
            h = fh;
            if ((long long)w * h > 120000000) return kNoRoom;
            for (UINT k = 1; k < n; k++) {   // frames that are only a part of the picture would need putting together: then the first one is all
                Held<IWICBitmapFrameDecode> other;
                UINT a = 0, b = 0;
                if (FAILED(file->GetFrame(k, &other)) || FAILED(other->GetSize(&a, &b)) || a != w || b != h) n = 1;
            }
            z = fitted(w, h, (int)n);
            to = std::make_unique<Writer>(out, z.w, z.h, (int)n);
        }
        int delay = 100;
        Held<IWICMetadataQueryReader> about;
        if (n > 1 && SUCCEEDED(frame->GetMetadataQueryReader(&about))) {
            PROPVARIANT v;
            PropVariantInit(&v);
            if (SUCCEEDED(about->GetMetadataByName(L"/ANMF/FrameDuration", &v))) delay = v.vt == VT_UI4 ? (int)min((ULONG)60000, v.ulVal) : v.vt == VT_UI2 ? v.uiVal : 100;
            PropVariantClear(&v);
        }
        std::vector<unsigned> px((size_t)z.w * z.h);
        if (FAILED(make->CreateFormatConverter(&plain)) || FAILED(plain->Initialize(frame.p, GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, nullptr, 0, WICBitmapPaletteTypeCustom)) ||
            FAILED(make->CreateBitmapScaler(&small_)) || FAILED(small_->Initialize(plain.p, z.w, z.h, WICBitmapInterpolationModeFant)) ||
            FAILED(small_->CopyPixels(nullptr, z.w * 4, (UINT)px.size() * 4, (BYTE*)px.data()))) break;
        to->add(px.data(), delay < 15 ? 100 : delay);
        if (!to->ok) return kNoRoom;
    }
    return to && to->finish() ? kFine : kUnknown;
}

// Videos, read by Windows itself. Only the pictures: the sound is left out.
static int readVideo(IStream* in, HANDLE out) {
    HMODULE plat = LoadLibraryExW(L"mfplat.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32), read = LoadLibraryExW(L"mfreadwrite.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);   // some editions of Windows have neither
    if (!plat || !read) return kUnknown;
    auto start = (decltype(&MFStartup))(void*)GetProcAddress(plat, "MFStartup");
    auto attributes = (decltype(&MFCreateAttributes))(void*)GetProcAddress(plat, "MFCreateAttributes");
    auto mediaType = (decltype(&MFCreateMediaType))(void*)GetProcAddress(plat, "MFCreateMediaType");
    auto bytesOf = (HRESULT(WINAPI*)(IStream*, IMFByteStream**))(void*)GetProcAddress(plat, "MFCreateMFByteStreamOnStream");
    auto readerOf = (decltype(&MFCreateSourceReaderFromByteStream))(void*)GetProcAddress(read, "MFCreateSourceReaderFromByteStream");
    if (!start || !attributes || !mediaType || !bytesOf || !readerOf || FAILED(start(MF_VERSION, MFSTARTUP_LITE))) return kUnknown;
    Held<IMFByteStream> bytes;
    Held<IMFAttributes> how;
    Held<IMFSourceReader> video;
    Held<IMFMediaType> want, is;
    const DWORD first = (DWORD)MF_SOURCE_READER_FIRST_VIDEO_STREAM;
    if (FAILED(bytesOf(in, &bytes)) || FAILED(attributes(&how, 1)) || FAILED(how->SetUINT32(MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, TRUE)) || FAILED(readerOf(bytes.p, how.p, &video))) return kUnknown;
    video->SetStreamSelection((DWORD)MF_SOURCE_READER_ALL_STREAMS, FALSE);
    if (FAILED(video->SetStreamSelection(first, TRUE)) || FAILED(mediaType(&want)) || FAILED(want->SetGUID(MF_MT_MAJOR_TYPE, MFMediaType_Video))) return kUnknown;
    // Windows can turn every video into plain pixels. Where it does not, the forms that decoders give are turned here.
    // Those of large videos are asked for first: decoders keep many pictures, and plain pixels take nearly three times the memory.
    const GUID forms[] = {MFVideoFormat_RGB32, MFVideoFormat_NV12, MFVideoFormat_I420, MFVideoFormat_IYUV};
    int form = -1;
    {
        Held<IMFMediaType> own;
        UINT64 size = 0;
        bool large = SUCCEEDED(video->GetNativeMediaType(first, 0, &own)) && SUCCEEDED(own->GetUINT64(MF_MT_FRAME_SIZE, &size)) && (size >> 32) * (size & 0xFFFFFFFF) > 2500000;
        for (int i : {large ? 1 : 0, large ? 0 : 1, 2, 3})
            if (SUCCEEDED(want->SetGUID(MF_MT_SUBTYPE, forms[i])) && SUCCEEDED(video->SetCurrentMediaType(first, nullptr, want.p))) { form = i; break; }
    }
    if (form < 0) return kUnknown;
    int w = 0, h = 0, stride = 0, left = 0, top = 0, cw = 0, ch = 0;   // cw, ch: the part that is picture; decoders fill up to whole blocks
    auto shape = [&] {
        Held<IMFMediaType> t;
        UINT64 size = 0;
        UINT32 s = 0;
        if (FAILED(video->GetCurrentMediaType(first, &t)) || FAILED(t->GetUINT64(MF_MT_FRAME_SIZE, &size))) return false;
        w = (int)(size >> 32);
        h = (int)(size & 0xFFFFFFFF);
        stride = SUCCEEDED(t->GetUINT32(MF_MT_DEFAULT_STRIDE, &s)) && s ? (int)s : form ? w : w * 4;
        left = top = 0;
        cw = w;
        ch = h;
        struct { WORD xPart; short x; WORD yPart; short y; LONG w, h; } a = {};
        UINT32 got = 0;
        if (SUCCEEDED(t->GetBlob(MF_MT_MINIMUM_DISPLAY_APERTURE, (UINT8*)&a, sizeof a, &got)) && got == sizeof a && a.x >= 0 && a.y >= 0 && a.w > 15 && a.h > 15 && a.w <= w - a.x && a.h <= h - a.y) {
            left = a.x & ~1;
            top = a.y & ~1;
            cw = a.w - (a.w < w ? 2 : 0);   // the last pixels already have some of the filling in their colour
            ch = a.h - (a.h < h ? 2 : 0);
        }
        return w > 0 && h > 0 && w <= 8192 && h <= 8192 && (form ? stride >= w : std::abs(stride) >= w * 4) && std::abs(stride) <= 65536;
    };
    if (!shape()) return kNoRoom;
    if ((long long)w * h > kMostFrame) return kLargeFilm;
    PROPVARIANT v;
    PropVariantInit(&v);
    long long length = kFilmLength;   // ms
    if (SUCCEEDED(video->GetPresentationAttribute((DWORD)MF_SOURCE_READER_MEDIASOURCE, MF_PD_DURATION, &v)) && v.vt == VT_UI8) length = max(1ll, min((long long)kFilmLength, (long long)(v.uhVal.QuadPart / 10000)));
    PropVariantClear(&v);
    int n = (int)min((long long)kMostFrames, length / kFilmEach + 2);
    Fitted z = fitted(cw, ch, n, kMostFilm);
    Writer to(out, z.w, z.h, n, true);
    std::vector<unsigned> px((size_t)z.w * z.h), full;
    ULONGLONG began = GetTickCount64();
    long long shown = -1, origin = -1;
    while (to.ok && to.count() < n && GetTickCount64() - began < kHelperTime * 3 / 4) {
        DWORD flags = 0;
        LONGLONG when = 0;
        Held<IMFSample> sample;
        if (FAILED(video->ReadSample(first, 0, nullptr, &flags, &when, &sample)) || flags & (MF_SOURCE_READERF_ERROR | MF_SOURCE_READERF_ENDOFSTREAM)) break;
        if (flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED && !shape()) break;
        if (!sample.p) continue;
        when /= 10000;
        if (origin < 0) origin = when;
        when -= origin;
        if (when >= length) break;
        if (shown >= 0 && when < shown + kFilmEach - 5) continue;
        Held<IMFMediaBuffer> data;
        BYTE* p = nullptr;
        DWORD size = 0;
        if (FAILED(sample->ConvertToContiguousBuffer(&data)) || FAILED(data->Lock(&p, nullptr, &size))) break;
        int halfStride = form > 1 ? (stride + 1) / 2 : stride, halfRows = (h + 1) / 2;
        unsigned long long need = form ? (unsigned long long)stride * h + (unsigned long long)halfStride * halfRows * (form > 1 ? 2 : 1) : (unsigned long long)std::abs(stride) * (h - 1) + w * 4;
        bool whole = size >= need;
        int by = form && cw / 2 >= z.w && ch / 2 >= z.h ? 2 : 1, fw = cw / by, fh = ch / by;   // half the size is enough for a much smaller result
        if (whole && form) {
            full.resize((size_t)fw * fh);
            const BYTE *U = p + (size_t)stride * h, *V = form > 1 ? U + (size_t)halfStride * halfRows : U + 1;
            int step = form > 1 ? 1 : 2;
            for (int y = 0; y < fh; y++) {
                int Y = top + y * by;
                const BYTE *one = p + (size_t)Y * stride + left, *two = by > 1 ? one + stride : one, *u_ = U + (size_t)(Y / 2) * halfStride + left / 2 * step, *v_ = V + (size_t)(Y / 2) * halfStride + left / 2 * step;
                unsigned* to_ = &full[(size_t)y * fw];
                for (int x = 0; x < fw; x++) {
                    int X = x * by, light = by > 1 ? (one[X] + one[X + 1] + two[X] + two[X + 1] + 2) >> 2 : one[X];
                    int l = 298 * (light - 16) + 128, u = u_[X / 2 * step] - 128, v = v_[X / 2 * step] - 128;
                    to_[x] = 0xFF000000u | byteOf((l + 459 * v) >> 8) << 16 | byteOf((l - 55 * u - 136 * v) >> 8) << 8 | byteOf((l + 541 * u) >> 8);
                }
            }
        }
        if (whole) {
            BYTE* corner = form ? (BYTE*)full.data() : (stride < 0 ? p + (size_t)-stride * (h - 1) : p) + (ptrdiff_t)top * stride + left * 4;
            Bitmap from(fw, fh, form ? fw * 4 : stride, PixelFormat32bppRGB, corner), small_(z.w, z.h, z.w * 4, PixelFormat32bppPARGB, (BYTE*)px.data());
            Graphics g(&small_);
            g.SetInterpolationMode(InterpolationModeHighQualityBilinear);
            g.SetPixelOffsetMode(PixelOffsetModeHalf);
            ImageAttributes edge;
            edge.SetWrapMode(WrapModeTileFlipXY);
            g.DrawImage(&from, RectF(0, 0, (float)z.w, (float)z.h), 0, 0, (float)fw, (float)fh, UnitPixel, &edge);
        }
        data->Unlock();
        if (!whole) break;
        for (auto& c : px) c |= 0xFF000000u;
        if (shown >= 0) to.last((int)(when - shown));
        to.add(px.data(), kFilmEach);
        shown = when;
    }
    return !to.ok ? kNoRoom : to.finish() ? kFine : kUnknown;
}
int runPictureHelper(HANDLE in, HANDLE out) {
    SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
    LARGE_INTEGER size;
    if (!GetFileSizeEx(in, &size) || size.QuadPart <= 0 || size.QuadPart > kMostFile) return kNoRoom;
    HGLOBAL mem = GlobalAlloc(GMEM_MOVEABLE, (SIZE_T)size.QuadPart);
    if (!mem) return kNoRoom;
    void* p = GlobalLock(mem);
    bool read = readAt(in, 0, p, (size_t)size.QuadPart);
    GlobalUnlock(mem);
    IStream* s = nullptr;
    if (!read || FAILED(CreateStreamOnHGlobal(mem, TRUE, &s))) return kBroken;
    ULONG_PTR token;
    GdiplusStartupInput gi;
    if (GdiplusStartup(&token, &gi, nullptr) != Ok) return kBroken;
    CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    int result = kUnknown;
    bool film = false;   // videos start with one of these; anything else never gets as far as the video reader
    if (BYTE* b = (BYTE*)GlobalLock(mem)) {
        film = size.QuadPart > 64 && (!memcmp(b + 4, "ftyp", 4) || !memcmp(b + 4, "moov", 4) || !memcmp(b, "\x1A\x45\xDF\xA3", 4) || !memcmp(b, "\x30\x26\xB2\x75", 4) || (!memcmp(b, "RIFF", 4) && !memcmp(b + 8, "AVI ", 4)));
        GlobalUnlock(mem);
    }
    for (auto way : {readWithGdi, readWithWic, readVideo}) {
        LARGE_INTEGER zero = {};
        if (way == readVideo && !film) break;
        s->Seek(zero, STREAM_SEEK_SET, nullptr);
        if ((result = way(s, out)) != kUnknown) break;
    }
    return result;
}

// A copy of our own rights without the privileges and with the lowest trust, so that a picture that
// takes over the helper can change nothing on the PC.
static HANDLE lowToken() {
    HANDLE own = nullptr, low = nullptr;
    if (!OpenProcessToken(GetCurrentProcess(), TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT, &own)) return nullptr;
    if (!CreateRestrictedToken(own, DISABLE_MAX_PRIVILEGE, 0, nullptr, 0, nullptr, 0, nullptr, &low)) low = nullptr;
    CloseHandle(own);
    if (!low) return nullptr;
    SID_IDENTIFIER_AUTHORITY label = {{0, 0, 0, 0, 0, 16}};
    PSID sid = nullptr;
    bool ok = false;
    if (AllocateAndInitializeSid(&label, 1, 0x1000 /* low */, 0, 0, 0, 0, 0, 0, 0, &sid)) {
        TOKEN_MANDATORY_LABEL l = {{sid, SE_GROUP_INTEGRITY}};
        ok = SetTokenInformation(low, TokenIntegrityLevel, &l, sizeof l + GetLengthSid(sid));
        FreeSid(sid);
    }
    if (!ok) { CloseHandle(low); return nullptr; }
    return low;
}
std::wstring importPicture(const std::wstring& path, std::wstring& problem) {
    problem = L"That picture could not be read.";
    SECURITY_ATTRIBUTES pass = {sizeof pass, nullptr, TRUE};
    if (!roomLeft()) { problem = L"There is too little room left on the disk."; return L""; }
    HANDLE in = CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ, &pass, OPEN_EXISTING, 0, nullptr);
    if (in == INVALID_HANDLE_VALUE) return L"";
    Side side;
    LARGE_INTEGER size;
    if (side.f == INVALID_HANDLE_VALUE || !GetFileSizeEx(in, &size) || size.QuadPart > kMostFile) {
        if (side.f != INVALID_HANDLE_VALUE) problem = L"That file is too large. 200 MB is the most.";
        CloseHandle(in);
        return L"";
    }
    HANDLE job = CreateJobObjectW(nullptr, nullptr);
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION limit = {};
    limit.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_PROCESS_MEMORY | JOB_OBJECT_LIMIT_ACTIVE_PROCESS | JOB_OBJECT_LIMIT_PRIORITY_CLASS;
    limit.BasicLimitInformation.ActiveProcessLimit = 1;
    limit.BasicLimitInformation.PriorityClass = BELOW_NORMAL_PRIORITY_CLASS;
    limit.ProcessMemoryLimit = kMostHelper;
    bool limited = job && SetInformationJobObject(job, JobObjectExtendedLimitInformation, &limit, sizeof limit);
    JOBOBJECT_BASIC_UI_RESTRICTIONS ui = {JOB_OBJECT_UILIMIT_DESKTOP | JOB_OBJECT_UILIMIT_EXITWINDOWS | JOB_OBJECT_UILIMIT_GLOBALATOMS | JOB_OBJECT_UILIMIT_HANDLES |
                                          JOB_OBJECT_UILIMIT_READCLIPBOARD | JOB_OBJECT_UILIMIT_WRITECLIPBOARD | JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS | JOB_OBJECT_UILIMIT_DISPLAYSETTINGS};
    if (job) SetInformationJobObject(job, JobObjectBasicUIRestrictions, &ui, sizeof ui);

    wchar_t exe[MAX_PATH];
    GetModuleFileNameW(nullptr, exe, MAX_PATH);
    std::wstring line = L"\"" + std::wstring(exe) + L"\" --picture " + std::to_wstring((UINT_PTR)in) + L" " + std::to_wstring((UINT_PTR)side.f);
    HANDLE both[] = {in, side.f};
    STARTUPINFOEXW si = {};
    si.StartupInfo.cb = sizeof si;
    SIZE_T n = 0;
    InitializeProcThreadAttributeList(nullptr, 1, 0, &n);
    std::vector<BYTE> list(n);
    si.lpAttributeList = (LPPROC_THREAD_ATTRIBUTE_LIST)list.data();
    bool only = InitializeProcThreadAttributeList(si.lpAttributeList, 1, 0, &n) &&   // it gets these two files and nothing else
                UpdateProcThreadAttribute(si.lpAttributeList, 0, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, both, sizeof both, nullptr, nullptr);
    PROCESS_INFORMATION pi = {};
    DWORD flags = CREATE_SUSPENDED | CREATE_NO_WINDOW | EXTENDED_STARTUPINFO_PRESENT;
    HANDLE low = lowToken();
    bool runs = limited && only && low && CreateProcessAsUserW(low, exe, &line[0], nullptr, nullptr, TRUE, flags, nullptr, nullptr, &si.StartupInfo, &pi);
    if (!runs) logf(L"pictures: the helper with low trust does not start (%lu)", GetLastError());   // and then nothing is read at all
    DWORD code = kBroken;
    if (runs) {
        if (AssignProcessToJobObject(job, pi.hProcess)) {
            ResumeThread(pi.hThread);
            if (WaitForSingleObject(pi.hProcess, kHelperTime) != WAIT_OBJECT_0) code = kNoRoom;
            else GetExitCodeProcess(pi.hProcess, &code);
        }
        TerminateProcess(pi.hProcess, 1);
        WaitForSingleObject(pi.hProcess, 5000);
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
    }
    if (only) DeleteProcThreadAttributeList(si.lpAttributeList);
    if (low) CloseHandle(low);
    if (job) CloseHandle(job);
    CloseHandle(in);
    logf(L"pictures: %lld KB read, result %lu", size.QuadPart / 1024, code);
    if (code == kUnknown) problem = L"This kind of file is not a picture Multi-bar can read.";
    if (code == kNoRoom) problem = L"That picture is too large.";
    if (code == kLargeFilm) problem = L"That video is too large. 4K is the most: 4096 x 2160.";
    if (code != kFine) return L"";
    std::wstring title = baseName(path);
    size_t dot = title.rfind(L'.');
    std::wstring name = side.keep(dot && dot != std::wstring::npos ? title.substr(0, dot) : title);
    if (!name.empty()) problem.clear();
    return name;
}

// ---- scaling ---------------------------------------------------------------------------------
// For each pixel of the result: from which one on, and how much of each. The parts add up to 256.
struct Mix { int from; std::vector<unsigned short> part; };
static std::vector<Mix> mixes(double from, double len, int n, int size) {
    std::vector<Mix> v(n);
    double each = len / n, wide = max(1.0, each);   // smaller: the average; larger: between the two nearest
    for (int i = 0; i < n; i++) {
        double c = from + (i + 0.5) * each;
        int a = max(0, min(size - 1, (int)std::floor(c - wide / 2 - (each < 1 ? 0.5 : 0) + 1e-6))), b = max(a, min(size - 1, (int)std::ceil(c + wide / 2 + (each < 1 ? 0.5 : 0) - 1e-6) - 1));
        std::vector<double> w;
        double sum = 0;
        for (int k = a; k <= b; k++) {
            double x = each < 1 ? max(0.0, 1 - std::fabs(k + 0.5 - c)) : max(0.0, min(k + 1.0, c + wide / 2) - max((double)k, c - wide / 2));
            w.push_back(x);
            sum += x;
        }
        if (sum <= 0) { w[0] = sum = 1; }
        v[i].from = a;
        int left = 256;
        size_t most = 0;
        for (size_t k = 0; k < w.size(); k++) {
            v[i].part.push_back((unsigned short)(w[k] / sum * 256));
            left -= v[i].part.back();
            if (w[k] > w[most]) most = k;
        }
        v[i].part[most] = (unsigned short)(v[i].part[most] + left);
    }
    return v;
}
// The part of a frame at x, y that is sw by sh large becomes w by h.
// A soft one, by the mean of what lies around, twice. around: the other end comes next, for repeated ones
static void blurred(std::vector<unsigned>& px, int w, int h, int r, bool around) {
    static std::vector<unsigned> line;
    const __m128i zero = _mm_setzero_si128();
    for (int turn = 0; turn < 4; turn++) {
        bool down = turn & 1;
        int n = down ? h : w, rows = down ? w : h, step = down ? w : 1;
        int R = min(r, (n - 1) / 2);
        if (R < 1) continue;
        line.resize(n);
        const __m128 part = _mm_set1_ps(1.0f / (2 * R + 1));
        auto at = [&](int i) { return _mm_unpacklo_epi16(_mm_unpacklo_epi8(_mm_cvtsi32_si128((int)line[i < 0 ? (around ? i + n : 0) : i >= n ? (around ? i - n : n - 1) : i]), zero), zero); };
        for (int k = 0; k < rows; k++) {
            unsigned* p = &px[down ? k : (size_t)k * w];
            for (int i = 0; i < n; i++) line[i] = p[(size_t)i * step];
            __m128i sum = zero;
            for (int i = -R; i <= R; i++) sum = _mm_add_epi32(sum, at(i));
            for (int i = 0; i < n; i++) {
                __m128i v = _mm_cvtps_epi32(_mm_mul_ps(_mm_cvtepi32_ps(sum), part));
                p[(size_t)i * step] = (unsigned)_mm_cvtsi128_si32(_mm_packus_epi16(_mm_packs_epi32(v, v), zero));
                sum = _mm_add_epi32(sum, _mm_sub_epi32(at(i + R + 1), at(i - R)));
            }
        }
    }
}
static void coloured(std::vector<unsigned>& px, int dark, unsigned tint) {
    unsigned keep = 256 * (100 - dark) / 100, tr = tint >> 16 & 255, tg = tint >> 8 & 255, tb = tint & 255;
    for (auto& p : px) {
        unsigned a = p >> 24, r = p >> 16 & 255, g = p >> 8 & 255, b = p & 255;
        if (tint) {
            unsigned light = (r * 77 + g * 150 + b * 29) >> 8;
            r = light * tr / 255; g = light * tg / 255; b = light * tb / 255;
        }
        p = a << 24 | (r * keep >> 8) << 16 | (g * keep >> 8) << 8 | b * keep >> 8;
    }
}
static bool scaled(Picture& p, int frame, double x, double y, double sw, double sh, int w, int h, std::vector<unsigned>& out) {
    static std::vector<unsigned> src, mid;
    static std::vector<unsigned short> sum;
    auto down = mixes(y, sh, h, p.h), across = mixes(x, sw, w, p.w);
    int top = down[0].from, end = down[h - 1].from + (int)down[h - 1].part.size();
    if (!p.rows(frame, top, end, src)) return false;
    const __m128i zero = _mm_setzero_si128();
    mid.resize((size_t)w * (end - top));
    for (int r = 0; r < end - top; r++) {
        const unsigned* s = &src[(size_t)r * p.w];
        unsigned* d = &mid[(size_t)r * w];
        for (int i = 0; i < w; i++) {
            const Mix& m = across[i];
            __m128i t = _mm_set1_epi16(128);
            for (size_t k = 0; k < m.part.size(); k++) if (m.part[k])
                t = _mm_add_epi16(t, _mm_mullo_epi16(_mm_unpacklo_epi8(_mm_cvtsi32_si128((int)s[m.from + k]), zero), _mm_set1_epi16((short)m.part[k])));
            d[i] = (unsigned)_mm_cvtsi128_si32(_mm_packus_epi16(_mm_srli_epi16(t, 8), zero));
        }
    }
    out.resize((size_t)w * h);
    sum.resize((size_t)w * 4 + 8);
    for (int j = 0; j < h; j++) {
        const Mix& m = down[j];
        std::fill(sum.begin(), sum.end(), 128);
        for (size_t k = 0; k < m.part.size(); k++) {
            if (!m.part[k]) continue;
            const unsigned* s = &mid[(size_t)(m.from - top + k) * w];
            const __m128i by = _mm_set1_epi16((short)m.part[k]);
            int i = 0;
            for (; i + 2 <= w; i += 2) {
                __m128i* t = (__m128i*)&sum[(size_t)i * 4];
                _mm_storeu_si128(t, _mm_add_epi16(_mm_loadu_si128(t), _mm_mullo_epi16(_mm_unpacklo_epi8(_mm_loadl_epi64((const __m128i*)(s + i)), zero), by)));
            }
            if (i < w) for (int q = 0; q < 4; q++) sum[i * 4 + q] = (unsigned short)(sum[i * 4 + q] + (s[i] >> q * 8 & 255) * m.part[k]);
        }
        unsigned* d = &out[(size_t)j * w];
        int i = 0;
        for (; i + 2 <= w; i += 2) _mm_storel_epi64((__m128i*)(d + i), _mm_packus_epi16(_mm_srli_epi16(_mm_loadu_si128((const __m128i*)&sum[(size_t)i * 4]), 8), zero));
        if (i < w) d[i] = (sum[i * 4] >> 8) | (unsigned)(sum[i * 4 + 1] >> 8) << 8 | (unsigned)(sum[i * 4 + 2] >> 8) << 16 | (unsigned)(sum[i * 4 + 3] >> 8) << 24;
    }
    return true;
}
BitmapPtr firstFrame(const std::wstring& name, int most, int frame) {
    auto p = openPicture(name);
    if (!p) return nullptr;
    double f = min(1.0, (double)most / max(p->w, p->h));
    int w = max(1, (int)(p->w * f)), h = max(1, (int)(p->h * f));
    std::vector<unsigned> px;
    if (!scaled(*p, max(0, min(frame, p->frames() - 1)), 0, 0, p->w, p->h, w, h, px)) return nullptr;
    auto b = std::make_shared<Bitmap>(w, h, PixelFormat32bppPARGB);
    BitmapData d;
    Rect all(0, 0, w, h);
    if (b->LockBits(&all, ImageLockModeWrite, PixelFormat32bppPARGB, &d) != Ok) return nullptr;
    for (int y = 0; y < h; y++) memcpy((BYTE*)d.Scan0 + (ptrdiff_t)y * d.Stride, &px[(size_t)y * w], w * 4);
    b->UnlockBits(&d);
    return b;
}
int pictureLight(const std::wstring& name) {
    static std::map<std::wstring, int> known;   // a name always means the same picture
    auto it = known.find(name);
    if (it != known.end()) return it->second;
    auto p = openPicture(name);
    std::vector<unsigned> px;
    if (!p) return -1;
    int w = min(64, p->w), h = min(64, p->h), n = min(8, p->frames());   // a video often starts dark
    long long light = 0, solid = 0;
    for (int i = 0; i < n; i++) {
        if (!scaled(*p, p->frames() * i / n, 0, 0, p->w, p->h, w, h, px)) return -1;
        for (unsigned v : px) { solid += v >> 24; light += (v >> 16 & 255) * 77 + (v >> 8 & 255) * 150 + (v & 255) * 29; }
    }
    return known[name] = solid < 153ll * w * h * n ? -1 : (int)(light / 256 * 255 / solid);
}
void fadePixels(unsigned* px, size_t n, int percent) {
    if (percent >= 100) return;
    unsigned k = (unsigned)max(0, percent) * 256 / 100;
    for (size_t i = 0; i < n; i++) if (unsigned v = px[i]) px[i] = ((v & 0xFF00FF) * k >> 8 & 0xFF00FF) | ((v >> 8 & 0xFF00FF) * k & 0xFF00FF00);
}

// ---- on a bar -----------------------------------------------------------------------------------
const unsigned* PictureLayer::paint(const std::wstring& name, const Lay& lay, int w, int h, int scale96, bool side, double t) {
    int length = side ? h : w, real = lay.real;
    if (real <= length || length <= 0 || real > 16384 || lay.fit == 1 || lay.fit == 2) { cut_ = {}; return whole(name, lay, w, h, scale96, side, t); }
    // A preview shorter than the bar has the buttons of both ends, so it shows the picture there: its ends
    // (and its middle), each fading into the next.
    int was = shown_;   // none of these slides
    bool same = key_.size() && (int)cut_.size() == w * h;
    std::wstring key = key_;
    const unsigned* p = whole(name, lay, side ? w : real, side ? real : h, scale96, side, t);
    if (!p) return nullptr;
    if (same && was == shown_ && key == key_ && cutMiddle_ == lay.middle && cutFrom_ == real) return cut_.data();
    cutMiddle_ = lay.middle;
    cutFrom_ = real;
    cut_.resize((size_t)w * h);
    struct Part { int end, shift; } parts[3];
    int n = 0, soft = max(1, min(length / 8, MulDiv(96, scale96, 96)));
    if (lay.middle) { parts[n++] = {length / 3, 0}; parts[n++] = {length * 2 / 3, (real - length) / 2}; }
    else parts[n++] = {length * 7 / 10, 0};
    parts[n++] = {length + soft, real - length};
    std::vector<int> one(length), two(length), much(length);   // from where, and how much of the second, of 256
    for (int i = 0, k = 0; i < length; i++) {
        while (i >= parts[k].end + soft / 2) k++;
        int into = k + 1 < n ? i - (parts[k].end - soft / 2) : 0;
        one[i] = i + parts[k].shift;
        two[i] = i + parts[into > 0 ? k + 1 : k].shift;
        much[i] = into > 0 ? min(256, into * 256 / soft) : 0;
    }
    auto mixed = [](unsigned a, unsigned b, unsigned k) {
        return ((((a & 0xFF00FF) * (256 - k) + (b & 0xFF00FF) * k) >> 8) & 0xFF00FF) | ((((a >> 8) & 0xFF00FF) * (256 - k) + ((b >> 8) & 0xFF00FF) * k) & 0xFF00FF00);
    };
    for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
        int i = side ? y : x;
        cut_[(size_t)y * w + x] = side ? mixed(p[(size_t)one[i] * w + x], p[(size_t)two[i] * w + x], much[i]) : mixed(p[(size_t)y * real + one[i]], p[(size_t)y * real + two[i]], much[i]);
    }
    return cut_.data();
}
int PictureLayer::offset(double t) const {
    if (!drift_ || every_ < 1) return 0;
    double at = std::fmod(-t * drift_, (double)every_);   // to the right, or down, when it is more than 0
    return min(every_ - 1, (int)(at < 0 ? at + every_ : at));
}
const unsigned* PictureLayer::whole(const std::wstring& name, const Lay& lay, int w, int h, int scale96, bool side, double t) {
    std::wstring key = name + L"|" + std::to_wstring(lay.fit) + L"|" + std::to_wstring(lay.at) + L"|" + std::to_wstring(scale96) + (side ? L"|" : L"-") + std::to_wstring(lay.blur) + L"|" + std::to_wstring(lay.dark) + L"|" + std::to_wstring(lay.tint);
    if (key != key_ || w != w_ || h != h_ || !pic_) {
        key_ = key;
        w_ = w;
        h_ = h;
        shown_ = -1;
        frames_.clear();
        pic_ = openPicture(name);
        if (pic_) frames_.resize(pic_->frames());
        out_.clear();
    }
    if (!pic_ || w <= 0 || h <= 0) return nullptr;
    int n = pic_->frameAt(t);
    drift_ = lay.fit == 1 || lay.fit == 2 ? lay.drift : 0;
    if (n == shown_ && offset(t) == off_) return out_.data();

    // The size of one copy, and which part of the picture it shows
    double pw = pic_->w, ph = pic_->h, sx = 0, sy = 0, sw = pw, sh = ph;
    int cw = w, ch = h;
    bool repeat = lay.fit == 1 || lay.fit == 2;
    if (lay.fit == 0) {
        double f = max(w / pw, h / ph);
        sw = w / f;
        sh = h / f;
        sx = (pw - sw) * lay.at / 100;
        sy = (ph - sh) * lay.at / 100;
    } else if (lay.fit == 1) { cw = max(1, (int)std::lround(pw * scale96 / 96)); ch = max(1, (int)std::lround(ph * scale96 / 96)); }
    else if (lay.fit == 2 || lay.fit == 3) {
        double f = side ? w / pw : h / ph;
        cw = side ? w : max(1, (int)std::lround(pw * f));
        ch = side ? max(1, (int)std::lround(ph * f)) : h;
    }
    if (repeat || lay.fit == 3) {   // no more of it than fits
        bool slides = drift_ && max(cw, ch) <= 8192;   // all of it comes by
        if (cw > w && (side || !slides)) { double k = (double)w / cw; sx = (pw - pw * k) * (lay.fit == 3 ? lay.at / 100.0 : 0); sw = pw * k; cw = w; }
        if (ch > h && (!side || !slides)) { double k = (double)h / ch; sy = (ph - ph * k) * (lay.fit == 3 ? lay.at / 100.0 : 0); sh = ph * k; ch = h; }
    }
    auto& f = frames_[n];
    static std::vector<unsigned> once;
    bool keep = (pic_->frames() > 1 || drift_) && ((size_t)cw * ch * 4 * pic_->frames() <= most);
    std::vector<unsigned>& now = keep ? f : once;
    if (!keep || f.empty()) {
        if (!scaled(*pic_, n, sx, sy, sw, sh, cw, ch, now)) return nullptr;
        if (lay.blur) blurred(now, cw, ch, max(1, MulDiv(lay.blur, scale96, 96)), repeat);
        if (lay.dark || lay.tint) coloured(now, lay.dark, lay.tint);
    }
    shown_ = n;
    every_ = side ? ch : cw;
    off_ = offset(t);
    if (cw == w && ch == h && !off_) { out_ = now; return out_.data(); }
    out_.assign((size_t)w * h, 0);
    int x0 = repeat ? 0 : (int)std::lround((w - cw) * lay.at / 100.0), y0 = repeat ? 0 : (int)std::lround((h - ch) * lay.at / 100.0);
    if (off_) {   // starts with a part of one
        for (int y = 0; y < h; y++) {
            const unsigned* line = &now[(size_t)((y + (side ? off_ : 0)) % ch) * cw];
            for (int x = 0, from = side ? 0 : off_; x < w; x += cw - from, from = 0) memcpy(&out_[(size_t)y * w + x], line + from, (size_t)min(cw - from, w - x) * 4);
        }
        return out_.data();
    }
    for (int y = y0; y < h; y++) {
        int q = y - y0;
        if (q >= ch) { if (!repeat) break; q %= ch; }
        for (int x = x0; x < w; x += cw) {
            memcpy(&out_[(size_t)y * w + x], &now[(size_t)q * cw], (size_t)min(cw, w - x) * 4);
            if (!repeat) break;
        }
    }
    return out_.data();
}
