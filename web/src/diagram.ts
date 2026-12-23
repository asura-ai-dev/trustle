import { stateLabel } from "./state-label";
import { t as tr } from "./i18n";
import { esc } from "./escape";
export { esc };
import { grid } from "./grid";
import type { Difference } from "./options";
import dagre from "@dagrejs/dagre";

export const diagramViewport = matchMedia("(max-width: 900px)");
type Span = { line: number; col: number };
type Named = { id: string; label: string; span: Span };
export type Expr =
  | { int: number }
  | { bool: boolean }
  | { state: string }
  | { var: string }
  | { op: "not"; arg: Expr }
  | { op: string; left: Expr; right: Expr };
type Rule = Named & { expr: Expr };
export type Selection = { kind: "state" | "edge" | "rule"; index: number };
export type Model = {
  id: string;
  title: string;
  states: (Named & { terminal: boolean; note?: string; files?: string[] })[];
  initial: string;
  transitions: {
    label: string;
    from: string;
    to: string;
    event: string;
    guard: Expr | null;
    effects: { var: string; expr: Expr }[];
    span: Span;
  }[];
  vars: (Named & {
    init: boolean | number;
    kind: "int" | "bool";
    min: number | null;
    max: number | null;
  })[];
  invariants: Rule[];
  reachables: Rule[];
};
export type Step = {
  rejected?: boolean;
  step: number;
  state: string;
  vars: Record<string, boolean | number>;
  transition: number | null;
  label: string;
  event: string;
  enabled?: { label: string; event: string; transition: number }[];
  violations?: string[];
};
const clip = (s: string, n: number) =>
  s.length > n ? s.slice(0, n - 1) + "…" : s;

const words =
  typeof Intl.Segmenter === "function"
    ? new Intl.Segmenter(document.documentElement.lang, { granularity: "word" })
    : undefined;

function wrapLabel(text: string, limit: number, flexible = false) {
  const lines: string[] = [];
  while (text.length > limit) {
    // Keep enough room on subsequent lines without splitting words
    // merely to fill the first line.
    const remaining = Math.ceil(text.length / limit) - 1;
    const min = Math.max(
      Math.floor(limit / 2),
      text.length - remaining * limit,
    );
    let boundary = 0;
    let particle = 0;
    for (const { index, segment } of words?.segment(text) ?? []) {
      const end = index + segment.length;
      if (end > limit) {
        if (!index && /^[a-zA-Z]+$/.test(segment) && end <= limit * 1.6)
          boundary = end;
        break;
      }
      if (end < min || /^[をでにがのはへと、。・）]/.test(text[end])) continue;
      boundary = end;
      if (/[をでにがのはへと]$|して$/.test(text.slice(0, end))) particle = end;
    }
    // Latin labels read better on one extra line than split mid-word.
    const space = /^[ -~①-⑳]+$/.test(text) ? text.lastIndexOf(" ", limit) : -1;
    const cut =
      space > 0 && (flexible || space >= min)
        ? space
        : particle || boundary || limit;
    lines.push(text.slice(0, cut).trim());
    text = text.slice(cut).trimStart();
  }
  return [...lines, text];
}

