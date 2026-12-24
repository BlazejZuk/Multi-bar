/* Fake libXinerama: cuts one virtual screen into monitors of 1280x800, so 2560x800 is two of them,
   3840x800 three in a row and 2560x1600 two above two. */
#include <X11/Xlib.h>
#include <stdlib.h>
typedef struct { int n; short x, y, w, h; } Info;
int XineramaQueryExtension(Display *d, int *a, int *b) { *a = *b = 0; return 1; }
int XineramaQueryVersion(Display *d, int *a, int *b) { *a = 1; *b = 1; return 1; }
int XineramaIsActive(Display *d) { return 1; }
Info *XineramaQueryScreens(Display *d, int *n) {
    int cols = DisplayWidth(d, DefaultScreen(d)) / 1280, rows = DisplayHeight(d, DefaultScreen(d)) / 800;
    Info *i = malloc(cols * rows * sizeof *i);
    for (int k = *n = cols * rows; k-- > 0;) i[k] = (Info){k, k % cols * 1280, k / cols * 800, 1280, 800};
    return i;
}
