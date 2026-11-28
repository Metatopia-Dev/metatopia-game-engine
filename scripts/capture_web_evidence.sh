#!/usr/bin/env bash
# Build the wasm portal, then record browser runtime evidence with Playwright (Chromium + WebGPU):
# evidence/playwright/report.json (page/console/HTTP errors across 4 pages x 3 viewports) and
# side-by-side viewport sheets. Requires: npm i -g playwright && npx playwright install chromium
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
./web/portal/build.sh
NODE_PATH="${NODE_PATH:-$(npm root -g)}" node scripts/capture_web_evidence.cjs
