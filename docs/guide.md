# Guide to RustyBar

A separate taskbar for every monitor, for Windows 11 only. Each bar has its own pinned apps and lists only
the windows on its monitor. Apps open on the monitor whose bar you used.

It hides the Windows taskbar while it runs and shows it again when it exits. It does not change how
Windows is set up. A few small things it does write outside its own folder: "Start with Windows", if you switch that on; the sound
output, if you pick another one on a bar; the place where Task Manager remembers its window, when you open it from a bar; and which
random design this session has, a note that Windows drops when you sign out. A second, idle copy of RustyBar (you will see two in Task Manager) looks after
the first one: if it crashes, the Windows taskbar comes back at once and your bars a moment later.

## Using it
- Click a pin: open the app on this monitor. Middle-click: open another window here.
- Drag a button to another bar, or right-click > Move to other monitor: move the window. With three or more monitors
  the menu names each of them ("the middle monitor", "the lower left monitor").
- Hover over a button: preview of the window. Click it to switch, or click its X to close the window.
- Drag along the same bar: reorder. Apps that are not pinned can stand between the pinned ones or before them; the bar
  remembers the place for the next time the app is open. Right-click a window: pin or unpin.
- Tray icons are on both bars. The ones you keep visible in Windows sit on the bar, the rest are under
  the ^ arrow. Right-click an empty spot > Choose which tray icons stay visible to change that.
- Right-click a button: recent files and tasks of the app, and window commands.
- Right-click a button > Choose another icon: any picture or program icon instead of the app's own.
- Network, sound and battery icons: click for quick settings, scroll the mouse wheel to change the volume.
  On a monitor with other scaling than the main one, where Windows cannot show its quick settings, RustyBar opens
  a panel of its own: the volume of the PC and of every app, a choice of speakers, and links to the settings.
  The designer (Tray and extras > Status icons open) can make it the standard on every bar.
- Clock: a click opens Windows' notifications and calendar. Windows shows them on the main monitor only, so the other
  bars open a calendar of their own there, with week numbers; point at a day to see how far away it is.
- Windows key: Start opens on the monitor of the window you are using, with its bar, also over full-screen apps.
- Windows key + 1 to 9: the first nine apps on the bar of the monitor you are using. Press again for the
  app's next window; add Shift for a new window.
- Windows key + T brings the keyboard to the apps on the bar of the monitor you are using, and Windows key + B to the tray icons at its end.
  The arrow keys go from button to button, Tab to the next part of the bar and F6 to the bar of the next monitor. Enter presses a
  button, Shift + Enter opens a new window of the app, and Shift + F10 or the menu key opens its menu (on the clock and other buttons that are no app: the menu of the bar). The arrow that points away from the edge of the screen
  opens the pictures of an app's windows, where Delete closes one. Hidden icons, sound, calendar and the list of notifications work with
  the same keys; Page Up and Page Down turn the volume in larger steps and the calendar by a month. Escape goes back, in the end to the window you came from.
- Drag a file onto a button: open it with that app, on this monitor. Rest on the button of an open window
  first to bring it forward and drop the file inside. Drag a program or shortcut to a bar: pin it there.
- Previews of apps that play music or video have previous, play and next buttons.
- The thin strip at the very end of a bar shows the desktop: a click minimizes the windows on the monitor of that bar, and a second click
  brings them back. "Show desktop clears only its own monitor" on the Home page, switched off, makes it clear all monitors at once, as Windows does.
- The bell counts notifications that arrived since you last opened them. Windows shows its notification centre on the
  main monitor only, so the bell of the other bars opens a list of its own there: scroll for older ones, click one to
  go to its app. Removing them, or answering, works in Windows' own; there is a link to it.
- Apps opened from the desktop open on the monitor where you clicked. A file that opens in a window you already have,
  such as a PDF in the browser, brings that window along (RustyBar settings > Behaviour can switch that off).
- Right-click a button > Always open on this monitor: new windows of that app go there however you start it. Only a
  click on the other bar still opens it on that bar's monitor.
- Right-click a button > How it opens: on one monitor, on the one with the mouse or where it was last; in the middle,
  filling the monitor or in one half of it; and whether that also counts when you open it from another bar.
- RustyBar settings > Apps has all of these rules in one list, and what counts for apps without a rule: for those opened
  from a bar, from Start, from the desktop, and for windows that come by themselves, such as links.
