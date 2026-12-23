import { t as tr, count } from "./i18n";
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
  return `<details><summary>${tr(`式で使える名前と書き方`, `Expression reference`)}</summary>
    ${[...m.states, ...m.vars].map((s) => `<div>${esc(s.label)}　<code>${esc(s.id)}</code></div>`).join("")}
    <p>${tr(`現在の状態は `, `Check the current state with `)}<code>state == ${esc(m.initial)}</code>${tr(" のように書きます。等しいときは ==、違うときは !=、かつは &amp;&amp;、またはは ||、ならばは =&gt; です。", ". Use == for equality, != for inequality, &amp;&amp; for AND, || for OR and =&gt; for implication.")}</p></details>`;
}
function template(m: Model) {
  if (!m.vars.length) return "";
  return `<details id="simple"><summary>${tr(`かんたんに式を作る`, `Build an expression`)}</summary>
    <label>${tr(`約束の形`, `Pattern`)}<select id="pattern"><option>${tr(`この状態のとき、変数がこの値になる`, `In this state, the variable must equal this value`)}</option><option>${tr(`変数がこの値のとき、この状態にならない`, `With this value, the state must be different`)}</option></select></label>
    <label>${tr("状態", "State")}<select id="rule-state">${options(m.states)}</select></label>
    <label>${tr("変数", "Variable")}<select id="rule-var">${options(m.vars)}</select></label>
    <label>${tr("値", "Value")}<span id="rule-value"></span></label>
    <button type="button" id="compose">${tr(`式に入れる`, `Insert expression`)}</button>
  </details>`;
}
export function bindTemplate(m: Model) {
  const variable = document.querySelector<HTMLSelectElement>("#rule-var");
  if (!variable) return;
  function values() {
    const v = m.vars[variable!.selectedIndex];
    document.querySelector("#rule-value")!.innerHTML =
      v.kind === "bool"
        ? tr(
            '<select id="value"><option value="true">はい</option><option value="false">いいえ</option></select>',
            '<select id="value"><option value="true">Yes</option><option value="false">No</option></select>',
          )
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
    return `${label(tr("状態名", "State name"), s.label)}
      <label><input type="checkbox" name="initial" ${initial ? "checked disabled" : ""}>${tr(`初期状態にする`, `Initial state`)}</label>
      <label><input type="checkbox" name="terminal" ${s.terminal ? "checked" : ""} ${outgoing ? "disabled" : ""}>${tr(`終了状態にする`, `Terminal state`)}</label>
      ${outgoing ? tr("<small>終了にするには、先にこの状態から出る矢印を削除・移動してください。</small>", "<small>Move or delete outgoing arrows before marking this state as terminal.</small>") : ""}
      <button>${tr("変更を反映", "Apply changes")}</button>
      <button type="button" id="remove" ${initial ? "disabled" : ""}>${tr(`この状態を削除`, `Delete state`)}</button>
      <small>${initial ? tr("削除するには、別の状態を初期状態にしてください。", "Choose another initial state before deleting this one.") : tr(`つながっている矢印も一緒に削除します（${related}件）。`, `This will also delete ${count(related, "connected arrow")}.`)}</small>`;
  }
  if (kind === "edge") {
    const t = m.transitions[index];
    return `${label(tr("操作名", "Action name"), t.label)}
      <label>${tr(`出発元`, `From`)}<select name="from">${options(
        m.states.filter((s) => !s.terminal),
        t.from,
      )}</select></label>
      <label>${tr(`行き先`, `To`)}<select name="to">${options(m.states, t.to)}</select></label>
      <label>${tr(`発動条件（when）`, `Guard (when)`)}<input name="guard" value="${esc(expression(t.guard))}" placeholder="${tr("空欄ならいつでも", "Blank means always")}"></label>
      ${m.vars.length ? tr("<strong>変数の変化（do）</strong>", "<strong>Variable updates (do)</strong>") : ""}
      ${m.vars.map((v, i) => `<label>${esc(v.label)}${tr("（", " (")}${esc(v.id)}${tr("）", ")")}<input name="effect${i}" placeholder="${tr("空欄なら変えない", "Leave blank to keep the value")}" value="${esc(expression(t.effects.find((a) => a.var === v.id)?.expr))}"></label>`).join("")}
      ${reference(m)}
      <button>${tr("変更を反映", "Apply changes")}</button>
      <button type="button" id="remove">${tr(`この操作を削除`, `Delete action`)}</button>`;
  }
  const rule = m.invariants[index];
  return `${label(tr("約束の名前", "Invariant name"), rule?.label ?? tr("新しい約束", "New invariant"))}
    ${template(m)}
    <label>${tr(`守る約束の式（invariant）`, `Invariant expression`)}<input name="expr" required value="${esc(expression(rule?.expr))}"></label>
    ${reference(m)}
    <button>${rule ? tr("変更を反映", "Apply changes") : tr("約束を追加", "Add invariant")}</button>`;
}
export function panel(m: Model, selection?: Selection) {
  const name = (id: string) => esc(m.states.find((s) => s.id === id)!.label);
  return `<h2>${tr(`図を編集する`, `Edit diagram`)} ${selection ? tr('<button id="deselect">一覧へ</button>', '<button id="deselect">Back to list</button>') : ""}</h2>
    <p role="alert" id="edit-error"></p>
    ${
      selection
        ? `<form id="fields">${fields(m, selection)}</form>`
        : `
      <p>${tr(`図の状態や矢印をクリックして編集できます。`, `Select a state or arrow in the diagram to edit it.`)}</p>
      <h3>${tr("状態", "States")}</h3><div class="choices">
      ${m.states.map((s, i) => `<button data-state="${i}">${esc(s.label)}${s.terminal ? tr("（終了）", " (terminal)") : ""}</button>`).join("")}</div>
      <h3>${tr("操作", "Actions")}</h3><div class="choices">
      ${m.transitions.map((t, i) => `<button data-edge="${i}">${esc(t.label)}<small>${name(t.from)} → ${name(t.to)}</small></button>`).join("")}</div>`
    }`;
}
