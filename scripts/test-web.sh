#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
./scripts/build-wasm.sh
cd web
if [ ! -d node_modules/@playwright/test ]; then
  npm install
fi
npx playwright test