- When a monitor was off or asleep and returns, windows that Windows moved to another monitor go back to it. Behaviour >
  Windows return with this monitor can switch that off.
- Right-click an empty spot > Use another design: any ready-made design or one of your own.
- Right-click an empty spot > Buttons and layout: the most common choices, such as centred buttons or
  hiding the bar until the mouse is at the edge. Everything else is in the designer.
- Right-click an empty spot: also start with Windows, and Exit.

## RustyBar settings
Right-click an empty spot > RustyBar settings: one window for everything, with a Home page, each monitor, where apps
open, clicks and previews, the designer, and copies of your settings. Changes there count at once; only the designer
waits for "Use on my bars".
- Every setting has a "?" behind its name. Point at it to read in a sentence or two what the setting does. Click it, or press F1 on the
  setting under the mouse or the keyboard, for the whole explanation: most of the less obvious settings show there in a small moving picture what
  happens with each of their choices. The picture is only an example; looking at the choices changes nothing. Escape or F1 closes it.
- Everything there works without a mouse: Tab and Shift + Tab, arrow keys inside a group, a list or a slider, Enter or Space to press, Escape to
  close, Ctrl + Tab for the next section. Under Layout, Ctrl with an arrow key moves a part of the bar and Delete takes it off. Only drawing needs a mouse.
- A bar can hide only while a window is in its way, turn opaque beside a maximized window, or stay faint until the
  mouse comes.
- Each monitor can have a design of its own: click it on the Monitors page and pick one. What you choose for "All monitors"
  counts for every monitor again, also for those with a design of their own. Ctrl + Z brings theirs back.
- A bar can change its design while a certain app is in use on its monitor.
- The look can change by itself: another design at night, or a new one every day.
- Three keys of your own, for example to move the window in use to the other monitor.
- Buttons can show the name of the app instead of the window title, and apps you name can stay off the bars.
- Everything is in English and Polish. It follows the language of Windows; General > Language changes it.
- General > Keep a copy saves everything you have set up in one file: designs, also the saved ones, pictures, behaviour, pins, chosen
  icons, all rules for apps, and the language. "Use a copy" replaces what is set now, all of it or nothing, and Ctrl + Z takes it back until you close
  the window. Copies of older versions still open. Pins and designs belong to their monitor, so on another PC those of a monitor it does not have wait in the files.
  A copy tells which apps you have and where they are. To share a look, share a design instead ("Save file…" in the designer).
- A copy or a design from somebody else can only use the pictures inside it. RustyBar asks before it uses a copy with buttons that open something new;
  in a single design such buttons open nothing until you say what.
- Behaviour > A look that changes by itself > Another design: another one every day, or a random one each time the PC starts, from the ready-made
  designs, your own or both. "Another one now" picks again. Sleep does not count as a start.
- With only one monitor connected, settings that need two are grey. They keep what you chose for when the other one is back, and so do
  the designs and rules of a monitor that is off.
- General > Load default settings brings back the design, the behaviour and the rules for where apps open that RustyBar came with. Saved
  designs, pictures, pins and rules for single apps stay.

## The designer
It is the section Designer of that window. Right-click an empty spot > Design this bar, or start `Design the bar.bat`. It works without the bars running.
- The top half is a pretend desktop with your bar on it. It works: click the buttons, open Start, drag windows.
  The clock and the status icons open RustyBar's own calendar and sound panel.
- Drag any part of the bar to another place. The Layout page has the parts that are not on the bar yet, such
  as music buttons and a display for processor and memory.
- Right-click a part of the bar to get to its settings. A blue dot marks what you changed; click it to undo that.
- Start from a ready-made design, "Surprise me" or the colours of your wallpaper. Save your own by name,
  or as a `.rustybar` file to share (`.multibar` files from before the new name open as well). A design from somebody else never brings a button that opens something.
- "Find a setting" above the list of pages searches all settings; Ctrl+F goes there.
- Own parts: up to three parts with any text, live values such as `{week}`, `{time Tokyo}` or `{free C}`, a
  picture, and a program, folder or web address that a click opens. The page has examples.
- Mouse and clicks: what a middle click, a double click on empty space and the mouse wheel do, and when
  previews appear.
- App boxes: frames, pills, glass, neon, tabs and more around the buttons of apps, also in the colour of each app's icon.
- Animation: 13 moving backgrounds (northern lights, neon grid, snow, an equalizer that follows the sound and more) that react to the mouse, a
  light that runs along the edge, and how buttons arrive, start, ask for attention and react to a click. The ready-made
  designs show what is possible. Point at one and it reacts like the real bar.
