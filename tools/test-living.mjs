import { matrix } from "./test-i18n.mjs";
// Run after cargo build --release -p trustle-cli with Playwright on NODE_PATH.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import {
  mkdtempSync,
  rmSync,
  writeFileSync,
  copyFileSync,
  readdirSync,
  readFileSync,
} from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";

const { chromium } = createRequire(import.meta.url)("playwright");
const binary = resolve("target/release/trustle");
const root = mkdtempSync(join(tmpdir(), "trustle-living-"));
const opts = {
  cwd: root,
  encoding: "utf8",
  env: { ...process.env, HOME: root },
};
const original = `model review "申請"
states { a "下書き" files ["src/review.rs"], b "審査中", c "承認済み", d "完了" }
initial a
var stable: bool = true "共通"
on submit "旧申請" from a -> b
on approve "承認" from b -> c
on close "完了" from c -> d
on reset "再開" from d -> a
invariant distinct "下書きと完了は同時に成立しない": state == a => state != d
invariant common "常に成立": stable
reachable done "完了できる": state == d`;
const living = (action) =>
  JSON.parse(execFileSync(binary, ["living", action, "--json"], opts));

// Optionally exercise a real project by copying its designs into the throwaway root.
const sourceDir = process.env.TRUSTLE_LIVING_FIXTURES;
const names = sourceDir
  ? readdirSync(sourceDir)
      .filter((n) => n.endsWith(".trustle"))
      .sort()
  : ["a.trustle", "b.trustle"];
const slug = names[0].slice(0, -8);
const first = join(root, names[0]);
let server, browser, english;
try {
  if (sourceDir) {
    for (const n of names) copyFileSync(join(sourceDir, n), join(root, n));
  } else {
    writeFileSync(first, original);
    writeFileSync(
      join(root, "b.trustle"),
      original
        .replace('review "申請"', 'other "別の設計"')
        .replace('d "完了"', 'd "完了", old "旧状態"')
        .replace("initial a", "initial a\nterminal old")
        .replace("on reset", 'on archive "保管" from d -> old\non reset'),
    );
  }
  assert.equal(living("init").ok, true);
  // Exercise every design in both versions and with the old edge overlaid.
  for (const name of names) {
    const path = join(root, name);
    const src = readFileSync(path, "utf8");
    let next = src.replace(/^on \w+ "[^"]+"/m, 'on revised "変更後の操作"');
    assert.notEqual(src, next);
    if (!sourceDir)
      next = next
        .replace(', old "旧状態"', "")
        .replace("terminal old\n", "")
        .replace('on archive "保管" from d -> old\n', "");
    writeFileSync(path, next);
  }
  const v2 = readFileSync(first, "utf8");
  for (const d of living("build").data.designs) assert.equal(d.version, 2);
  server = spawn(binary, ["living", "serve", "--port", "0"], opts);
  const output = createInterface({ input: server.stdout });
  const [url] = await once(output, "line", {
    signal: AbortSignal.timeout(10000),
  });
  assert.match(url, /^http:\/\/127\.0\.0\.1:\d+\/$/);
  browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
  });
  for (const width of [1100, 390]) {
    for (const theme of ["light", "dark"])
      await check(browser, url, width, theme);
  }
  // Confirm a live update (not just a successful connection). Only the copy changes.
  const page = await browser.newPage();
  await page.goto(url + "d/" + slug);
  writeFileSync(first, v2.replace("変更後の操作", "再更新した操作"));
  await page.waitForFunction(
    () => document.querySelector("#versionSelect")?.value === "3",
    undefined,
    { timeout: 8000 },
  );
  assert.equal(new URL(page.url()).pathname, "/d/" + slug);
  await page.close();
  console.log("SSE v2 → v3 OK");
  const done = once(server, "exit");
  server.kill();
  await done;
  // Use a separate ledger so no Japanese fixture can appear in the tabs or history.
  english = mkdtempSync(join(tmpdir(), "trustle-english-"));
  const settings = {
    ...opts,
    cwd: english,
    env: { ...opts.env, HOME: english },
  };
  const file = join(english, "review.trustle");
  const source = `model review "Review"
states { a "Waiting for manager approval" files ["src/review.rs"], b "Waiting for approval", c "Approved and paid out" }
initial a
terminal c
var sent: bool = false "Submitted"
on submit "Submit" from a -> b do sent = true
on approve "Approve" from b -> c
invariant valid "Approved requests were submitted": state == c => sent`;
  writeFileSync(file, source);
  execFileSync(binary, ["living", "init"], settings);
  writeFileSync(file, source.replace('"Submit"', '"Send for review"'));
  execFileSync(binary, ["living", "build"], settings);
  server = spawn(binary, ["living", "serve", "--port", "0"], settings);
  const [address] = await once(
    createInterface({ input: server.stdout }),
    "line",
    { signal: AbortSignal.timeout(10000) },
  );
  await matrix(browser, address, "living");
  for (const width of [1100, 390]) {
    const view = await browser.newPage({ viewport: { width, height: 900 } });
    await view.goto(address + "?lang=en");
    for (const label of [
      "Waiting for manager approval",
      "Waiting for approval",
      "Approved and paid out",
    ]) {
      const node = view.locator(`.svg-node[aria-label="${label}"]`);
      await node.waitFor();
      const rows = await node.locator(".node-label tspan").allTextContents();
      assert.equal(rows.join(" "), label);
      assert(
        await node.evaluate(
          (g) =>
            g.querySelector(".node-label").getBBox().width <=
            g.querySelector(".node-box").width.baseVal.value,
        ),
      );
    }
    await view.close();
    console.log("Living state labels fit at word boundaries", width);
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
    if (english) rmSync(english, { recursive: true, force: true });
    rmSync(root, { recursive: true, force: true });
  }
}

