import { t, count, preferences } from "./i18n";
import { diagnostic, scope } from "./report";
import type { Expr, Step } from "./diagram";
import "./style.css";
import { comparisonSummary, panel, preview, type Proposal } from "./options";
import { Editor } from "./editor";
import { esc, diagram, diagramViewport, type Model } from "./diagram";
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
// Both the editor and the simulator replace the SVG on every change.
const stateNode = (target: EventTarget | null) =>
  target instanceof Element ? target.closest<SVGGElement>("[data-tip]") : null;
function hideTip() {
  el("state-tip")?.remove();
}
function showTip(node: SVGGElement) {
  const chart = el("chart");
  hideTip();
  const tip = document.createElement("div");
  tip.id = "state-tip";
  tip.setAttribute("role", "tooltip");
  tip.innerHTML = node.dataset.tip!;
  chart.append(tip);
  const bounds = chart.getBoundingClientRect();
  const box = node.getBoundingClientRect();
  const left = Math.max(8, bounds.left + 8),
    right = Math.min(innerWidth, bounds.right) - 8;
  const top = Math.max(8, bounds.top + 8),
    bottom = Math.min(innerHeight, bounds.bottom) - 8;
  tip.style.maxWidth = right - left + "px";
  tip.style.maxHeight = bottom - top + "px";
  const { width, height } = tip.getBoundingClientRect();
  tip.style.left =
    Math.max(
      left,
      Math.min(right - width, box.left + (box.width - width) / 2),
    ) + "px";
  const y =
    box.bottom + 10 + height <= bottom
      ? box.bottom + 10
      : box.top - height - 10;
  tip.style.top = Math.max(top, Math.min(bottom - height, y)) + "px";
}
app.addEventListener("pointerover", (e) => {
  const node = stateNode(e.target);
  if (
    e.pointerType !== "touch" &&
    node &&
    !node.contains(e.relatedTarget as Node | null)
  )
    showTip(node);
});
app.addEventListener("pointerout", (e) => {
  const node = stateNode(e.target);
  if (
    e.pointerType !== "touch" &&
    node &&
    !node.contains(e.relatedTarget as Node | null)
  )
    hideTip();
});
app.addEventListener("focusin", (e) => {
  const node = stateNode(e.target);
  if (node) showTip(node);
});
app.addEventListener("focusout", hideTip);
document.addEventListener("pointerdown", (e) => {
  const node = stateNode(e.target);
  if (node) showTip(node);
  else hideTip();
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") hideTip();
  const node = stateNode(e.target);
  if (node && (e.key === "Enter" || e.key === " ")) {
    e.preventDefault();
    showTip(node);
    if (editor.active)
      node.dispatchEvent(new MouseEvent("click", { bubbles: true }));
  }
});
window.addEventListener("scroll", hideTip, true);
window.addEventListener("resize", hideTip);
let revision = 0;
let fitComparison = false;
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
    message(t("コピーしました", "Copied"));
  } catch {
    window.prompt(t("コピーしてください", "Copy this text"), text);
  }
}
const list = (xs: string[]) => xs.map((s) => `<li>${esc(s)}</li>`).join("");
function describe(m: Model, e: Expr): string {
  if ("int" in e) return String(e.int);
  if ("bool" in e) return e.bool ? "true" : "false";
  if ("state" in e) return `“${m.states.find((s) => s.id === e.state)?.label}”`;
  if ("var" in e)
    return m.vars.find((v) => v.id === e.var)?.label ?? "the current state";
  if ("arg" in e) return `not (${describe(m, e.arg)})`;
  const ops: Record<string, string> = {
    eq: "is",
    ne: "is not",
    lt: "<",
    le: "≤",
    gt: ">",
    ge: "≥",
    and: "and",
    or: "or",
    add: "+",
    sub: "−",
  };
  const left = describe(m, e.left),
    right = describe(m, e.right);
  if (e.op === "implies") return `if ${left}, then ${right}`;
  const text = `${left} ${ops[e.op]} ${right}`;
  return ["and", "or", "add", "sub"].includes(e.op) ? `(${text})` : text;
}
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
  const goals = t(
    lines
      .slice(promises + m.invariants.length)
      .map((s) => s.replace(/^到達したい状態　/, "")),
    m.reachables.map((r) => `${r.label} (${describe(m, r.expr)})`),
  );
  const initial = t(lines.slice(0, actions), [
    [
      `Start in “${title(m.initial)}”.`,
      ...m.states
        .filter((s) => s.terminal)
        .map((s) => `“${s.label}” is a terminal state.`),
    ].join(" "),
    ...m.vars.map((v) => `${v.label} starts at ${v.init}.`),
  ]);
  const cards = m.invariants.map((rule, i) => {
    const status = failed.has(rule.id)
      ? t('<b class="bad">! 違反あり</b>', '<b class="bad">! Violated</b>')
      : partial
        ? t('<b class="pending">未確認</b>', '<b class="pending">Unchecked</b>')
        : t('<b class="good">✓ 確認済み</b>', '<b class="good">✓ Verified</b>');
    const line = lines[promises + i];
    const prefix = `守る約束　${rule.label}（`;
    const condition =
      line.startsWith(prefix) && line.endsWith("）")
        ? line.slice(prefix.length, -1)
        : line;
    return `<li><div><strong>${esc(rule.label)}</strong>
      <p>${esc(t(condition, describe(m, rule.expr)))}</p>${editor.active ? `<div class="rule-tools"><button data-rule="${i}">${t("編集", "Edit")}</button><button data-delete-rule="${i}">${t("削除", "Delete")}</button></div>` : ""}</div>${status}</li>`;
  });
  const rows = m.transitions.map((t, i) => {
    const from = title(t.from);
    const to = title(t.to);
    const line = lines[actions + i];
    // チップと重複する文だけを外す。説明の形式が変わったら全文を残す。
    const start = `「${from}」で`;
    const move = `「${t.label}」を選ぶと「${to}」になります。`;
    const at = line.indexOf(move, start.length);
    const notesJa =
      line.startsWith(start) && at >= 0
        ? [
            line.slice(start.length, at).replace(/なら、$/, "なら選べます。"),
            line.slice(at + move.length),
          ]
        : [line];
    const notes =
      document.documentElement.lang === "ja"
        ? notesJa
        : [
            t.guard ? `Available when ${describe(m, t.guard)}.` : "",
            ...t.effects.map(
              (a) =>
                `Set ${m.vars.find((v) => v.id === a.var)?.label} to ${describe(m, a.expr)}.`,
            ),
          ];
    return `<li><div class="flow"><span>${esc(from)}</span> → <strong>${esc(t.label)}</strong> → <span>${esc(to)}</span></div>
      ${notes
        .filter(Boolean)
        .map((note) => `<p>${esc(note)}</p>`)
        .join("")}</li>`;
  });
  return `<section class="rules"><h2>${t(`設計を日本語で確認`, `Review the design`)}</h2>
    <h3>${t("守る約束", "Invariants")} ${editor.active ? `<button data-rule="${m.invariants.length}">${t(`＋ 約束を追加`, `+ Add invariant`)}</button>` : ""}</h3><ul class="promises">${cards.join("")}</ul>
    <details><summary>${t(`詳しいルール一覧を見る`, `View all rules`)}<span>${t(`（操作 ${rows.length}件・変数 ${m.vars.length}件）`, ` (${count(rows.length, "action")} · ${count(m.vars.length, "variable")})`)}</span></summary>
      <h3>${t(`はじめの状態と変数`, `Initial state and variables`)}</h3><ul>${list(initial)}</ul>
      ${rows.length ? `<h3>${t(`操作ごとの動き`, `Actions and effects`)}</h3><ul class="moves">${rows.join("")}</ul>` : ""}
      ${goals.length ? `<h3>${t(`到達目標`, `Reachability goals`)}</h3><ul>${list(goals)}</ul>` : ""}
    </details>
    <button id="feedback">${t(`AI への修正依頼をコピー`, `Copy request for AI`)}</button></section>`;
}

