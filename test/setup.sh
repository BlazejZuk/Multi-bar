#!/bin/bash
# Builds the helpers and starts the fake displays that the tests use.
cd "$(dirname "$0")"
# Needs mingw-w64 and: rustup target add x86_64-pc-windows-gnu
T=x86_64-pc-windows-gnu; H="testapp probe jumplists extras own looks pictures clicks"
cargo build --release --target $T --bin MultiBar $(printf -- '--example %s ' $H) && cp ../target/$T/release/MultiBar.exe .. && for t in $H; do cp ../target/$T/release/examples/$t.exe .; done
# The same program with a pretend music player and speakers, for features.sh; RUSTFLAGS replaces the flags in .cargo/config.toml
mkdir -p ../build; RUSTFLAGS="-C target-feature=+crt-static --cfg MULTIBAR_TEST" cargo build --release --target $T --target-dir ../target/test --bin MultiBar && cp ../target/test/$T/release/MultiBar.exe ../build/MultiBar-test.exe
mkdir -p /tmp/shim; gcc -shared -fPIC -o /tmp/shim/libXinerama.so.1 xinerama_shim.c -lX11
./displays.sh
