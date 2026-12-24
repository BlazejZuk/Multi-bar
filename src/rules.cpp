// On which monitor windows open, and how large: one set of rules for all apps, and rules for single apps.
#include "design.h"

Rules g_rules;

const std::vector<RuleField>& ruleFields() {
    static const std::vector<RuleField> v = {
        {L"bar", &Rules::bar, L"Opened from a bar", L"A click on a pinned app, or Open new window.", L"On the monitor of that bar|Where the app likes"},
        {L"start", &Rules::start, L"Opened from Start or search", L"Also from the Windows key.", L"On the monitor where Start was open|On the monitor with the mouse|On the main monitor|Where the app likes"},
        {L"desktop", &Rules::desktop, L"Opened from the desktop", L"Icons, and files that open in a new window.", L"On the monitor of the icon|On the main monitor|Where the app likes"},
        {L"other", &Rules::other, L"Everything else", L"Links, windows that other programs open, and apps that start with Windows.",
         L"Where the app likes|On the monitor with the mouse|On the monitor of the window in use|On the main monitor|With the other windows of that app|Where the app was last"},
        {L"size", &Rules::size, L"A window that is brought to its monitor", L"", L"Keeps its size and place|Goes to the middle|Fills the monitor"},
        {L"insist", &Rules::insist, L"Apps that jump back", L"Some apps move back to where they were while they start. Multi-bar can bring them here again.", L"For a moment|For 10 seconds|Leave them"},
    };
    return v;
}
static int countOf(const wchar_t* choices) {
    int n = 1;
    for (; *choices; choices++) n += *choices == L'|';
    return n;
}
void rulesLoad() {
    Rules r;
    std::wstring t = readText(dataDir() + L"\\rules.txt");
    for (size_t a = 0; a < t.size();) {
        size_t b = min(t.find(L'\n', a), t.size()), e = t.find(L'=', a);
        if (e < b)
            for (auto& f : ruleFields())
                if (t.compare(a, e - a, f.key) == 0) r.*f.num = max(0, min(_wtoi(t.c_str() + e + 1), countOf(f.choices) - 1));
        a = b + 1;
    }
    g_rules = r;
}
bool rulesSave() {
    std::wstring t;
    for (auto& f : ruleFields()) if (g_rules.*f.num) t += std::wstring(f.key) + L"=" + std::to_wstring(g_rules.*f.num) + L"\r\n";
    return writeText(dataDir() + L"\\rules.txt", t);
}

const wchar_t* appPlaces() { return L"As the app likes|In the middle|Fills the monitor|Left half|Right half|Upper half|Lower half"; }
// In the file: the monitor, and after it |place=2 and |strict=1 when they are set
AppRule ruleOf(const App& a) {
    AppRule r;
    std::wstring v = homeOf(a);
    size_t bar = v.find(L'|');
    r.monitor = v.substr(0, bar);
    for (; bar != std::wstring::npos; bar = v.find(L'|', bar + 1)) {
        if (v.compare(bar + 1, 6, L"place=") == 0) r.place = max(0, min(_wtoi(v.c_str() + bar + 7), countOf(appPlaces()) - 1));
        if (v.compare(bar + 1, 8, L"strict=1") == 0) r.strict = true;
    }
    return r;
}
void setRule(const App& a, const AppRule& r) {
    std::wstring v = r.monitor;
    if (r.place) v += L"|place=" + std::to_wstring(r.place);
    if (r.strict && !r.monitor.empty()) v += L"|strict=1";
    setHome(a, v);
}

HMONITOR monitorNamed(const std::wstring& id) {
    struct Q { const std::wstring& id; HMONITOR found; } q = {id, nullptr};
    if (!id.empty())
        EnumDisplayMonitors(nullptr, nullptr, [](HMONITOR m, HDC, LPRECT, LPARAM p) -> BOOL {
            MONITORINFOEXW mi;
            mi.cbSize = sizeof mi;
            Q& q = *(Q*)p;
            if (GetMonitorInfoW(m, &mi) && stableId(mi.szDevice) == q.id) q.found = m;
            return !q.found;
        }, (LPARAM)&q);
    return q.found;
}

void rulesTick() {
    if (g_rules.other != 5 && !anyHome(L"last")) return;
    std::vector<const Win*> v;
    for (auto& w : g_windows) if (w.mon && !w.app.target.empty()) v.push_back(&w);
    std::sort(v.begin(), v.end(), [](const Win* a, const Win* b) { return a->used > b->used; });
    for (size_t i = 0; i < v.size(); i++) {   // of every app, the window that was used last
        if (std::any_of(v.begin(), v.begin() + i, [&](const Win* o) { return sameApp(o->app, v[i]->app); })) continue;
        MONITORINFOEXW mi;
        mi.cbSize = sizeof mi;
        if (GetMonitorInfoW(v[i]->mon, &mi)) setLastMonitor(v[i]->app, stableId(mi.szDevice));
    }
}
