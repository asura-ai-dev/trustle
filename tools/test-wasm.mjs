import { createRequire } from "node:module";
import { createServer } from "node:http";
import { gzipSync } from "node:zlib";
import { matrix } from "./test-i18n.mjs";
import { readFileSync } from "node:fs";
import { once } from "node:events";
import { execFileSync, spawn } from "node:child_process";
import assert from "node:assert/strict";

const { chromium } = createRequire(import.meta.url)("playwright");
const { instance } = await WebAssembly.instantiate(
  readFileSync("web/dist-static/trustle_wasm.wasm"),
);
const w = instance.exports;
function run(query) {
  const input = Buffer.from(JSON.stringify(query));
  const ptr = w.reserve(input.length);
  new Uint8Array(w.memory.buffer, ptr, input.length).set(input);
  const len = w.execute();
  return JSON.parse(Buffer.from(w.memory.buffer, w.result(), len).toString());
}

for (const query of [null, [], 42, {}, { source: false }]) {
  const report = run(query);
  assert.equal(report.ok, false);
  assert.equal(report.diagnostics[0].code, "CONFIG");
  console.log(JSON.stringify(query), "CONFIG OK");
}
for (const name of ["login-lock", "login-lock-buggy"]) {
  const file = "examples/" + name + ".trustle";
  const source = readFileSync(file, "utf8");
  for (const action of ["check", "simulate", "explain", "suggest"]) {
    const events =
      action === "simulate"
        ? ["password_ng", "password_ng", "password_ng_lock"]
        : [];
    const wasm = run({ source, action, events });
    let native;
    try {
      native = execFileSync("target/debug/trustle", [
        action,
        file,
        "--json",
        ...(events.length ? ["--events", events.join(",")] : []),
      ]);
    } catch (e) {
      if (e.status !== 1 || action !== "check" || name !== "login-lock-buggy")
        throw e;
      native = e.stdout;
    }
    assert.deepEqual(wasm, JSON.parse(native));
    console.log(name, action, "OK");
  }
}

const ir = run({
  source: readFileSync("examples/login-lock-buggy.trustle", "utf8"),
}).data.ir;
const formatted = run({ action: "format", ir });
const { source } = formatted.data;
delete formatted.data.source;
assert.deepEqual(formatted, run({ action: "check", source }));
assert.equal(formatted.diagnostics[0].code, "E101");
ir.transitions.at(-1).to = "logged_out";
assert.equal(run({ action: "format", ir }).ok, true);
for (const extra of [
  { ir: {} },
  { max_depth: 10001 },
  { ir: "x".repeat(262145) },
])
  assert.equal(
    run({ action: "format", ir, ...extra }).diagnostics[0].code,
    "CONFIG",
  );
ir.states[0].terminal = true;
assert.equal(run({ action: "format", ir }).diagnostics[0].code, "E001");
console.log("format OK");

