#!/usr/bin/env bash
# Build the browser portal explorer into web/portal/pkg (serve web/portal/ over HTTP).
# Requires: rustup target add wasm32-unknown-unknown
#           cargo install wasm-bindgen-cli --version <wasm-bindgen version in Cargo.lock>
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

cargo build -p metatopia_web_portal --release --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir web/portal/pkg \
  "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/metatopia_web_portal.wasm"

if command -v wasm-opt >/dev/null 2>&1; then
  wasm-opt -O3 web/portal/pkg/metatopia_web_portal_bg.wasm -o web/portal/pkg/metatopia_web_portal_bg.wasm
fi
ls -l web/portal/pkg
echo "Serve with: python3 -m http.server -d web/portal 8080  ->  http://localhost:8080"