export function diagram(
  m: Model,
  trace: Step[],
  current: string,
  edit?: { selection?: Selection },
  comparison?: { base: Model; diff: Difference },
) {
  // Append ghosts only to the layout. Simulation and trace indices always
  // refer to the candidate, including branches with the same event.
  const edgeCount = m.transitions.length;
  const stateCount = m.states.length;
  const blueEdges = new Set<number>();
  const blueStates = new Set<string>();
  if (comparison) {
    const { base, diff } = comparison;
    for (const t of diff.added_transitions) blueEdges.add(t.index);
    for (const t of diff.changed_transitions) blueEdges.add(t.after_index);
    for (const id of [...diff.added_states, ...diff.changed_states])
      blueStates.add(id);
    m = {
      ...m,
      states: [
        ...m.states,
        ...base.states.filter((s) => diff.removed_states.includes(s.id)),
      ],
      transitions: [
        ...m.transitions,
        ...diff.removed_transitions.map((t) => base.transitions[t.index]),
      ],
    };
  }
  const pick = (kind: Selection["kind"], index: number) => {
    if (!edit) return "";
    const selected =
      edit.selection?.kind === kind && edit.selection.index === index;
    return `data-${kind}="${index}" class="pick${selected ? " selected" : ""}"`;
  };
  const g = new dagre.graphlib.Graph({ multigraph: true });
  const key = (id: string) => "n_" + id;
  g.setGraph({
    rankdir: "LR",
    ranksep: 88,
    nodesep: 44,
    edgesep: 28,
    marginx: 16,
    marginy: 20,
  });
  for (const s of m.states)
    g.setNode(key(s.id), {
      width: Math.max(132, Math.min(12, s.label.length) * 17 + 30),
      height: 60,
    });
  const labels = m.transitions.map((t, i) => {
    const order = trace
      .filter((v) => v.transition === i)
      .map((v) =>
        v.step <= 20
          ? String.fromCharCode(0x245f + v.step)
          : "(" + v.step + ")",
      );
    const number =
      order.length > 4 ? order[0] + "…" + order.at(-1) : order.join("");
    const label =
      (number ? number + " " : "") +
      clip(t.label, /^[ -~]+$/.test(t.label) ? 30 : 18);
    g.setEdge(
      key(t.from),
      key(t.to),
      { width: label.length * 14 + 16, height: 26, labelpos: "c" },
      String(i),
    );
    return { label, number, hot: !!number };
  });
  // Keep three-state previews in the same triangle as the original.
  // Keep loops on the initial state above it and reserve separate return lanes.
  const ids = [
    m.initial,
    ...m.states
      .filter((s) => s.id !== m.initial)
      .map((s) => s.id)
      .reverse(),
  ];
  const routes = m.transitions.map(
    (t) => ids.indexOf(t.from) * 3 + ids.indexOf(t.to),
  );
  // An extra return can pass between the two diagonal lanes when the
  // bottom row is empty. Keep the original arrow in place for comparison.
  if (ids.length === 3 && !routes.includes(5) && !routes.includes(7)) {
    const back = routes.lastIndexOf(3);
    if (back !== routes.indexOf(3)) routes[back] = 9;
  }
  const compact =
    ids.length === 3 &&
    new Set(routes).size === routes.length &&
    !routes.includes(4) &&
    !routes.includes(8) &&
    m.states.every(
      (s) =>
        s.label.length <= 6 ||
        (/^[ -~]+$/.test(s.label) && s.label.length <= 11),
    );
  const small = diagramViewport.matches;
  const layout = ids.length >= 4 ? grid(m, small, edgeCount) : undefined;
  const keyRows: string[] = [],
    backdrops: string[] = [];
  const keyNumbers = new Map<string, number>();
  const branches = new Map<
    number,
    { lines: string[]; vertical: boolean; badge?: number }
  >();
  if (layout) {
    layout.cards.forEach((pos, i) =>
      Object.assign(g.node(key(m.states[i].id)), pos, {
        width: layout.w,
        height: layout.h,
      }),
    );
    layout.edges.forEach(({ x, y, points, indices, vertical, narrow }) => {
      // Ghosts are appended after the current transitions. Keep a gutter
      // between the two groups, even for wrapped and vertical labels.
      const split = indices.findIndex((i) => i >= edgeCount);
      const gap = split > 0 ? 14 : 0;
      const first = m.transitions[indices[0]].label.split("（")[0];
      const shared =
        !gap &&
        indices.length > 1 &&
        first &&
        indices.every((i) => m.transitions[i].label.startsWith(first + "（"));
      const rows = indices.map((i, j) => {
        const raw = m.transitions[i].label;
        const suffix = shared
          ? "・" + raw.slice(first.length + 1).replace(/）$/, "")
          : raw;
        const step = labels[i].number;
        const limit = vertical ? 20 : narrow ? 6 : 10;
        const lines = wrapLabel(
          clip((step ? step + " " : "") + suffix, limit * 3),
          limit,
        );
        if (shared && j === 0) lines.unshift(clip(first, limit));
        return lines;
      });
      const lineCount = rows.flat().length;
      let top = y - (lineCount * 18 + gap) / 2;
      if (!small && !vertical) {
        const w = Math.max(...rows.flat().map((line) => line.length)) * 14 + 8;
        backdrops.push(
          `<rect x="${x - w / 2}" y="${top - 2}" width="${w}" height="${lineCount * 18 + gap + 4}" rx="6" fill="light-dark(#fafcfe,#18222e)" pointer-events="none"/>`,
        );
      }
      let badge: number | undefined;
      if (small) {
        const items = indices
          .map((i) => {
            const color =
              i >= edgeCount
                ? "light-dark(#627389,#b6c6d8)"
                : blueEdges.has(i)
                  ? "light-dark(#2563eb,#8dbdff)"
                  : labels[i].hot
                    ? "light-dark(#b42d36,#ff989f)"
                    : "inherit";
            const separator =
              gap && i === indices[split]
                ? ";margin-top:6px;border-top:1px dashed currentColor;padding-top:6px"
                : "";
            return `<span ${pick("edge", i)} style="color:${color}${separator}">${esc(labels[i].number + " " + m.transitions[i].label)}</span>`;
          })
          .join("");
        // Equal sets of actions can share a key, but never merge edit targets.
        badge = keyNumbers.get(items);
        if (!badge) {
          badge = keyRows.length + 1;
          keyNumbers.set(items, badge);
          keyRows.push(`<li><b>${badge}</b><div>${items}</div></li>`);
        }
      }
      indices.forEach((i, j) => {
        const t = m.transitions[i];
        const edge = g.edge(key(t.from), key(t.to), String(i));
        // Give each branch its own arrow and editing target.
        if (j === split) top += gap;
        const delta =
          (j - (indices.length - 1) / 2) * (small ? 6 : 10) +
          (j < split ? -1 : 1) * (small ? gap / 4 : gap / 2);
        const across = points[0].y === points[points.length - 1].y;
        const lines = rows[j];
        Object.assign(edge, {
          x: vertical && !small ? x + delta : x,
          y: small || vertical ? y : top + lines.length * 9,
          points: points.map((p) => ({
            x: p.x + (across ? 0 : delta),
            y: p.y + (across ? delta : 0),
          })),
        });
        top += lines.length * 18;
        branches.set(i, {
          lines,
          vertical,
          badge: j === 0 ? badge : undefined,
        });
      });
    });
  } else if (compact) {
    const positions = [
      [255, 100],
      [90, 292],
      [420, 292],
    ];
    positions.forEach(([x, y], i) =>
      Object.assign(g.node(key(ids[i])), { x, y, width: 122 }),
    );
    const lanes: Record<number, number[][]> = {
      0: [
        [255, 26],
        [220, 70],
        [220, 26],
        [290, 26],
        [290, 70],
      ],
      1: [
        [65, 172],
        [194, 100],
        [65, 100],
        [65, 262],
      ],
      2: [
        [445, 172],
        [316, 100],
        [445, 100],
        [445, 262],
      ],
      3: [
        [187, 212],
        [126, 262],
        [219, 130],
      ],
      9: [
        [255, 294],
        [151, 294],
        [255, 294],
        [255, 130],
      ],
      6: [
        [323, 212],
        [384, 262],
        [291, 130],
      ],
      5: [
        [255, 277],
        [151, 309],
        [359, 309],
      ],
      7: [
        [255, 349],
        [420, 322],
        [420, 349],
        [90, 349],
        [90, 322],
      ],
    };
    for (const e of g.edges()) {
      const [[x, y], ...points] = lanes[routes[Number(e.name)]];
      Object.assign(g.edge(e), {
        x,
        y,
        points: points.map(([x, y]) => ({ x, y })),
      });
    }
  } else dagre.layout(g);
  const { width, height } =
    layout ??
    (compact
      ? { width: 510, height: routes.includes(7) ? 385 : 346 }
      : g.graph());
  const colors = {
    grey: "#8696aa",
    red: "light-dark(#ca3c43,#ff929a)",
    blue: "light-dark(#2563eb,#8dbdff)",
    ghost: "#b7c3d2",
  };
  const paths: string[] = [],
    tags: string[] = [];
  for (const e of g.edges()) {
    const { points, x, y } = g.edge(e);
    const { label, hot } = labels[Number(e.name)];
    const ghost = Number(e.name) >= edgeCount;
    const blue = blueEdges.has(Number(e.name));
    const marker = ghost ? "ghost" : blue ? "blue" : hot ? "red" : "grey";
    const color = colors[marker];
    const group = ghost
      ? 'pointer-events="none"'
      : pick("edge", Number(e.name));
    const d = points.map((p) => p.x + "," + p.y).join(" ");
    paths.push(
      `<g ${group}>${edit ? `<polyline points="${d}" fill="none" stroke="transparent" stroke-width="20"/>` : ""}<polyline points="${d}" fill="none" stroke="${color}" stroke-width="${blue ? 3.4 : hot ? 2.6 : 1.6}" ${ghost ? 'stroke-dasharray="6 5"' : ""} stroke-linejoin="round" marker-end="url(#${marker})"/></g>`,
    );
    const branch = branches.get(Number(e.name));
    if (small && branch) {
      if (branch.badge)
        tags.push(
          `<g class="route-id"><circle cx="${x}" cy="${y}" r="11" fill="#435974"/><text x="${x}" y="${y + 5}" fill="white" font-size="14" font-weight="700">${branch.badge}</text></g>`,
        );
      continue;
    }
    const route = routes[Number(e.name)];
    const limit =
      route === 0 || route === 7 ? 24 : route === 5 || route === 9 ? 11 : 8;
    const lines =
      branch?.lines ??
      (compact
        ? wrapLabel(
            label,
            /^[ -~①-⑳]+$/.test(label) ? Math.floor(limit * 1.75) : limit,
            true,
          )
        : [label]);
    let hitArea = "";
    if (edit && lines.length > 1 && !branch?.vertical) {
      const w = Math.max(...lines.map((line) => line.length)) * 14 + 8;
      const h = lines.length * 18;
      hitArea = `<rect x="${x - w / 2}" y="${y - h / 2}" width="${w}" height="${h}" style="fill:transparent;stroke:none"/>`;
    }
    if (branch?.vertical) {
      tags.push(
        `<g ${group} ${blue || ghost ? "data-difference" : ""}><text x="${x}" y="${y}" class="edge" style="writing-mode:vertical-rl" fill="${ghost ? "light-dark(#8998ab,#bdcbda)" : blue || hot ? color : "light-dark(#526379,#b6c6d8)"}">${esc(label)}</text></g>`,
      );
      continue;
    }
    tags.push(
      `<g ${group} ${blue || ghost ? "data-difference" : ""}>${hitArea}<text x="${x}" y="${y + 5}" fill="${ghost ? "light-dark(#8998ab,#bdcbda)" : blue || hot ? color : "light-dark(#526379,#b6c6d8)"}" class="edge" font-weight="${hot ? 700 : 500}"><title>${esc(m.transitions[Number(e.name)].label)}</title>${lines.map((l, i) => `<tspan x="${x}" y="${y + 5 + (i - (lines.length - 1) / 2) * 18}">${esc(l)}</tspan>`).join("")}</text></g>`,
    );
  }
  const cards = m.states.map((s, i) => {
    const { x, y, width: w } = g.node(key(s.id));
    const active = current === s.id;
    const ghost = i >= stateCount;
    const blue = blueStates.has(s.id);
    const violation = trace.at(-1)?.state === s.id;
    const detail = !!(s.note || s.files?.length);
    const description =
      [
        ghost ? tr("比較相手にのみ存在", "Only in the comparison design") : "",
        s.id === m.initial ? tr("初期状態", "Initial state") : "",
        active && !edit ? tr("現在の状態", "Current state") : "",
        s.terminal ? tr("終了状態", "Terminal state") : "",
      ]
        .filter(Boolean)
        .join(tr("・", " · ")) || tr("途中の状態", "Intermediate state");
    const tip = `<strong>${esc(s.label)}</strong><small>${description}</small>${s.note ? `<p>${esc(s.note)}</p>` : ""}${(s.files ?? []).map((f) => `<code>${esc(f)}</code>`).join("")}`;
    const h = layout?.h ?? 60;
    const title = layout
      ? s.label.replace(/（[^（）]*）$/, "") || s.label
      : s.label;
    const limit = layout ? (small ? 5 : 10) : 12;
    const normal = layout && small ? 14 : 16;
    const maxRows = layout && small ? 3 : 2;
    const fitted = stateLabel(title, w - 12, normal, maxRows, 700);
    const lines =
      fitted?.lines ??
      (layout
        ? wrapLabel(clip(title, limit * maxRows), limit)
        : [clip(title, limit)]);
    const status = [
      active
        ? `<tspan fill="light-dark(#08786e,#77d8c9)">● ${edit ? tr("初期", "Initial") : tr("現在地", "Current")}</tspan>`
        : "",
      violation
        ? tr(
            '<tspan fill="light-dark(#b42d36,#ff989f)">違反発生</tspan>',
            '<tspan fill="light-dark(#b42d36,#ff989f)">Violation</tspan>',
          )
        : s.terminal
          ? tr("終了", "End")
          : "",
    ]
      .filter(Boolean)
      .join("　");
    const font = fitted?.font ?? normal;
    const stacked = !layout && lines.length > 1;
    const spacing = lines.length === 3 || stacked ? 16 : 20;
    const baseline =
      (status ? (layout || stacked ? -5 : -3) : 5) -
      ((lines.length - 1) * spacing) / 2;
    return `<g tabindex="0" role="group" aria-label="${esc([s.label, description, s.note, ...(s.files ?? [])].filter(Boolean).join(tr("、", ", ")))}" data-tip="${esc(tip)}" ${blue || ghost ? "data-difference" : ""} ${ghost ? 'opacity="0.65"' : pick("state", i)} transform="translate(${x} ${y})">
      <rect x="${-w / 2}" y="${-h / 2}" width="${w}" height="${h}" rx="12" fill="${active ? "light-dark(#edf8f6,#27403f)" : "light-dark(#ffffff,#1d2936)"}" stroke="${blue ? colors.blue : active ? "light-dark(#08786e,#77d8c9)" : "light-dark(#b7c7d5,#64778c)"}" stroke-width="${active ? 3.5 : blue ? 2.6 : 1.3}" ${ghost ? 'stroke-dasharray="6 5"' : ""}/>
      ${detail ? `<circle cx="${w / 2 - 10}" cy="${-h / 2 + 10}" r="3" fill="${blue ? colors.blue : "#509f99"}"/>` : ""}
      <text font-size="${font}" font-weight="700" fill="light-dark(#182f42,#ecf3fb)">${lines.map((l, j) => `<tspan x="0" y="${baseline + j * spacing}">${esc(l)}</tspan>`).join("")}</text>
      ${status ? `<text y="${layout ? 28 : 17}" font-size="12" fill="light-dark(#526379,#b6c6d8)" font-weight="600" ${layout && small && status.includes("　") ? 'textLength="72" lengthAdjust="spacingAndGlyphs"' : ""}>${status}</text>` : ""}</g>`;
  });
  return `<svg role="group" ${layout ? 'class="grid-map"' : ""} aria-label="${tr("状態と操作の流れ", "States and actions")}" viewBox="0 0 ${width} ${height}" style="max-width:${compact ? 620 : width!}px;--diagram-width:${layout ? 0 : comparison ? width! : compact ? 0 : width! * 0.78}px" text-anchor="middle">
    <defs>${Object.entries(colors)
      .map(
        ([id, color]) =>
          `<marker id="${id}" markerWidth="10" markerHeight="10" refX="9" refY="5" orient="auto" markerUnits="userSpaceOnUse"><path d="M0 0L10 5L0 10Z" fill="${color}"/></marker>`,
      )
      .join("")}</defs>
    ${[...paths, ...backdrops, ...tags, ...cards].join("")}</svg>${keyRows.length ? `<ol class="route-key">${keyRows.join("")}</ol>` : ""}`;
}
