import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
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
  for (const action of ["check", "simulate", "explain"]) {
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