let redraw = () => {};
async function display(
  base: Report,
  proposal?: Proposal,
  other?: Proposal,
  steps?: Step[],
  cachedEx?: Report,
) {
  redraw = () => {
    void display(base, proposal, other, steps, cachedEx);
  };
  document.title = t("Trustle | 設計の確認", "Trustle | Design review");
  const r = proposal ? preview(proposal) : base;
  const options = editor.options;
  const rev = ++revision;
  clearTimeout(timer);
  const { ir: m, source, states_checked: countChecked } = r.data;
  const errors = r.diagnostics.filter((d) => d.severity === "error");
  const incomplete = r.status === "incomplete";
  const trace = errors.find((d) => d.trace)?.trace ?? [];
  const shareBtn = el("share") as HTMLButtonElement;
  shareBtn.textContent = editor.active
    ? t("共有リンクをコピー", "Copy share link")
    : t("リンクをコピー", "Copy link");
  shareBtn.disabled = !source;
  shareBtn.onclick = async () => {
    try {
      await copy(await share(source));
    } catch (e) {
      message(
        e instanceof ShareTooLarge
          ? e.message
          : t(
              "共有リンクを作れませんでした。",
              "Could not create a share link.",
            ),
      );
    }
  };
  if (!m) {
    app.innerHTML = `<section><h1>${t(`設計を読み取れません`, `Could not read the design`)}</h1><ul>${list(errors.map((d) => diagnostic(d)))}</ul></section>`;
    return;
  }
  const branch = (s: { transition: number | null }) => "@" + s.transition;
  // Replay traces omit enabled actions. Simulate up to the current step,
  // as Stop does, before rendering the controls in the new language.
  const last = steps?.at(-1);
  const reusable = editor.active || last?.enabled || last?.rejected;
  const [ex, start] = cachedEx && reusable
    ? [cachedEx, undefined]
    : await Promise.all([
        cachedEx ?? request("explain", source),
        editor.active
          ? undefined
          : request("simulate", source, steps?.slice(1).map(branch)),
      ]);
  if (rev !== revision) return;
  const partial = incomplete || errors.some((d) => d.code === "E102");
  const failed = new Set(errors.flatMap((d) => d.invariant_id ?? []));
  const statusJa = errors.length
    ? `抜け道あり（${errors.length}件${incomplete ? "・探索途中" : ""}）`
    : incomplete
      ? "確認が不完全"
      : r.diagnostics.length
        ? `抜け道なし・注意あり（${r.diagnostics.length}件）`
        : "抜け道なし";
  const status = t(
    statusJa,
    errors.length
      ? `${count(errors.length, "issue")} found${incomplete ? " · Search incomplete" : ""}`
      : incomplete
        ? "Incomplete check"
        : r.diagnostics.length
          ? `No violations · ${count(r.diagnostics.length, "warning")}`
          : "Passed",
  );
  const checked = scope(
    countChecked,
    m.invariants.length,
    r.diagnostics,
    r.status,
  );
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
    <div class="meta">${t(`${partial ? "" : "全"}${countChecked}通りを確認　·　守る約束 ${m.invariants.length}件`, `${count(countChecked, "combination")} checked · ${count(m.invariants.length, "invariant")}`)}</div></div>
    <b class="badge ${tone}">${tone === "good" ? "✓" : "!"}　${status}</b></div>
    <details class="scope"><summary>${t("確認済み・まだ確認していないこと", `Verification scope`)}</summary>
    <h3>${t("確認済み", "Verified")}</h3><ul>${list(t(r.verified, checked.verified))}</ul><h3>${t(`まだ確認していないこと`, `Not verified`)}</h3><ul>${list(t(r.not_verified, checked.pending))}</ul></details>
    ${
      r.diagnostics.length || incomplete
        ? `<div class="alert ${errors.length ? "bad" : "warn"}"><div>${incomplete ? t("<strong>上限に達したため、確認を途中で止めました。</strong>", "<strong>The search reached its limit and stopped early.</strong>") : ""}
    ${!incomplete && !errors.length ? t(`<strong>注意あり（${r.diagnostics.length}件）</strong>`, `<strong>${count(r.diagnostics.length, "warning")}</strong>`) : ""}
    ${r.diagnostics.map((d) => `<div>${esc(diagnostic(d))}</div>`).join("")}</div>
    ${!editor.active && trace.length > 1 ? t('<button id="play">▶　抜け道を再生</button>', '<button id="play">▶ Replay issue</button>') : ""}</div>`
        : ""
    }
    ${options?.options.length ? panel(base, options, proposal) : ""}
    <div class="layout">
    <section class="map">${editor.toolbar()}<div id="chart"></div>
    <div class="legend"><span>${editor.active ? t("青は選択中", "Blue indicates the selection") : t("太枠は現在地", "Bold outline marks the current state")}</span>${trace.length ? t('<span class="red">赤は抜け道の順番</span>', '<span class="red">Red numbers trace the issue</span>') : ""}${proposal ? t('<span class="blue">青はこの案で追加・変更</span><span class="dashed">破線は相手にだけある部分</span><button id="zoom" hidden></button>', '<span class="blue">Blue marks additions and changes</span><span class="dashed">Dashed lines appear only in the other design</span><button id="zoom" hidden></button>') : ""}</div>${editor.exports()}</section>
    <section id="controls" aria-live="polite"></section></div>
    ${rules(m, ex.data.lines, failed, partial, title)}
    <details><summary>${t(`AI 用の元テキスト`, `Design source`)}</summary><pre>${esc(source)}</pre></details>`;
  if (options) {
    app.querySelectorAll<HTMLButtonElement>("[data-preview]").forEach((btn) => {
      btn.onclick = () => {
        const next = options.options[Number(btn.dataset.preview)];
        editor.compare(base, next, next && (next === other ? proposal : other));
      };
    });
    if (proposal) el("adopt").onclick = () => editor.adopt(base, proposal);
  }
  let history = start?.data.steps ?? steps ?? [];
  redraw = () => {
    if (!editor.active && !editor.dirty && samples.includes(base)) {
      void receive(t(samples[0], samples[1]), history);
      return;
    }
    const fields = () =>
      Array.from(
        document.querySelectorAll<HTMLInputElement | HTMLSelectElement>(
          "#fields input,#fields select",
        ),
      );
    const saved = fields();
    const details = Array.from(app.querySelectorAll("details"), (d) => d.open);
    void display(base, proposal, other, history, ex);
    app.querySelectorAll("details").forEach((d, i) => (d.open = details[i]));
    saved.forEach((old, i) => {
      const field = fields()[i];
      if (
        field instanceof HTMLSelectElement &&
        old instanceof HTMLSelectElement
      ) {
        field.selectedIndex = old.selectedIndex;
        if (field.id === "rule-var") field.dispatchEvent(new Event("change"));
      } else if (
        field &&
        old instanceof HTMLInputElement &&
        old.value !== old.defaultValue
      )
        field.value = old.value;
    });
  };
  let playing = false;
  let generation = 0;
  const play = el("play");
  const controls = el("controls");
  const chart = el("chart");
  const zoom = el("zoom");
  if (zoom) {
    const updateZoom = () => {
      chart.classList.toggle("fit", fitComparison);
      zoom.textContent = fitComparison
        ? t("通常サイズ", "Actual size")
        : t("全体を見る", "Fit to view");
    };
    updateZoom();
    zoom.onclick = () => {
      fitComparison = !fitComparison;
      updateZoom();
      if (!fitComparison) {
        const change = chart.querySelector("[data-difference]");
        if (change) {
          const rect = change.getBoundingClientRect();
          const area = chart.getBoundingClientRect();
          chart.scrollBy(
            rect.x - area.x + (rect.width - area.width) / 2,
            rect.y - area.y + (rect.height - area.height) / 2,
          );
        }
      }
    };
  }
  function drawChart() {
    chart.innerHTML = diagram(
      m,
      trace,
      history.at(-1)!.state,
      undefined,
      proposal && {
        base: other ? other.check.ir : base.data.ir,
        diff: (other && proposal.vs_options?.[other.id]) ?? proposal.diff,
      },
    );
    if (zoom)
      zoom.hidden =
        !!chart.querySelector(".grid-map") ||
        chart.querySelector("svg")!.viewBox.baseVal.width <= chart.clientWidth;
  }
  if (options && proposal?.vs_options) {
    const buttons = app.querySelectorAll<HTMLButtonElement>("[data-compare]");
    const updateComparison = () => {
      el("diff-summary").innerHTML = comparisonSummary(proposal, other);
      buttons.forEach((btn) => {
        const selected = options.options[Number(btn.dataset.compare)] === other;
        btn.setAttribute("aria-pressed", String(selected));
        if (btn.closest(".comparison"))
          btn.textContent = selected
            ? t("図で比較中", "Comparing")
            : t("図でもこの案と比べる", "Compare in diagram");
      });
    };
    buttons.forEach((btn) => {
      btn.onclick = () => {
        other = options.options[Number(btn.dataset.compare)];
        updateComparison();
        drawChart();
        if (btn.closest(".comparison"))
          el("diff-summary").scrollIntoView({ block: "start" });
      };
    });
    updateComparison();
  }
  function draw() {
    const now = history.at(-1)!;
    const disabled = playing ? "disabled" : "";
    drawChart();
    if (play)
      play.textContent = playing
        ? t(
            `■　再生中 ${now.step} / ${trace.length - 1}`,
            `■ Playing ${now.step} / ${trace.length - 1}`,
          )
        : t("▶　抜け道を再生", "▶ Replay issue");
    controls.innerHTML = `<h2>${t(`操作を試す`, `Try actions`)} <small>${t(`${now.step} 手目`, `Step ${now.step}`)}</small></h2>
      <div class="now"><strong>${esc(title(now.state))}</strong>
      ${m.vars.map((v) => `<div>${esc(v.label)} <b>${typeof now.vars[v.id] === "boolean" ? (now.vars[v.id] ? t("はい", "Yes") : t("いいえ", "No")) : now.vars[v.id]}${v.max == null ? "" : " / " + v.max}</b></div>`).join("")}</div>
      ${now.rejected ? t('<p class="alert bad">この操作は変数の範囲を超えるため実行できません。「1手戻す」で別の操作を選ぶか、「最初から」でやり直してください。</p>', '<p class="alert bad">This action exceeds a variable’s range. Go back one step or restart.</p>') : now.violations?.length || (trace.length && now === trace.at(-1)) ? t('<p class="alert bad">ここで約束を守れません。</p>', '<p class="alert bad">An invariant fails here.</p>') : ""}
      <div class="events">${now.enabled?.map((v, i) => `<button data-choice="${i}" ${disabled}>${esc(v.label)} <span>→</span></button>`).join("") || (!playing && now.enabled ? t("選べる操作はありません", "No actions available") : "")}</div>
      <div class="actions"><button id="back" ${now.step ? "" : "disabled"}>${t(`↶ 1手戻す`, `↶ Step back`)}</button><button id="reset">${t(`最初から`, `Restart`)}</button></div>
      <h3>${t(`ここまでの操作`, `Action history`)}</h3>
      ${now.step ? `<ol>${list(history.slice(1).map((v) => v.label))}</ol>` : t('<p class="empty">操作を選ぶと、ここに履歴が残ります。</p>', '<p class="empty">Choose an action to see it here.</p>')}`;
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
      if (!sim.ok) message(diagnostic(sim.diagnostics[0]));
      history = sim.data.steps;
      draw();
    } catch {
      message(
        t(
          "操作を試せませんでした。接続を確認してください。",
          "Could not run the action. Check your connection.",
        ),
      );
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
      t(
        `「${m.title}」の${errors.length ? "抜け道を直してください。" : "操作を変更したいです。"}`,
        `${errors.length ? "Please fix the issues in" : "Please update the actions in"} “${m.title}”.`,
      ),
    ];
    for (const d of r.diagnostics) {
      lines.push(t(d.summary_ja.replace(/。?$/, "。"), diagnostic(d)));
    }
    const steps = errors.length
      ? route
      : history
          .slice(1)
          .map((s) => s.label)
          .join(" → ");
    if (steps)
      lines.push(
        t(`操作の順番は「${steps}」です。`, `Action sequence: ${steps}.`),
      );
    if (incomplete)
      lines.push(
        t("探索は途中で止まっています。", "The search stopped early."),
      );
    if (editor.active || !base.data.can_save || proposal)
      lines.push("", source);
    return copy(lines.join("\n"));
  };
  if (!editor.active) {
    draw();
    diagramViewport.onchange = drawChart;
  }
  editor.mount(trace, !!proposal);
}
let samples: Report[] = [];
function receive(r: Report, steps?: Step[]) {
  return editor
    .receive(r, steps)
    .catch(() =>
      message(t("表示を更新できませんでした", "Could not refresh the view.")),
    );
}
preferences(() => {
  hideTip();
  el("notice").textContent = "";
  redraw();
});
el("share").textContent = t("リンクをコピー", "Copy link");
document.title = t("Trustle | 設計の確認", "Trustle | Design review");
connect((r, en) => {
  samples = en ? [r, en] : [];
  return receive(en ? t(r, en) : r);
}).catch((e) => {
  redraw = () => {
    el("share").textContent = t("リンクをコピー", "Copy link");
    document.title = t("Trustle | 設計の確認", "Trustle | Design review");
    app.textContent =
      e instanceof ShareTooLarge
        ? new ShareTooLarge().message
        : t(
            "共有リンクまたは接続を確認してください。",
            "Check the shared link or your connection.",
          );
  };
  redraw();
});
window.addEventListener("hashchange", () => location.reload());

window.addEventListener("beforeunload", (e) => {
  if (editor.dirty) e.preventDefault();
});
