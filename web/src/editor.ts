import {
  diagram,
  diagramViewport,
  type Expr,
  type Model,
  type Selection,
  type Step,
} from "./diagram";
import type { Proposal } from "./options";
import { format, localReport, select, save, type Report } from "./transport";
import { bindTemplate, panel } from "./forms";

const el = (id: string) => document.getElementById(id)!;
const span = { line: 1, col: 1 };
function nextId(m: Model, prefix: string) {
  const used = new Set([
    m.id,
    ...[...m.states, ...m.vars, ...m.invariants, ...m.reachables].map(
      (v) => v.id,
    ),
    ...m.transitions.map((t) => t.event),
  ]);
  let i = 1;
  while (used.has(prefix + i)) i++;
  return prefix + i;
}
function download(r: Report) {
  const link = document.createElement("a");
  link.download = r.data.ir.id + ".trustle";
  link.href = URL.createObjectURL(
    new Blob([r.data.source], { type: "text/plain;charset=utf-8" }),
  );
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}

export class Editor {
  active = false;
  private current!: Report;
  private original!: Report;
  private disk!: Report;
  private external?: Report;
  private undo: Report[] = [];
  private selection?: Selection;
  private connecting = false;
  private from?: number;
  private busy = false;
  private pending?: Report;
  private draft = false;

