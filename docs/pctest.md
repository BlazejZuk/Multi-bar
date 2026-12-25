# What pctest does to the PC (Rust and C++ version alike; read from the source, not run)
Run: `pctest <full path>\MultiBar.exe <full path>\testapp.exe <full path of a NEW folder> [parts]`. No parts = all 15, very roughly 10 minutes (its waits added up, not measured).
Needs two monitors and no running Multi-bar. Stop it: put a file named `stop` into the folder. Hands off mouse and keyboard meanwhile.

**Before running**
- Exit any other program that replaces the taskbar. Otherwise its bar can cover ours (clicks are refused, checks fail), and at the
  end pctest leaves the Windows taskbars VISIBLE and may set another work area than that program had.
- Never give `%APPDATA%\MultiBar` as the folder: settings.txt and design.txt in it are overwritten, log.txt is deleted.
- Close store apps (Settings and so on), or the display settings check is skipped. Save work in other programs.

**Changes while it runs, and puts back at the end or after `stop`**
- Starts MultiBar.exe: hides the Windows taskbars, shows a bar on each monitor. At the end it is closed and shows the taskbars (its watchdog process does the same after a crash).
- Work area of the monitors (mainly part designs): changed for the session, with other programs' maximized windows resized to it. Multi-bar sets it back to what the Windows taskbars leave free.
- While the bars run, a keyboard hook of Multi-bar handles the Win key and Win+numbers, and Ctrl+Alt+Shift+Q exits it. All programs are asked to hand in their tray icons again.
- Opens and closes its own windows (left.exe, jumpy.exe, solo.exe: copies of testapp), one of them full screen (part full).
- Keeps the PC and the screen awake until it ends.
- Opens and closes: Start (some 45 times), quick settings, Windows display settings (part menu), Multi-bar's designer (part designer).
- Part crash kills its MultiBar.exe on purpose, checks that the Windows taskbars return, and starts it again twice.
- `game=x.exe` only: minimizes that program's window for the other parts, restores and clicks it in its own part.

**Real input it sends**
- Moves the mouse all the time and lifts other programs' limits on the pointer. Before each press it checks that the window under the pointer is ours; otherwise no click and a FAIL.
- Keys: Win, Win+1, Esc; Ctrl+Z and Ctrl+S only with Multi-bar's own window in front. Risk: if Multi-bar did not get Win+1, Windows starts the first app of its own taskbar.

**Not put back**
- The work folder stays: apps\*.exe, settings.txt, design.txt, log.txt, report.txt. Delete it by hand.
- Mouse position, the window in front, and the order of windows. A `game=` window is restored even if it was minimized before.
- Every window with the class name TestApp is closed, and at the end a running Multi-bar designer is ended without a question, also one that you opened.
- Windows may remember solo.exe in its list of tray icons, and the test programs in its own usage lists.
- Your own windows on the right-hand monitor can be moved or resized by part comeback (it pretends that this monitor is off).
- Nothing in the registry is written by pctest. Multi-bar would only take over an autostart entry of its old version DualBar.

**If pctest itself is killed or its console is closed**
- Nothing is cleaned up: the bars go on. Press Ctrl+Alt+Shift+Q, or run `MultiBar.exe --restore` after ending MultiBar.exe. Close the test windows by hand.

**Smallest useful run:** `... bars` (under a minute: no clicks, no keys, but the bars replace the taskbar). Then `launch windows`. Leave out start, menu, designs, soak and crash for a gentle run.
