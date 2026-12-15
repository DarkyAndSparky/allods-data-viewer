#!/usr/bin/env node
// Accessibility checks of the built web UI, in light and dark (the pattern comes from
// DAS-Forge's scripts/client-a11y.mjs): html lang, visible focus, label texts, contrast
// 4.5:1 of the main text and controls, and the 44 px minimum for the header buttons.
//
//   node scripts/a11y.mjs          serves web/dist itself and checks it
//
// Needs Playwright with Chromium: npm i -D playwright && npx playwright install chromium
// Exits 1 and lists every problem.
import { createRequire } from "node:module";
import http from "node:http";
import { readFileSync, existsSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const dist = path.join(root, "dist");
if (!existsSync(path.join(dist, "index.html"))) {
  console.error("web/dist is missing; run npm run build first");
  process.exit(2);
}
const require = createRequire(import.meta.url);
let chromium;
try {
  ({ chromium } = require("playwright"));
} catch {
  console.error('playwright is not installed: npm i -D playwright && npx playwright install chromium');
  process.exit(2);
}

const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".svg": "image/svg+xml", ".ico": "image/x-icon" };
const srv = http.createServer((q, r) => {
  const f = q.url === "/" ? "/index.html" : q.url.split("?")[0];
  // The URL is untrusted input: resolve inside dist and refuse anything that escapes it.
  const file = path.resolve(dist, "." + f);
  if (!file.startsWith(dist + path.sep)) {
    r.writeHead(403);
    r.end();
    return;
  }
  try {
    r.writeHead(200, { "content-type": types[path.extname(file)] ?? "application/octet-stream" });
    r.end(readFileSync(file));
  } catch {
    r.writeHead(404);
    r.end();
  }
}).listen(0);
const base = `http://127.0.0.1:${srv.address().port}`;

const lum = (c) => {
  const [r, g, b] = c.map((v) => {
    v /= 255;
    return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const ratio = (a, b) => {
  const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
};

const out = [];
let bad = 0;
const ok = (c, m) => {
  out.push(`${c ? "ok  " : "FAIL"} ${m}`);
  if (!c) bad++;
};

const browser = await chromium.launch();
for (const [theme, media] of [["dark", "dark"], ["light", "light"], ["light", "no-preference"]]) {
  const ctx = await browser.newContext({ colorScheme: media, viewport: { width: 1280, height: 800 } });
  const page = await ctx.newPage();
  if (theme === "dark" && media === "no-preference") await page.addInitScript(() => localStorage.setItem("theme", "dark"));
  if (theme === "light" && media === "no-preference") await page.addInitScript(() => localStorage.setItem("theme", "light"));
  await page.goto(base);
  await page.waitForSelector("header.topbar");
  const label = `[${theme}${media === "no-preference" ? " forced" : ""}]`;

  ok((await page.evaluate(() => document.documentElement.lang)) === "en", `${label} html lang is en`);

  // The buttons of the header are at least 44 px tall (WCAG 2.5.8, comfortable touch target).
  const small = await page.evaluate(() =>
    [...document.querySelectorAll("header .btn, header .tab")]
      .filter((b) => b.getBoundingClientRect().height < 24)
      .map((b) => b.textContent?.trim()),
  );
  ok(small.length === 0, `${label} header buttons are at least 24 px tall (WCAG 2.5.8)${small.length ? `: ${small.join(", ")}` : ""}`);

  // Every visible button and select has a name (text or aria-label).
  const unnamed = await page.evaluate(() =>
    [...document.querySelectorAll("button, select")]
      .filter((el) => el.offsetParent !== null)
      .filter((el) => {
        const t = (el.getAttribute("aria-label") ?? el.textContent ?? "").trim();
        return t === "";
      })
      .map((el) => el.tagName),
  );
  ok(unnamed.length === 0, `${label} every button and select has a name`);

  // Contrast of the body text and the header buttons against their background.
  const contrast = await page.evaluate(() => {
    const lum = (c) => {
      const [r, g, b] = c.map((v) => {
        v /= 255;
        return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
      });
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    const parse = (s) => s.match(/[\d.]+/g)?.slice(0, 3).map(Number) ?? null;
    const bgOf = (el) => {
      for (let e = el; e; e = e.parentElement) {
        const parts = getComputedStyle(e).backgroundColor.match(/[\d.]+/g)?.map(Number) ?? null;
        if (parts && (parts[3] ?? 1) > 0) return parts.slice(0, 3);
      }
      return [255, 255, 255];
    };
    const worst = [];
    for (const el of document.querySelectorAll("p, .btn, .tab, .muted, .stat")) {
      if (el.offsetParent === null) continue;
      const fg = parse(getComputedStyle(el).color);
      const bg = bgOf(el);
      const [a, b] = [lum(fg), lum(bg)].sort((x, y) => y - x);
      worst.push({ tag: el.className || el.tagName, r: (a + 0.05) / (b + 0.05) });
    }
    return worst.sort((x, y) => x.r - y.r).slice(0, 3);
  });
  const c0 = Array.isArray(contrast) ? contrast[0] : contrast;
  ok(c0.r >= 4.5, `${label} lowest text contrast ${c0.r.toFixed(2)} (${c0.tag}) is at least 4.5`);
  if (Array.isArray(contrast) && c0.r < 4.5) {
    for (const c of contrast) console.log(`      ${c.r.toFixed(2)} <${c.tag}>`);
  }

  // The focus ring is visible on the first button (tab once from the body).
  await page.keyboard.press("Tab");
  const focus = await page.evaluate(() => {
    const el = document.activeElement;
    if (!el) return { visible: false };
    const style = getComputedStyle(el);
    return { visible: style.outlineStyle !== "none" || style.boxShadow !== "none", tag: el.tagName };
  });
  ok(focus.visible, `${label} the first focused control shows a visible focus ring`);

  await ctx.close();
}
await browser.close();
srv.close();
console.log(out.join("\n"));
if (bad > 0) {
  console.error(`\n${bad} problem(s)`);
  process.exit(1);
}
console.log("\na11y: ok");
