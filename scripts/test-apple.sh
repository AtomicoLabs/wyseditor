#!/bin/zsh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
cargo build -p wys-ffi --release
cd apple
swift test
SIM="${WYS_IOS_SIM:-iPhone 17}"
xcodebuild test -scheme WysEditor -destination "platform=iOS Simulator,name=${SIM}" -quiet
