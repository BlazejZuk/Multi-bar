// The sections of the window beside the designer: Home, Monitors, Apps, Behaviour and General.
#include "ui.h"
#include "custom.h"
#include "pictures.h"
#include <set>

// Loading icons can take longer than all the rest, so the page appears first and they come in after it, a few per picture.
static BitmapPtr iconOf(const App& a, const RECT& r) {
    static std::set<std::wstring> had;
    static double last = -100, spent = 0;
    std::wstring key = a.target + L"|" + a.aumid;
    if (had.count(key)) return appIcon(a, 96);
    if (g_now != last) { spent = g_now - last > 0.5 ? 1 : 0; last = g_now; }
    if (spent > 0.008) { stir(r); return nullptr; }
    double from = seconds();
    BitmapPtr i = appIcon(a, 96);
    spent += seconds() - from;
    had.insert(key);
    return i;
}
static void run(const std::wstring& what) { g_later = [what] { ShellExecuteW(nullptr, nullptr, what.c_str(), nullptr, nullptr, SW_SHOWNORMAL); }; }
static void startBars() {
    wchar_t exe[MAX_PATH];
    GetModuleFileNameW(nullptr, exe, MAX_PATH);
    run(exe);
}
static bool barsRun() {   // asked twice a second at most, since looking for a window is not free
    static double asked = -10;
    static bool on;
    if (g_now - asked > 0.5) { asked = g_now; on = barsWindow() != nullptr; }
    return on;
}

// The monitors as they stand on the desk, each with its bar. Returns the height; a click picks one.
static int deskPicture(const RECT& r, int y, int high) {
    if (g_monitors.empty()) return 0;
    RECT all = g_monitors[0].rc;
    for (auto& m : g_monitors) { RECT sum; UnionRect(&sum, &all, &m.rc); all = sum; }
    double k = min((double)(r.right - r.left - px(40)) / (all.right - all.left), (double)(high - px(48)) / (all.bottom - all.top));
    int w = (int)((all.right - all.left) * k), left = (r.left + r.right - w) / 2;
    box(rect(r.left, y, r.right - r.left, high), 10, g_look.card);
    bool stacked = false;   // then the names go into the pictures
    for (auto& m : g_monitors) for (auto& o : g_monitors) stacked |= o.rc.top >= m.rc.bottom;
    for (auto& m : g_monitors) {
        RECT q = {left + (LONG)((m.rc.left - all.left) * k) + px(3), y + px(14) + (LONG)((m.rc.top - all.top) * k) + px(3),
                  left + (LONG)((m.rc.right - all.left) * k) - px(3), y + px(14) + (LONG)((m.rc.bottom - all.top) * k) - px(3)};
        const Design& d = g_saved.of(m.id);   // what the bars have, not what somebody tries out in the designer
        bool on = g_section == Section::Monitors && g_target == m.id;
        if (d.none) { box(q, 0, g_look.field); say(L"No bar", q, g_look.dim, 1, 12); }
        else drawCard(d, q);
        outline(q, 0, on ? g_look.accent : inside(q) ? g_look.dim : g_look.line, on ? 3 : 1);
        std::wstring name = g_edit.own.count(m.id) ? tr(L"%1, own design", m.label) : m.label;
        if (stacked) {
            int nw = min(widthOf(name, 12, on) + px(16), (int)(q.right - q.left) - px(8)), mid = (q.left + q.right) / 2, at = (q.top + q.bottom) / 2;
            box({mid - nw / 2, at - px(11), mid + nw / 2, at + px(11)}, 11, Gdiplus::Color(190, 20, 22, 28));
            say(name, {mid - nw / 2 + px(6), at - px(11), mid + nw / 2 - px(6), at + px(11)}, Gdiplus::Color(255, 255, 255), 1, 12, on);
        } else say(name, {q.left, q.bottom + px(4), q.right, q.bottom + px(26)}, on ? g_look.text : g_look.dim, 1, 12, on);
        if (clicked(q)) { if (g_section != Section::Monitors) openSection(Section::Monitors); pickMonitor(m.id); }
    }
    return high + px(8);
}

