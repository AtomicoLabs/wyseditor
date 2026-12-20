#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
export PATH="$HOME/.cargo/bin:$PATH"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-$ANDROID_HOME/ndk/29.0.13113456}}"
OUT="$ROOT/android/wyseditor/src/main/jniLibs"
mkdir -p "$OUT"
cargo ndk -t arm64-v8a --platform 24 -o "$OUT" build -p wys-jni --release
