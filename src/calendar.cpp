// The calendar that opens at the clock, on the monitor of its bar.
#include "panel.h"

static int g_month, g_year;         // the month that is shown
static RECT g_days[42], g_back, g_next, g_title, g_link;
static SYSTEMTIME g_first;          // the day in the upper left
static int px(int v) { return panelPx(v); }
static bool in(const RECT& r) { POINT p = panelMouse(); return PtInRect(&r, p); }

static std::wstring date(const SYSTEMTIME& t, const wchar_t* format) {
    wchar_t b[100] = L"";
    GetDateFormatEx(dateLocale(), format ? 0 : DATE_LONGDATE, &t, format, b, 100, nullptr);
    return b;
}
static SYSTEMTIME today() {
    SYSTEMTIME t;
    GetLocalTime(&t);
    return addDays({t.wYear, t.wMonth, 0, t.wDay, 0, 0, 0, 0}, 0);
}
static void turn(int months) {
    int n = g_year * 12 + g_month - 1 + months;
    if (n < 1700 * 12 || n > 9000 * 12) return;
    g_year = n / 12;
    g_month = n % 12 + 1;
    panelPlace();
}
static void open(HWND) {
    SYSTEMTIME t = today();
    g_year = t.wYear;
    g_month = t.wMonth;
    panelPlace();
}
static void close() {}

static SIZE build() {
    int cell = px(36), high = px(32), left = px(8) + px(30), top = px(88), wide = left + 7 * cell + px(10);
    DWORD monday = 0;   // the first day of a week: 0 is Monday, 6 is Sunday
    GetLocaleInfoEx(LOCALE_NAME_USER_DEFAULT, LOCALE_IFIRSTDAYOFWEEK | LOCALE_RETURN_NUMBER, (LPWSTR)&monday, sizeof monday / sizeof(wchar_t));
    SYSTEMTIME one = addDays({(WORD)g_year, (WORD)g_month, 0, 1, 0, 0, 0, 0}, 0);
    g_first = addDays(one, -(((one.wDayOfWeek + 6) % 7 - (int)monday + 7) % 7));
    for (int i = 0; i < 42; i++) g_days[i] = {left + i % 7 * cell, top + i / 7 * high, left + (i % 7 + 1) * cell, top + (i / 7 + 1) * high};
    g_next = {wide - px(44), px(34), wide - px(12), px(64)};
    g_back = {g_next.left - px(34), g_next.top, g_next.left - px(2), g_next.bottom};
    g_title = {px(10), g_next.top, g_back.left - px(6), g_next.bottom};
    int y = top + 6 * high + px(13);
    g_link = {px(8), y, wide - px(8), y + px(34)};
    return {wide, y + px(42)};
}
static std::wstring distance(int days) {
    int n = abs(days);
    if (!n) return tr(L"today");
    std::wstring t = n >= 14 && n % 7 == 0 ? trCount(n / 7, L"%1 week|%1 weeks") : trCount(n, L"%1 day|%1 days");
    return tr(days > 0 ? L"in %1" : L"%1 ago", t);
}
static void paint(Gdiplus::Graphics& g, const RECT& c) {
    const Theme& t = g_theme;
    std::wstring font = popupFont();
    SYSTEMTIME now = today();
    int hot = -1;
    for (int i = 0; i < 42; i++) if (in(g_days[i])) hot = i;
    SYSTEMTIME told = hot >= 0 ? addDays(g_first, hot) : now;
    std::wstring line = date(told, nullptr);
    if (int days = daysBetween(now, told)) line += L", " + distance(days);
    drawText(g, line, {px(14), px(8), c.right - px(10), px(32)}, font, (float)px(12), false, t.accent);
    if (in(g_title)) fillRound(g, g_title, (float)px(5), t.hover);
    drawText(g, date({(WORD)g_year, (WORD)g_month, 0, 1, 0, 0, 0, 0}, L"MMMM yyyy"), {g_title.left + px(4), g_title.top, g_title.right, g_title.bottom}, font, (float)px(15), true, t.text);
    Gdiplus::Pen pen(t.text, px(3) / 2.0f);
    pen.SetStartCap(Gdiplus::LineCapRound);
    pen.SetEndCap(Gdiplus::LineCapRound);
    for (int side : {-1, 1}) {
        const RECT& r = side < 0 ? g_back : g_next;
        if (in(r)) fillRound(g, r, (float)px(5), t.hover);
        float x = (r.left + r.right) / 2.0f, y = (r.top + r.bottom) / 2.0f, d = px(5) * 0.9f;
        Gdiplus::PointF p[] = {{x - side * d / 2, y - d}, {x + side * d / 2, y}, {x - side * d / 2, y + d}};
        g.DrawLines(&pen, p, 3);
    }
    for (int i = 0; i < 7; i++) {
        const RECT& r = g_days[i];
        drawText(g, date(addDays(g_first, i), L"ddd"), {r.left - px(4), r.top - px(24), r.right + px(4), r.top}, font, (float)px(11), false, t.dim, 1);
    }
    for (int i = 0; i < 42; i++) {
        SYSTEMTIME d = addDays(g_first, i);
        const RECT& r = g_days[i];
        bool is = !daysBetween(now, d), other = d.wMonth != g_month;
        if (i % 7 == 0) drawText(g, std::to_wstring(weekOf(addDays(d, 3))), {px(6), r.top, r.left - px(4), r.bottom}, font, (float)px(10), false, t.dim, 1);
        RECT q = {r.left + px(2), r.top + px(1), r.right - px(2), r.bottom - px(1)};
        if (is) fillRound(g, q, (float)px(6), t.accent);
        else if (i == hot) fillRound(g, q, (float)px(6), t.hover);
        // Dark on a light accent, light on a dark one.
        int bright = (t.accent.GetR() * 299 + t.accent.GetG() * 587 + t.accent.GetB() * 114) / 1000;
        drawText(g, std::to_wstring(d.wDay), r, font, (float)px(12), is, is ? (bright > 140 ? Gdiplus::Color(20, 20, 20) : Gdiplus::Color(255, 255, 255)) : other ? t.dim : t.text, 1);
    }
    Gdiplus::Pen edge(Gdiplus::Color(90, 128, 128, 128));
    g.DrawLine(&edge, (INT)px(12), (INT)g_link.top - px(6), (INT)c.right - px(12), (INT)g_link.top - px(6));
    if (in(g_link)) fillRound(g, g_link, (float)px(5), t.hover);
    drawText(g, tr(L"Notifications"), {g_link.left + px(8), g_link.top, g_link.right, g_link.bottom}, font, (float)px(12), false, t.text);
}

static void down(POINT) {}
static void move(POINT) {}
static void up(POINT p) {
    if (PtInRect(&g_back, p)) turn(-1);
    else if (PtInRect(&g_next, p)) turn(1);
    else if (PtInRect(&g_title, p)) open(nullptr);   // back to this month
    else if (PtInRect(&g_link, p)) { panelClose(); notifySeen(); pressWinKey('N'); }
}
static void wheel(POINT, int steps) { turn(-steps); }
const PanelKind kCalendarPanel = {open, close, build, paint, down, move, up, wheel};
