# MultiBar

Native C++17 Win32 taskbar replacement for Windows 11, one bar per monitor. No frameworks, one static exe.
Windows is the only target. Linux is just where Claude compiles and tests it.

- Claude builds with `apt install mingw-w64`, `make`. The Makefile must keep `-lshell32` ahead of other
  import libraries: mingw otherwise binds some shell functions to DLLs that lack them on real Windows.
  After adding an API call, check the import with `x86_64-w64-mingw32-objdump -p MultiBar.exe`.
- Test: `apt install wine wine64 openbox xvfb imagemagick xdotool`, `test/setup.sh` (two fake monitors), copy
  `test/testapp.exe` into the prefix as `C:\t\{left,right,jumpy,solo}.exe`, then `test/all.sh`, or
  `test/run.sh`; `D=:9 PFX=/tmp/wp6 test/features.sh` covers 0.7's additions (`test/part.sh` runs a stretch of it); `WINBAR=1 D=:8 PFX=/tmp/wp5 test/run.sh` also
  covers hiding and restoring the Windows taskbar; `test/monitors.sh` runs on three or four fake monitors. They can run at the same time. Create a Wine prefix first with `wineboot -i`.
  `test/displays.sh` restarts fake displays that ended. Run Wine with a clean environment, as test/env.sh does; it crashes otherwise.
- `test/pctest.cpp` is the test for a real PC with two monitors (see its head comment). It uses its own settings
  folder (`MULTIBAR_HOME`), clicks and types only into our own windows, and stops when a file named `stop` appears there.
- One `Design` struct and one `Field` table (`src/design.h`) drive storage, limits, the real bar, the preview and
  the designer's pages. A new setting is one line in the struct and one in the table, plus its use in `render.cpp`.
- What moves: `frames.cpp` ticks with the monitor (WM_FRAME, only when somebody calls `frameNext`), `motion.cpp` keeps the state
  of every button (`Act`), `canvas.cpp` redraws only the buttons whose fingerprint (`pictureOf` in `render.cpp`) changed, `show.cpp`
  draws moving backgrounds, `popup.cpp` fades and glides our small windows. Something new that a button shows has to be part
  of its fingerprint, or it does not appear. `test/clicks.exe C:\o` draws all effects of a click (`clicks.cpp`; they are worked out from their age alone), `test/clicks.sh` tries them on real bars. `test/looks.exe shows C:\o` draws all backgrounds and prints what they cost.
- What answers to the mouse is a layer of its own between background and buttons (`effects.cpp`): `follow.cpp` follows it, `clicks.cpp`
  plays on a click on empty space. Only the stretch they report (`followSpan`, `clicksSpan`) is drawn, with the tools in `brush.h`.
  `test/looks.exe follow C:\o` draws every effect and prints its cost; `test/follow.sh` and `test/clicks.sh` try them on the real bar.
- The designer keeps its picture (`g_bits`): `say`, `box` and `outline` write pixels directly, because GDI+ is 20 times slower.
  The log has "designer pictures" and "bar pictures" with their drawing times.
- `src/rules.cpp` has the rules for the monitor and size of windows (`rules.txt`, and `monitors.txt` per app), `launch.cpp` acts
  on them. Windows gets place and size of a window without scaling of its own wrong when one `SetWindowPos` sets both.
- `src/settings.cpp` has the sections of the settings window beside the designer, `src/ui.h` what they draw with.
- `src/pictures.cpp` reads pictures from outside in a helper process with low trust (`--picture`) and keeps them in a format of our
  own; the bars only read that. `custom.cpp` is the page for them, `paint.cpp` the drawing on it. Never open a file from outside elsewhere.
- `src/panel.cpp` is the window for our own panels (sound, calendar); a new panel is one `PanelKind`. They exist because Windows
  opens its own on the main monitor and cuts them off on a monitor with other scaling (19 ways to move them failed).
- Wine cannot show the Start menu, store apps, work areas or mixed scaling. Those need a real PC.
- Never change Windows settings to hide the taskbar. Only hide its windows, so any crash is recoverable.
- Texts are written in English in the source, and `src/lang.cpp` has the Polish ones. `say`, `button` and `widthOf` translate by themselves; a text with
  something put into it uses `tr(L"... %1", x)` or `trCount`. Run `test/texts.py -v` after a new text. Files and the log keep English.
- The log must not contain window titles.
- `README.md` is the front page for people who don't know Multi-bar; `docs/guide.md` explains every function and comes along in the zip
  (`make zip`). A new function goes into the guide. Neither has a version number. Pictures only from the simulated monitors, never from a real desktop.
- The repository is meant to be public: nothing about a person's PC, folders or private programs in files or commit messages.
