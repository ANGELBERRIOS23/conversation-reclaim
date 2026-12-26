#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/windows"
target=x86_64-pc-windows-gnu
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/../target}"
out="$CARGO_TARGET_DIR/$target/release"
mkdir -p "$out"
x86_64-w64-mingw32-windres -i reclaim.rc -O coff -o "$out/reclaim-res.o"
cargo rustc --release --target "$target" --locked --manifest-path ../Cargo.toml -- -C "link-arg=$out/reclaim-res.o"
makensis -V3 "-DOUT=$out" installer.nsi
