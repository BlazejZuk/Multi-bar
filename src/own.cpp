// The parts people fill themselves: a text in which words in braces are replaced by live values,
// such as "Week {week}|{time Tokyo}". A | starts a second line.
#include "design.h"
#include <shlwapi.h>

const OwnPart& ownPart(int n) {
    static const OwnPart p[] = {{&Design::own1, &Design::ownPicture1, &Design::ownOpen1}, {&Design::own2, &Design::ownPicture2, &Design::ownOpen2},
                                {&Design::own3, &Design::ownPicture3, &Design::ownOpen3}};
    return p[n];
}
int ownIndex(Kind k) { return k == Kind::Own1 ? 0 : k == Kind::Own2 ? 1 : k == Kind::Own3 ? 2 : -1; }
bool ownUses(const Design& d, const wchar_t* what) {
    for (Kind k : {Kind::Own1, Kind::Own2, Kind::Own3})
        if ((d.*ownPart(ownIndex(k)).text).find(what) != std::wstring::npos && hasPart(d, k)) return true;
    return false;
}

static ULONGLONG ticks(const SYSTEMTIME& t) {
    FILETIME f = {};
    SystemTimeToFileTime(&t, &f);
    return (ULONGLONG)f.dwHighDateTime << 32 | f.dwLowDateTime;
}
static SYSTEMTIME fromTicks(ULONGLONG n) {
    FILETIME f = {(DWORD)n, (DWORD)(n >> 32)};
    SYSTEMTIME t = {};
    FileTimeToSystemTime(&f, &t);
    return t;
}
static const ULONGLONG kHour = 36000000000ULL, kDay = 24 * kHour;
static std::wstring timeAs(const SYSTEMTIME& t, const std::wstring& f) {
    wchar_t b[100] = L"";
    GetTimeFormatEx(LOCALE_NAME_USER_DEFAULT, f.empty() ? TIME_NOSECONDS : 0, &t, f.empty() ? nullptr : f.c_str(), b, 100);
    return b;
}
static std::wstring dateAs(const SYSTEMTIME& t, const std::wstring& f) {
    wchar_t b[100] = L"";
    GetDateFormatEx(f.empty() ? LOCALE_NAME_USER_DEFAULT : dateLocale(), f.empty() ? DATE_SHORTDATE : 0, &t, f.empty() ? nullptr : f.c_str(), b, 100, nullptr);
    return b;
}
SYSTEMTIME addDays(const SYSTEMTIME& t, int days) { return fromTicks(ticks(t) + days * (LONGLONG)kDay); }
int daysBetween(const SYSTEMTIME& a, const SYSTEMTIME& b) { return (int)(((LONGLONG)ticks(b) - (LONGLONG)ticks(a)) / (LONGLONG)kDay); }
int weekOf(const SYSTEMTIME& t) {   // as calendars in Europe count: week 1 has the year's first Thursday
    SYSTEMTIME day = {t.wYear, t.wMonth, 0, t.wDay, 0, 0, 0, 0};
    ULONGLONG n = ticks(day);
    SYSTEMTIME thursday = fromTicks(n + (3 - (t.wDayOfWeek + 6) % 7) * (LONGLONG)kDay), first = {thursday.wYear, 1, 0, 1, 0, 0, 0, 0};
    return (int)((ticks(thursday) - ticks(first)) / kDay / 7) + 1;
}

