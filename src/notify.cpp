// New notifications for the bell, and the badges of Microsoft Store apps. Windows only tells
// packaged apps about these, but it keeps them in a small database in the user's own folder.
// We open that read-only every two seconds and never look at what a notification says.
#include "common.h"
#include <map>
#include <mutex>
#include <thread>

static std::mutex g_lock;
static NotifyState g_now;
static std::map<std::wstring, std::wstring> g_badges;   // app ID in lower case, badge
static HANDLE g_wake;
static unsigned long long g_seen;                       // FILETIME of the last look at the notification centre

NotifyState notifyState() {
    std::lock_guard<std::mutex> g(g_lock);
    return g_now;
}
std::wstring storeBadge(const App& a) {
    if (a.aumid.empty()) return L"";
    std::lock_guard<std::mutex> g(g_lock);
    auto it = g_badges.find(lower(a.aumid));
    return it == g_badges.end() ? L"" : it->second;
}

// Windows has SQLite built in, as winsqlite3.dll.
struct Sqlite {
    int(WINAPI* open)(const char*, void**, int, const char*) = nullptr;
    int(WINAPI* close)(void*) = nullptr;
    int(WINAPI* prepare)(void*, const char*, int, void**, const char**) = nullptr;
    int(WINAPI* step)(void*) = nullptr;
    int(WINAPI* finalize)(void*) = nullptr;
    int(WINAPI* timeout)(void*, int) = nullptr;
    int(WINAPI* bindInt)(void*, int, long long) = nullptr;
    long long(WINAPI* columnInt)(void*, int) = nullptr;
    const void*(WINAPI* columnBlob)(void*, int) = nullptr;
    int(WINAPI* columnBytes)(void*, int) = nullptr;
    bool load() {
        HMODULE d = LoadLibraryExW(L"winsqlite3.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
        if (!d) return false;
        bool ok = true;
        auto get = [&](auto& f, const char* n) { f = (std::decay_t<decltype(f)>)(void*)GetProcAddress(d, n); ok = ok && f; };
        get(open, "sqlite3_open_v2");
        get(close, "sqlite3_close");
        get(prepare, "sqlite3_prepare_v2");
        get(step, "sqlite3_step");
        get(finalize, "sqlite3_finalize");
        get(timeout, "sqlite3_busy_timeout");
        get(bindInt, "sqlite3_bind_int64");
        get(columnInt, "sqlite3_column_int64");
        get(columnBlob, "sqlite3_column_blob");
        get(columnBytes, "sqlite3_column_bytes");
        return ok;
    }
    std::string text(void* st, int c) const {
        const void* p = columnBlob(st, c);
        return p ? std::string((const char*)p, columnBytes(st, c)) : "";
    }
};

static std::wstring wide(const std::string& s) {
    std::wstring w(s.size(), 0);
    if (!s.empty()) w.resize(MultiByteToWideChar(CP_UTF8, 0, s.data(), (int)s.size(), &w[0], (int)w.size()));
    return w;
}

// <badge value="3"/> or <badge value="newMessage"/>. A name becomes a plain dot.
std::wstring badgeText(std::string xml) {
    xml.erase(std::remove(xml.begin(), xml.end(), '\0'), xml.end());   // some apps store it as UTF-16
    size_t p = xml.find("value=");
    if (p == std::string::npos || p + 7 >= xml.size()) return L"";
    size_t e = xml.find(xml[p + 6], p + 7);
    if (e == std::string::npos) return L"";
    std::string v = xml.substr(p + 7, e - p - 7);
    if (v.empty() || v == "0" || v == "none") return L"";
    if (v.find_first_not_of("0123456789") != std::string::npos) return L"\x2022";
    return v.size() > 2 ? L"99+" : wide(v);
}

static unsigned long long nowTime() {
    FILETIME f;
    GetSystemTimeAsFileTime(&f);
    return (unsigned long long)f.dwHighDateTime << 32 | f.dwLowDateTime;
}

static std::wstring databaseFile() {
    wchar_t dir[MAX_PATH] = L"";
    if (FAILED(SHGetFolderPathW(nullptr, CSIDL_LOCAL_APPDATA, nullptr, 0, dir))) return L"";
    return std::wstring(dir) + L"\\Microsoft\\Windows\\Notifications\\wpndatabase.db";
}
// Size and time of the database and of the file that holds its latest changes.
// Windows writes those times down late. exact: the beginning of the third file could be read, where
// SQLite counts every change (its "wal-index", shared by all who have the database open).
static std::wstring databaseState(bool& exact) {
    std::wstring s, file = databaseFile();
    for (const wchar_t* part : {L"", L"-wal"}) {
        WIN32_FILE_ATTRIBUTE_DATA a = {};
        GetFileAttributesExW((file + part).c_str(), GetFileExInfoStandard, &a);
        for (DWORD n : {a.nFileSizeLow, a.ftLastWriteTime.dwHighDateTime, a.ftLastWriteTime.dwLowDateTime}) s += std::to_wstring(n) + L" ";
    }
    DWORD head[12], got = 0;
    HANDLE h = CreateFileW((file + L"-shm").c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, nullptr, OPEN_EXISTING, 0, nullptr);
    exact = h != INVALID_HANDLE_VALUE && ReadFile(h, head, sizeof head, &got, nullptr) && got == sizeof head;
    if (h != INVALID_HANDLE_VALUE) CloseHandle(h);
    if (exact) for (DWORD n : head) s += std::to_wstring(n) + L" ";
    return s;
}

bool readNotifications(unsigned long long since, NotifyState& state, std::vector<std::pair<std::wstring, std::wstring>>& badges) {
    static Sqlite q;
    static bool ok = q.load();
    std::wstring file = databaseFile();
    if (!ok || file.empty()) return false;
    std::string u8(file.size() * 3 + 1, 0);
    WideCharToMultiByte(CP_UTF8, 0, file.c_str(), -1, &u8[0], (int)u8.size(), nullptr, nullptr);
    void* db = nullptr;
    bool done = q.open(u8.c_str(), &db, 1 /* read only */, nullptr) == 0;
    if (done) {
        q.timeout(db, 200);
        void* st = nullptr;
        done = q.prepare(db, "SELECT COUNT(*) FROM Notification WHERE Type='toast' AND ArrivalTime>?1 AND (ExpiryTime=0 OR ExpiryTime>?2)",
                         -1, &st, nullptr) == 0;
        if (done) {
            q.bindInt(st, 1, (long long)since);
            q.bindInt(st, 2, (long long)nowTime());
            done = q.step(st) == 100;
            if (done) state.fresh = (int)q.columnInt(st, 0);
        }
        q.finalize(st);
        st = nullptr;
        if (done && q.prepare(db, "SELECT h.PrimaryId, n.Payload FROM Notification n JOIN NotificationHandler h ON n.HandlerId=h.RecordId "
                                  "WHERE n.Type='badge' AND (n.ExpiryTime=0 OR n.ExpiryTime>?1) ORDER BY n.ArrivalTime", -1, &st, nullptr) == 0) {
            q.bindInt(st, 1, (long long)nowTime());
            while (q.step(st) == 100) badges.push_back({lower(wide(q.text(st, 0))), badgeText(q.text(st, 1))});
        }
        q.finalize(st);
    }
    q.close(db);
    state.known = done;
    return done;
}

void notifyStart() {
    g_seen = g_cfg.seen ? g_cfg.seen : nowTime();
    g_wake = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    std::thread([] {
        bool told = false;
        std::wstring last;
        int skipped = 0;
        for (;;) {
            unsigned long long since;
            { std::lock_guard<std::mutex> g(g_lock); since = g_seen; }
            // Reading takes some work, so it is left out while the file is as it was, though not for long.
            bool exact;
            std::wstring state = databaseState(exact) + std::to_wstring(since);
            if (state == last && ++skipped < (exact ? 30 : 5)) { WaitForSingleObject(g_wake, 2000); continue; }
            skipped = 0;
            NotifyState s;
            std::vector<std::pair<std::wstring, std::wstring>> list;
            bool ok = readNotifications(since, s, list);
            if (!told) logf(L"notifications: %ls", ok ? L"readable" : L"not readable, the bell shows no count");
            told = true;
            last = ok ? state : L"";
            std::map<std::wstring, std::wstring> badges;
            for (auto& b : list) {
                if (b.second.empty()) badges.erase(b.first);
                else badges[b.first] = b.second;
            }
            bool changed;
            {
                std::lock_guard<std::mutex> g(g_lock);
                if (since != g_seen) continue;   // looked at meanwhile: count again
                if (!ok && g_now.known) { s = g_now; badges = g_badges; }   // busy for a moment
                changed = s.fresh != g_now.fresh || s.known != g_now.known || badges != g_badges;
                g_now = s;
                g_badges = badges;
            }
            if (changed) PostMessageW(g_mainWnd, WM_STATUS_CHANGED, 0, 0);
            WaitForSingleObject(g_wake, 2000);
        }
    }).detach();
}
void notifySeen() {   // the notification centre was opened
    unsigned long long t = nowTime();
    bool had;
    {
        std::lock_guard<std::mutex> g(g_lock);
        g_seen = t;
        had = g_now.fresh > 0;
        g_now.fresh = 0;
    }
    g_cfg.seen = t;
    if (had) { g_cfg.save(); barsRepaint(); }
    SetEvent(g_wake);
}