static int looksRows(const RECT& r, int y, int from, int rows) {   // designs to click on, for the monitor that is chosen
    auto& ready = readyDesigns();
    int gap = px(8), wide = r.right - r.left, cols = wide > px(840) ? 4 : 3, w = (wide - gap * (cols - 1)) / cols;
    const Design& has = g_saved.of(g_target);   // of(L"") is the shared one
    for (int i = 0; i < cols * rows; i++) {
        auto& k = ready[(from + i) % ready.size()];
        RECT q = rect(r.left + i % cols * (w + gap), y + i / cols * (px(96) + gap), w, px(96));
        if (q.bottom < g_clip.top || q.top > g_clip.bottom) continue;
        bool on = same(dressed(k.d, has), has);
        box(q, 8, inside(q) ? g_look.cardHot : g_look.card);
        drawCard(k.d, rect(q.left + px(4), q.top + px(4), w - px(8), px(62)));
        outline(q, 8, on ? g_look.accent : inside(q) ? g_look.dim : g_look.line, on ? 2 : 1);
        say(k.name, {q.left + px(12), q.top + px(68), q.right - px(8), q.bottom - px(3)}, g_look.text, 0, 12, true);
        if (!clicked(q)) continue;
        useNow(dressed(k.d, g_d));
        std::wstring told = tr(L"Your bars use \x201C%1\x201D. Ctrl + Z takes it back.", tr(k.name));
        for (auto& m : g_monitors) if (m.id == g_target) told = tr(L"%1: \x201C%2\x201D. Ctrl + Z takes it back.", m.label, tr(k.name));
        note(told);
    }
    return rows * (px(96) + gap);
}
static const std::vector<NamedDesign>& ownDesigns() {   // looked for now and then: the page is drawn far more often than they change
    static std::vector<NamedDesign> own;
    static double asked = -100;
    if (g_now - asked > 5) { asked = g_now; own = savedDesigns(); }
    return own;
}

