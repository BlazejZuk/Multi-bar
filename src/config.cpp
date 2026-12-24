#include "common.h"

Config g_cfg;
static const wchar_t* kRunKey = L"Software\\Microsoft\\Windows\\CurrentVersion\\Run";

static std::wstring path() { return dataDir() + L"\\settings.txt"; }

static std::vector<std::wstring> split(const std::wstring& s, wchar_t sep) {
    std::vector<std::wstring> out;
    size_t a = 0;
    for (;;) {
        size_t b = s.find(sep, a);
        out.push_back(s.substr(a, b == std::wstring::npos ? b : b - a));
        if (b == std::wstring::npos) return out;
        a = b + 1;
    }
}

// The pins the user already has on the Windows taskbar, as a starting point.
static std::vector<App> importWindowsPins() {
    std::vector<App> out;
    wchar_t buf[MAX_PATH] = L"";
    SHGetFolderPathW(nullptr, CSIDL_APPDATA, nullptr, 0, buf);
    std::wstring dir = std::wstring(buf) +
        L"\\Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar\\";
    WIN32_FIND_DATAW fd;
    HANDLE f = FindFirstFileW((dir + L"*.lnk").c_str(), &fd);
    if (f != INVALID_HANDLE_VALUE) {
        do {
            App a = resolveShortcut(dir + fd.cFileName);
            if (!a.target.empty() || !a.aumid.empty()) out.push_back(a);
        } while (FindNextFileW(f, &fd));
        FindClose(f);
    }
    if (out.empty()) {
        wchar_t win[MAX_PATH] = L"";
        GetWindowsDirectoryW(win, MAX_PATH);
        App a;
        a.name = L"File Explorer";
        a.target = std::wstring(win) + L"\\explorer.exe";
        out.push_back(a);
    }
    return out;
}

std::vector<App>& Config::pinsFor(const std::wstring& monitor) {
    for (auto& p : pins)
        if (p.monitor == monitor) return p.apps;
    // The returned reference stays valid only until the next new monitor.
    pins.push_back({monitor, importWindowsPins()});
    save();
    return pins.back().apps;
}

// Version 0.1 was called DualBar. Carry over its pins and settings once, close it if
// it is still running, and take over its place in the Windows startup list.
void Config::importFromDualBar() {
    if (HWND old = FindWindowW(L"DualBar.Main", nullptr)) {
        PostMessageW(old, WM_CLOSE, 0, 0);
        for (int i = 0; i < 30 && IsWindow(old); i++) Sleep(100);
    }
    std::wstring from = dirName(dataDir()) + L"\\DualBar\\settings.txt";
    CopyFileW(from.c_str(), path().c_str(), TRUE);   // TRUE: never overwrite newer settings
    if (RegGetValueW(HKEY_CURRENT_USER, kRunKey, L"DualBar", RRF_RT_REG_SZ, nullptr, nullptr, nullptr) == ERROR_SUCCESS) {
        setStartsWithWindows(true);
        RegDeleteKeyValueW(HKEY_CURRENT_USER, kRunKey, L"DualBar");
    }
}

// Up to 0.7 these were kept here. Now design.txt has them, and they are only read once.
static std::vector<std::pair<const wchar_t*, bool*>> options(Config& c) {
    return {{L"labels", &c.labels}, {L"group", &c.group}, {L"centre", &c.centre}, {L"autohide", &c.autoHide},
            {L"search", &c.search}, {L"taskview", &c.taskView}, {L"widgets", &c.widgets}, {L"bell", &c.bell}};
}

void Config::load() {
    HANDLE f = CreateFileW(path().c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING, 0, nullptr);
    if (f == INVALID_HANDLE_VALUE) { firstRun = true; return; }
    std::string raw(GetFileSize(f, nullptr), 0);
    DWORD got = 0;
    if (!raw.empty()) ReadFile(f, &raw[0], (DWORD)raw.size(), &got, nullptr);
    CloseHandle(f);
    std::wstring txt(got + 1, 0);
    txt.resize(MultiByteToWideChar(CP_UTF8, 0, raw.data(), got, &txt[0], got + 1));
    Pins* cur = nullptr;
    for (auto line : split(txt, L'\n')) {
        if (!line.empty() && line.back() == L'\r') line.pop_back();
        bool option = false;
        for (auto& o : options(*this)) {
            std::wstring key = std::wstring(o.first) + L"=";
            if (line.compare(0, key.size(), key) == 0) { *o.second = line[key.size()] == L'1'; option = true; }
        }
        if (option) continue;
        if (line.compare(0, 5, L"seen=") == 0) seen = wcstoull(line.c_str() + 5, nullptr, 10);
        else if (line.compare(0, 8, L"monitor=") == 0) {
            pins.push_back({line.substr(8), {}});
            cur = &pins.back();
        } else if (line.compare(0, 4, L"pin=") == 0 && cur) {
            auto p = split(line.substr(4), L'\t');
            p.resize(5);
            cur->apps.push_back({p[0], p[1], p[2], p[3], p[4]});
        }
    }
}

void Config::save() {
    std::wstring t;
    t += L"seen=" + std::to_wstring(seen) + L"\r\n";
    for (auto& m : pins) {
        t += L"monitor=" + m.monitor + L"\r\n";
        for (auto& a : m.apps)
            t += L"pin=" + a.name + L"\t" + a.target + L"\t" + a.args + L"\t" + a.aumid + L"\t" + a.dir + L"\r\n";
    }
    std::string u8(t.size() * 3 + 1, 0);
    int n = WideCharToMultiByte(CP_UTF8, 0, t.data(), (int)t.size(), &u8[0], (int)u8.size(), nullptr, nullptr);
    // Write to the side and swap in, so a crash cannot leave half a file.
    std::wstring tmp = path() + L".new";
    HANDLE f = CreateFileW(tmp.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, 0, nullptr);
    if (f == INVALID_HANDLE_VALUE) return;
    DWORD w = 0;
    BOOL ok = WriteFile(f, u8.data(), n, &w, nullptr);
    CloseHandle(f);
    if (ok && (int)w == n) MoveFileExW(tmp.c_str(), path().c_str(), MOVEFILE_REPLACE_EXISTING);
}

bool startsWithWindows() {
    return RegGetValueW(HKEY_CURRENT_USER, kRunKey, APP_NAME, RRF_RT_REG_SZ, nullptr, nullptr, nullptr) == ERROR_SUCCESS;
}
void setStartsWithWindows(bool on) {
    if (!on) { RegDeleteKeyValueW(HKEY_CURRENT_USER, kRunKey, APP_NAME); return; }
    wchar_t exe[MAX_PATH];
    GetModuleFileNameW(nullptr, exe, MAX_PATH);
    std::wstring v = L"\"" + std::wstring(exe) + L"\"";
    RegSetKeyValueW(HKEY_CURRENT_USER, kRunKey, APP_NAME, REG_SZ, v.c_str(), (DWORD)((v.size() + 1) * 2));
}
