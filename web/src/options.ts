import { esc, type Model } from "./diagram";
import type { Report } from "./transport";

export type Difference = {
  added_states: string[];
  removed_states: string[];
  changed_states: string[];
  added_vars: string[];
  removed_vars: string[];
  changed_vars: string[];
  added_invariants: string[];
  removed_invariants: string[];
  changed_invariants: string[];
  invariants_changed: boolean;
  reachables_changed: boolean;
  added_transitions: { index: number }[];
  removed_transitions: { index: number }[];
  changed_transitions: { after_index: number }[];
  summary_ja: string[];
};
export type Proposal = {
  id: string;
  label: string;
  title: string;
  source: string;
  recommended: boolean;
  reason: string;
  pros: string[];
  cons: string[];
  check: Omit<Report, "data"> & {
    ir: Model;
    states_checked: number;
    errors: number;
    warnings: number;
  };
  diff: Difference;
  // Each key identifies the starting proposal. This proposal is the destination.
  vs_options?: Record<string, Difference>;
};
export type OptionSet = {
  auto: boolean;
  base_source: string;
  question: string;
  options: Proposal[];
};

export function preview(p: Proposal): Report {
  const { ir, states_checked, ...report } = p.check;
  return {
    ...report,
    data: { ir, source: p.source, states_checked, lines: [], steps: [] },
  };
}

function verdict(r: Omit<Report, "data">) {
  if (r.diagnostics.some((d) => d.severity === "error"))
    return '<b class="red">! 抜け道あり</b>';
  if (r.status === "incomplete") return '<b class="pending">! 確認が不完全</b>';
  if (r.diagnostics.length) return '<b class="pending">! 注意あり</b>';
  return '<b class="passed">✓ 抜け道なし</b>';
}

function summaryList(lines: string[]) {
  return `<ul>${lines.map((line) => `<li>${esc(line)}</li>`).join("")}</ul>`;
}

function comparisons(set: OptionSet, active: Proposal) {
  const peers = set.options.filter((p) => p !== active);
  const diffs = active.vs_options;
  if (!peers.length || !diffs) return "";
  const cards = peers.map((p) => {
    const diff = diffs[p.id];
    return `<article class="comparison">
      <strong>${esc(p.label)} → ${esc(active.label)}</strong>
      ${summaryList(diff.summary_ja)}
      <button data-compare="${set.options.indexOf(p)}">図でもこの案と比べる</button>
    </article>`;
  });
  return `<h3>他の案との違い</h3>
    <div class="comparison-grid">${cards.join("")}</div>
    <div class="compare-pills" role="group" aria-label="比べる相手">
      <strong>比べる相手</strong>
      <button data-compare="-1">いまの設計</button>
      ${peers.map((p) => `<button data-compare="${set.options.indexOf(p)}">${esc(p.label)}</button>`).join("")}
    </div>
    <div id="diff-summary" aria-live="polite"></div>`;
}

export function comparisonSummary(active: Proposal, other?: Proposal) {
  const heading = `<strong>${other ? esc(other.label) : "いまの設計"} → ${esc(active.label)}</strong>`;
  const d = other && active.vs_options?.[other.id];
  if (!d) return heading + summaryList(active.diff.summary_ja);
  const counts = (
    label: string,
    added: unknown[],
    changed: unknown[],
    removed: unknown[],
  ) => {
    const items = [
      added.length && `追加 ${added.length}`,
      changed.length && `変更 ${changed.length}`,
      removed.length && `削除 ${removed.length}`,
    ].filter(Boolean);
    return items.length ? `${label}（${items.join("・")}）` : "";
  };
  const lines = [
    counts("状態", d.added_states, d.changed_states, d.removed_states),
    counts(
      "操作",
      d.added_transitions,
      d.changed_transitions,
      d.removed_transitions,
    ),
    counts(
      "守る約束",
      d.added_invariants,
      d.changed_invariants,
      d.removed_invariants,
    ),
    counts("変数", d.added_vars, d.changed_vars, d.removed_vars),
    d.reachables_changed ? "到達目標に変更あり" : "",
  ].filter(Boolean);
  return heading + summaryList(lines.length ? lines : d.summary_ja);
}

export function panel(base: Report, set: OptionSet, active?: Proposal) {
  const card = (p?: Proposal, i = -1) => `
    <button data-preview="${i}" aria-pressed="${p === active}">
      <span class="option-label">${p ? esc(p.label) : "いまの設計"}
        ${p?.recommended ? '<span class="good">おすすめ</span>' : ""}
        ${p?.diff.invariants_changed || p?.diff.reachables_changed ? '<span class="warn">約束・目標に変更あり</span>' : ""}
      </span>
      ${p ? `<strong>${esc(p.title)}</strong>` : ""}
      ${verdict(p?.check ?? base)}
      ${p?.reason ? `<small>${esc(p.reason)}</small>` : ""}
    </button>`;
  const note = (heading: string, lines: string[]) =>
    lines.length
      ? `<p><strong>${heading}</strong>${lines.map(esc).join("　")}</p>`
      : "";
  return `<section class="options">
    <h2>${esc(set.question)}<small>${set.auto ? "自動候補" : "提案"}</small></h2>
    <div class="option-grid">${card()}${set.options.map(card).join("")}</div>
    ${
      active
        ? `<div class="option-detail">
      <div>${active.vs_options ? "" : note("変更点", active.diff.summary_ja)}
        ${note("メリット", active.pros)}${note("注意点", active.cons)}
        ${set.auto && /(^|\s)(#|\/\/)/m.test(base.data.source) ? "<small>自動候補では元のコメントと書式が失われます。</small>" : ""}</div>
      <button id="adopt">この案を採用して反映</button>
    </div>
    ${comparisons(set, active)}`
        : ""
    }
  </section>`;
}
