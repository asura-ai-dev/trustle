import { t } from "./i18n";
import { diagnostic } from "./report";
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
      steps?: Step[],
    ) => Promise<void>,
    private message: (text: string) => void,
  ) {}
  get dirty() {
    return this.draft || this.current?.data.source !== this.disk?.data.source;
  }
  async receive(r: Report, steps?: Step[]) {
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
    await this.load(r, steps);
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
          r.diagnostics[0]
            ? diagnostic(r.diagnostics[0])
            : t("採用できませんでした", "Could not adopt this option."),
        );
      await this.load(r);
      this.message(
        r.data.saved
          ? t(
              "採用してファイルに保存しました",
              "Option adopted and saved to the file.",
            )
          : t(
              "採用しました（共有リンクや .trustle 保存で持ち帰れます）",
              "Option adopted. Copy a link or download the .trustle file to keep it.",
            ),
      );
    });
  }
  private async load(r: Report, steps?: Step[]) {
    this.disk = this.original = this.current = r;
    this.external = undefined;
    this.undo = [];
    this.draft = false;
    this.clearSelection();
    if (!r.data.ir) this.active = false;
    await this.display(r, undefined, undefined, steps);
  }
  private clearSelection() {
    this.selection = undefined;
    this.connecting = false;
    this.from = undefined;
  }
  private status() {
    if (!el("dirty")) return;
    el("dirty").textContent = this.draft
      ? t("入力中・未反映", "Unapplied edits")
      : this.dirty
        ? t("未保存の変更あり", "Unsaved changes")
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
    return `<h2>${t(`状態の流れ`, `State diagram`)} <button id="toggle">${this.active ? t("試す画面へ戻る", "Back to simulation") : t("図を編集", "Edit diagram")}</button></h2>
      <div class="edit-status"><small id="dirty"></small>
        <button id="external" hidden>${t(`外部で更新されました（読み込む）`, `File changed externally. Reload`)}</button></div>
      ${
        this.active
          ? `<div class="tools">
        <button id="add">${t(`＋ 状態を追加`, `+ Add state`)}</button>
        <button id="connect">${t("→ 矢印を引く", "→ Draw arrow")}</button>
        <button id="undo" ${this.undo.length ? "" : "disabled"}>${t(`↶ 編集を戻す`, `↶ Undo`)}</button>
        <button id="restore" ${this.current === this.original ? "disabled" : ""}>${t(`最初に戻す`, `Restore original`)}</button>
        </div><p id="guide" role="status"></p>`
          : ""
      }`;
  }
  exports() {
    return this.active
      ? `<div class="tools exports">
      ${this.disk.data.can_save ? t('<button id="save">ファイルに保存</button>', '<button id="save">Save to file</button>') : ""}
      <button id="download">${t(`.trustle を保存`, `Download .trustle`)}</button>
      ${this.dirty && /(^|\s)(#|\/\/)/m.test(this.original.data.source) ? t("<small>図から作り直すため、元のコメントや書式は保存されません。</small>", "<small>Rebuilding from the diagram discards the original comments and formatting.</small>") : ""}</div>`
      : "";
  }
  private discard() {
    if (
      this.draft &&
      !confirm(
        t("反映していない入力を破棄しますか？", "Discard unapplied edits?"),
      )
    )
      return false;
    this.draft = false;
    return true;
  }
  private async run(action: () => Promise<void>) {
    if (this.busy) return;
    const lang = el("langBtn") as HTMLButtonElement;
    lang.disabled = true;
    this.busy = true;
    el("app").inert = true;
    try {
      await action();
    } catch (e) {
      this.error(
        e instanceof Error
          ? e.message
          : t("更新できませんでした", "Could not update the design."),
      );
    } finally {
      lang.disabled = false;
      this.busy = false;
      el("app").inert = false;
      this.status();
      if (this.pending) {
        const update = this.pending;
        this.pending = undefined;
        await this.receive(update).catch(() =>
          this.error(
            t("表示を更新できませんでした", "Could not refresh the view."),
          ),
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
      this.error(diagnostic(r.diagnostics[0]));
      return;
    }
    if (hasUnsafeInteger(r.data.ir)) {
      return this.error(
        t(
          "ブラウザで正確に扱える整数の範囲を超えています。",
          "An integer exceeds the range this browser can represent accurately.",
        ),
      );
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
    if (!r.data.saved) return this.error(diagnostic(r.diagnostics[0]));
    this.disk = r;
    if (this.external?.data.source === r.data.source) this.external = undefined;
    this.message(t("保存しました", "Saved"));
  }
  mount(trace: Step[], previewing = false) {
    const m = this.current.data.ir;
    this.status();
    el("external").onclick = () => {
      if (
        this.external &&
        confirm(
          t(
            "今の編集を破棄して外部の変更を読み込みますか？",
            "Discard your edits and load the changes from disk?",
          ),
        )
      ) {
        void this.run(() => this.load(this.external!));
      }
    };
    (el("toggle") as HTMLButtonElement).disabled = previewing;
    el("toggle").onclick = () => {
      if (!this.discard()) return;
      if (!this.active && hasUnsafeInteger(m))
        return this.message(
          t(
            "大きな整数を正確に扱えないため、この図は編集できません。",
            "This diagram contains integers too large to edit accurately in this browser.",
          ),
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
        label: m.states.some((s) => s.label === t("新しい状態", "New state"))
          ? t("新しい状態 ", "New state ") + id.slice(6)
          : t("新しい状態", "New state"),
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
          return this.message(t("状態を選んでください", "Select a state."));
        const state = m.states[selection.index];
        if (this.from === undefined) {
          if (state.terminal) {
            el("guide").textContent = t(
              "終了状態からは矢印を引けません（終了を外すと引けます）",
              "Clear the terminal flag before drawing an outgoing arrow.",
            );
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
          label: t("新しい操作", "New action"),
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
        ? t("キャンセル", "Cancel")
        : t("→ 矢印を引く", "→ Draw arrow");
      el("guide").textContent = !this.connecting
        ? ""
        : this.from === undefined
          ? t("出発元の状態を選んでください", "Select the starting state.")
          : t("行き先の状態を選んでください", "Select the destination state.");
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
      if (!label.trim())
        return this.error(t("名前を入力してください", "Enter a name."));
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
              t("この状態は約束・到達目標「", "This state is referenced by “") +
                references.map((rule) => rule.label).join(t("」「", "”, “")) +
                t(
                  "」で使われています。先に参照先を変更してください。",
                  "”. Update those references first.",
                ),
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
