// Panels that open beside a button of the bar. panel.cpp has the window; each kind fills it.
#pragma once
#include "design.h"

struct PanelKind {
    void (*open)(HWND h);                             // the window exists; it shows with the first panelPlace
    void (*close)();
    SIZE (*build)();                                  // lays everything out
    void (*paint)(Gdiplus::Graphics& g, const RECT& c);
    void (*down)(POINT p), (*move)(POINT p), (*up)(POINT p);
    void (*wheel)(POINT p, int steps);
};
extern const PanelKind kSoundPanel, kCalendarPanel;
int panelPx(int v);
POINT panelMouse();                                   // -1,-1 when it is elsewhere
void panelPlace();                                    // again, after something changed
void panelPaint();
void panelGlyph(Gdiplus::Graphics& g, wchar_t c, const RECT& r, float size, const Gdiplus::Color& col);