int homePage(const RECT& r, int y) {
    int top = y, gap = px(8), wide = r.right - r.left;
    bool on = barsRun();
    say(APP_TITLE, rect(r.left + px(2), y, px(300), px(34)), g_look.text, 0, 22, true);
    std::wstring state = !on ? L"The bars are not running." : g_monitors.size() == 1 ? L"Your bar is running." : tr(L"Running on %1 monitors.", std::to_wstring(g_monitors.size()));
    say(state, rect(r.left + px(2), y + px(32), wide, px(22)), g_look.dim);
    if (!on && button(L"Start the bars", rect(r.right - px(140), y + px(8), px(140), px(34)), true)) startBars();
    y += px(64);
    y += deskPicture(r, y, px(230));

    // Until somebody has made the bar their own, or closes it
    static const std::wstring seen = dataDir() + L"\\welcome.txt";
    static bool welcome = readText(seen).empty() && same(g_edit.all, Design());
    if (welcome) {
        RECT q = rect(r.left, y, wide, px(132));
        box(q, 10, g_look.card);
        outline(q, 10, g_look.accent);
        say(L"First steps", {q.left + px(16), q.top + px(8), q.right, q.top + px(34)}, g_look.text, 0, 14, true);
        RECT x = {q.right - px(36), q.top + px(8), q.right - px(10), q.top + px(34)};
        if (inside(x)) box(x, 5, g_look.cardHot);
        say(L"\x00D7", x, g_look.dim, 1, 15);
        struct { const wchar_t *what, *about, *go; } steps[] = {{L"1  Choose a design", L"Many to start from, and most of them move", L"Designs"}, {L"2  Add a picture of yours", L"Or draw on the bar, or use an animation", L"Own pictures"},
                                                                {L"3  Say where apps open", L"For all apps, or one by one", nullptr}};
        int sw = (wide - px(32) - 2 * gap) / 3;
        for (int i = 0; i < 3; i++) {
            RECT s = rect(q.left + px(16) + i * (sw + gap), q.top + px(42), sw, px(74));
            box(s, 8, inside(s) ? g_look.cardHot : g_look.field);
            say(steps[i].what, {s.left + px(12), s.top + px(12), s.right - px(8), s.top + px(38)}, g_look.text, 0, 13, true);
            say(steps[i].about, {s.left + px(12), s.top + px(38), s.right - px(8), s.top + px(60)}, g_look.dim, 0, 11);
            if (clicked(s)) { if (steps[i].go) openDesignerPage(steps[i].go); else openSection(Section::Apps); }
        }
        if (clicked(x)) { welcome = false; writeText(seen, L"seen"); g_again = true; }
        y += px(132) + gap;
    }

    struct { const wchar_t *name, *about; Section s; } ways[] = {
        {L"Change the look", L"Designs, colours, pictures, movement", Section::Designer}, {L"Where apps open", L"Rules for all apps and for single ones", Section::Apps},
        {L"Clicks and previews", L"What the mouse does on the bar", Section::Behaviour}, {L"Each monitor", L"A design of its own, place, size, hiding", Section::Monitors}};
    int cols = wide > px(840) ? 4 : 2, w = (wide - gap * (cols - 1)) / cols, h = px(62), n = 0;
    for (auto& k : ways) {
        RECT q = rect(r.left + n % cols * (w + gap), y + n / cols * (h + gap), w, h);
        box(q, 8, inside(q) ? g_look.cardHot : g_look.card);
        outline(q, 8, inside(q) ? g_look.accent : g_look.line);
        say(k.name, {q.left + px(14), q.top + px(9), q.right - px(8), q.top + px(32)}, g_look.text, 0, 14, true);
        say(k.about, {q.left + px(14), q.top + px(32), q.right - px(8), q.top + px(53)}, g_look.dim, 0, 11);
        if (clicked(q)) openSection(k.s);
        n++;
    }
    y += (n + cols - 1) / cols * (h + gap);

    // A few looks to try, others every day
    y += heading(r, y, L"Try another look");
    if (button(L"All designs", rect(r.right - px(120), y - px(34), px(120), px(30)))) openDesignerPage(L"Designs");
    SYSTEMTIME now;
    GetLocalTime(&now);
    y += looksRows(r, y, now.wDay * 4, 1);

    y += heading(r, y, L"Changed most often", g_target.empty() ? L"" : L"These count for one monitor now. Choose \x201C" L"All monitors\x201D on another page to change every bar.");
    int half = wide > px(760) ? (wide - gap) / 2 : wide, rowH = px(46);
    RECT a = rect(r.left, y, half, rowH), b = half == wide ? rect(r.left, y + rowH + gap, half, rowH) : rect(r.left + half + gap, y, half, rowH);
    RECT c = card(a, L"Start and apps in the middle");
    c.left = a.left;
    if (toggle(c, appsCentred(g_d))) centreApps(g_d);
    c = card(b, L"Start with Windows");
    c.left = b.left;
    static int starts = -1;
    if (starts < 0) starts = startsWithWindows();
    if (toggle(c, starts)) { setStartsWithWindows(!starts); starts = -1; g_again = true; }
    y = b.bottom + gap;
    y += fieldList(r, y, fieldsOf({&Design::labels, &Design::group, &Design::autoHide, &Design::allMonitors, &Design::preview, &Design::motion}));
    return y - top;
}

int monitorsPage(const RECT& r, int y) {
    int top = y;
    y += deskPicture(r, y, px(250));
    std::wstring who = L"All monitors";
    for (auto& m : g_monitors) if (m.id == g_target) who = m.label;
    bool own = !g_target.empty() && g_edit.own.count(g_target);
    y += heading(r, y, who, g_target.empty() ? L"Click a monitor above to give it a design and settings of its own."
                            : own ? L"It has a design of its own. \x201CUse the shared one again\x201D at the top takes that back." : L"It follows \x201C" L"All monitors\x201D until you change something here.");
    const wchar_t* every = L"Use it on every monitor";
    if (own && button(every, rect(r.right - widthOf(every) - px(26), y - px(50), widthOf(every) + px(26), px(32)))) {
        Designs n = g_edit;
        n.all = g_d;
        keepWhole(n.all, g_edit.all);
        n.all.hidden = g_d.hidden;
        n.all.none = 0;
        n.own.clear();
        g_target.clear();
        replaceDesigns(n);
        note(L"Every bar uses these settings now. Ctrl + Z takes it back.");
        return y - top;
    }
    // Its design, by picture or by name
    static int from = 0;
    y += heading(r, y, g_target.empty() ? L"Design of all bars without one of their own" : L"Design of this monitor");
    const wchar_t *more = L"Show others", *all = L"Open the designer";
    int aw = widthOf(all) + px(26), mw = widthOf(more) + px(26);
    if (button(all, rect(r.right - aw, y - px(34), aw, px(30)))) openDesignerPage(L"Designs");
    if (button(more, rect(r.right - aw - px(8) - mw, y - px(34), mw, px(30)))) { from += r.right - r.left > px(840) ? 4 : 3; g_again = true; }
    y += looksRows(r, y, from, 1);
    std::vector<std::wstring> names = {g_target.empty() ? L"Choose by name" : own ? L"The same as all monitors" : L"The same as all monitors (now)"};
    std::vector<Design> looks = {Design()};
    int at = 0;
    for (auto v : {&readyDesigns(), &ownDesigns()})
        for (auto& k : *v) {
            looks.push_back(v == &ownDesigns() ? k.d : dressed(k.d, g_d));   // one's own designs are complete
            names.push_back(k.name);
            if (!at && (own || g_target.empty()) && same(looks.back(), g_saved.of(g_target))) at = (int)names.size() - 1;
        }
    if (own && !at) { at = (int)names.size(); names.push_back(L"One you made for it"); }
    chooser(card(rect(r.left, y, r.right - r.left, px(46)), L"By name"), names, at, [looks](int i) {
        if (i && i < (int)looks.size()) useNow(looks[i]);
        else if (!i && !g_target.empty()) { g_edit.own.erase(g_target); g_d = g_edit.all; }
    });
    y += px(54);

    y += heading(r, y, L"Size and place");
    y += fieldList(r, y, fieldsOf(L"Size and place"));
    y += heading(r, y, L"Its windows");
    y += fieldList(r, y, fieldsOf({&Design::allMonitors, &Design::comeback, &Design::bring}));
    return y - top;
}

