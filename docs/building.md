# Building Multi-bar

You don't need this to use Multi-bar. It is a Windows program and runs only on Windows.

## On Windows
Install [Rust](https://rustup.rs) (with the Visual Studio C++ build tools it asks for) and run

    cargo build --release

The program is `target\release\MultiBar.exe`, a single file that needs nothing else.
`cargo build --release --examples` also builds the test helpers, into `target\release\examples`.

## Tests
- `test/` runs under Wine on two fake monitors. `CLAUDE.md` lists what to install and the commands. These scripts were carried over
  from the C++ project; `test/setup.sh` builds with cargo, and has not been run yet with the Rust version.
- `examples/pctest.rs` is a test for a real PC with two monitors. It moves the mouse and opens windows of its own, so leave the PC
  alone meanwhile; its first lines explain how to start and stop it.

Wine can't show the Start menu, Store apps or monitors with different scaling. Changes to those need a real PC.