// Re-measure the final SVG independently of the placement algorithm. Sample
// at <= 1 SVG unit intervals, checking the full background as well as text.
async function geometry(page, context) {
  const { errors, nodes, count } = await page
    .locator("#diagramSvg")
    .evaluate((svg) => {
      const all = (s) => Array.from(svg.querySelectorAll(s));
      const paths = all(".edge-path").map((p) => {
        const length = p.getTotalLength(),
          n = Math.ceil(length);
        const points = Array.from({ length: n + 1 }, (_, i) => {
          const { x, y } = p.getPointAtLength((length * i) / n);
          return { x, y };
        });
        return { id: p.parentNode.dataset.edge, points };
      });
      const errors = [];
      const labels = all(".svg-caption");
      if (
        labels.length !== paths.length ||
        new Set(labels.map((g) => g.dataset.edge)).size !== paths.length
      )
        throw Error("missing captions");
      for (const group of labels) {
        const id = group.dataset.edge;
        for (const element of group.querySelectorAll(
          ".edge-label-bg,.edge-label",
        )) {
          const rect = element.getBBox();
          const x = rect.x + rect.width / 2,
            y = rect.y + rect.height / 2;
          let own = Infinity,
            other = Infinity;
          for (const path of paths) {
            let distance = Infinity,
              hit = false;
            for (const pt of path.points) {
              const u = Math.abs(pt.x - x),
                v = Math.abs(pt.y - y);
              distance = Math.min(distance, u * u + v * v);
              if (u <= rect.width / 2 + 1 && v <= rect.height / 2 + 1)
                hit = true;
            }
            if (path.id === id) own = Math.sqrt(distance);
            else {
              other = Math.min(other, Math.sqrt(distance));
              if (hit) errors.push({ id, crossedBy: path.id });
            }
          }
          if (own > other + 3 || own > 42)
            errors.push({ id, own, other, element: element.tagName });
        }
      }
      const nodes = all(".svg-node:not(.is-removed)").map((g) => {
        const { x, y } = g.querySelector(".node-box").getBBox();
        return [g.dataset.node, x, y];
      });
      return { errors, nodes, count: paths.length };
    });
  assert(count > 0);
  assert.deepEqual(errors, [], context + " " + JSON.stringify(errors));
  return nodes;
}