const server = spawn("target/debug/trustle", ["serve", "--port", "0"]);
try {
  const [line] = await once(server.stdout, "data");
  const url = line.toString().trim();
  const sampleBrowser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
  });
  try {
    await checkSample(sampleBrowser, url);
    await checkDemoReconnect(sampleBrowser, url);
  } finally {
    await sampleBrowser.close();
  }
  const base_source = readFileSync("examples/login-lock-buggy.trustle", "utf8");
  for (const [expr, ja, en] of [
    ["nope", "未定義の変数「nope」", 'Undefined variable "nope"'],
    ["(true", "「)」が必要です", 'Expected ")"'],
    ["1", "式の型が違います。Bool が必要です", "Expected Bool, found Int"],
  ]) {
    for (const query of [
      { action: "check", source: base_source + `\ninvariant bad "Bad": ${expr}` },
      {
        action: "format",
        ir: run({ source: base_source }).data.ir,
        expressions: { invariant: 0, expr },
      },
    ]) {
      const native = await fetch(url + "/api/" + query.action, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(query),
      });
      const wasm = run(query);
      assert.deepEqual(wasm, await native.json());
      const d = wasm.diagnostics[0];
      assert.equal(d.code, "E001");
      assert.equal(
        d.summary_ja,
        (query.action === "format" ? "守る約束の式を確認してください。" : "") + ja,
      );
      assert(d.summary_en.includes(en));
    }
  }
  console.log("E001 syntax, names and types HTTP / WASM OK");
  const enriched = base_source.replace(
    '"未ログイン"',
    '"未ログイン" note "開始" files ["src/main.rs"]',
  );
  const query = { action: "format", ir: run({ source: enriched }).data.ir };
  const nativeFormat = await fetch(url + "/api/format", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(query),
  });
  const result = run(query);
  assert.deepEqual(result, await nativeFormat.json());
  assert.equal(result.data.ir.states[0].note, "開始");
  assert.deepEqual(result.data.ir.states[0].files, ["src/main.rs"]);
  const options = run({ action: "suggest", source: base_source }).data.options;
  assert.equal(options.length, 2);
  options[0].source = options[0].source.replace(
    '"未ログイン"',
    '"未ログイン" note "開始" files ["src/main.rs"]',
  );
  for (const extra of [
    {},
    {
      base_source: base_source + '\nreachable extra "目標": fail_count > 3',
      options: [
        { id: "remove", title: "目標を削除", source: base_source },
        {
          id: "relax",
          title: "目標を緩和して変数を追加",
          source:
            base_source +
            '\nreachable extra "目標": fail_count > 2\nvar flag: bool = false "確認済み"',
        },
      ],
    },
    { max_states: 1 },
    { max_depth: 10001 },
    { options: [] },
    { options: [{ id: "a", title: "案", source: "bad" }] },
  ]) {
    const query = {
      action: "evaluate_options",
      base_source,
      question: "どの案にしますか？",
      options,
      ...extra,
    };
    const native = await fetch(url + "/api/evaluate_options", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(query),
    });
    const wasm = run(query);
    assert.deepEqual(wasm, await native.json());
    const posted = await fetch(url + "/api/options", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(query),
    });
    const registration = await posted.json();
    const snapshot = run({ ...query, action: "options" });
    if (!wasm.ok) {
      assert.deepEqual(snapshot, registration);
      continue;
    }
    assert.deepEqual(registration.data.options_set, wasm.data);
    assert.deepEqual(
      snapshot,
      await (await fetch(url + "/api/options")).json(),
    );
    const [first, second] = wasm.data.options;
    assert.deepEqual(Object.keys(first.vs_options), [second.id]);
    assert.deepEqual(Object.keys(second.vs_options), [first.id]);
    if (extra.options) {
      assert.deepEqual(second.vs_options[first.id].added_vars, ["flag"]);
      assert.deepEqual(first.vs_options[second.id].removed_vars, ["flag"]);
    } else {
      assert.deepEqual(first.diff.changed_states, ["logged_out"]);
      assert.deepEqual(second.vs_options[first.id].changed_states, [
        "logged_out",
      ]);
      assert.deepEqual(first.check.ir.states[0].files, ["src/main.rs"]);
      assert.equal(
        second.vs_options[first.id].added_transitions[0].event,
        "reset_password",
      );
    }
  }
  console.log("evaluate_options and /api/options HTTP / WASM OK");
} finally {
  const done = once(server, "exit");
  server.kill();
  await done;
}

// Exercise the bundled WebAssembly build over HTTP and the native SSE server.
const file = "examples/login-lock-buggy.en.trustle";
const english = readFileSync(file, "utf8");
const staticServer = createServer((req, res) => {
  const path =
    new URL(req.url, "http://localhost").pathname.slice(1) || "index.html";
  const mime = {
    "index.html": "text/html",
    "app.js": "text/javascript",
    "app.css": "text/css",
    "trustle_wasm.wasm": "application/wasm",
  };
  if (!Object.hasOwn(mime, path)) {
    res.writeHead(404).end();
    return;
  }
  res.writeHead(200, { "Content-Type": mime[path] });
  res.end(readFileSync("web/dist-static/" + path));
});
const native = spawn("target/debug/trustle", ["serve", file, "--port", "0"]);
let browser;
try {
  const [line] = await once(native.stdout, "data", {
    signal: AbortSignal.timeout(10000),
  });
  staticServer.listen(0, "127.0.0.1");
  await once(staticServer, "listening");
  browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
  });
  const nativeUrl = line.toString().trim();
  await checkReplay(browser, nativeUrl);
  await matrix(browser, nativeUrl, "serve");
  const url = "http://127.0.0.1:" + staticServer.address().port + "/";
  await checkSample(browser, url);
  await checkReplay(browser, url);
  await checkSharedDesign(browser, url);
  await matrix(
    browser,
    url + "#s=" + gzipSync(english).toString("base64url"),
    "wasm",
  );
} finally {
  await browser?.close();
  staticServer.close();
  if (native.exitCode === null && native.signalCode === null) {
    const done = once(native, "exit");
    native.kill();
    await done;
  }
}

