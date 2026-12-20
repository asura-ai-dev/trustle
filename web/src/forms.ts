import { esc, type Expr, type Model, type Selection } from "./diagram";

const tokens: Record<string, string> = {
  add: "+",
  sub: "-",
  eq: "==",
  ne: "!=",
  lt: "<",
  le: "<=",
  gt: ">",
  ge: ">=",
  and: "&&",
  or: "||",
  implies: "=>",
};
function expression(e?: Expr | null): string {
  if (!e) return "";
  if ("int" in e) return String(e.int);
  if ("bool" in e) return String(e.bool);
  if ("var" in e) return e.var;
  if ("state" in e) return e.state;
  if ("arg" in e) return "!" + expression(e.arg);
  return `(${expression(e.left)} ${tokens[e.op]} ${expression(e.right)})`;
}
function options(items: Model["states"] | Model["vars"], selected?: string) {
  return items
    .map(
      (s) =>
        `<option value="${esc(s.id)}" ${s.id === selected ? "selected" : ""}>${esc(s.label)}</option>`,
    )
    .join("");
}
const label = (name: string, value: string) =>
  `<label>${name}<input name="label" required value="${esc(value)}"></label>`;
function reference(m: Model) {
  return `<details><summary>式で使える名前と書き方</summary>
    ${[...m.states, ...m.vars].map((s) => `<div>${esc(s.label)}　<code>${esc(s.id)}</code></div>`).join("")}
    <p>現在の状態は <code>state == ${esc(m.initial)}</code> のように書きます。等しいときは ==、違うときは !=、かつは &amp;&amp;、またはは ||、ならばは =&gt; です。</p></details>`;
}
function template(m: Model) {
  if (!m.vars.length) return "";
  return `<details id="simple"><summary>かんたんに式を作る</summary>
    <label>約束の形<select id="pattern"><option>この状態のとき、変数がこの値になる</option><option>変数がこの値のとき、この状態にならない</option></select></label>
    <label>状態<select id="rule-state">${options(m.states)}</select></label>
    <label>変数<select id="rule-var">${options(m.vars)}</select></label>
    <label>値<span id="rule-value"></span></label>
    <button type="button" id="compose">式に入れる</button>
  </details>`;
}
export function bindTemplate(m: Model) {
  const variable = document.querySelector<HTMLSelectElement>("#rule-var");
  if (!variable) return;
  function values() {
    const v = m.vars[variable!.selectedIndex];
    document.querySelector("#rule-value")!.innerHTML =
      v.kind === "bool"
        ? '<select id="value"><option value="true">はい</option><option value="false">いいえ</option></select>'
        : `<input id="value" type="number" min="${v.min}" max="${v.max}" value="${v.min}">`;
  }
  variable.onchange = values;
  values();
  document.getElementById("compose")!.onclick = () => {
    const value = document.querySelector<HTMLInputElement>("#value")!;
    if (!value.value || !value.reportValidity()) return;
    const state =
      document.querySelector<HTMLSelectElement>("#rule-state")!.value;
    const condition = `${variable.value} == ${value.value}`;
    const field = document.querySelector<HTMLInputElement>("[name=expr]")!;
    field.value =
      document.querySelector<HTMLSelectElement>("#pattern")!.selectedIndex === 0
        ? `state == ${state} => ${condition}`
        : `${condition} => state != ${state}`;
    field.dispatchEvent(new Event("input", { bubbles: true }));
    field.focus();
  };
}
function fields(m: Model, { kind, index }: Selection) {
  if (kind === "state") {
    const s = m.states[index];
    const initial = m.initial === s.id;
    const outgoing = m.transitions.some((t) => t.from === s.id);
    const related = m.transitions.filter(
      (t) => t.from === s.id || t.to === s.id,
    ).length;
    return `${label("状態名", s.label)}
      <label><input type="checkbox" name="initial" ${initial ? "checked disabled" : ""}>初期状態にする</label>
      <label><input type="checkbox" name="terminal" ${s.terminal ? "checked" : ""} ${outgoing ? "disabled" : ""}>終了状態にする</label>
      ${outgoing ? "<small>終了にするには、先にこの状態から出る矢印を削除・移動してください。</small>" : ""}
      <button>変更を反映</button>
      <button type="button" id="remove" ${initial ? "disabled" : ""}>この状態を削除</button>
      <small>${initial ? "削除するには、別の状態を初期状態にしてください。" : `つながっている矢印も一緒に削除します（${related}件）。`}</small>`;
  }
  if (kind === "edge") {
    const t = m.transitions[index];
    return `${label("操作名", t.label)}
      <label>出発元<select name="from">${options(
        m.states.filter((s) => !s.terminal),
        t.from,
      )}</select></label>
      <label>行き先<select name="to">${options(m.states, t.to)}</select></label>
      <label>発動条件（when）<input name="guard" value="${esc(expression(t.guard))}" placeholder="空欄ならいつでも"></label>
      ${m.vars.length ? "<strong>変数の変化（do）</strong>" : ""}
      ${m.vars.map((v, i) => `<label>${esc(v.label)}（${esc(v.id)}）<input name="effect${i}" placeholder="空欄なら変えない" value="${esc(expression(t.effects.find((a) => a.var === v.id)?.expr))}"></label>`).join("")}
      ${reference(m)}
      <button>変更を反映</button>
      <button type="button" id="remove">この操作を削除</button>`;
  }
  const rule = m.invariants[index];
  return `${label("約束の名前", rule?.label ?? "新しい約束")}
    ${template(m)}
    <label>守る約束の式（invariant）<input name="expr" required value="${esc(expression(rule?.expr))}"></label>
    ${reference(m)}
    <button>${rule ? "変更を反映" : "約束を追加"}</button>`;
}
export function panel(m: Model, selection?: Selection) {
  const name = (id: string) => esc(m.states.find((s) => s.id === id)!.label);
  return `<h2>図を編集する ${selection ? '<button id="deselect">一覧へ</button>' : ""}</h2>
    <p role="alert" id="edit-error"></p>
    ${
      selection
        ? `<form id="fields">${fields(m, selection)}</form>`
        : `
      <p>図の状態や矢印をクリックして編集できます。</p>
      <h3>状態</h3><div class="choices">
      ${m.states.map((s, i) => `<button data-state="${i}">${esc(s.label)}${s.terminal ? "（終了）" : ""}</button>`).join("")}</div>
      <h3>操作</h3><div class="choices">
      ${m.transitions.map((t, i) => `<button data-edge="${i}">${esc(t.label)}<small>${name(t.from)} → ${name(t.to)}</small></button>`).join("")}</div>`
    }`;
}
