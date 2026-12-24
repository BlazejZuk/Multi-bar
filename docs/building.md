# Building Multi-bar

You don't need this to use Multi-bar. It is a Windows program and runs only on Windows.

## On Windows
- With [MSYS2](https://www.msys2.org): open its "MINGW64" window, run `pacman -S make python mingw-w64-x86_64-gcc` once,
  then `make` in this folder.
- With Visual Studio 2022 and its C++ desktop tools: run `build.bat`. It also builds the test helpers.

## From Linux
`apt install mingw-w64`, then `make`. It makes the same Windows program. `make zip` packs it with the guide.

## Tests
- `test/` runs under Wine on two fake monitors. `CLAUDE.md` lists what to install and the commands.
- `test/pctest.cpp` is a test for a real PC with two monitors. It moves the mouse and opens windows of its own, so leave the PC
  alone meanwhile; its first lines explain how to start and stop it.

Wine can't show the Start menu, Store apps or monitors with different scaling. Changes to those need a real PC.
