#!/usr/bin/env node
// Records the wasm32 + WebGPU portal explorer (web/portal) in GPU-backed headless Chromium:
// walks the 4-chart portal loop, then visits the H3 honeycomb and Klein-bottle scenes.
// Usage: NODE_PATH="$(npm root -g)" node scripts/record_web_walkthrough.cjs <out.webm>
"use strict";
const http = require("http");
const fs = require("fs");
const path = require("path");
const { chromium } = require("playwright");

const ROOT = path.resolve(__dirname, "..");
const OUT = path.resolve(process.argv[2] || "web-walkthrough.webm");
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };

const server = http.createServer((req, res) => {
  const file = path.join(ROOT, "web", "portal", path.normalize(decodeURIComponent(new URL(req.url, "http://x").pathname)));
  const target = file.endsWith(path.sep) ? path.join(file, "index.html") : file;
  if (!target.startsWith(path.join(ROOT, "web", "portal")) || !fs.existsSync(target)) return res.writeHead(404).end();
  res.writeHead(200, { "content-type": TYPES[path.extname(target)] || "application/octet-stream" });
  fs.createReadStream(target).pipe(res);
});

(async () => {
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const browser = await chromium.launch({
    args: ["--enable-unsafe-webgpu", "--enable-gpu", "--use-angle=metal", "--ignore-gpu-blocklist"],
  });
  const dir = fs.mkdtempSync(path.join(require("os").tmpdir(), "web-walk-"));
  const context = await browser.newContext({ viewport: { width: 1280, height: 720 }, recordVideo: { dir, size: { width: 1280, height: 720 } } });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.waitForTimeout(2500);

  const hud = () => page.textContent("#hud");
  const press = (code) => page.evaluate((c) => {
    window.dispatchEvent(new KeyboardEvent("keydown", { code: c }));
    window.dispatchEvent(new KeyboardEvent("keyup", { code: c }));
  }, code);
  const hold = (code, down) => page.evaluate(([c, d]) => window.dispatchEvent(new KeyboardEvent(d ? "keydown" : "keyup", { code: c })), [code, down]);

  // 1. Walk forward through all four charts (E3 -> H3 -> S3 -> Escher -> E3)
  const charts = new Set();
  await hold("KeyW", true);
  for (let i = 0; i < 24; i++) {
    await page.waitForTimeout(500);
    charts.add((await hud()).match(/chart (.*?) ·/)?.[1]);
  }
  await hold("KeyW", false);
  // 2. Hyperbolic honeycomb, 3. Klein bottle labyrinth (walk a little in each)
  for (const scene of ["Digit2", "Digit5"]) {
    await press(scene);
    await page.waitForTimeout(1200);
    await hold("KeyW", true);
    await page.waitForTimeout(3500);
    await hold("KeyW", false);
  }
  const finalHud = await hud();
  await context.close();
  await browser.close();
  server.close();
  const vid = fs.readdirSync(dir).find((f) => f.endsWith(".webm"));
  fs.copyFileSync(path.join(dir, vid), OUT);
  console.log(JSON.stringify({ out: OUT, chartsVisited: [...charts].filter(Boolean), finalHud, errors }));
  process.exitCode = errors.length ? 1 : 0;
})();
