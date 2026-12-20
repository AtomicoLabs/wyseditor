#!/bin/zsh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$PATH"
./scripts/build-android-ffi.sh
if ! adb devices | grep -q "device$"; then
  echo "No Android device/emulator attached" >&2
  exit 1
fi
cd android
./gradlew :wyseditor:connectedDebugAndroidTest --offline || ./gradlew :wyseditor:connectedDebugAndroidTest