- Animation > Follows the mouse on the bar: a light, a comet, water with waves, sparks, grass with flowers, dots, columns, lightning, fire,
  bubbles, colours for the whole bar, or an animal. Rusty the cat runs after the mouse and falls asleep. Kumek the frog hops after it,
  catches a fly and croaks. Together, Kumek sleeps on Rusty's back. The colours of the other effects can change along the bar.
  Size, strength and how long the trail stays can be set. They cost nothing while the mouse is not on the bar.
- Click an empty spot of the bar and something happens there: a ripple, sparks, confetti, a wave to both ends, lightning, water,
  bouncing balls, pixels, hearts, ink or a whirl, or another one every time. Quick clicks add up. Choose it, its colours, size
  and speed from moving examples under Animation > A click on empty space. The double click and both other mouse buttons do what they did before.
- Own pictures: use a photo, a pattern, a GIF or a video (its first 20 seconds, without sound) as the bar's background,
  or draw and write on the bar yourself and let the drawing move with one click, or frame by frame. Your drawings stay until
  you delete them there. A picture or GIF can also be on the buttons of apps, the Start button and own parts.
  RustyBar keeps its own copy, read by a separate process with few rights and limits on size, memory and time. A saved
  design file includes its pictures.
- Moving backgrounds stop while a full-screen app covers the bar, while the screen is off, and on battery (that one
  can be switched). "Buttons move > As Windows" makes the bar follow Windows'
  own setting for animation effects, "Not at all" switches all movement of the buttons off.
- "Design for" gives one monitor a design of its own, or no bar at all (Size and place > No bar on this monitor). The
  windows of a monitor without a bar are on the main one.
- The bar can be at the bottom, the top, the left or the right (Size and place > Screen edge). Window titles need the
  bottom or the top.
- Nothing changes on your real bars until you press "Use on my bars". "Preview" shows the design on them without saving it:
  they follow what you do in the designer, and "Stop preview" brings the previous design back. If you close the window during
  a preview, it asks whether to keep the design. Should the window crash, the bars go back by themselves.
- "Before" and "New design" on the picture switch between what your bars have now and what you are making.

## Screen readers and high contrast
- Bars, panels and the settings window tell screen readers such as Narrator and NVDA what is there: names, values and what is chosen.
- While high contrast is on in Windows (contrast themes), the bars, panels and the settings window use its colours, without pictures, transparency or
  effects behind texts. Your design is kept and comes back with the normal colours; the designer's preview goes on showing it.

## Getting the Windows taskbar back
Any one of: right-click an empty spot > Exit; Ctrl+Alt+Shift+Q; end both RustyBar entries in Task
Manager and run `RustyBar.exe --restore`; restart the PC.

After a crash RustyBar starts again by itself, but not without end: at the third crash within five minutes, or the
sixth in a day, it stays closed, leaves you the Windows taskbar and says so. Exit and Task Manager always close it for good.

## Known limits
- A bar at the left, right or top can cover desktop icons there. Drag them away from it once.
- Blur needs Windows' own "Transparency effects" (Settings > Personalization > Colors). Without them the bar is
  see-through without blur.
- The bell and the badges of Microsoft Store apps read the database in which Windows keeps notifications.
  RustyBar opens it read-only and counts. It reads what they say only while you have its own list open on
  another monitor, and keeps and logs none of it. Windows does not document this file, so an update could end it. The
  bell then stays, without a number, and opens Windows' notifications on the main monitor.
- Buttons that an app adds to its own preview for anything but media do not show.
- Windows does not let a normal program move windows that run as administrator, and while such a window
  is in front the Windows key opens Start on the main monitor.

Settings and a log (program names and positions, no window titles) are in %APPDATA%\RustyBar. Beside a file that was changed lies the
version before, with `.old` at the end of its name. If a file is damaged, that one is used, and the damaged one is kept as `.damaged` at the next change.
While another program holds a file, RustyBar saves nothing over it and reads it as soon as it is free.

## Coming from MultiBar
RustyBar was called MultiBar (or Multi-bar) up to 0.14. At its first start it closes MultiBar if that is running, copies its settings,
designs, pictures and rules, and takes over "Start with Windows". %APPDATA%\MultiBar stays as it was. Only one of the two shows
bars at a time.