// The rules of a time zone, found by a city or by Windows' own name for it.
static bool zoneOf(const std::wstring& name, TIME_ZONE_INFORMATION& z) {
    static const struct { const wchar_t *city, *zone; } known[] = {   // the bigger ones that Windows does not list
        {L"new york", L"Eastern"}, {L"washington", L"Eastern"}, {L"boston", L"Eastern"}, {L"miami", L"Eastern"}, {L"toronto", L"Eastern"}, {L"montreal", L"Eastern"},
        {L"chicago", L"Central"}, {L"houston", L"Central"}, {L"dallas", L"Central"}, {L"denver", L"Mountain"}, {L"phoenix", L"US Mountain"},
        {L"los angeles", L"Pacific"}, {L"san francisco", L"Pacific"}, {L"seattle", L"Pacific"}, {L"las vegas", L"Pacific"}, {L"vancouver", L"Pacific"},
        {L"honolulu", L"Hawaiian"}, {L"mexico city", L"Central|(Mexico)"}, {L"sao paulo", L"E. South America"}, {L"rio de janeiro", L"E. South America"}, {L"buenos aires", L"Argentina"},
        {L"london", L"GMT"}, {L"dublin", L"GMT"}, {L"lisbon", L"GMT"}, {L"edinburgh", L"GMT"}, {L"paris", L"Romance"}, {L"madrid", L"Romance"}, {L"brussels", L"Romance"},
        {L"copenhagen", L"Romance"}, {L"berlin", L"W. Europe"}, {L"amsterdam", L"W. Europe"}, {L"rome", L"W. Europe"}, {L"vienna", L"W. Europe"}, {L"zurich", L"W. Europe"},
        {L"stockholm", L"W. Europe"}, {L"oslo", L"W. Europe"}, {L"warsaw", L"Central European"}, {L"prague", L"Central Europe"}, {L"budapest", L"Central Europe"},
        {L"athens", L"GTB"}, {L"bucharest", L"GTB"}, {L"helsinki", L"FLE"}, {L"kyiv", L"FLE"}, {L"istanbul", L"Turkey"}, {L"moscow", L"Russian"}, {L"cairo", L"Egypt"},
        {L"lagos", L"W. Central Africa"}, {L"nairobi", L"E. Africa"}, {L"johannesburg", L"South Africa"}, {L"cape town", L"South Africa"}, {L"dubai", L"Arabian"}, {L"riyadh", L"Arab"},
        {L"karachi", L"Pakistan"}, {L"delhi", L"India"}, {L"new delhi", L"India"}, {L"mumbai", L"India"}, {L"dhaka", L"Bangladesh"}, {L"bangkok", L"SE Asia"}, {L"hanoi", L"SE Asia"},
        {L"jakarta", L"SE Asia"}, {L"singapore", L"Singapore"}, {L"kuala lumpur", L"Singapore"}, {L"manila", L"Singapore"}, {L"hong kong", L"China"}, {L"beijing", L"China"},
        {L"shanghai", L"China"}, {L"taipei", L"Taipei"}, {L"seoul", L"Korea"}, {L"tokyo", L"Tokyo"}, {L"osaka", L"Tokyo"}, {L"perth", L"W. Australia"}, {L"adelaide", L"Cen. Australia"},
        {L"brisbane", L"E. Australia"}, {L"sydney", L"AUS Eastern"}, {L"melbourne", L"AUS Eastern"}, {L"auckland", L"New Zealand"}, {L"wellington", L"New Zealand"}};
    struct Found { bool ok; TIME_ZONE_INFORMATION z; };
    static std::map<std::wstring, Found> cache;   // of misses too: this runs with every drawing
    std::wstring want = lower(name);
    auto it = cache.find(want);
    if (it == cache.end()) {
        if (cache.size() > 500) cache.clear();
        Found f = {};
        const std::wstring all = L"SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Time Zones\\";
        auto read = [&](const std::wstring& key) {
            struct { LONG bias, standard, daylight; SYSTEMTIME toStandard, toDaylight; } r = {};   // as Windows stores it
            DWORD n = sizeof r;
            if (RegGetValueW(HKEY_LOCAL_MACHINE, (all + key).c_str(), L"TZI", RRF_RT_REG_BINARY, nullptr, &r, &n) || n != sizeof r) return false;
            f.z.Bias = r.bias; f.z.StandardBias = r.standard; f.z.DaylightBias = r.daylight;
            f.z.StandardDate = r.toStandard; f.z.DaylightDate = r.toDaylight;
            return f.ok = true;
        };
        for (auto& k : known) {
            if (want != k.city) continue;
            std::wstring key = k.zone;
            size_t cut = key.find(L'|');
            read(cut == std::wstring::npos ? key + L" Standard Time" : key.substr(0, cut) + L" Standard Time " + key.substr(cut + 1));
        }
        HKEY list = nullptr;
        if (!f.ok && !RegOpenKeyExW(HKEY_LOCAL_MACHINE, all.c_str(), 0, KEY_READ, &list)) {
            wchar_t key[256], shown[300];
            for (DWORD i = 0, n = 256; !f.ok && !RegEnumKeyExW(list, i, key, &n, nullptr, nullptr, nullptr, nullptr); i++, n = 256) {
                if (lower(key) == want) { read(key); continue; }
                DWORD size = sizeof shown;   // "(UTC+01:00) Sarajevo, Skopje, Warsaw, Zagreb"
                if (RegGetValueW(list, key, L"Display", RRF_RT_REG_SZ, nullptr, shown, &size)) continue;
                std::wstring s = lower(shown);
                size_t at = s.find(L") ");
                at = at == std::wstring::npos ? 0 : at + 2;
                while (at < s.size() && !f.ok) {
                    size_t e = min(s.find(L", ", at), s.size());
                    if (s.compare(at, e - at, want) == 0) read(key);
                    at = e + 2;
                }
            }
            RegCloseKey(list);
        }
        it = cache.emplace(want, f).first;
    }
    z = it->second.z;
    return it->second.ok;
}
// "Tokyo HH:mm" or "utc+9 HH:mm": moves the time to that place and leaves the format in `rest`.
static bool elsewhere(std::wstring& rest, SYSTEMTIME& t) {
    SYSTEMTIME utc = {}, there = {};
    if (rest.empty()) return true;
    if (!TzSpecificLocalTimeToSystemTime(nullptr, &t, &utc)) return false;
    if (lower(rest.substr(0, 3)) == L"utc") {
        wchar_t* end = nullptr;
        double hours = wcstod(rest.c_str() + 3, &end);
        if (hours < -14 || hours > 14) return false;
        t = fromTicks(ticks(utc) + (LONGLONG)(hours * (double)kHour));
        while (*end == L' ') end++;
        rest = std::wstring(end);
        return true;
    }
    for (size_t e = rest.size(); e != std::wstring::npos && e; e = rest.rfind(L' ', e - 1)) {   // the longest name that fits
        TIME_ZONE_INFORMATION z;
        if (!zoneOf(rest.substr(0, e), z) || !SystemTimeToTzSpecificLocalTime(&z, &utc, &there)) continue;
        t = there;
        rest = e < rest.size() ? rest.substr(e + 1) : L"";
        break;
    }
    return true;
}

