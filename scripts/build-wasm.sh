#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
export PATH="$HOME/.cargo/bin:$PATH"
wasm-pack build crates/wys-wasm --target web --out-dir "$ROOT/web/pkg" --release
