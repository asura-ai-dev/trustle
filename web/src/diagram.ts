import type { Difference } from "./options";
import dagre from "@dagrejs/dagre";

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
  states: (Named & { terminal: boolean })[];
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
export const esc = (s: string) =>
  s
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
const clip = (s: string, n: number) =>
  s.length > n ? s.slice(0, n - 1) + "…" : s;

const words =
  typeof Intl.Segmenter === "function"
    ? new Intl.Segmenter("ja", { granularity: "word" })
    : undefined;

function wrapLabel(text: string, limit: number) {
  const lines: string[] = [];
  while (text.length > limit) {
    const min = Math.min(
      Math.ceil(limit / 2),
      Math.max(3, text.length - limit),
    );
    let boundary = 0;
    let particle = 0;
    for (const { index, segment } of words?.segment(text) ?? []) {
      const end = index + segment.length;
      if (end > limit) break;
      if (end < min || /^[をでにがのはへと、。]/.test(text[end])) continue;
      boundary = end;
      if (/[をでにがのはへと]$|して$/.test(text.slice(0, end))) particle = end;
    }
    const cut = particle || boundary || limit;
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
    const label = (number ? number + " " : "") + clip(t.label, 18);
    g.setEdge(
      key(t.from),
      key(t.to),
      { width: label.length * 14 + 16, height: 26, labelpos: "c" },
      String(i),
    );
    return { label, hot: !!number };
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
    m.states.every((s) => s.label.length <= 6);
  if (compact) {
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
  const { width, height } = compact
    ? { width: 510, height: routes.includes(7) ? 385 : 346 }
    : g.graph();
  const colors = {
    grey: "#8696aa",
    red: "#ca3c43",
    blue: "#2563eb",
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
    const route = routes[Number(e.name)];
    const limit =
      route === 0 || route === 7 ? 24 : route === 5 || route === 9 ? 11 : 8;
    const lines = compact ? wrapLabel(label, limit) : [label];
    let hitArea = "";
    if (edit && lines.length > 1) {
      const w = Math.max(...lines.map((line) => line.length)) * 14 + 8;
      const h = lines.length * 18;
      hitArea = `<rect x="${x - w / 2}" y="${y - h / 2}" width="${w}" height="${h}" style="fill:transparent;stroke:none"/>`;
    }
    tags.push(
      `<g ${group}>${hitArea}<text x="${x}" y="${y + 5}" fill="${ghost ? "#8998ab" : blue || hot ? color : "#526379"}" class="edge" font-weight="${hot ? 700 : 500}"><title>${esc(m.transitions[Number(e.name)].label)}</title>${lines.map((l, i) => `<tspan x="${x}" y="${y + 5 + (i - (lines.length - 1) / 2) * 18}">${esc(l)}</tspan>`).join("")}</text></g>`,
    );
  }
  const cards = m.states.map((s, i) => {
    const { x, y, width: w } = g.node(key(s.id));
    const active = current === s.id;
    const ghost = i >= stateCount;
    const blue = blueStates.has(s.id);
    const violation = trace.at(-1)?.state === s.id;
    const status = [
      active
        ? `<tspan fill="#08786e">● ${edit ? "初期" : "現在地"}</tspan>`
        : "",
      violation
        ? '<tspan fill="#b42d36">違反発生</tspan>'
        : s.terminal
          ? "終了"
          : "",
    ]
      .filter(Boolean)
      .join("　");
    return `<g ${ghost ? 'opacity="0.58" pointer-events="none"' : pick("state", i)} transform="translate(${x} ${y})"><title>${esc(s.label)} (${esc(s.id)})</title>
      <rect x="${-w / 2}" y="-30" width="${w}" height="60" rx="12" fill="${active ? "#edf8f6" : "#ffffff"}" stroke="${blue ? colors.blue : active ? "#08786e" : "#b7c7d5"}" stroke-width="${active ? 3.5 : blue ? 2.6 : 1.3}" ${ghost ? 'stroke-dasharray="6 5"' : ""}/>
      <text y="${status ? -3 : 6}" font-size="16" font-weight="700" fill="#182f42">${esc(clip(s.label, 12))}</text>
      ${status ? `<text y="17" font-size="12" fill="#526379" font-weight="600">${status}</text>` : ""}</g>`;
  });
  return `<svg role="img" aria-label="状態と操作の流れ" viewBox="0 0 ${width} ${height}" style="max-width:${compact ? 620 : width!}px;min-width:${compact ? 0 : width! * 0.78}px" text-anchor="middle">
    <defs>${Object.entries(colors)
      .map(
        ([id, color]) =>
          `<marker id="${id}" markerWidth="10" markerHeight="10" refX="9" refY="5" orient="auto" markerUnits="userSpaceOnUse"><path d="M0 0L10 5L0 10Z" fill="${color}"/></marker>`,
      )
      .join("")}</defs>
    ${[...paths, ...tags, ...cards].join("")}</svg>`;
}
