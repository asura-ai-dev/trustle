import "./style.css";
import { panel, preview, type Proposal } from "./options";
import { Editor } from "./editor";
import { esc, diagram, type Model } from "./diagram";
import {
  connect,
  share,
  request,
  ShareTooLarge,
  type Report,
} from "./transport";

const el = (id: string) => document.getElementById(id)!;
const app = el("app");
const editor = new Editor(display, message);
let revision = 0;
let timer: number | undefined;
let notice: number | undefined;
function message(text: string) {
  el("notice").textContent = text;
  clearTimeout(notice);
  notice = window.setTimeout(() => (el("notice").textContent = ""), 3200);
}
async function copy(text: string) {
  try {
    await navigator.clipboard.writeText(text);
    message("コピーしました");
  } catch {
    window.prompt("コピーしてください", text);
  }
}
const list = (xs: string[]) => xs.map((s) => `<li>${esc(s)}</li>`).join("");
function rules(
  m: Model,
  lines: string[],
  failed: Set<string>,
  partial: boolean,
  title: (id: string) => string,
) {
  // explain の順序は初期状態、変数、操作、約束、到達目標。
  const actions = 1 + m.vars.length;
  const promises = actions + m.transitions.length;
  const goals = lines.slice(promises + m.invariants.length);
  const cards = m.invariants.map((rule, i) => {
    const status = failed.has(rule.id)
      ? '<b class="bad">! 違反あり</b>'
      : partial
        ? '<b class="pending">未確認</b>'
        : '<b class="good">✓ 確認済み</b>';
    const line = lines[promises + i];
    const prefix = `守る約束　${rule.label}（`;
    const condition =
      line.startsWith(prefix) && line.endsWith("）")
        ? line.slice(prefix.length, -1)
        : line;
    return `<li><div><strong>${esc(rule.label)}</strong>
      <p>${esc(condition)}</p>${editor.active ? `<div class="rule-tools"><button data-rule="${i}">編集</button><button data-delete-rule="${i}">削除</button></div>` : ""}</div>${status}</li>`;
  });
  const rows = m.transitions.map((t, i) => {
    const from = title(t.from);
    const to = title(t.to);
    const line = lines[actions + i];
    // チップと重複する文だけを外す。説明の形式が変わったら全文を残す。
    const start = `「${from}」で`;
    const move = `「${t.label}」を選ぶと「${to}」になります。`;
    const at = line.indexOf(move, start.length);
    const notes =
      line.startsWith(start) && at >= 0
        ? [
            line.slice(start.length, at).replace(/なら、$/, "なら選べます。"),
            line.slice(at + move.length),
          ]
        : [line];
    return `<li><div class="flow"><span>${esc(from)}</span> → <strong>${esc(t.label)}</strong> → <span>${esc(to)}</span></div>
      ${notes
        .filter(Boolean)
        .map((note) => `<p>${esc(note)}</p>`)
        .join("")}</li>`;
  });
  return `<section class="rules"><h2>設計を日本語で確認</h2>
    <h3>守る約束 ${editor.active ? `<button data-rule="${m.invariants.length}">＋ 約束を追加</button>` : ""}</h3><ul class="promises">${cards.join("")}</ul>
    <details><summary>詳しいルール一覧を見る<span>（操作 ${rows.length}件・変数 ${m.vars.length}件）</span></summary>
      <h3>はじめの状態と変数</h3><ul>${list(lines.slice(0, actions))}</ul>
      ${rows.length ? `<h3>操作ごとの動き</h3><ul class="moves">${rows.join("")}</ul>` : ""}
      ${goals.length ? `<h3>到達目標</h3><ul>${list(goals.map((s) => s.replace(/^到達したい状態　/, "")))}</ul>` : ""}
    </details>
    <button id="feedback">AI への修正依頼をコピー</button></section>`;
}