async function checkSample(browser, url) {
  const page = await browser.newPage({ locale: "ja-JP", colorScheme: "light" });
  try {
    await page.goto(url + "?lang=ja");
    await page.locator("#toggle").waitFor();
    await page.click("#langBtn");
    await page.waitForFunction(
      () => document.querySelector("h1")?.textContent.startsWith("Sign-in"),
      undefined,
      { timeout: 5000 },
    );
    assert.doesNotMatch(
      await page.locator("body").innerText(),
      /[ぁ-んァ-ヶ一-龥]/,
    );
    await page.click("#themeBtn");
    assert.equal(await page.locator("html").getAttribute("data-theme"), "dark");
  } finally {
    await page.close();
  }
}

async function checkReplay(browser, url) {
  const page = await browser.newPage();
  page.setDefaultTimeout(6000);
  try {
    await page.goto(url + "?lang=en");
    await page.click("#play");
    await page.locator("#play", { hasText: "Playing 1 /" }).waitFor();
    await page.click("#langBtn");
    await page.locator("[data-choice]:enabled").first().waitFor();
    assert.equal(await page.locator("#controls small").innerText(), "1 手目");
    assert.equal(await page.locator("#play").innerText(), "▶　抜け道を再生");
    assert.equal(await page.locator("[data-choice]:enabled").count(), 2);
    await page.click('[data-choice="1"]');
    await page.locator("#controls small", { hasText: "2 手目" }).waitFor();
    console.log("Replay stops at the current step with enabled actions OK");
  } finally {
    await page.close();
  }
}

async function checkSharedDesign(browser, url) {
  const page = await browser.newPage();
  page.setDefaultTimeout(6000);
  const open = (source) =>
    page.goto(url + "?lang=en#s=" + gzipSync(source).toString("base64url"));
  try {
    await open(english + '\ninvariant bad "Bad": nope');
    await page.getByText('Undefined variable "nope"').waitFor();
    await page.click("#langBtn");
    await page.getByText("未定義の変数「nope」", { exact: true }).waitFor();
    await open(`model request "Request"
states { a "Draft", b "Waiting for approval", c "Approved and paid out", d "Done" }
initial a
on submit "Submit" from a -> b
on pay "Pay" from b -> c
on close "Close" from c -> d
invariant valid "Valid": state != d`);
    for (const width of [1100, 390]) {
      await page.setViewportSize({ width, height: 900 });
      await page.locator("#chart .grid-map").waitFor();
      await page.waitForFunction(
        (w) => document.querySelector("#chart svg")?.viewBox.baseVal.width === w,
        width === 390 ? 390 : 1000,
      );
      for (const label of ["Waiting for approval", "Approved and paid out"]) {
        const node = page.locator(`#chart [data-tip][aria-label^="${label}"]`);
        const aria = await node.getAttribute("aria-label");
        assert(aria.startsWith(label + ", "));
        assert(!aria.includes("、"));
        const rows = await node
          .locator("text")
          .first()
          .locator("tspan")
          .allTextContents();
        assert.equal(rows.join(" "), label);
        assert(
          await node.evaluate(
            (g) =>
              g.querySelector("text").getBBox().width <=
              g.querySelector("rect").width.baseVal.value,
          ),
        );
      }
    }
    console.log("English error detail, state wrapping and ARIA separators OK");
  } finally {
    await page.close();
  }
}

async function checkDemoReconnect(browser, url) {
  const page = await browser.newPage();
  page.setDefaultTimeout(6000);
  try {
    await page.addInitScript(() => {
      window.EventSource = class extends EventSource {
        constructor(...args) {
          super(...args);
          window.live = this;
        }
      };
    });
    await page.goto(url + "?lang=en");
    await page.click("#toggle");
    await page.locator('button[data-state="0"]').first().click();
    await page.fill('#fields [name="label"]', "Edited locally");
    await page.locator("#fields button").first().click();
    await page.locator("#dirty", { hasText: "Unsaved changes" }).waitFor();
    await page.click("#langBtn");
    // Reopen the actual stream and wait for the app to handle its first snapshot.
    await page.evaluate(async () => {
      const old = window.live;
      old.close();
      const next = new EventSource(old.url);
      await new Promise((resolve, reject) => {
        next.onerror = () => reject(new Error("SSE reconnect failed"));
        next.onmessage = async (e) => {
          await old.onmessage(e);
          resolve();
        };
      });
      next.close();
    });
    assert.equal(await page.locator("#external").isHidden(), true);
    assert.equal(await page.locator("#dirty").innerText(), "未保存の変更あり");
    assert.equal(
      await page.inputValue('#fields [name="label"]'),
      "Edited locally",
    );
    console.log("Edited demo survives language switch and SSE reconnect OK");
  } finally {
    await page.close();
  }
}
