#include "common.h"
#include <cstdarg>
#include <cstdio>

std::wstring dataDir() {
    static std::wstring d;
    if (d.empty()) {
        wchar_t buf[MAX_PATH] = L"";
        SHGetFolderPathW(nullptr, CSIDL_APPDATA, nullptr, 0, buf);
        d = std::wstring(buf) + L"\\" APP_NAME;
        // Tests run with a folder of their own, so they never touch the real settings.
        if (DWORD n = GetEnvironmentVariableW(L"MULTIBAR_HOME", buf, MAX_PATH); n && n < MAX_PATH) d = buf;
        CreateDirectoryW(d.c_str(), nullptr);
    }
    return d;
}

// ---- files -----------------------------------------------------------------------
std::wstring readText(const std::wstring& file) {
    HANDLE f = CreateFileW(file.c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE, nullptr, OPEN_EXISTING, 0, nullptr);
    if (f == INVALID_HANDLE_VALUE) return L"";
    DWORD size = GetFileSize(f, nullptr), got = 0;
    std::string raw(size < 1024 * 1024 ? size : 0, 0);
    if (!raw.empty()) ReadFile(f, &raw[0], size, &got, nullptr);
    CloseHandle(f);
    std::wstring t(got + 1, 0);
    t.resize(MultiByteToWideChar(CP_UTF8, 0, raw.data(), got, &t[0], got + 1));
    return t;
}
bool writeText(const std::wstring& file, const std::wstring& t) {   // to the side first, so a crash cannot leave half a file
    std::string u8(t.size() * 3 + 1, 0);
    int n = WideCharToMultiByte(CP_UTF8, 0, t.data(), (int)t.size(), &u8[0], (int)u8.size(), nullptr, nullptr);
    std::wstring tmp = file + L".new";
    HANDLE f = CreateFileW(tmp.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, 0, nullptr);
    if (f == INVALID_HANDLE_VALUE) return false;
    DWORD w = 0;
    BOOL ok = WriteFile(f, u8.data(), n, &w, nullptr);
    CloseHandle(f);
    return ok && (int)w == n && MoveFileExW(tmp.c_str(), file.c_str(), MOVEFILE_REPLACE_EXISTING);
}

// The log holds program names and positions only, never window titles.
void logf(const wchar_t* fmt, ...) {
    static HANDLE f = INVALID_HANDLE_VALUE;
    if (f == INVALID_HANDLE_VALUE) {
        std::wstring p = dataDir() + L"\\log.txt";
        WIN32_FILE_ATTRIBUTE_DATA a;
        if (GetFileAttributesExW(p.c_str(), GetFileExInfoStandard, &a) && a.nFileSizeLow > 512 * 1024)
            DeleteFileW(p.c_str());
        f = CreateFileW(p.c_str(), FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE, nullptr,
                        OPEN_ALWAYS, 0, nullptr);
        if (f == INVALID_HANDLE_VALUE) return;
    }
    wchar_t msg[1024];
    va_list ap;
    va_start(ap, fmt);
    _vsnwprintf(msg, 1023, fmt, ap);
    va_end(ap);
    msg[1023] = 0;
    SYSTEMTIME t;
    GetLocalTime(&t);
    wchar_t line[1100];
    _snwprintf(line, 1099, L"%02d-%02d %02d:%02d:%02d.%03d %ls\r\n", t.wMonth, t.wDay, t.wHour,
               t.wMinute, t.wSecond, t.wMilliseconds, msg);
    line[1099] = 0;
    char u8[4400];
    int n = WideCharToMultiByte(CP_UTF8, 0, line, -1, u8, sizeof u8, nullptr, nullptr);
    DWORD w;
    if (n > 1) WriteFile(f, u8, n - 1, &w, nullptr);
}

std::wstring lower(std::wstring s) {
    if (!s.empty()) CharLowerBuffW(&s[0], (DWORD)s.size());
    return s;
}
std::wstring baseName(const std::wstring& p) {
    size_t i = p.find_last_of(L"\\/");
    return i == std::wstring::npos ? p : p.substr(i + 1);
}
std::wstring dirName(const std::wstring& p) {
    size_t i = p.find_last_of(L"\\/");
    return i == std::wstring::npos ? L"" : p.substr(0, i);
}
std::wstring className(HWND h) {
    wchar_t c[256] = L"";
    GetClassNameW(h, c, 256);
    return c;
}
bool sameRect(const RECT& a, const RECT& b) { return EqualRect(&a, &b); }
