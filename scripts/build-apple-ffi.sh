#!/bin/zsh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
export PATH="$HOME/.cargo/bin:$PATH"
cargo build -p wys-ffi --release
cargo build -p wys-ffi --release --target aarch64-apple-ios-sim
rm -rf apple/Vendor/WysFFI.xcframework
mkdir -p apple/Vendor
xcodebuild -create-xcframework \
  -library "$ROOT/target/release/libwys_ffi.a" -headers "$ROOT/apple/Sources/CWys/include" \
  -library "$ROOT/target/aarch64-apple-ios-sim/release/libwys_ffi.a" -headers "$ROOT/apple/Sources/CWys/include" \
  -output "$ROOT/apple/Vendor/WysFFI.xcframework"