static bool value(std::wstring name, std::wstring rest, const Scene& s, bool widest, std::wstring& out) {
    auto percent = [&](int n) { return n < 0 ? std::wstring(L"\x2013") : std::to_wstring(widest ? 100 : n) + L"%"; };
    name = lower(name);
    if (name == L"cpu") out = percent(s.load.cpu);
    else if (name == L"memory") out = percent(s.load.memory);
    else if (name == L"battery") out = percent(s.quick.battery);
    else if (name == L"volume") out = percent(s.quick.muted ? 0 : s.quick.volume);
    else if (name == L"week") out = std::to_wstring(weekOf(s.now));
    else if (name == L"date" || name == L"time") {
        SYSTEMTIME t = s.now;
        if (!elsewhere(rest, t)) return false;
        out = name == L"date" ? dateAs(t, rest) : timeAs(t, rest);
    } else if (name == L"days") {               // until or since that day
        int y = 0, m = 0, d = 0;
        if (swscanf(rest.c_str(), L"%d-%d-%d", &y, &m, &d) != 3 || y < 1700 || y > 9000 || m < 1 || m > 12 || d < 1 || d > 31) return false;
        SYSTEMTIME a = {s.now.wYear, s.now.wMonth, 0, s.now.wDay, 0, 0, 0, 0}, b = {(WORD)y, (WORD)m, 0, (WORD)d, 0, 0, 0, 0};
        ULONGLONG from = ticks(a), to = ticks(b);
        if (!to) return false;
        out = std::to_wstring((to > from ? to - from : from - to) / kDay);
    } else if (name == L"free") {               // room on a drive
        wchar_t root[] = L"C:\\";
        if (!rest.empty() && iswalpha(rest[0])) root[0] = rest[0];
        ULARGE_INTEGER n = {};
        if (GetDriveTypeW(root) != DRIVE_FIXED || !GetDiskFreeSpaceExW(root, &n, nullptr, nullptr)) return false;
        out = std::to_wstring(n.QuadPart >> 30) + L" GB";
    } else if (name == L"uptime") {
        ULONGLONG m = GetTickCount64() / 60000;
        out = (m >= 1440 ? std::to_wstring(m / 1440) + L" d " : L"") + std::to_wstring(m / 60 % 24) + L" h" + (m < 1440 ? L" " + std::to_wstring(m % 60) + L" min" : L"");
    } else return false;
    return true;
}
std::wstring ownText(const std::wstring& pattern, const Scene& s, bool widest) {
    std::wstring out;
    for (size_t i = 0; i < pattern.size(); i++) {
        size_t e = pattern[i] == L'{' ? pattern.find(L'}', i) : std::wstring::npos;
        if (e != std::wstring::npos) {
            std::wstring in = pattern.substr(i + 1, e - i - 1), v;
            size_t gap = in.find(L' ');
            if (value(in.substr(0, gap), gap == std::wstring::npos ? L"" : in.substr(gap + 1), s, widest, v)) { out += v; i = e; continue; }
        }
        out += pattern[i] == L'|' && out.find(L'\n') == std::wstring::npos ? L'\n' : pattern[i];
    }
    return out;
}

