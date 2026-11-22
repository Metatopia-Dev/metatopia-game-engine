#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "[1/4] Rust formatting check (cargo fmt --check)"
cargo fmt --check

echo "[2/4] Strict Clippy lint check (lib + bin + tests)"
cargo clippy --lib --bin metatopia --tests -- -D warnings

echo "[3/4] Automated unit, integration & doc-test suite"
cargo test

echo "[4/4] Example targets compile check"
cargo check --examples

echo "PASS: metatopia-game-engine quality gate succeeded."
