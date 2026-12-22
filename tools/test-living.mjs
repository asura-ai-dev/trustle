// Run after cargo build --release -p trustle-cli with Playwright on NODE_PATH.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";

const { chromium } = createRequire(import.meta.url)("playwright");
const binary = resolve("target/release/trustle");
const root = mkdtempSync(join(tmpdir(), "trustle-living-"));
const opts = { cwd: root, encoding: "utf8", env: { ...process.env, HOME: root } };
const original = `model review "申請"
states { a "下書き", b "審査中", c "承認済み", d "完了" }
initial a
on submit "旧申請" from a -> b
on approve "承認" from b -> c
on close "完了" from c -> d
on reset "再開" from d -> a
invariant distinct "下書きと完了は同時に成立しない": state == a => state != d
reachable done "完了できる": state == d`;
const living = (action) => JSON.parse(execFileSync(binary, ["living", action, "--json"], opts));

async function check(browser, url, width, theme) {
  const page = await browser.newPage({
    viewport: { width, height: 900 }, colorScheme: theme, reducedMotion: "reduce",
  });
  const errors = [];
  page.on("console", (msg) => { if (msg.type() === "error") errors.push(msg.text()); });
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto(url + "d/a");
  assert.equal(await page.locator("html").getAttribute("data-theme"), theme);
  const kpi = page.locator(".kpi-card");
  assert.match(await kpi.nth(1).innerText(), /0\s*\/ 2 設計/);
  assert.match(await kpi.nth(2).innerText(), /2件\s*D1 未証明 \/ D2 未証明/);
  const toggle = page.locator("#diff-switch");
  assert.equal(await toggle.isDisabled(), false);
  await toggle.click();
  assert.equal(await toggle.getAttribute("aria-checked"), "true");
  const metrics = await page.locator("#figure-canvas").evaluate((figure) => {
    const line = (marker) => figure.querySelector(`polyline[marker-end="url(#${marker})"]`);
    const blue = line("blue"), grey = line("ghost");
    const midpoint = (edge) => edge.getPointAtLength(edge.getTotalLength() / 2)
      .matrixTransform(edge.getScreenCTM());
    const a = midpoint(blue), b = midpoint(grey);
    const label = (text) => [...figure.querySelectorAll("text.edge,.route-key span")]
      .find((el) => el.textContent.includes(text)).getBoundingClientRect();
    const next = label("新申請"), old = label("旧申請");
    return {
      blue: getComputedStyle(blue).stroke, grey: getComputedStyle(grey).stroke,
      thick: blue.getAttribute("stroke-width"), dash: grey.getAttribute("stroke-dasharray"),
      lineGap: Math.hypot(a.x - b.x, a.y - b.y),
      labelGap: Math.max(next.top - old.bottom, old.top - next.bottom,
                         next.left - old.right, old.left - next.right),
      overflow: document.documentElement.scrollWidth - innerWidth,
    };
  });
  assert.notEqual(metrics.blue, metrics.grey);
  assert.equal(metrics.thick, "3.4");
  assert.equal(metrics.dash, "6 5");
  assert.ok(metrics.lineGap > 6 && metrics.labelGap >= 4, JSON.stringify(metrics));
  assert.equal(metrics.overflow, 0);
  const firstVersion = async () => {
    assert.equal(await toggle.isDisabled(), true);
    assert.equal(await toggle.getAttribute("aria-checked"), "false");
    assert.equal(await page.locator("#diff-note").isVisible(), false);
    assert.equal(await page.locator("polyline[stroke-dasharray]").count(), 0);
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth), 0);
  };
  await page.selectOption("#ver-select", "1");
  await firstVersion();
  await page.selectOption("#ver-select", "2");
  assert.equal(await toggle.isDisabled(), false);
  await page.locator(".design-row").nth(1).click();
  await firstVersion();
  await page.close();
  assert.deepEqual(errors, []);
  console.log(width, theme, metrics, "KPI 0/2 + 2, v1 disabled, errors 0");
}

let server, browser;
try {
  writeFileSync(join(root, "a.trustle"), original);
  writeFileSync(join(root, "b.trustle"), original.replace('review "申請"', 'other "別の設計"'));
  assert.equal(living("init").ok, true);
  writeFileSync(join(root, "a.trustle"), original.replace('submit "旧申請"', 'apply "新申請"'));
  assert.equal(living("build").data.designs[0].version, 2);
  server = spawn(binary, ["living", "serve", "--port", "0"], opts);
  const output = createInterface({ input: server.stdout });
  const [url] = await once(output, "line", { signal: AbortSignal.timeout(10000) });
  assert.match(url, /^http:\/\/127\.0\.0\.1:\d+\/$/);
  browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH });
  for (const width of [1100, 390]) {
    for (const theme of ["light", "dark"]) await check(browser, url, width, theme);
  }
} finally {
  try {
    await browser?.close();
  } finally {
    if (server?.pid && server.exitCode === null && server.signalCode === null) {
      const exit = once(server, "exit");
      server.kill();
      await exit;
    }
    rmSync(root, { recursive: true, force: true });
  }
}