// ---- apps ------------------------------------------------------------------------------------------
static std::vector<App> g_known;             // pinned, open, with a choice of their own, or added here
static void addKnown(const App& a) {
    std::wstring exe = lower(baseName(a.target));
    if (exe == L"multibar.exe" || (a.name.empty() && exe.empty())) return;
    for (auto& k : g_known) if (sameApp(k, a) || sameApp(a, k)) return;
    g_known.push_back(a);
    if (lower(a.name) + L".exe" == exe) g_known.back().name = appName(a);
    if (a.name.empty()) g_known.back().name = exe.substr(0, exe.rfind(L'.'));
}
static void findApps(const RECT& r) {
    static double asked = -100;
    if (asked < 0 && asked > -200) { asked = -200; stir(r); return; }   // the first picture of the page does not wait for this
    if (g_now - asked < 4) return;
    asked = g_now;
    if (g_known.empty()) {
        for (auto& m : g_cfg.pins) for (auto& p : m.apps) addKnown(p);
        for (auto& p : appsWithChoices()) addKnown(p);
    }
    refreshWindows();
    for (auto& w : g_windows) addKnown(w.app);
}
static void addButton(const RECT& r) {
    if (!button(L"Add an app\x2026", r)) return;
    g_later = [] {
        std::wstring p;
        if (!pickFile(g_wnd, false, L"Programs and shortcuts\0*.exe;*.lnk\0All files\0*.*\0", L"", p)) return;
        App a;
        if (lower(p).size() > 4 && lower(p).substr(p.size() - 4) == L".lnk") a = resolveShortcut(p);
        else { a.target = p; a.dir = dirName(p); a.name = baseName(p).substr(0, baseName(p).rfind(L'.')); }
        size_t before = g_known.size();
        addKnown(a);
        note(before == g_known.size() ? L"That app is in the list already." : L"Added at the end of the list.");
    };
}
int iconsPage(const RECT& r, int y) {
    int top = y, gap = px(8);
    findApps(r);
    y += fieldsPage(r, y) + px(6);
    y += heading(r, y, L"Icons of your apps", L"Any picture or program icon instead of the app's own.");
    addButton(rect(r.right - px(130), y - px(48), px(130), px(32)));
    int cols = max(1, (int)(r.right - r.left + gap) / px(250)), w = (r.right - r.left - gap * (cols - 1)) / cols, h = px(46), n = 0;
    for (auto& a : g_known) {
        RECT q = rect(r.left + n % cols * (w + gap), y + n / cols * (h + gap), w, h);
        n++;
        if (q.bottom < g_clip.top || q.top > g_clip.bottom) continue;
        bool own = hasOwnIcon(a);
        RECT back = {q.right - px(38), q.top + px(9), q.right - px(10), q.bottom - px(9)};
        box(q, 8, inside(q) ? g_look.cardHot : g_look.card);
        if (own) box(rect(q.left + px(5), q.top + h / 2 - px(3), px(6), px(6)), 3, g_look.accent);
        if (BitmapPtr i = drawn(q) ? iconOf(a, q) : nullptr) g_g->DrawImage(i.get(), (INT)q.left + px(15), (INT)q.top + px(9), px(28), px(28));
        sayAsIs(a.name, {q.left + px(53), q.top, own ? back.left - px(4) : q.right - px(10), q.bottom}, g_look.text);
        if (own && button(L"\x00D7", back)) { setOwnIcon(a, L""); iconsChanged(); }
        else if (clicked(q) && !(own && inside(back)))
            g_later = [a] {
                std::wstring p;
                if (!pickFile(g_wnd, false, kIcons, L"", p)) return;
                if (setOwnIcon(a, p)) iconsChanged();
                else note(L"There is no picture in that file that Multi-bar can use.");
            };
    }
    return y + (n + cols - 1) / cols * (h + gap) - top;
}
static void ruleRow(const RuleField& f, const RECT& q) {
    RECT c = card(q, f.label, f.about);
    auto num = f.num;
    chooser(c, split(f.choices), g_rules.*num, [num](int i) {
        g_rules.*num = i;
        if (rulesSave()) tellBars(); else note(L"The rules could not be saved.");
    });
}
int rulesFound(const RECT& r, int y) {
    int top = y;
    for (auto& f : ruleFields())
        if (finds(std::wstring(f.label) + L" " + f.about + L" " + f.choices + L" " + tr(f.label) + L" " + tr(f.about) + L" " + tr(f.choices) + L" monitor apps open rule")) { ruleRow(f, rect(r.left, y, r.right - r.left, px(54))); y += px(62); }
    return y - top;
}
// The list of programs without a button is a text in the design, "one.exe; two.exe"
static bool isHidden(const std::wstring& exe) { return (L"; " + lower(g_d.hidden) + L";").find(L"; " + exe + L";") != std::wstring::npos; }
static void hide(const std::wstring& exe, bool on) {
    std::wstring all = L"; " + g_d.hidden + L";";
    size_t at = lower(all).find(L"; " + exe + L";");
    if (on && at == std::wstring::npos) g_d.hidden += (g_d.hidden.empty() ? L"" : L"; ") + exe;
    if (!on && at != std::wstring::npos) {
        all.erase(at, exe.size() + 2);
        g_d.hidden = all.size() > 3 ? all.substr(2, all.size() - 3) : L"";
    }
}
// A look for a bar while a certain app is in use on its monitor
static int appLookRows(const RECT& r, int y) {
    int top = y;
    y += heading(r, y, L"A design for single apps", L"The bar of a monitor looks like this while that app is in use there. Its height and place stay.");
    auto set = [](std::vector<std::pair<std::wstring, std::wstring>> v) {
        std::wstring t;
        for (auto& a : v) t += (t.empty() ? L"" : L";") + a.first + L"=" + a.second;
        Design was = g_d;
        g_d = g_edit.all;   // these count for the whole PC
        g_d.appDesigns = t;
        if (g_target.empty()) return;
        g_edit.all = g_d;
        g_d = was;
    };
    std::vector<std::wstring> names;
    for (auto v : {&readyDesigns(), &ownDesigns()}) for (auto& d : *v) if (d.name.find(L';') == std::wstring::npos) names.push_back(d.name);
    auto have = appLooks((g_target.empty() ? g_d : g_edit.all).appDesigns);
    auto title = [](const std::wstring& exe) { for (auto& k : g_known) if (lower(baseName(k.target)) == exe) return k.name; return exe; };
    for (size_t i = 0; i < have.size(); i++) {
        RECT q = rect(r.left, y, r.right - r.left, px(46)), x = {q.right - px(38), q.top + px(9), q.right - px(10), q.bottom - px(9)};
        y += px(54);
        std::vector<std::wstring> all = names;
        int at = (int)(std::find(all.begin(), all.end(), have[i].second) - all.begin());
        if (at == (int)all.size()) all.push_back(tr(L"%1 (deleted)", have[i].second));
        RECT c = card(q, title(have[i].first));
        c.right = x.left - px(8);
        chooser(c, all, at, [have, i, names, set](int n) { auto v = have; if (n < (int)names.size()) { v[i].second = names[n]; set(v); } });
        if (button(L"\x00D7", x)) { auto v = have; v.erase(v.begin() + i); set(v); break; }
    }
    std::vector<std::wstring> apps = {L"Choose an app\x2026"}, exes = {L""};
    for (auto& k : g_known) {
        std::wstring exe = lower(baseName(k.target));
        bool had = exe.empty() || exe == L"applicationframehost.exe" || std::find(exes.begin(), exes.end(), exe) != exes.end();
        for (auto& h : have) had |= h.first == exe;
        if (!had) { apps.push_back(k.name); exes.push_back(exe); }
    }
    if (have.size() < 12 && !names.empty())
        chooser(card(rect(r.left, y, r.right - r.left, px(46)), have.empty() ? L"Add one" : L"Add another"), apps, 0,
                [have, exes, names, set](int i) { if (i <= 0) return; auto v = have; v.push_back({exes[i], names[min(4, (int)names.size() - 1)]}); set(v); });
    y += px(54);
    return y - top;
}

