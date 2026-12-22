import { readFileSync } from "node:fs";
import { once } from "node:events";
import { execFileSync, spawn } from "node:child_process";
import assert from "node:assert/strict";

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
  const base_source = readFileSync("examples/login-lock-buggy.trustle", "utf8");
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
