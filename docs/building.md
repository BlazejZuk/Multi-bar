# Building RustyBar

RustyBar is a Windows program and runs only on Windows. It can be built there, or on Linux.

`rust-toolchain.toml` names the version of Rust; `cargo` fetches it by itself the first time.

## On Windows
Install [Rust](https://rustup.rs) (with the Visual Studio C++ build tools it asks for) and run

    cargo build --release

The program is `target\release\RustyBar.exe`, a single file that needs nothing else.
`cargo build --release --examples` also builds the test helpers, into `target\release\examples`.

## On Linux
Install mingw-w64 (`apt install mingw-w64`) and Rust, and run

    rustup target add x86_64-pc-windows-gnu
    cargo build --release --target x86_64-pc-windows-gnu

The program is `target/x86_64-pc-windows-gnu/release/RustyBar.exe`. mingw has to be told to use the C library `lucrt`; `.cargo/config.toml`
does that. If you set `RUSTFLAGS` yourself, it replaces those flags: then add `-C target-feature=+crt-static -C link-arg=-lucrt`, as `test/setup.sh` does.

## Checks on GitHub
Every pull request is built on Windows, and these have to pass. You can run them yourself before you send one:

    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked
    python test/texts.py

- The first one finds mistakes that the compiler can see. Clippy's remarks about taste are off, see `Cargo.toml`.
- `cargo test` runs the quick tests in `tests/`: reading and writing of texts and files, dates, languages. They take less than a second, open
  no windows and use a settings folder of their own. What can be tried without a taskbar belongs there.
- The last one looks for texts without a Polish translation (needs Python).

## Tests of the whole program
- `test/` runs under Wine on two fake monitors. `CLAUDE.md` lists what to install and the commands. These scripts were carried over
  from the C++ project; `test/setup.sh` builds with cargo.
- `examples/pctest.rs` is a test for a real PC with two monitors. It moves the mouse and opens windows of its own, so leave the PC
  alone meanwhile; its first lines explain how to start and stop it.

Wine can't show the Start menu, Store apps or monitors with different scaling. Changes to those need a real PC.
