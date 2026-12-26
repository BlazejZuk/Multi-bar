#!/bin/bash
# Builds the helpers and starts the fake displays that the tests use.
cd "$(dirname "$0")"
# Needs mingw-w64
rustup target add x86_64-pc-windows-gnu || exit 1   # for the version of Rust in rust-toolchain.toml
export RUSTFLAGS="-C target-feature=+crt-static -C link-arg=-lucrt"   # as in .cargo/config.toml, which is not asked when RUSTFLAGS is set
T=x86_64-pc-windows-gnu; H="testapp probe jumplists extras own looks pictures clicks"
cargo build --release --target $T --bin RustyBar $(printf -- '--example %s ' $H) && cp ../target/$T/release/RustyBar.exe .. && for t in $H; do cp ../target/$T/release/examples/$t.exe .; done
# The same program with a pretend music player and speakers, for features.sh
mkdir -p ../build; RUSTFLAGS="$RUSTFLAGS --cfg RUSTYBAR_TEST" cargo build --release --target $T --target-dir ../target/test --bin RustyBar && cp ../target/test/$T/release/RustyBar.exe ../build/RustyBar-test.exe
mkdir -p /tmp/shim; gcc -shared -fPIC -o /tmp/shim/libXinerama.so.1 xinerama_shim.c -lX11
./displays.sh
