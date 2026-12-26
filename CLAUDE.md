# RustyBar

Win32 taskbar replacement for Windows 11 in Rust, one bar per monitor. No frameworks, one static exe.
A 1:1 port of [MultiBar 0.14](https://github.com/BlazejZuk/RustyBar/tree/v0.14) (C++17), its name until December 2026; names, files and comments are those of the original.
Windows is the only target. Linux is just where Claude compiles and tests it.

- Build: `cargo build --release` (MSVC toolchain, `+crt-static`). `src/base.rs` stands for std::wstring and globals, `src/gdip.rs` for the GDI+ classes, `common.rs`, `design_h.rs` and `ui_h.rs` for the headers.
- GitHub (`.github/workflows/checks.yml`) builds every pull request on Windows and runs Clippy, `cargo test` and `test/texts.py`; strangers can send one, so it stays without
  secrets and with read-only rights. `rust-toolchain.toml` fixes the version of Rust. Quick tests go into `tests/`; one that touches settings sets `RUSTYBAR_HOME` first, as `tests/quick.rs` does.
  On Linux: `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings`; `cargo test --target x86_64-pc-windows-gnu --no-run` and start the exe it names under Wine.
- Test: `apt install wine wine64 openbox xvfb imagemagick xdotool`, `test/setup.sh` (two fake monitors), copy
  `test/testapp.exe` into the prefix as `C:\t\{left,right,jumpy,solo}.exe`, then `test/all.sh`, or
  `test/run.sh`; `D=:9 PFX=/tmp/wp6 test/features.sh` covers 0.7's additions (`test/part.sh` runs a stretch of it); `WINBAR=1 D=:8 PFX=/tmp/wp5 test/run.sh` also
  covers hiding and restoring the Windows taskbar; `test/monitors.sh` runs on three or four fake monitors. They can run at the same time. Create a Wine prefix first with `wineboot -i`.
  `test/displays.sh` restarts fake displays that ended. Run Wine with a clean environment, as test/env.sh does; it crashes otherwise.
- `examples/pctest.rs` is the test for a real PC with two monitors (see its head comment). It uses its own settings
  folder (`RUSTYBAR_HOME`), clicks and types only into our own windows, and stops when a file named `stop` appears there.
- `tests/files.rs` tries the format of every settings file, in a folder of its own: `cargo test --test files`, on Linux with the RUSTFLAGS of `test/setup.sh`,
  `--target x86_64-pc-windows-gnu --no-run` and the exe under Wine. `test/files.sh` tries the same on real bars. Files are never opened directly:
  `src/files.rs` does that. What a person has set up goes through `keptRead` and `keptWrite` (nothing is saved over a file that could not be read; `.old`, `.damaged`), the rest
  through `readText` and `writeText`. A new settings file also belongs in `src/copies.rs` ("Keep a copy"), which decides as well what a copy or design from somebody else may bring.
- One `Design` struct and one `Field` table (`src/design_h.rs`) drive storage, limits, the real bar, the preview and
  the designer's pages. A new setting is one line in the struct and one in the table, plus its use in `render.rs`.
- What the whole program shares is a `G<T>` (`L<T>` when code has to make it) and belongs to the thread that uses it first; for several threads there are
  `AllThreads`, atomics and Mutex. `get()` lends it until the end of the block or statement, and a call to Windows can run any of our window procedures
  meanwhile, so copy out what you need first (`copy()`, `v()`), above all in `if let`, `match` and `for`, which keep what they look into for their whole
  body. Lists that change while others read them (windows, tray icons, rows, tiles) are a `List<T>`, whose readers get the entries as they were; a bar is a
  `BarRef`: pass that, and `get()` only for a moment. Lending one twice for a change, or in another thread, stops a test version (`tests/shared.rs`) and
  writes "shared data" with both places into the log of the finished one; `finish` in `test/helpers.sh` fails over such a line.
- What moves: `frames.rs` ticks with the monitor (WM_FRAME, only when somebody calls `frameNext`), `motion.rs` keeps the state
  of every button (`Act`), `canvas.rs` redraws only the buttons whose fingerprint (`pictureOf` in `render.rs`) changed, `show.rs`
  draws moving backgrounds, `popup.rs` fades and glides our small windows. Something new that a button shows has to be part
  of its fingerprint, or it does not appear. `test/clicks.exe C:\o` draws all effects of a click (`clicks.rs`; they are worked out from their age alone), `test/clicks.sh` tries them on real bars. `test/looks.exe shows C:\o` draws all backgrounds and prints what they cost.
- What answers to the mouse is a layer of its own between background and buttons (`effects.rs`): `follow.rs` follows it, `clicks.rs`
  plays on a click on empty space. Only the stretch they report (`followSpan`, `clicksSpan`) is drawn, with the tools in `brush.rs`.
  `test/looks.exe follow C:\o` draws every effect and prints its cost; `test/follow.sh` and `test/clicks.sh` try them on the real bar.
- The designer keeps its picture (`g_bits`): `say`, `box` and `outline` write pixels directly, because GDI+ is 20 times slower.
  `sign` puts a single sign exactly into the middle of a small circle, which `say` cannot.
  The log has "designer pictures" and "bar pictures" with their drawing times.
- A preview is `preview.txt`: the bars show it (`loadShown`) while the settings window exists, and it is never saved. `test/preview.sh` tries it, `test/pages.sh`
  that all pages show the same state, `test/random.sh` the random design per session (remembered in a volatile registry key, so it ends with the session).
- `test/small.sh` has checks for single bugs that were found by using the program: a monitor that was off, clicks that slip, texts with words of our files.
  A window that is minimized tells other programs nothing about its old place in Wine, so what is minimized while its monitor is off needs a real PC.
- Another design can give the bars new windows, and a click that is on its way to the old ones is lost. `clickWaits` in `src/bar/b.rs` holds that back,
  also for a button message that is still in the queue; whatever replaces a bar's window asks it first.
- With one monitor, what needs two is drawn by `resting` (`src/designer/b.rs`): greyed, no input, its value kept. A setting that needs two belongs in `needsTwo`; `test/alone.sh` tries it.
- What is chosen for all monitors goes to every one that is connected, also to those with a design of their own (`toEvery`, `commit` in `src/designer/a.rs`);
  one that is away keeps its own. `test/every.sh` tries it.
- The apps of a bar are one row (`Pins::row` in `src/config.rs`): pins, and between or before them apps that are not pinned (`placed`). Up to the last pin the row
  is saved; behind it the order of `g_windows` decides. `dropItem` in `src/bar/b.rs` moves things in it, `test/order.sh` tries it.
- A web app (`webAppIds` in `src/apps.rs`) gets its picture by its ID, never from its window or its program: both can show the logo of the browser. The test build knows one, `webapp.exe`.
- `src/rules.rs` has the rules for the monitor and size of windows (`rules.txt`, and `monitors.txt` per app), `launch.rs` acts
  on them. Windows gets place and size of a window without scaling of its own wrong when one `SetWindowPos` sets both.
- Bring a minimized window back only through `activateWindow` in `launch.rs`: SW_RESTORE asked twice takes a maximized window out of that state.
  `test/states.sh` tries that with slow apps, and "show desktop" at the outermost pixel. Wine does not tell other programs whether a minimized window was maximized.
- Without a mouse: in the settings window every control is a stop (`src/designer/stops.rs`): `clicked` makes one, `stop`, `called` and `label` name it, `together` makes a group
  for the arrow keys, `hit` is for what only the mouse needs. On the bars it is `src/bar/keys.rs`, in the windows beside them `src/small.rs` (a new panel lists its `parts`).
  `src/access.rs` tells screen readers (one IAccessible for each window; they can ask whenever Windows is called, also while `NotifyWinEvent` runs, so nothing may be lent then) and has the colours of high contrast (`contrastNow`, `plainDesign`). `test/keys.sh` tries all of it;
  `test/probe.exe access RustyBar.Bar` lists what a screen reader gets, `probe keys` presses keys on a bar, `RUSTYBAR_FAKE_CONTRAST=1` pretends high contrast in the test build.
- `src/explain.rs` has what the "?" beside every setting says: a short text for each, a long one for those that are not obvious, and what to show with it.
  A new setting needs an entry there and its Polish (`cargo test` looks for both). `src/designer/help.rs` is the "?" itself, `src/designer/demo.rs` draws
  the moving pictures; `test/looks.exe stories C:\o` draws all of them on sheets, `test/help.sh` tries the "?" in the window.
- `src/settings.rs` has the sections of the settings window beside the designer, `src/ui_h.rs` what they draw with.
- `src/shell.rs` has the second copy (`runWatchdog`): after a crash it shows the taskbar and starts the bars again (`--again`), at most as often as
  `kReturns` says; the bars start a new one if it ends itself. Exit (code 0) and Task Manager (1) end RustyBar for good. `test/crash.sh` tries all of that.
- Any program can send our windows a message. What a message carries goes through `Parcels` (our own) or `pointedAt` (from Windows) in `src/base.rs`,
  never a pointer straight from wParam or lParam. Paths have no fixed length: `ofAnyLength`, `exePath` and the like in `src/util.rs`.
- Nothing that waits belongs on the thread of the bars. The mouse hook of the panels has a thread of its own (`clicksTell` in `popup.rs`).
- `src/pictures.rs` reads pictures and chosen icons from outside in a helper process with low trust (`--picture`, `--icon`) and keeps them in a format of our
  own; the bars only read that. `custom.rs` is the page for them, `paint.rs` the drawing on it. Never open a file from outside elsewhere.
- `src/panel.rs` is the window for our own panels (sound, calendar, notifications in `notes.rs`); a new panel is one `PanelKind`. They exist because Windows
  opens its own on the main monitor and cuts them off on a monitor with other scaling (19 ways to move them failed).
- `src/oldname.rs` takes over from MultiBar: closes it, copies its folder once, reads its files (`.multibar`, "multi-bar design 1").
  `OLD=<MultiBar.exe of 0.14> test/oldname.sh` tries that. The name MultiBar stays only there and where the history is told.
- Wine cannot show the Start menu, store apps, work areas or mixed scaling. Those need a real PC.
- Never change Windows settings to hide the taskbar. Only hide its windows, so any crash is recoverable.
- Texts are written in English in the source, and `src/lang.rs` has the Polish ones. `say`, `button` and `widthOf` translate by themselves; a text with
  something put into it uses `tr(L"... %1", x)` or `trCount`. Run `test/texts.py -v` after a new text. Files and the log keep English.
- The log must not contain window titles.
- `README.md` is the front page for people who don't know RustyBar; `docs/guide.md` explains every function and comes along in the zip.
  A new function goes into the guide. Neither has a version number. Pictures only from the simulated monitors, never from a real desktop.
- The repository is meant to be public: nothing about a person's PC, folders or private programs in files or commit messages.