async function display(base: Report, proposal?: Proposal) {
  const r = proposal ? preview(proposal) : base;
  const options = editor.options;
  const rev = ++revision;
  clearTimeout(timer);
  const { ir: m, source, states_checked: count } = r.data;
  const errors = r.diagnostics.filter((d) => d.severity === "error");
  const incomplete = r.status === "incomplete";
  const trace = errors.find((d) => d.trace)?.trace ?? [];
  const shareBtn = el("share") as HTMLButtonElement;
  shareBtn.textContent = editor.active
    ? "共有リンクをコピー"
    : "リンクをコピー";
  shareBtn.disabled = !source;
  shareBtn.onclick = async () => {
    try {
      await copy(await share(source));
    } catch (e) {
      message(
        e instanceof ShareTooLarge
          ? e.message
          : "共有リンクを作れませんでした。",
      );
    }
  };
  if (!m) {
    app.innerHTML = `<section><h1>設計を読み取れません</h1><ul>${list(errors.map((d) => d.summary_ja))}</ul></section>`;
    return;
  }
  const [ex, start] = await Promise.all([
    request("explain", source),
    editor.active ? undefined : request("simulate", source),
  ]);
  if (rev !== revision) return;
  const partial = incomplete || errors.some((d) => d.code === "E102");
  const failed = new Set(errors.flatMap((d) => d.invariant_id ?? []));
  const status = errors.length
    ? `抜け道あり（${errors.length}件${incomplete ? "・探索途中" : ""}）`
    : incomplete
      ? "確認が不完全"
      : r.diagnostics.length
        ? `抜け道なし・注意あり（${r.diagnostics.length}件）`
        : "抜け道なし";
  const tone = errors.length
    ? "bad"
    : incomplete || r.diagnostics.length
      ? "warn"
      : "good";
  const names = new Map(m.states.map((s) => [s.id, s.label]));
  const title = (id: string) => names.get(id)!;
  const route = trace
    .slice(1)
    .map((v) => v.label)
    .join(" → ");
  document.title = m.title + " | Trustle";
  app.innerHTML = `
    <div class="summary"><div><h1>${esc(m.title)}</h1>
    <div class="meta">${partial ? "" : "全"}${count}通りを確認　·　守る約束 ${m.invariants.length}件</div></div>
    <b class="badge ${tone}">${tone === "good" ? "✓" : "!"}　${status}</b></div>
    <details class="scope"><summary>確認済み・まだ確認していないこと</summary>
    <h3>確認済み</h3><ul>${list(r.verified)}</ul><h3>まだ確認していないこと</h3><ul>${list(r.not_verified)}</ul></details>
    ${
      r.diagnostics.length || incomplete
        ? `<div class="alert ${errors.length ? "bad" : "warn"}"><div>${incomplete ? "<strong>上限に達したため、確認を途中で止めました。</strong>" : ""}
    ${!incomplete && !errors.length ? `<strong>注意あり（${r.diagnostics.length}件）</strong>` : ""}
    ${r.diagnostics.map((d) => `<div>${esc(d.summary_ja)}</div>`).join("")}</div>
    ${!editor.active && trace.length > 1 ? '<button id="play">▶　抜け道を再生</button>' : ""}</div>`
        : ""
    }
    ${options?.options.length ? panel(base, options, proposal) : ""}
    <div class="layout">
    <section class="map">${editor.toolbar()}<div id="chart"></div>
    <div class="legend"><span>${editor.active ? "青は選択中" : "太枠は現在地"}</span>${trace.length ? '<span class="red">赤は抜け道の順番</span>' : ""}${proposal ? '<span class="blue">青はこの案で変わる部分</span><span class="dashed">点線は消える部分</span>' : ""}</div>${editor.exports()}</section>
    <section id="controls" aria-live="polite"></section></div>
    ${rules(m, ex.data.lines, failed, partial, title)}
    <details><summary>AI 用の元テキスト</summary><pre>${esc(source)}</pre></details>`;
  if (options) {
    app.querySelectorAll<HTMLButtonElement>("[data-preview]").forEach((btn) => {
      btn.onclick = () =>
        editor.compare(base, options.options[Number(btn.dataset.preview)]);
    });
    if (proposal) el("adopt").onclick = () => editor.adopt(base, proposal);
  }
  const branch = (s: { transition: number | null }) => "@" + s.transition;
  let history = start?.data.steps ?? [];
  let playing = false;
  let generation = 0;
  const play = el("play");
  const controls = el("controls");
  function draw() {
    const now = history.at(-1)!;
    const disabled = playing ? "disabled" : "";
    el("chart").innerHTML = diagram(
      m,
      trace,
      now.state,
      undefined,
      proposal && { base: base.data.ir, diff: proposal.diff },
    );
    if (play)
      play.textContent = playing
        ? `■　再生中 ${now.step} / ${trace.length - 1}`
        : "▶　抜け道を再生";
    controls.innerHTML = `<h2>操作を試す <small>${now.step} 手目</small></h2>
      <div class="now"><strong>${esc(title(now.state))}</strong>
      ${m.vars.map((v) => `<div>${esc(v.label)} <b>${typeof now.vars[v.id] === "boolean" ? (now.vars[v.id] ? "はい" : "いいえ") : now.vars[v.id]}${v.max == null ? "" : " / " + v.max}</b></div>`).join("")}</div>
      ${now.rejected ? '<p class="alert bad">この操作は変数の範囲を超えるため実行できません。「1手戻す」で別の操作を選ぶか、「最初から」でやり直してください。</p>' : now.violations?.length || (trace.length && now === trace.at(-1)) ? '<p class="alert bad">ここで約束を守れません。</p>' : ""}
      <div class="events">${now.enabled?.map((v, i) => `<button data-choice="${i}" ${disabled}>${esc(v.label)} <span>→</span></button>`).join("") || (!playing && now.enabled ? "選べる操作はありません" : "")}</div>
      <div class="actions"><button id="back" ${now.step ? "" : "disabled"}>↶ 1手戻す</button><button id="reset">最初から</button></div>
      <h3>ここまでの操作</h3>
      ${now.step ? `<ol>${list(history.slice(1).map((v) => v.label))}</ol>` : '<p class="empty">操作を選ぶと、ここに履歴が残ります。</p>'}`;
    controls
      .querySelectorAll<HTMLButtonElement>("[data-choice]")
      .forEach((btn, i) => {
        btn.onclick = () =>
          move([...history.slice(1).map(branch), branch(now.enabled![i])]);
      });
    el("reset").onclick = () => move([]);
    el("back").onclick = () => move(history.slice(1, -1).map(branch));
  }
  async function move(events: string[]) {
    clearTimeout(timer);
    playing = false;
    const token = ++generation;
    try {
      const sim = await request("simulate", source, events);
      if (token !== generation || rev !== revision) return;
      if (!sim.ok) message(sim.diagnostics[0].summary_ja);
      history = sim.data.steps;
      draw();
    } catch {
      message("操作を試せませんでした。接続を確認してください。");
    }
  }
  if (play)
    play.onclick = () => {
      if (playing) {
        void move(history.slice(1).map(branch));
        return;
      }
      generation++;
      playing = true;
      function tick(i: number) {
        if (rev !== revision) return;
        history = trace.slice(0, i + 1);
        playing = i < trace.length - 1;
        draw();
        if (playing) timer = window.setTimeout(() => tick(i + 1), 930);
        else if (!trace[i].rejected) void move(history.slice(1).map(branch));
      }
      tick(0);
    };
  el("feedback").onclick = () => {
    const lines = [
      `「${m.title}」の${errors.length ? "抜け道を直してください。" : "操作を変更したいです。"}`,
    ];
    for (const d of r.diagnostics) {
      lines.push(d.summary_ja.replace(/。?$/, "。"));
    }
    const steps = errors.length
      ? route
      : history
          .slice(1)
          .map((s) => s.label)
          .join(" → ");
    if (steps) lines.push(`操作の順番は「${steps}」です。`);
    if (incomplete) lines.push("探索は途中で止まっています。");
    if (editor.active || !base.data.can_save || proposal)
      lines.push("", source);
    return copy(lines.join("\n"));
  };
  if (!editor.active) draw();
  editor.mount(trace, !!proposal);
}
connect((r) =>
  editor.receive(r).catch(() => message("表示を更新できませんでした")),
).catch((e) => {
  app.textContent =
    e instanceof ShareTooLarge
      ? e.message
      : "共有リンクまたは接続を確認してください。";
});
window.addEventListener("hashchange", () => location.reload());

window.addEventListener("beforeunload", (e) => {
  if (editor.dirty) e.preventDefault();
});
