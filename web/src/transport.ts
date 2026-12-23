import { t } from "./i18n";
import englishDemo from "../../examples/login-lock-buggy.en.trustle?raw";
import demo from "../../examples/login-lock-buggy.trustle?raw";
import type { Step, Model } from "./diagram";
import type { OptionSet, Proposal } from "./options";
export type Diagnostic = {
  code: string;
  summary_en?: string;
  span?: { line: number; col: number };
  summary_ja: string;
  severity: string;
  trace?: Step[];
  invariant_id?: string;
};
export type Report = {
  ok: boolean;
  status: string;
  data: {
    source: string;
    demo?: boolean;
    can_save?: boolean;
    can_select?: boolean;
    selection?: { selected_id: string };
    options?: OptionSet;
    saved?: boolean;
    ir: Model;
    states_checked: number;
    steps: Step[];
    lines: string[];
  };
  diagnostics: Diagnostic[];
  verified: string[];
  not_verified: string[];
};
type Wasm = {
  memory: WebAssembly.Memory;
  reserve: (n: number) => number;
  execute: () => number;
  result: () => number;
};
let wasm: Wasm | undefined;
export async function request(
  action: string,
  source: string,
  events: string[] = [],
): Promise<Report> {
  return send(action, { source, events });
}
export function format(ir: Model, expressions?: object) {
  return send("format", { ir, expressions });
}
export function save(source: string, base_source: string) {
  return send("save", { source, base_source });
}
export function select(p: Proposal, base_source: string) {
  return send("options/select", {
    option_id: p.id,
    option_source: p.source,
    base_source,
  });
}
export async function localReport(source: string) {
  const report = await request("check", source);
  report.data.source = source;
  if (report.diagnostics.some((d) => d.code === "E101")) {
    const result = await send<{ ok: boolean; data: OptionSet }>("suggest", {
      source,
    });
    if (result.ok && result.data.options.length)
      report.data.options = result.data;
  }
  return report;
}
async function send<T = Report>(action: string, payload: object): Promise<T> {
  const body = JSON.stringify({ action, ...payload });
  if (wasm) {
    const input = new TextEncoder().encode(body);
    const ptr = wasm.reserve(input.length);
    new Uint8Array(wasm.memory.buffer, ptr, input.length).set(input);
    const len = wasm.execute();
    return JSON.parse(
      new TextDecoder().decode(
        new Uint8Array(wasm.memory.buffer, wasm.result(), len),
      ),
    );
  }
  const r = await fetch("./api/" + action, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body,
  });
  if (!r.ok)
    throw Error(
      t(
        "設計を確認できませんでした。接続を確認してください。",
        "Could not check the design. Check your connection.",
      ),
    );
  return r.json();
}
const shareLimit = 256 * 1024;
export class ShareTooLarge extends Error {
  constructor() {
    super(
      t(
        "共有できる設計の上限（256 KiB）を超えています。",
        "The design exceeds the 256 KiB sharing limit.",
      ),
    );
  }
}
export async function share(source: string) {
  const blob = new Blob([source]);
  if (blob.size > shareLimit) throw new ShareTooLarge();
  const stream = blob.stream().pipeThrough(new CompressionStream("gzip"));
  const bytes = new Uint8Array(await new Response(stream).arrayBuffer());
  const data = btoa(Array.from(bytes, (v) => String.fromCharCode(v)).join(""))
    .replaceAll("+", "-")
    .replaceAll("/", "_")
    .replace(/=+$/, "");
  return location.href.split("#")[0] + "#s=" + data;
}
async function unpack(data: string) {
  const bytes = Uint8Array.from(
    atob(data.replaceAll("-", "+").replaceAll("_", "/")),
    (c) => c.charCodeAt(0),
  );
  const stream = new Blob([bytes])
    .stream()
    .pipeThrough(new DecompressionStream("gzip"));
  const reader = stream.getReader();
  const buffer = new Uint8Array(shareLimit);
  let size = 0;
  while (true) {
    const { done, value } = await reader.read();
    if (done) break;
    if (size + value.length > shareLimit) {
      await reader.cancel();
      throw new ShareTooLarge();
    }
    buffer.set(value, size);
    size += value.length;
  }
  return new TextDecoder("utf-8", { fatal: true }).decode(
    buffer.subarray(0, size),
  );
}
export async function connect(show: (r: Report, demoEn?: Report) => void) {
  const mode = document.querySelector("#mode")!;
  const setMode = (ja: string, en: string) => {
    mode.setAttribute("data-ja", ja);
    mode.setAttribute("data-en", en);
    mode.textContent = t(ja, en);
  };
  const hash = new URLSearchParams(location.hash.slice(1)).get("s");
  if (import.meta.env.MODE === "static") {
    const r = await fetch("./trustle_wasm.wasm");
    wasm = (await WebAssembly.instantiate(await r.arrayBuffer())).instance
      .exports as unknown as Wasm;
  }
  if (hash || wasm) {
    if (hash) setMode("共有された設計", "Shared design");
    else setMode("ブラウザで確認中", "In browser");
    if (hash) show(await localReport(await unpack(hash)));
    else show(await localReport(demo), await localReport(englishDemo));
  } else {
    const live = new EventSource("./api/live");
    let generation = 0;
    let demoSource: string | undefined;
    live.onmessage = async (e) => {
      setMode("接続中", "Connected");
      const next: Report = JSON.parse(e.data);
      const id = ++generation;
      if (!next.data.demo) {
        demoSource = undefined;
        return show(next);
      }
      // A reconnect repeats the same sample, even if the editor changed language.
      if (next.data.source === demoSource) return;
      // The native sample omits the last, unsafe password-reset action.
      const safe = englishDemo.split("on reset_password ")[0];
      const en = await localReport(safe).catch(() => undefined);
      if (id === generation) {
        if (en) demoSource = next.data.source;
        show(next, en);
      }
    };
    live.onerror = () => {
      setMode("再接続しています…", "Reconnecting…");
    };
  }
}
