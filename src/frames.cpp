// The clock of everything that moves. It ticks with the pictures of the monitor, 60 or 240 times a
// second, and only while somebody asks for the next tick.
#include "design.h"
#include <atomic>
#include <dwmapi.h>
#include <thread>

static HANDLE g_asked, g_sleep;
static HWND g_tell;
static std::atomic<double> g_pause{0};
static std::atomic<double> g_due{0}, g_sent{0};   // for the tests: when the next tick was wanted, and when the clock sent it

double seconds() {
    static LARGE_INTEGER per;
    if (!per.QuadPart) QueryPerformanceFrequency(&per);
    LARGE_INTEGER n;
    QueryPerformanceCounter(&n);
    return (double)n.QuadPart / per.QuadPart;
}
static bool sleepFor(double s, bool open) {   // exact, unlike Sleep; open: a new request ends it, and it returns false
    LARGE_INTEGER t;
    t.QuadPart = -(LONGLONG)(s * 1e7);
    if (s <= 0 || !SetWaitableTimer(g_sleep, &t, 0, nullptr, nullptr, FALSE)) return true;
    HANDLE both[] = {g_sleep, g_asked};
    return WaitForMultipleObjects(open ? 2 : 1, both, FALSE, 1000) != WAIT_OBJECT_0 + 1;
}
static void waitForPicture() {
    // Windows 11 has a clock that follows the fastest monitor; older Windows only this wait.
    using Wait = DWORD(WINAPI*)(UINT, const HANDLE*, DWORD);
    static HMODULE dll = LoadLibraryExW(L"dcomp.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    static Wait wait = dll ? (Wait)(void*)GetProcAddress(dll, "DCompositionWaitForCompositorClock") : nullptr;
    if (wait) wait(0, nullptr, 50);
    else DwmFlush();
}
void framesTell(HWND h) {
    g_tell = h;
    if (g_asked) return;
    g_asked = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    g_sleep = CreateWaitableTimerExW(nullptr, nullptr, 2 /* CREATE_WAITABLE_TIMER_HIGH_RESOLUTION */, TIMER_ALL_ACCESS);
    if (!g_sleep) g_sleep = CreateWaitableTimerW(nullptr, FALSE, nullptr);
    std::thread([] {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
        double last = 0;
        for (;;) {
            WaitForSingleObject(g_asked, INFINITE);
            while (!sleepFor(last + g_pause - seconds(), true)) {}
            waitForPicture();
            double now = seconds();
            if (now - last < 0.002) {   // neither clock waits here, as with the screen off
                sleepFor(last + 1 / 60.0 - now, false);
                now = seconds();
            }
            last = now;
            g_sent = now;
            PostMessageW(g_tell, WM_FRAME, 0, 0);
        }
    }).detach();
}
void framesStart() {
    static const bool trace = GetEnvironmentVariableW(L"MULTIBAR_HOME", nullptr, 0) > 0;
    double now = seconds(), due = g_due, sent = g_sent;
    if (trace && due && now - due > 0.03) logf(L"slow: a picture came %.0f ms late, %.0f ms after the clock sent it", (now - due) * 1000, sent > due ? (now - sent) * 1000 : -1.0);
    g_due = 0;
    g_pause = 1e9;
}
void frameNext(double pause) {
    if (pause < g_pause) {   // several can ask, and the first one counts
        g_pause = pause;
        g_due = seconds() + pause;
    }
    SetEvent(g_asked);
}