int appsPage(const RECT& r, int y) {
    int top = y, gap = px(8), h = px(54);
    findApps(r);
    y += heading(r, y, L"Where apps open", L"For every app that has no rule of its own below.");
    for (auto& f : ruleFields()) { ruleRow(f, rect(r.left, y, r.right - r.left, h)); y += h + gap; }
    y += px(6);

    y += heading(r, y, L"Rules for single apps", L"Your pinned and open apps. A rule counts however the app is started, except by a click on another monitor's bar.");
    addButton(rect(r.right - px(130), y - px(50), px(130), px(32)));
    std::vector<std::wstring> names = {L"No rule", L"Main monitor", L"Where the mouse is", L"Where it was last"}, ids = {L"", L"main", L"mouse", L"last"};
    for (auto& m : g_monitors) { names.push_back(m.label); ids.push_back(m.id); }
    auto places = split(appPlaces());
    for (auto& a : g_known) {
        RECT q = rect(r.left, y, r.right - r.left, h);
        y += h + px(6);
        if (q.bottom < g_clip.top || q.top > g_clip.bottom) continue;
        AppRule now = ruleOf(a);
        int at = 0;
        for (size_t i = 0; i < ids.size(); i++) if (ids[i] == now.monitor) at = (int)i;
        std::vector<std::wstring> all = names;
        if (!at && !now.monitor.empty()) { at = (int)all.size(); all.push_back(L"A monitor that is off now"); }
        box(q, 8, inside(q) ? g_look.cardHot : g_look.card);
        if (at || now.place) box(rect(q.left + px(5), q.top + h / 2 - px(3), px(6), px(6)), 3, g_look.accent);
        if (BitmapPtr i = drawn(q) ? iconOf(a, q) : nullptr) g_g->DrawImage(i.get(), (INT)q.left + px(15), (INT)q.top + px(13), px(28), px(28));
        RECT v = {q.right - px(142), q.top, q.right - px(12), q.bottom}, s = {v.left - px(196), q.top, v.left - px(16), q.bottom}, p = {s.left - px(168), q.top + px(12), s.left - px(12), q.bottom - px(12)}, m = {p.left - px(208), p.top, p.left - px(8), p.bottom};
        sayAsIs(a.name, {q.left + px(53), q.top, m.left - px(8), q.bottom}, g_look.text);
        auto set = [a](const AppRule& n) { setRule(a, n); iconsChanged(); };
        chooser(m, all, at, [now, ids, set](int i) { AppRule n = now; if (i < (int)ids.size()) { n.monitor = ids[i]; set(n); } });
        chooser(p, places, now.place, [now, set](int i) { AppRule n = now; n.place = i; set(n); });
        std::wstring exe = lower(baseName(a.target));
        if (!exe.empty()) {
            say(L"On the bars", v, g_look.dim, 0, 12);
            if (toggle(v, !isHidden(exe))) hide(exe, !isHidden(exe));
        }
        if (!at) continue;
        say(L"Also from other bars", s, g_look.dim, 0, 12);
        if (toggle(s, now.strict)) { AppRule n = now; n.strict = !n.strict; set(n); }
    }
    y += px(6);
    y += appLookRows(r, y);
    return y - top;
}

