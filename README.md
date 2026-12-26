# RustyBar

*RustyBar was called Multi-bar until version 0.14. That version, written in C++, stays under the
[tag v0.14](https://github.com/BlazejZuk/RustyBar/tree/v0.14); everything since then is in Rust.*

**A full taskbar on every monitor, for Windows 11.** Each one has its own apps, its own windows and, if you like,
its own look. An app opens on the monitor where you clicked it.

![Two monitors, each with its own taskbar: a plain one on the left, one with moving northern lights on the right](docs/pictures/two-monitors.jpg)

- **Apps open where you click.** Rules can also tie an app to one monitor, in the middle, full size or in one half of it.
- **Every bar can do everything:** Start, tray icons, window previews, jump lists, badges, clock, calendar and volume.
- **Move a window** to the other monitor by dragging its button there.
- **A designer** with ready-made looks, live preview, moving backgrounds and your own pictures.
- **Small and private:** one program of about 2 MB, nothing to install, no ads, no account, and it never goes online.
- In English and Polish.

## How it works

Click an app on a bar and it opens on that monitor. Drag its button to the other bar and the window follows.

![The browser opens on the right monitor, then on the left one; the chat window moves over when its button is dragged](docs/pictures/open-and-move.gif)

RustyBar hides the Windows taskbar while it runs and brings it back when you close it. It does not change how Windows is set up.
A few small things it does write outside its own folder: "Start with Windows", if you switch that on; the sound output, if you pick another one on a bar;
and, when you open Task Manager from a bar, the place where Task Manager remembers its window, so that it opens on that monitor.
If it ever crashes, a second copy of it that waits in the background brings the Windows taskbar back and starts the bars again.

## Make it yours

Start from a ready-made design and change anything: place, size, colours, clock, buttons, animations.

![The designer with a preview of the bar on top and ready-made designs below](docs/pictures/designer.png)

Some of the ready-made designs, as they move:

![Eleven designs: Christmas Eve, Northern lights, Magnifying dock, Neon grid, Lava lamp, Aquarium, Winter, Rainbow edge, Campfire, Deep space and Falling code](docs/pictures/designs.webp)

<details>
<summary><b>Effects that follow the mouse</b>, a cat included</summary>

![Twelve effects on the bar: light, comet, water, sparks, grass, dots, columns, lightning, fire, bubbles, colours and a cat](docs/pictures/follows-the-mouse.webp)

</details>

<details>
<summary><b>More of the settings</b>: a design for each monitor, and where apps open</summary>

![The Monitors page: every monitor can have a design of its own](docs/pictures/monitors.png)
![The Apps page: rules for the monitor and the size that apps open with](docs/pictures/apps.png)

</details>

The pictures were made on simulated monitors with stand-in apps, so letters look slightly different on a real PC.

## Try it

There is no ready download of RustyBar yet, so for now it has to be built first. The [download of version 0.14](https://github.com/BlazejZuk/RustyBar/releases/tag/v0.14)
is the earlier Multi-bar.

1. [Build it](docs/building.md) with `cargo build --release` and copy `target\release\RustyBar.exe` to a folder where it can stay.
2. Start `RustyBar.exe`.
3. Right-click an empty spot on a bar for the settings, the designer, starting with Windows, and Exit.

**Coming from Multi-bar?** Just start `RustyBar.exe`. It closes MultiBar if that is running and brings your settings, designs, pictures
and "Start with Windows" along. The old folder `%APPDATA%\MultiBar` stays as it was, as a way back; delete it when you no longer want it.

**To get the Windows taskbar back,** choose Exit there or press Ctrl+Alt+Shift+Q.

[The guide](docs/guide.md) explains everything it can do, and [its last part](docs/guide.md#known-limits) the known limits.

## Good to know

- It is a young project. The original was tested on one real PC with two monitors; three and four only on simulated ones.
  The Rust version was compared with the original part by part, and has been in use on a real PC only for a short time.
- Windows has no official way to replace its taskbar, so a Windows update can break parts of RustyBar.
- To do its work it notices the Windows key, clicks outside its own small windows, and which windows are open. All of that stays on your PC.
- Settings and a log are in `%APPDATA%\RustyBar`. The log has names of programs, but no window titles.
- To remove it, switch off "Start with Windows" if you used it, choose Exit, and delete its folder and `%APPDATA%\RustyBar`.

Something doesn't work? [Open an issue](../../issues) and say which version you have and how your monitors are arranged.

## For programmers

Plain Rust and the Windows API, without frameworks. [How to build and test it](docs/building.md), and [what is planned](ROADMAP.md).
GitHub builds every pull request on Windows and runs the quick tests.
Both versions are written with [Claude](https://claude.com/claude-code); `CLAUDE.md` has its working notes, which also explain how the code is laid out.

## Thanks

[RetroBar](https://github.com/dremin/RetroBar) and [ManagedShell](https://github.com/cairoshell/ManagedShell)
(both Apache License 2.0) worked out how Explorer places the Start menu and hands out tray icons. RustyBar follows what they found.

## Licence

[MIT](LICENSE): use it, change it and share it freely, without any guarantee. The original is © 2026 BlazejZuk.
