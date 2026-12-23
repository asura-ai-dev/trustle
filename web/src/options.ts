import { t } from "./i18n";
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
  summary_en: string[];
};
export type Proposal = {
  id: string;
  label: string;
  label_en?: string;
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

function label(p: Proposal) {
  return esc(t(p.label, p.label_en ?? p.label));
}
function summary(d: Difference) {
  return t(d.summary_ja, d.summary_en);
}

function verdict(r: Omit<Report, "data">) {
  if (r.diagnostics.some((d) => d.severity === "error"))
    return t(
      '<b class="red">! 抜け道あり</b>',
      '<b class="red">! Issues found</b>',
    );
  if (r.status === "incomplete")
    return t(
      '<b class="pending">! 確認が不完全</b>',
      '<b class="pending">! Incomplete check</b>',
    );
  if (r.diagnostics.length)
    return t(
      '<b class="pending">! 注意あり</b>',
      '<b class="pending">! Warnings</b>',
    );
  return t(
    '<b class="passed">✓ 抜け道なし</b>',
    '<b class="passed">✓ Passed</b>',
  );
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
      <strong>${label(p)} → ${label(active)}</strong>
      ${summaryList(summary(diff))}
      <button data-compare="${set.options.indexOf(p)}">${t(`図でもこの案と比べる`, `Compare in diagram`)}</button>
    </article>`;
  });
  return `<h3>${t(`他の案との違い`, `Differences from other options`)}</h3>
    <div class="comparison-grid">${cards.join("")}</div>
    <div class="compare-pills" role="group" aria-label="${t("比べる相手", "Compare with")}">
      <strong>${t("比べる相手", "Compare with")}</strong>
      <button data-compare="-1">${t("いまの設計", "Current design")}</button>
      ${peers.map((p) => `<button data-compare="${set.options.indexOf(p)}">${label(p)}</button>`).join("")}
    </div>
    <div id="diff-summary" aria-live="polite"></div>`;
}

export function comparisonSummary(active: Proposal, other?: Proposal) {
  const heading = `<strong>${other ? label(other) : t("いまの設計", "Current design")} → ${label(active)}</strong>`;
  const d = other && active.vs_options?.[other.id];
  if (!d) return heading + summaryList(summary(active.diff));
  const counts = (
    label: string,
    added: unknown[],
    changed: unknown[],
    removed: unknown[],
  ) => {
    const items = [
      added.length && t(`追加 ${added.length}`, `${added.length} added`),
      changed.length &&
        t(`変更 ${changed.length}`, `${changed.length} changed`),
      removed.length &&
        t(`削除 ${removed.length}`, `${removed.length} removed`),
    ].filter(Boolean);
    return items.length
      ? t(`${label}（${items.join("・")}）`, `${label} (${items.join(", ")})`)
      : "";
  };
  const lines = [
    counts(
      t("状態", "States"),
      d.added_states,
      d.changed_states,
      d.removed_states,
    ),
    counts(
      t("操作", "Actions"),
      d.added_transitions,
      d.changed_transitions,
      d.removed_transitions,
    ),
    counts(
      t("守る約束", "Invariants"),
      d.added_invariants,
      d.changed_invariants,
      d.removed_invariants,
    ),
    counts(
      t("変数", "Variables"),
      d.added_vars,
      d.changed_vars,
      d.removed_vars,
    ),
    d.reachables_changed
      ? t("到達目標に変更あり", "Reachability goals changed")
      : "",
  ].filter(Boolean);
  return heading + summaryList(lines.length ? lines : summary(d));
}

export function panel(base: Report, set: OptionSet, active?: Proposal) {
  const model = base.data.ir;
  const start = model.states.find((s) => s.id === model.initial)?.label;
  const action = base.diagnostics
    .find((d) => d.code === "E101" && d.trace?.at(-1)?.transition != null)
    ?.trace?.at(-1)?.label;
  function localized(p: Proposal) {
    if (!set.auto || document.documentElement.lang === "ja") return p;
    return p.id === "restore"
      ? {
          ...p,
          title: `Reset on “${action}”`,
          reason: "Keep the action and restart the flow.",
          pros: [`Users can start again from “${start}”.`],
          cons: ["All variables return to their initial values."],
        }
      : {
          ...p,
          title: `Remove “${action}”`,
          reason: "Remove the action that triggers the violation.",
          pros: ["Simplifies the flow."],
          cons: ["Users can no longer continue along this path."],
        };
  }
  const card = (p?: Proposal, i = -1) => `
    <button data-preview="${i}" aria-pressed="${p === active}">
      <span class="option-label">${p ? label(p) : t("いまの設計", "Current design")}
        ${p?.recommended ? t('<span class="good">おすすめ</span>', '<span class="good">Recommended</span>') : ""}
        ${p?.diff.invariants_changed || p?.diff.reachables_changed ? t('<span class="warn">約束・目標に変更あり</span>', '<span class="warn">Invariants or goals changed</span>') : ""}
      </span>
      ${p ? `<strong>${esc(localized(p).title)}</strong>` : ""}
      ${verdict(p?.check ?? base)}
      ${p?.reason ? `<small>${esc(localized(p).reason)}</small>` : ""}
    </button>`;
  const note = (heading: string, lines: string[]) =>
    lines.length
      ? `<p><strong>${heading}</strong>${lines.map(esc).join("　")}</p>`
      : "";
  return `<section class="options">
    <h2>${esc(set.auto ? t(set.question, "How should we fix the violation?") : set.question)}<small>${set.auto ? t("自動候補", "Suggested fixes") : t("提案", "Options")}</small></h2>
    <div class="option-grid">${card()}${set.options.map(card).join("")}</div>
    ${
      active
        ? `<div class="option-detail">
      <div>${active.vs_options ? "" : note(t("変更点", "Changes"), summary(active.diff))}
        ${note(t("メリット", "Benefits"), localized(active).pros)}${note(t("注意点", "Trade-offs"), localized(active).cons)}
        ${set.auto && /(^|\s)(#|\/\/)/m.test(base.data.source) ? t("<small>自動候補では元のコメントと書式が失われます。</small>", "<small>Suggested fixes discard the original comments and formatting.</small>") : ""}</div>
      <button id="adopt">${t(`この案を採用して反映`, `Adopt this option`)}</button>
    </div>
    ${comparisons(set, active)}`
        : ""
    }
  </section>`;
}
