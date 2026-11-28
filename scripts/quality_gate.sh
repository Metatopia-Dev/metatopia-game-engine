#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "[1/6] Rust formatting check (cargo fmt --all --check)"
cargo fmt --all --check

echo "[2/6] Strict Clippy lint check (lib + bin + tests)"
cargo clippy --lib --bin metatopia --tests -- -D warnings

echo "[3/6] Automated unit, integration, shader-validation & doc-test suite"
cargo test

echo "[4/6] Example targets compile check"
cargo check --examples

echo "[5/6] Portable core (no native features) + web portal crate"
cargo clippy --lib --no-default-features -- -D warnings
cargo check --no-default-features --all-targets
cargo test -p metatopia_web_portal

echo "[6/6] wasm32-unknown-unknown build check (web/portal)"
if rustup target list --installed | grep -q '^wasm32-unknown-unknown$'; then
  cargo clippy -p metatopia_web_portal --target wasm32-unknown-unknown -- -D warnings
else
  echo "SKIP: rustup target add wasm32-unknown-unknown to enable"
fi

echo "PASS: metatopia-game-engine quality gate succeeded."
