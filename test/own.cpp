// Checks the live values in the texts of own parts. Prints what is wrong and a count.
#include "../src/own.cpp"
#include <cstdio>
bool hasPart(const Design&, Kind) { return true; }
std::wstring lower(std::wstring s) { for (auto& c : s) c = (wchar_t)towlower(c); return s; }
const wchar_t* dateLocale() { return LOCALE_NAME_USER_DEFAULT; }
static App g_run;
static std::wstring g_owner;
void launchApp(const App& a, HMONITOR, const App* owner, const std::vector<std::wstring>*) { g_run = a; g_owner = owner ? owner->target : L""; }
static int bad, good;
static void is(const std::wstring& got, const std::wstring& want) { if (got == want) { good++; return; } bad++; printf("got '%ls', expected '%ls'\n", got.c_str(), want.c_str()); }
int wmain() {
    Scene s;
    s.now = {2026, 12, 4, 24, 15, 7, 9, 0};
    s.load.cpu = 7; s.load.memory = 58; s.quick.volume = 45;
    auto t = [&](const wchar_t* p) { return ownText(p, s); };
    is(t(L"Week {week}"), L"Week 52");
    s.now = {2027, 1, 5, 1, 0, 0, 0, 0}; is(t(L"{week}"), L"53");
    s.now = {2024, 12, 1, 30, 0, 0, 0, 0}; is(t(L"{week}"), L"1");
    s.now = {2026, 12, 4, 24, 15, 7, 9, 0};
    is(t(L"{time HH:mm:ss}|{date yyyy}"), L"15:07:09\n2026");
    is(t(L"a|b|c"), L"a\nb|c");
    is(t(L"{days 2027-01-01} {days 2026-12-20} {days 2026-12-24}"), L"8 4 0");
    is(t(L"{days soon} {nothing} {"), L"{days soon} {nothing} {");
    is(t(L"{cpu} {memory} {volume} {battery}"), L"7% 58% 45% \x2013");
    is(ownText(L"{cpu}", s, true), L"100%");
    SYSTEMTIME u; TzSpecificLocalTimeToSystemTime(nullptr, &s.now, &u);
    wchar_t w[20]; _snwprintf(w, 20, L"%02d:%02d", (u.wHour + 9) % 24, u.wMinute);
    is(t(L"{time utc+9 HH:mm}"), w);
    is(t(L"{time utc+99}"), L"{time utc+99}");
    s.now = {2026, 7, 3, 15, 12, 0, 0, 0}; TzSpecificLocalTimeToSystemTime(nullptr, &s.now, &u);   // summer there, winter below
    _snwprintf(w, 20, L"%02d:%02d", (u.wHour + 20) % 24, u.wMinute); is(t(L"{time New York HH:mm}"), w);
    s.now = {2026, 1, 4, 15, 12, 0, 0, 0}; TzSpecificLocalTimeToSystemTime(nullptr, &s.now, &u);
    _snwprintf(w, 20, L"%02d:%02d", (u.wHour + 19) % 24, u.wMinute); is(t(L"{time new york HH:mm}"), w);
    _snwprintf(w, 20, L"%02d:%02d", (u.wHour + 9) % 24, u.wMinute); is(t(L"{time Tokyo HH:mm}"), w);
    is(t(L"{time Atlantis}").substr(0, 1) == L"{" ? L"kept" : L"", L"");
    is(t(L"{date yyyy}"), L"2026");
    auto run = [](const wchar_t* p) { g_run = App(); ownOpen(p, nullptr); return g_run.target + L"|" + g_run.args; };
    is(run(L"  notepad.exe a b "), L"notepad.exe|a b");
    is(run(L"\"C:\\A b\\c.exe\"  -x y"), L"C:\\A b\\c.exe|-x y");
    is(run(L"\"C:\\A b\\c.exe\""), L"C:\\A b\\c.exe|");
    is(run(L"https://example.com/a b"), L"https://example.com/a b|");
    is(run(L"www.example.com"), L"https://www.example.com|");
    is(run(L"%windir%"), L"C:\\windows|"); is(g_owner.empty() ? L"none" : L"explorer", L"explorer");
    is(run(L"   "), L"|");
    printf("own parts: %d right, %d wrong\n", good, bad);
    return bad;
}
