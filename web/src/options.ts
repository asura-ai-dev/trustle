import { esc, type Model } from "./diagram";
import type { Report } from "./transport";

export type Difference = {
  added_states: string[];
  removed_states: string[];
  changed_states: string[];
  added_vars: string[];
  removed_vars: string[];
  changed_vars: string[];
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
      <div>${note("変更点", active.diff.summary_ja)}
        ${note("メリット", active.pros)}${note("注意点", active.cons)}
        ${set.auto && /(^|\s)(#|\/\/)/m.test(base.data.source) ? "<small>自動候補では元のコメントと書式が失われます。</small>" : ""}</div>
      <button id="adopt">この案を採用して反映</button>
    </div>`
        : ""
    }
  </section>`;
}