// A program with or without arguments, a file, a folder, or an address.
void ownOpen(const std::wstring& what, HMONITOR mon) {
    size_t a = what.find_first_not_of(L" \t"), b = what.find_last_not_of(L" \t");
    if (a == std::wstring::npos) return;
    std::wstring t = what.substr(a, b - a + 1);
    wchar_t full[2000] = L"";
    if (t.size() < 1000 && ExpandEnvironmentStringsW(t.c_str(), full, 2000)) t = full;
    App run;
    auto exists = [](const std::wstring& f) { return GetFileAttributesW(f.c_str()) != INVALID_FILE_ATTRIBUTES; };
    if (t[0] == L'"') {
        size_t e = t.find(L'"', 1);
        run.target = t.substr(1, e == std::wstring::npos ? e : e - 1);
        if (e != std::wstring::npos && e + 1 < t.size()) run.args = t.substr(t.find_first_not_of(L' ', e + 1) == std::wstring::npos ? t.size() : t.find_first_not_of(L' ', e + 1));
    } else if (exists(t) || PathIsURLW(t.c_str())) run.target = t;
    else {
        size_t gap = lower(t).find(L".exe ");
        run.target = t.substr(0, gap == std::wstring::npos ? gap : gap + 4);
        if (gap != std::wstring::npos) run.args = t.substr(gap + 5);
        else if (t.find(L"://") == std::wstring::npos && t.compare(0, 4, L"www.") == 0) run.target = L"https://" + t;
    }
    run.name = L"own part";
    DWORD at = GetFileAttributesW(run.target.c_str());
    if (at != INVALID_FILE_ATTRIBUTES && at & FILE_ATTRIBUTE_DIRECTORY) {   // the window belongs to Explorer
        wchar_t w[MAX_PATH] = L"";
        GetWindowsDirectoryW(w, MAX_PATH);
        App explorer;
        explorer.name = run.name;
        explorer.target = std::wstring(w) + L"\\explorer.exe";
        launchApp(run, mon, &explorer);
    } else launchApp(run, mon);
}
