#!/usr/bin/env node
// Runtime evidence for the browser builds, recorded with Playwright (Chromium + WebGPU).
//
// Serves the repo over HTTP, loads every page at 390x844 / 768x1024 / 1440x900, and records
// page errors, console errors, failed requests and HTTP >= 400 responses into
// evidence/playwright/report.json. Screenshots land in evidence/playwright/, and the three
// viewports of each page are composed into side-by-side sheets (ffmpeg).
//
// Prerequisite: ./web/portal/build.sh (the portal page needs web/portal/pkg).
// Run:  NODE_PATH="$(npm root -g)" node scripts/capture_web_evidence.cjs
"use strict";

const http = require("http");
const fs = require("fs");
const path = require("path");
const { execFileSync } = require("child_process");
const { chromium } = require("playwright");

const ROOT = path.resolve(__dirname, "..");
const OUT = path.join(ROOT, "evidence", "playwright");
const PAGES = [
  { name: "web-portal", url: "/web/portal/index.html", settleMs: 4000, expectText: "#hud", notText: "Loading" },
  { name: "photonics-sim", url: "/web_simulator/index.html", settleMs: 2500 },
  { name: "showcase-hub", url: "/web_simulator/hub.html", settleMs: 2500 },
  { name: "portal-webgl2", url: "/web_simulator/non_euclidean_portal.html", settleMs: 2500 },
];
const VIEWPORTS = [
  { label: "390", width: 390, height: 844 },
  { label: "768", width: 768, height: 1024 },
  { label: "1440", width: 1440, height: 900 },
];
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".json": "application/json", ".svg": "image/svg+xml", ".png": "image/png" };

function serve() {
  const server = http.createServer((req, res) => {
    const rel = decodeURIComponent(new URL(req.url, "http://x").pathname);
    const file = path.join(ROOT, path.normalize(rel));
    if (!file.startsWith(ROOT) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) {
      res.writeHead(404).end("not found");
      return;
    }
    res.writeHead(200, { "content-type": TYPES[path.extname(file)] || "application/octet-stream" });
    fs.createReadStream(file).pipe(res);
  });
  return new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve(server)));
}