async function check(browser, url, width, theme) {
  const mobile = width === 390;
  const reduce = theme === "dark";
  const page = await browser.newPage({
    locale: "ja-JP",
    viewport: { width, height: 900 },
    hasTouch: mobile,
    isMobile: mobile,
    colorScheme: theme,
    reducedMotion: reduce ? "reduce" : "no-preference",
  });
  page.setDefaultTimeout(5000);
  const errors = [],
    external = [],
    requests = [];
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("request", (r) => {
    requests.push(r.url());
    if (!r.url().startsWith(url)) external.push(r.url());
  });
  const $ = (s) => page.locator(s);
  const label = () => $("#flowPlayLabel").textContent();
  const overflow = async () =>
    assert.equal(
      await page.evaluate(
        () => document.documentElement.scrollWidth - innerWidth,
      ),
      0,
    );
  const off = async () => {
    assert.equal(await label(), "流れを再生");
    assert(!(await $("#flowGuide").isVisible()));
    assert.equal(await $(".is-now").count(), 0);
  };
  const v1 = async () => {
    assert(await $("#diffToggle").isDisabled());
    assert(!(await $("#diffToggle").isChecked()));
    assert(!(await $("#diffNotes").isVisible()));
    assert.equal(await $(".edge-removed").count(), 0);
    await overflow();
  };
  const themeIs = async (t) => {
    assert.equal(await $("html").getAttribute("data-theme"), t);
    assert.equal(
      await $("body").evaluate((b) => getComputedStyle(b).backgroundColor),
      t === "light" ? "rgb(250, 249, 245)" : "rgb(36, 33, 33)",
    );
  };
  try {
    const path = url + "d/" + slug;
    await page.goto(path);
    await themeIs(theme);
    const other = reduce ? "light" : "dark";
    await page.emulateMedia({ colorScheme: other });
    await page.waitForSelector(`html[data-theme="${other}"]`);
    await $("#themeBtn").click();
    await page.reload();
    await themeIs(theme);
    await page.goto(path + "?theme=" + other);
    await themeIs(other);
    await $("#themeBtn").click();
    await themeIs(theme);
    const total = names.length;
    assert.equal(await $(".tab-item").count(), total);
    assert.equal(
      await $(".global-status").innerText(),
      `全 ${total} 設計 抜け道なし · Rattle 証明 0/${total} · 要確認 ${total}`,
    );
    assert.equal(await $(".kpi-card,.design-row").count(), 0);
    const routes = [];
    for (let i = 0; i < total; i++) {
      const tab = $(".tab-item").nth(i);
      await tab.click();
      assert.equal(await tab.getAttribute("aria-selected"), "true");
      assert.equal(new URL(page.url()).pathname, "/d/" + names[i].slice(0, -8));
      await off();
      const context = [width, theme, names[i]].join(" ");
      const coords = await geometry(page, context + " v2");
      await overflow();
      const node = $(".svg-node.is-initial");
      if (mobile) await node.tap();
      else await node.hover();
      await $("#floatingTip.visible").waitFor();
      const file = sourceDir ? names[i] : "src/review.rs";
      for (const selector of ["#tipFile", ".fn-file"])
        assert((await $(selector).textContent()).includes(file));
      const promise = $(".promise-btn").first();
      const counts = [];
      for (const [index, btn] of (await $(".promise-btn").all()).entries()) {
        if (mobile) await btn.tap();
        else await btn.hover();
        await $("#highlightStatus.visible").waitFor();
        const nodes = await $(".svg-node.is-linked").count();
        const edges = await $(".svg-edge.is-linked").count();
        if (names[i] === "ticket-states.trustle") {
          const actual = await page.evaluate(() => ({
            states: Array.from(
              document.querySelectorAll(".svg-node.is-linked"),
              (g) => g.dataset.node,
            ),
            edges: Array.from(
              document.querySelectorAll(".svg-edge.is-linked"),
              (g) => Number(g.dataset.edge),
            ),
          }));
          assert.deepEqual(
            actual,
            [
              {
                states: ["ready", "working", "review", "done"],
                edges: [
                  0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 18, 19,
                  20,
                ],
              },
              { states: ["done"], edges: [13] },
              {
                states: ["waiting", "cancelled"],
                edges: [4, 7, 8, 9, 10, 11, 12, 14, 15, 16, 17, 18, 19, 20, 21],
              },
            ][index],
          );
        }
        const common = !nodes && !edges;
        counts.push([nodes, edges]);
        assert.equal(
          await $("#highlightStatusText").textContent(),
          common
            ? "全状態で共通の約束です"
            : `約束 ${index + 1} に関係する箇所を表示中`,
        );
        assert.equal(await $(".svg-caption.is-linked").count(), edges);
        if (common) {
          assert.equal(await $(".is-dimmed,.is-highlighting").count(), 0);
        } else if (index === 0) {
          for (const selector of [
            ".svg-edge.is-linked .edge-path",
            ".svg-node.is-linked .node-box",
          ]) {
            assert((await $(selector).count()) > 0);
            await page.waitForFunction(
              ([sel, color]) =>
                getComputedStyle(document.querySelector(sel)).stroke === color,
              [selector, reduce ? "rgb(239, 131, 84)" : "rgb(184, 72, 35)"],
            );
          }
          await page.waitForFunction(
            () =>
              getComputedStyle(document.querySelector(".is-dimmed")).opacity ===
              "0.28",
          );
        }
        if (mobile) await $("#highlightClearBtn").tap();
        else await page.mouse.move(2, 2);
        assert.equal(await $(".is-linked").count(), 0);
      }
      const expected = sourceDir
        ? {
            "record-open.trustle": [
              [1, 6],
              [1, 5],
              [6, 4],
              [1, 7],
            ],
            "record-reply.trustle": [
              [3, 3],
              [3, 3],
              [3, 3],
              [3, 3],
              [2, 4],
              [2, 4],
              [3, 5],
            ],
            "ticket-states.trustle": [
              [4, 19],
              [1, 1],
              [2, 15],
            ],
          }[names[i]]
        : [
            [2, 3],
            [0, 0],
          ];
      console.log(
        width,
        theme,
        names[i],
        "states/edges",
        counts.map((pair) => pair.join("/")).join(" "),
      );
      if (expected) assert.deepEqual(counts, expected);
      await $("#flowPlayBtn").click();
      assert.equal(await label(), "一時停止");
      assert(await $("#flowGuide").isVisible());
      assert(await $(".svg-node.is-now.is-initial").isVisible());
      const count = await $(".flow-route").count();
      routes.push(count);
      if (sourceDir) assert.equal(count, 3);
      await overflow();
      if (!mobile && i === 0) {
        await promise.hover();
        await page.waitForTimeout(2300);
        assert.match(await $(".flow-count").innerText(), /^1 \/ /);
        await page.mouse.move(2, 2);
        await page.waitForFunction(() =>
          document.querySelector(".flow-count").textContent.startsWith("2 /"),
        );
        await $("#flowPlayBtn").click();
        assert.equal(await label(), "続きを再生");
        await $("#flowPrevBtn").click();
        await $("#flowPlayBtn").click();
      }
      await promise.focus();
      assert(await $(".figure-plate.is-held").count());
      assert(!(await $(".svg-node.is-now").count()));
      await promise.blur();
      assert(await $(".svg-node.is-now").count());
      if (count > 1) {
        const last = $(".flow-route").last();
        await last.click();
        assert.equal(await last.getAttribute("aria-pressed"), "true");
      }
      if (mobile) await node.tap();
      else await node.click();
      assert.equal(await label(), "続きを再生");
      assert(await $("#floatingTip.visible").count());
      await $("#flowNextBtn").click();
      if (!reduce) {
        await $(".flow-spark").waitFor();
        const pos = await $(".flow-spark").getAttribute("transform");
        await page.waitForFunction(
          (p) =>
            document.querySelector(".flow-spark").getAttribute("transform") !==
            p,
          pos,
        );
      }
      await $(".svg-edge.is-passed").first().waitFor({ state: "attached" });
      assert(!(await $(".flow-spark").isVisible()));
      assert.match(await $("#flowGuide").innerText(), /2 \/ .*→/s);
      await $("#flowPrevBtn").click();
      assert(await $(".svg-node.is-now.is-initial").count());
      await $("#flowExitBtn").click();
      await off();
      await $("#flowPlayBtn").click();
      {
        const toggle = $("#diffToggle");
        assert(!(await toggle.isDisabled()));
        await toggle.check();
        await off();
        assert.deepEqual(
          await geometry(page, context + " diff"),
          coords,
          context + " moved nodes",
        );
        if (!sourceDir && i === 1)
          assert.equal(await $(".svg-node.is-removed").count(), 1);
        assert(await $("#diffNotes").isVisible());
        const metrics = await $("#diagramSvg").evaluate((svg) => {
          const fresh = svg.querySelector(".edge-added"),
            old = svg.querySelector(".edge-removed");
          const midpoint = (p) =>
            p
              .getPointAtLength(p.getTotalLength() / 2)
              .matrixTransform(p.getScreenCTM());
          const a = midpoint(fresh),
            b = midpoint(old);
          const x = svg
            .querySelector(".edge-label.is-added")
            .getBoundingClientRect();
          const y = svg
            .querySelector(".edge-label.is-removed")
            .getBoundingClientRect();
          return [
            getComputedStyle(fresh).strokeWidth,
            getComputedStyle(old).strokeDasharray,
            Math.hypot(a.x - b.x, a.y - b.y),
            Math.max(
              x.top - y.bottom,
              y.top - x.bottom,
              x.left - y.right,
              y.left - x.right,
            ),
          ];
        });
        assert.deepEqual(metrics.slice(0, 2), ["3.1px", "7px, 5px"]);
        assert(metrics[2] > 6 && metrics[3] > 0, JSON.stringify(metrics));
        await overflow();
        await $("#flowPlayBtn").click();
        assert(!(await toggle.isChecked()));
        await page.selectOption("#versionSelect", "1");
        await off();
        await v1();
        await geometry(page, context + " v1");
        assert(await $("#pastBanner").isVisible());
        assert.equal(
          new URL(page.url()).pathname,
          "/d/" + names[i].slice(0, -8) + "/v/1",
        );
        await page.reload();
        await v1();
        assert(await $("#pastBanner").isVisible());
        await $("#backLatestBtn").click();
        assert(!(await $("#pastBanner").isVisible()));
        await $("#flowPlayBtn").click();
      }
    }
    assert(requests.includes(url + "api/living/live"));
    assert.deepEqual(errors, []);
    assert.deepEqual(external, []);
    console.log(
      width,
      theme,
      "routes",
      routes,
      "playback, highlight, tooltip, diff, v1, SSE OK; mismatched labels/moved nodes/overflow/errors/external 0",
    );
  } finally {
    await page.close();
  }
}