static int nightRows(const RECT& r, int y) {
    int top = y;
    y += heading(r, y, L"A look that changes by itself", L"The place of the bar, what clicks do and your own parts stay as they are.");
    std::vector<std::wstring> names = {L"Off"};
    for (auto& d : readyDesigns()) names.push_back(d.name);
    for (auto& d : ownDesigns()) names.push_back(d.name);
    int at = 0;
    for (size_t i = 1; i < names.size(); i++) if (names[i] == g_d.nightDesign) at = (int)i;
    if (!at && !g_d.nightDesign.empty()) { at = (int)names.size(); names.push_back(tr(L"%1 (deleted)", g_d.nightDesign)); }
    y += fieldList(r, y, fieldsOf({&Design::daily}));
    chooser(card(rect(r.left, y, r.right - r.left, px(46)), L"Design at night"), names, at, [names](int i) { g_d.nightDesign = i ? names[i] : L""; });
    y += px(54);
    y += fieldList(r, y, fieldsOf({&Design::nightFrom, &Design::nightTo}));
    return y - top;
}
int behaviourPage(const RECT& r, int y) {
    int top = y;
    y += heading(r, y, L"Clicks and the mouse wheel");
    y += fieldList(r, y, fieldsOf({&Design::click, &Design::groupClick, &Design::middle, &Design::wheel, &Design::twice, &Design::emptyMiddle, &Design::volumeStep, &Design::desktopOne, &Design::lock}));
    if (g_target.empty()) { y += heading(r, y, L"Keys"); y += fieldList(r, y, fieldsOf({&Design::startOn, &Design::key1, &Design::key2, &Design::key3})); }
    if (g_target.empty()) y += nightRows(r, y);
    y += heading(r, y, L"Previews and names");
    y += fieldList(r, y, fieldsOf({&Design::preview, &Design::previewSize, &Design::previewDelay, &Design::tips}));
    y += heading(r, y, L"Hiding");
    y += fieldList(r, y, fieldsOf({&Design::autoHide, &Design::hideWhen, &Design::showDelay, &Design::hideDelay, &Design::reserve, &Design::faint, &Design::solid}));
    y += heading(r, y, L"Buttons and windows");
    y += fieldList(r, y, fieldsOf({&Design::group, &Design::several, &Design::labels, &Design::labelText, &Design::labelsFor, &Design::pins, &Design::badges, &Design::progress, &Design::sort, &Design::allMonitors, &Design::bring, &Design::comeback}));
    y += heading(r, y, L"Clock and status icons");
    y += fieldList(r, y, fieldsOf({&Design::calendar, &Design::panel}));
    return y - top;
}