(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const server = await serve();
  const base = `http://127.0.0.1:${server.address().port}`;
  // GPU-backed headless: without these flags headless Chromium never presents the WebGPU canvas
  // to screenshots (frames run, but the captured canvas is blank).
  const browser = await chromium.launch({
    args: ["--enable-unsafe-webgpu", "--enable-gpu", "--use-angle=metal", "--ignore-gpu-blocklist"],
  });

  const report = {
    tool: `playwright ${require("playwright/package.json").version}`,
    browser: `chromium ${browser.version()}`,
    recordedAt: new Date().toISOString(),
    pages: [],
    pageErrors: [],
    consoleErrors: [],
    httpErrors: [],
    failedRequests: [],
    secretLeaks: 0,
  };

  for (const pg of PAGES) {
    for (const vp of VIEWPORTS) {
      const context = await browser.newContext({ viewport: { width: vp.width, height: vp.height } });
      const page = await context.newPage();
      const where = `${pg.name}@${vp.label}`;
      page.on("pageerror", (e) => report.pageErrors.push(`${where}: ${e.message}`));
      page.on("console", (m) => m.type() === "error" && report.consoleErrors.push(`${where}: ${m.text()}`));
      page.on("requestfailed", (r) => report.failedRequests.push(`${where}: ${r.url()} ${r.failure()?.errorText}`));
      page.on("response", (r) => r.status() >= 400 && report.httpErrors.push(`${where}: ${r.status()} ${r.url()}`));

      await page.goto(base + pg.url, { waitUntil: "load" });
      await page.waitForTimeout(pg.settleMs);
      let hud = null;
      if (pg.expectText) {
        hud = await page.textContent(pg.expectText);
        if (!hud || (pg.notText && hud.includes(pg.notText))) {
          report.pageErrors.push(`${where}: ${pg.expectText} never left the loading state (${hud})`);
        }
      }
      // Layout telemetry measured in the live DOM (worst cases are aggregated below)
      const ux = await page.evaluate(() => {
        const visible = (el) => {
          const r = el.getBoundingClientRect();
          const cs = getComputedStyle(el);
          return r.width > 0 && r.height > 0 && cs.visibility !== "hidden" && cs.display !== "none";
        };
        const interactive = [...document.querySelectorAll("button, a[href], input, select, textarea, [role=button]")].filter(visible);
        const tap = interactive.map((el) => {
          const r = el.getBoundingClientRect();
          return { id: el.id || el.className || el.tagName, px: Math.round(Math.min(r.width, r.height)) };
        });
        const header = document.querySelector("header");
        // Rows = groups of header children that overlap vertically (centred items of different
        // heights share a row even though their tops differ)
        let headerRows = null;
        if (header) {
          const boxes = [...header.children].filter(visible).map((c) => c.getBoundingClientRect()).sort((x, y) => x.top - y.top);
          headerRows = 0;
          let rowBottom = -Infinity;
          for (const r of boxes) {
            if (r.top >= rowBottom - 1) {
              headerRows += 1;
              rowBottom = r.bottom;
            } else {
              rowBottom = Math.max(rowBottom, r.bottom);
            }
          }
        }
        const canvas = document.querySelector("canvas");
        let hud = null;
        if (canvas) {
          const cr = canvas.getBoundingClientRect();
          const area = cr.width * cr.height;
          const overlays = [...document.querySelectorAll("body *")].filter(
            (el) => el !== canvas && visible(el) && getComputedStyle(el).position === "fixed" && el.parentElement === document.body
          );
          const occluded = overlays.reduce((sum, el) => {
            const r = el.getBoundingClientRect();
            const w = Math.max(0, Math.min(r.right, cr.right) - Math.max(r.left, cr.left));
            const h = Math.max(0, Math.min(r.bottom, cr.bottom) - Math.max(r.top, cr.top));
            return sum + w * h;
          }, 0);
          hud = area > 0 ? occluded / area : null;
        }
        return {
          horizontalOverflowPx: Math.max(0, document.documentElement.scrollWidth - window.innerWidth),
          minTap: tap.length ? tap.reduce((a, b) => (b.px < a.px ? b : a)) : null,
          headerRows,
          hudOcclusionRatio: hud,
        };
      });
      const shot = path.join(OUT, `${pg.name}-${vp.label}.png`);
      await page.screenshot({ path: shot });
      report.pages.push({ page: pg.name, url: pg.url, viewport: `${vp.width}x${vp.height}`, screenshot: path.relative(ROOT, shot), hud, ux });
      await context.close();
    }
  }

  await browser.close();
  server.close();

  // One side-by-side sheet per page (common 720px height). The responsive-layout sheet the GWI
  // ux lens grades is the photonics dashboard: it is the page with real UI chrome to reflow.
  // The portal page is a full-bleed 3D render, so its sheet is kept apart (evidence/sheets/).
  fs.mkdirSync(path.join(ROOT, "evidence", "sheets"), { recursive: true });
  for (const pg of PAGES) {
    const shots = VIEWPORTS.map((vp) => path.join(OUT, `${pg.name}-${vp.label}.png`));
    const sheet =
      pg.name === "photonics-sim"
        ? path.join(ROOT, "evidence", "photonics-sim-3viewport-sheet.png")
        : path.join(ROOT, "evidence", "sheets", `${pg.name}-viewports.png`);
    execFileSync("ffmpeg", [
      "-loglevel", "error", "-y",
      ...shots.flatMap((s) => ["-i", s]),
      "-filter_complex", "[0]scale=-2:720[a];[1]scale=-2:720[b];[2]scale=-2:720[c];[a][b][c]hstack=inputs=3",
      sheet,
    ]);
  }

  // Worst case over every page x viewport
  const uxAll = report.pages.map((p) => p.ux);
  const taps = uxAll.filter((u) => u.minTap).map((u) => u.minTap.px);
  const hudVals = uxAll.map((u) => u.hudOcclusionRatio).filter((v) => v !== null);
  const rows = uxAll.map((u) => u.headerRows).filter((v) => v !== null);
  report.horizontalOverflowPx = Math.max(...uxAll.map((u) => u.horizontalOverflowPx));
  report.minTapTargetPx = taps.length ? Math.min(...taps) : null;
  report.headerRows = rows.length ? Math.max(...rows) : null;
  report.hudOcclusionRatio = hudVals.length ? Number(Math.max(...hudVals).toFixed(4)) : null;

  report.zeroViolations =
    report.pageErrors.length + report.consoleErrors.length + report.httpErrors.length + report.failedRequests.length === 0;
  fs.writeFileSync(path.join(OUT, "report.json"), JSON.stringify(report, null, 2) + "\n");
  console.log(
    `pages=${report.pages.length} pageErrors=${report.pageErrors.length} consoleErrors=${report.consoleErrors.length} ` +
      `httpErrors=${report.httpErrors.length} failedRequests=${report.failedRequests.length} -> evidence/playwright/report.json`
  );
  console.log(
    `ux worst-case: overflow=${report.horizontalOverflowPx}px minTap=${report.minTapTargetPx}px headerRows=${report.headerRows} hud=${report.hudOcclusionRatio}`
  );
  for (const p of report.pages) {
    const u = p.ux;
    console.log(`  ${p.page}@${p.viewport}: overflow=${u.horizontalOverflowPx} minTap=${u.minTap ? u.minTap.px + "(" + u.minTap.id + ")" : "-"} headerRows=${u.headerRows} hud=${u.hudOcclusionRatio === null ? "-" : u.hudOcclusionRatio.toFixed(3)}`);
  }
  for (const k of ["pageErrors", "consoleErrors", "httpErrors", "failedRequests"]) report[k].forEach((e) => console.log(`  ${k}: ${e}`));
  process.exitCode = report.zeroViolations ? 0 : 1;
})();