  constructor(
    private display: (
      r: Report,
      p?: Proposal,
      other?: Proposal,
    ) => Promise<void>,
    private message: (text: string) => void,
  ) {}
  get dirty() {
    return this.draft || this.current?.data.source !== this.disk?.data.source;
  }
  async receive(r: Report) {
    if (this.busy) {
      this.pending = r;
      return;
    }
    if (this.disk && r.data.source === this.disk.data.source) {
      this.external = undefined;
      const changed =
        JSON.stringify(this.disk.data.options) !==
        JSON.stringify(r.data.options);
      // Retain object identity on SSE reconnect so the open card stays usable.
      if (!changed) r.data.options = this.disk.data.options;
      this.disk = r;
      if (changed && !this.active && !this.dirty)
        await this.display(this.current);
      this.status();
      return;
    }
    if (this.dirty) {
      this.external = r;
      this.status();
      return;
    }
    await this.load(r);
  }
  get options() {
    if (!this.active && !this.dirty && !this.external)
      return this.disk.data.options;
  }
  compare(base: Report, p?: Proposal, other?: Proposal) {
    if (
      base !== this.current ||
      !this.options ||
      (p && !this.options.options.includes(p))
    )
      return;
    void this.run(() => this.display(base, p, other));
  }
  adopt(base: Report, p: Proposal) {
    if (base !== this.current || !this.options?.options.includes(p)) return;
    void this.run(async () => {
      const remote = this.disk.data.can_save || this.disk.data.can_select;
      const r = remote
        ? await select(p, base.data.source)
        : await localReport(p.source);
      if (!r.data.ir || (remote && r.data.selection?.selected_id !== p.id))
        return this.error(
          r.diagnostics[0]?.summary_ja ?? "採用できませんでした",
        );
      await this.load(r);
      this.message(
        r.data.saved
          ? "採用してファイルに保存しました"
          : "採用しました（共有リンクや .trustle 保存で持ち帰れます）",
      );
    });
  }
  private async load(r: Report) {
    this.disk = this.original = this.current = r;
    this.external = undefined;
    this.undo = [];
    this.draft = false;
    this.clearSelection();
    if (!r.data.ir) this.active = false;
    await this.display(r);
  }
  private clearSelection() {
    this.selection = undefined;
    this.connecting = false;
    this.from = undefined;
  }
  private status() {
    if (!el("dirty")) return;
    el("dirty").textContent = this.draft
      ? "入力中・未反映"
      : this.dirty
        ? "未保存の変更あり"
        : "";
    el("external").hidden = !this.external;
    if (el("save"))
      (el("save") as HTMLButtonElement).disabled =
        !!this.external || !this.dirty || this.draft;
    for (const id of ["download", "share", "feedback"]) {
      const button = el(id) as HTMLButtonElement;
      if (button) button.disabled = this.draft;
    }
  }
  toolbar() {
    return `<h2>状態の流れ <button id="toggle">${this.active ? "試す画面へ戻る" : "図を編集"}</button></h2>
      <div class="edit-status"><small id="dirty"></small>
        <button id="external" hidden>外部で更新されました（読み込む）</button></div>
      ${
        this.active
          ? `<div class="tools">
        <button id="add">＋ 状態を追加</button>
        <button id="connect">→ 矢印を引く</button>
        <button id="undo" ${this.undo.length ? "" : "disabled"}>↶ 編集を戻す</button>
        <button id="restore" ${this.current === this.original ? "disabled" : ""}>最初に戻す</button>
        </div><p id="guide" role="status"></p>`
          : ""
      }`;
  }
  exports() {
    return this.active
      ? `<div class="tools exports">
      ${this.disk.data.can_save ? '<button id="save">ファイルに保存</button>' : ""}
      <button id="download">.trustle を保存</button>
      ${this.dirty && /(^|\s)(#|\/\/)/m.test(this.original.data.source) ? "<small>図から作り直すため、元のコメントや書式は保存されません。</small>" : ""}</div>`
      : "";
  }
  private discard() {
    if (this.draft && !confirm("反映していない入力を破棄しますか？"))
      return false;
    this.draft = false;
    return true;
  }
  private async run(action: () => Promise<void>) {
    if (this.busy) return;
    this.busy = true;
    el("app").inert = true;
    try {
      await action();
    } catch (e) {
      this.error(e instanceof Error ? e.message : "更新できませんでした");
    } finally {
      this.busy = false;
      el("app").inert = false;
      this.status();
      if (this.pending) {
        const update = this.pending;
        this.pending = undefined;
        await this.receive(update).catch(() =>
          this.error("表示を更新できませんでした"),
        );
      }
    }
  }
  private error(text: string) {
    if (el("edit-error")) el("edit-error").textContent = text;
    this.message(text);
  }
  private async change(m: Model, selection?: Selection, expressions?: object) {
    const r = await format(m, expressions);
    if (!r.data.ir) {
      this.error(r.diagnostics[0].summary_ja);
      return;
    }
    if (hasUnsafeInteger(r.data.ir)) {
      return this.error("ブラウザで正確に扱える整数の範囲を超えています。");
    }
    this.undo.push(this.current);
    if (this.undo.length > 50) this.undo.shift();
    this.current = r;
    this.draft = false;
    this.clearSelection();
    this.selection = selection;
    await this.display(r);
    const badge = document.querySelector(".badge");
    if (badge?.textContent && badge.getBoundingClientRect().top < 0)
      this.message(badge.textContent);
  }
  private async persist() {
    const r = await save(this.current.data.source, this.disk.data.source);
    if (!r.data.saved) return this.error(r.diagnostics[0].summary_ja);
    this.disk = r;
    if (this.external?.data.source === r.data.source) this.external = undefined;
    this.message("保存しました");
  }
  mount(trace: Step[], previewing = false) {
    const m = this.current.data.ir;
    this.status();
    el("external").onclick = () => {
      if (
        this.external &&
        confirm("今の編集を破棄して外部の変更を読み込みますか？")
      ) {
        void this.run(() => this.load(this.external!));
      }
    };
    (el("toggle") as HTMLButtonElement).disabled = previewing;
    el("toggle").onclick = () => {
      if (!this.discard()) return;
      if (!this.active && hasUnsafeInteger(m))
        return this.message(
          "大きな整数を正確に扱えないため、この図は編集できません。",
        );
      this.active = !this.active;
      this.clearSelection();
      void this.run(() => this.display(this.current));
    };
    if (!this.active) return;
    el("download").onclick = () => download(this.current);
    if (el("save")) el("save").onclick = () => this.run(() => this.persist());
    el("undo").onclick = () => {
      if (!this.discard()) return;
      this.current = this.undo.pop()!;
      this.clearSelection();
      void this.run(() => this.display(this.current));
    };
    el("restore").onclick = () => {
      if (!this.discard()) return;
      this.undo.push(this.current);
      this.current = this.original;
      this.clearSelection();
      void this.run(() => this.display(this.current));
    };
    el("add").onclick = () => {
      if (!this.discard()) return;
      const next = structuredClone(m);
      const index = next.states.length;
      const id = nextId(m, "state_");
      next.states.push({
        id,
        label: m.states.some((s) => s.label === "新しい状態")
          ? "新しい状態 " + id.slice(6)
          : "新しい状態",
        terminal: false,
        span,
      });
      void this.run(() => this.change(next, { kind: "state", index }));
    };
    el("connect").onclick = () => {
      if (!this.discard()) return;
      const start = !this.connecting;
      this.clearSelection();
      this.connecting = start;
      draw();
    };
    const choose = (selection?: Selection) => {
      if (!this.discard()) return;
      if (this.connecting && selection) {
        if (selection.kind !== "state")
          return this.message("状態を選んでください");
        const state = m.states[selection.index];
        if (this.from === undefined) {
          if (state.terminal) {
            el("guide").textContent =
              "終了状態からは矢印を引けません（終了を外すと引けます）";
            return;
          }
          this.from = selection.index;
          this.selection = selection;
          draw();
          return;
        }
        const next = structuredClone(m);
        const index = next.transitions.length;
        next.transitions.push({
          event: nextId(m, "event_"),
          label: "新しい操作",
          from: m.states[this.from].id,
          to: state.id,
          guard: null,
          effects: [],
          span,
        });
        void this.run(() => this.change(next, { kind: "edge", index }));
        return;
      }
      this.clearSelection();
      this.selection = selection;
      draw();
      if (
        selection &&
        (selection.kind === "rule" || matchMedia("(max-width:850px)").matches)
      )
        el("controls").scrollIntoView({ block: "nearest" });
    };
    const drawDiagram = () => {
      el("chart").innerHTML = diagram(m, trace, m.initial, {
        selection: this.selection,
      });
      document
        .querySelectorAll<HTMLElement>("[data-state],[data-edge],[data-rule]")
        .forEach((node) => {
          node.onclick = () => {
            const kind =
              node.dataset.state !== undefined
                ? "state"
                : node.dataset.edge !== undefined
                  ? "edge"
                  : "rule";
            choose({ kind, index: Number(node.dataset[kind]) });
          };
        });
    };
    const draw = () => {
      this.status();
      el("connect").textContent = this.connecting
        ? "キャンセル"
        : "→ 矢印を引く";
      el("guide").textContent = !this.connecting
        ? ""
        : this.from === undefined
          ? "出発元の状態を選んでください"
          : "行き先の状態を選んでください";
      el("controls").innerHTML = panel(
        m,
        this.connecting ? undefined : this.selection,
      );
      drawDiagram();
      if (this.selection && !this.connecting) {
        el("deselect").onclick = () => choose();
        this.bindForm(m, this.selection);
      }
    };
    document
      .querySelectorAll<HTMLButtonElement>("[data-delete-rule]")
      .forEach((btn) => {
        btn.onclick = () => {
          if (!this.discard()) return;
          const next = structuredClone(m);
          next.invariants.splice(Number(btn.dataset.deleteRule), 1);
          void this.run(() => this.change(next));
        };
      });
    draw();
    diagramViewport.onchange = drawDiagram;
  }
  private bindForm(m: Model, selection: Selection) {
    const { kind, index } = selection;
    const form = el("fields") as HTMLFormElement;
    bindTemplate(m);
    form.oninput = () => {
      this.draft = true;
      this.status();
    };
    form.onchange = (e) => {
      const field = e.target as HTMLInputElement;
      if (
        field.name &&
        (field.type === "checkbox" || field.tagName === "SELECT")
      )
        form.requestSubmit();
    };
    form.onsubmit = (e) => {
      e.preventDefault();
      const data = new FormData(form);
      const read = (name: string) => String(data.get(name) ?? "").trim();
      const label = String(data.get("label") ?? "");
      if (!label.trim()) return this.error("名前を入力してください");
      const next = structuredClone(m);
      let expressions: object | undefined;
      if (kind === "state") {
        const s = next.states[index];
        s.label = label;
        if (data.has("initial")) next.initial = s.id;
        s.terminal = data.has("terminal");
      } else if (kind === "edge") {
        Object.assign(next.transitions[index], {
          label,
          from: read("from"),
          to: read("to"),
        });
        const effects = m.vars
          .map((v, i) => [v.id, read("effect" + i)])
          .filter(([, value]) => value);
        expressions = { transition: index, guard: read("guard"), effects };
      } else {
        if (!next.invariants[index])
          next.invariants.push({
            id: nextId(m, "rule_"),
            label,
            expr: { bool: true },
            span,
          });
        next.invariants[index].label = label;
        expressions = { invariant: index, expr: read("expr") };
      }
      void this.run(() => this.change(next, selection, expressions));
    };
    if (el("remove"))
      el("remove").onclick = () => {
        if (!this.discard()) return;
        const next = structuredClone(m);
        if (kind === "state") {
          const s = next.states[index];
          if (m.initial === s.id || m.states.length === 1) return;
          const references = [...m.invariants, ...m.reachables].filter((rule) =>
            refersTo(rule.expr, s.id),
          );
          if (references.length) {
            return this.error(
              "この状態は約束・到達目標「" +
                references.map((rule) => rule.label).join("」「") +
                "」で使われています。先に参照先を変更してください。",
            );
          }
          next.states.splice(index, 1);
          next.transitions = next.transitions.filter(
            (t) => t.from !== s.id && t.to !== s.id,
          );
        } else next.transitions.splice(index, 1);
        void this.run(() => this.change(next));
      };
  }
}

function hasUnsafeInteger(value: unknown): boolean {
  if (typeof value === "number") return !Number.isSafeInteger(value);
  return (
    !!value &&
    typeof value === "object" &&
    Object.values(value).some(hasUnsafeInteger)
  );
}

function refersTo(expr: Expr, id: string): boolean {
  if ("state" in expr) return expr.state === id;
  if ("arg" in expr) return refersTo(expr.arg, id);
  return (
    "left" in expr && (refersTo(expr.left, id) || refersTo(expr.right, id))
  );
}