// ---- general -----------------------------------------------------------------------------------------
static const wchar_t kAllHead[] = L"multi-bar settings 1", kPart[] = L"==== ";
static const wchar_t* const kKept[] = {L"design.txt", L"rules.txt"};
static std::wstring everything() {
    std::wstring t = std::wstring(kAllHead) + L"\r\n";
    for (auto f : kKept) t += std::wstring(kPart) + f + L"\r\n" + readText(dataDir() + L"\\" + f) + L"\r\n";
    return t;
}
static bool restore(const std::wstring& t) {   // only the files we know, and only through the code that checks every value
    if (t.compare(0, lstrlenW(kAllHead), kAllHead)) return false;
    for (auto f : kKept) {
        std::wstring head = std::wstring(kPart) + f + L"\r\n";
        size_t a = t.find(head);
        if (a == std::wstring::npos) continue;
        a += head.size();
        size_t b = t.find(kPart, a);
        writeText(dataDir() + L"\\" + f, t.substr(a, b == std::wstring::npos ? b : b - a));
    }
    rulesLoad();
    rulesSave();
    Designs d;
    d.load();
    replaceDesigns(d);
    return true;
}
int generalPage(const RECT& r, int y) {
    int top = y, h = px(54), gap = px(8);
    auto row = [&](const wchar_t* t, const wchar_t* about) { RECT q = rect(r.left, y, r.right - r.left, h); y += h + gap; return card(q, t, about); };
    auto end = [](RECT c, const wchar_t* t) { c.left = c.right - widthOf(t) - px(32); return c; };
    static int starts = -1;
    if (starts < 0) starts = startsWithWindows();
    bool on = barsRun();
    y += heading(r, y, L"Multi-bar");
    if (toggle(row(L"Start with Windows", L"The bars are there as soon as you sign in."), starts)) { setStartsWithWindows(!starts); starts = -1; g_again = true; }
    RECT c = row(on ? L"The bars are running" : L"The bars are not running", on ? L"Stopping them brings the Windows taskbar back." : L"The Windows taskbar is in use.");
    if (on ? button(L"Stop the bars", end(c, L"Stop the bars")) : button(L"Start the bars", end(c, L"Start the bars"), true)) {
        if (on) PostMessageW(barsWindow(), WM_CLOSE, 0, 0); else startBars();
    }

    chooser(row(L"Language (Język)", L"Of the bars, their menus and this window."), split(L"As Windows|English|Polski"), languageChosen(), [](int i) { changeLanguage(i); });

    y += heading(r, y, L"Your settings");
    static const wchar_t kinds[] = L"Multi-bar settings\0*.multibarset\0All files\0*.*\0";
    c = row(L"Keep a copy", L"Designs of all monitors, your pictures, behaviour and the rules for apps, in one file.");
    if (button(L"Save a copy\x2026", end(c, L"Save a copy\x2026")))
        g_later = [] {
            std::wstring p = tr(L"My settings.multibarset");
            if (!pickFile(g_wnd, true, kinds, L"multibarset", p)) return;
            std::vector<std::wstring> pictures = picturesOf(g_edit.all);
            for (auto& m : g_edit.own)
                for (auto& n : picturesOf(m.second)) if (std::find(pictures.begin(), pictures.end(), n) == pictures.end()) pictures.push_back(n);
            note(savePackage(p, everything(), pictures) ? L"Saved." : L"The file could not be saved.");
        };
    c = row(L"Use a copy", L"Replaces what is set now. Ctrl + Z takes the designs back.");
    if (button(L"Open a copy\x2026", end(c, L"Open a copy\x2026")))
        g_later = [] {
            std::wstring p;
            if (!pickFile(g_wnd, false, kinds, L"multibarset", p)) return;
            bringPackage(p, [](bool good, const std::wstring& t) {
                if (!good) { note(L"That file is not a copy of Multi-bar settings."); return; }
                if (t.find(L"\nownOpen") != std::wstring::npos &&
                    MessageBoxW(g_wnd, tr(L"This copy has buttons that open programs or addresses. Use it only if it is your own."), APP_TITLE, MB_OKCANCEL | MB_ICONQUESTION) != IDOK) return;
                note(restore(t) ? L"Your bars use these settings now." : L"That file is not a copy of Multi-bar settings.");
            });
        };
    c = row(L"Back to the standard", L"The design and behaviour of every bar. Saved designs, pins and rules for apps stay.");
    if (button(L"Reset\x2026", end(c, L"Reset\x2026")))
        g_later = [] {
            if (MessageBoxW(g_wnd, tr(L"Set the design and behaviour of every bar back to the standard? You can undo this until you close the window."), APP_TITLE, MB_OKCANCEL | MB_ICONQUESTION) == IDOK)
                replaceDesigns(Designs());
        };
    c = row(L"Folder with the settings", L"Also has the log, with program names but no window titles.");
    if (button(L"Open", end(c, L"Open"))) run(dataDir());

    y += heading(r, y, L"Keys");
    static const wchar_t* keys[][2] = {{L"Windows key", L"Start, on the monitor of the window in use"}, {L"Windows key + 1 to 9", L"The first nine apps on that bar; with Shift a new window"},
                                       {L"Ctrl + Alt + Shift + Q", L"Ends Multi-bar and brings the Windows taskbar back"}, {L"Ctrl + Alt + Shift + 1 to 3", L"What you choose on the page Behaviour"}, {L"Ctrl + F", L"Finds a setting in this window"}, {L"Ctrl + Z, Ctrl + Y", L"Undo and redo in this window"}};
    for (auto& k : keys) {
        RECT q = rect(r.left, y, r.right - r.left, px(36));
        box(q, 8, g_look.card);
        say(k[0], {q.left + px(14), q.top, q.left + px(220), q.bottom}, g_look.text, 0, 13, true);
        say(k[1], {q.left + px(224), q.top, q.right, q.bottom}, g_look.dim);
        y += px(40);
    }
    say(APP_TITLE L" " APP_VERSION, rect(r.left + px(2), y + px(4), px(300), px(24)), g_look.dim, 0, 12);
    return y + px(32) - top;
}
