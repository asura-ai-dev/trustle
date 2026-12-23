import { stateLabel } from "./state-label";
import { t } from "./i18n";
import type { Model } from "./diagram";
import { esc } from "./escape";
import { arrange } from "./grid";
import type { Difference } from "./options";

type Box = { x: number; y: number; w: number; h: number };
const width = 1040;
export const compact = matchMedia("(max-width: 720px)");
const textWidth = (s: string) =>
  Array.from(s).reduce((n, c) => n + (c.charCodeAt(0) < 128 ? 0.57 : 1), 0);
function lines(s: string, limit: number, maxRows = 2) {
  const size = textWidth(s);
  if (size <= limit) return [s];
  const target = Math.min(
    limit,
    Math.ceil(size / Math.min(maxRows, Math.ceil(size / limit))),
  );
  // Prefer word boundaries when the full label fits on the available lines.
  if (/^[ -~]+$/.test(s) && s.includes(" ")) {
    const words = s.split(" ");
    const rows = [words[0]];
    for (const word of words.slice(1)) {
      const i = rows.length - 1;
      if (textWidth(rows[i] + " " + word) <= limit) rows[i] += " " + word;
      else rows.push(word);
    }
    if (rows.length <= maxRows && rows.every((row) => textWidth(row) <= limit))
      return rows;
  }
  const rows = [""];
  for (const c of s) {
    const i = rows.length - 1;
    if (textWidth(rows[i] + c) <= (i === maxRows - 1 ? limit : target))
      rows[i] += c;
    else if (rows.length < maxRows) rows.push(c);
    else {
      rows[i] = Array.from(rows[i]).slice(0, -1).join("") + "…";
      break;
    }
  }
  return rows;
}

// Lanes use a fixed page direction, even when the endpoints are reversed.
function curve(
  a: Box,
  b: Box,
  lane: number,
  count: number,
  rowGap: number,
  firstRow: boolean,
) {
  const dx = b.x - a.x,
    dy = b.y - a.y;
  const sx = Math.sign(dx),
    sy = Math.sign(dy);
  const { x, y } = a;
  const small = compact.matches;
  const spread = small ? 84 : 58;
  const port = lane * Math.min(42, (Math.min(a.w, b.w) - 48) / count);
  if (a === b) {
    const side = firstRow ? -1 : 1;
    const top = y + (side * a.h) / 2,
      reach = top + side * 72;
    const cx =
      x +
      lane * Math.min(small ? 142 : 112, (a.w - 44) / Math.max(1, count - 1));
    return `M ${cx - 21} ${top} C ${cx - 40} ${reach},${cx + 40} ${reach},${cx + 21} ${top + side * 5}`;
  }
  if (!dy && Math.abs(dx) > 440) {
    const side = firstRow ? -1 : 1;
    const top = y + (side * a.h) / 2;
    const h =
      top + side * ((small ? 202 : 166) + (lane + (count - 1) / 2) * spread);
    return `M ${x + port} ${top} C ${x + port - sx * 64} ${h},${b.x + port + sx * 64} ${h},${b.x + port} ${top + side * 5}`;
  }
  if (!dy) {
    const start = x + (sx * a.w) / 2,
      end = b.x - sx * (b.w / 2 + 6);
    const level = y + lane * Math.min(30, (a.h - 16) / count);
    const bend = y + lane * spread * 1.38;
    return `M ${start} ${level} C ${(start + end) / 2} ${bend},${(start + end) / 2} ${bend},${end} ${level}`;
  }
  if (Math.abs(dy) > rowGap && !dx) {
    const side = x <= width / 2 ? -1 : 1;
    const outer = x + side * (140 + port / 2);
    const end = b.x + side * (b.w / 2 + 6);
    return `M ${x + (side * a.w) / 2} ${y} C ${outer} ${y},${outer} ${y + 30 * sy},${outer} ${y + 60 * sy} S ${outer} ${b.y},${end} ${b.y}`;
  }
  const start = y + (sy * a.h) / 2,
    finish = b.y - sy * (b.h / 2 + 6);
  if (Math.abs(dy) > rowGap) {
    const mid = x + sx * 127 + port;
    return `M ${x + port} ${start} C ${x + port} ${start + sy * 75},${mid} ${start + sy * 40},${mid} ${y + sy * rowGap} C ${mid} ${finish - sy * 98},${b.x + port} ${finish - sy * 98},${b.x + port} ${finish}`;
  }
  if (!dx) {
    const bend = x + lane * (small ? 134 : 104);
    return `M ${x + port} ${start} C ${bend} ${start + sy * 62},${bend} ${finish - sy * 62},${x + port} ${finish}`;
  }
  const x1 = x + sx * a.w * 0.23 + port;
  const x2 = b.x - sx * b.w * 0.23 + port;
  const level = (start + finish) / 2 - sx * sy * lane * spread * 1.2;
  return `M ${x1} ${start} C ${x1} ${level},${x2} ${level},${x2} ${finish}`;
}

const overlaps = (a: Box, b: Box) =>
  Math.abs(a.x - b.x) < (a.w + b.w) / 2 + 5 &&
  Math.abs(a.y - b.y) < (a.h + b.h) / 2 + 5;

// Sample in SVG units so the clearance test also covers long return curves.
// Every candidate, including the least-bad one in a crowded diagram, stays
// on a short normal to the middle half of its own path.
function captions(
  svg: SVGSVGElement,
  transitions: Model["transitions"],
  boxes: Box[],
  height: number,
) {
  const occupied: Box[] = [];
  const paths = Array.from(svg.querySelectorAll<SVGPathElement>(".edge-path"));
  const curves = paths.map((p) => {
    const len = p.getTotalLength();
    const n = Math.max(1, Math.ceil(len / 3));
    const points = Array.from({ length: n + 1 }, (_, i) => {
      const { x, y } = p.getPointAtLength((len * i) / n);
      return { x, y };
    });
    const bounds = p.getBBox();
    return { len, points, bounds };
  });
  const small = compact.matches;
  const spacing = small ? 21 : 16;
  const labels = paths.map((p, i) => {
    const label = transitions[i].label;
    const { len, bounds } = curves[i];
    const narrow = bounds.width < 170 || bounds.height > bounds.width;
    const rows = lines(label, small ? (narrow ? 5 : 7) : narrow ? 7 : 9, 3);
    const w = Math.max(
      46,
      ...rows.map((s) => textWidth(s) * (small ? 18 : 12.6) + 12),
    );
    const h = rows.length * spacing + 4;
    const choices = [];
    for (let step = -8; step <= 8; step++) {
      const t = len * (0.5 + step / 32);
      const pt = p.getPointAtLength(t),
        a = p.getPointAtLength(t - 1),
        b = p.getPointAtLength(t + 1);
      const dx = b.x - a.x,
        dy = b.y - a.y,
        norm = Math.hypot(dx, dy) || 1;
      for (const offset of [0, 8, -8, 16, -16, 22, -22, 30, -30, 38, -38]) {
        const x = pt.x - (offset * dy) / norm,
          y = pt.y + (offset * dx) / norm;
        const box = { x, y, w, h };
        let cost = Math.abs(step) * 2 + Math.abs(offset) * 0.5;
        if (x < w / 2 || x > width - w / 2 || y < h / 2 || y > height - h / 2)
          cost += 1e6;
        if (boxes.some((b) => overlaps(b, box))) cost += 1e5;
        let nearest = Infinity;
        for (const [j, { points, bounds }] of curves.entries()) {
          if (
            x < bounds.x - w / 2 - 48 ||
            x > bounds.x + bounds.width + w / 2 + 48 ||
            y < bounds.y - h / 2 - 48 ||
            y > bounds.y + bounds.height + h / 2 + 48
          )
            continue;
          let hit = false;
          for (const q of points) {
            const u = Math.abs(q.x - x),
              v = Math.abs(q.y - y);
            if (u < w / 2 + 4 && v < h / 2 + 4) hit = true;
            if (i !== j) nearest = Math.min(nearest, u * u + v * v);
          }
          if (hit) cost += i === j ? 60 : 1e7;
        }
        const margin = Math.sqrt(nearest) - Math.abs(offset);
        if (margin < 4) cost += 1e8;
        cost += Math.max(0, 14 - margin) * 3;
        choices.push({ box, cost });
      }
    }
    choices.sort((a, b) => a.cost - b.cost);
    return {
      p,
      label,
      rows,
      choices,
      free: choices.filter((c) => c.cost < 1e4).length,
    };
  });
  // Place constrained labels first. Keep data-edge identity independent of order.
  const positions = new Map<SVGPathElement, Box>();
  for (const { p, choices } of [...labels].sort((a, b) => a.free - b.free)) {
    let best = choices[0].box,
      score = Infinity;
    for (const { box, cost } of choices) {
      if (cost >= score) break;
      const penalty = occupied.some((b) => overlaps(box, b)) ? 1e4 : 0;
      if (cost + penalty < score) {
        score = cost + penalty;
        best = box;
      }
    }
    occupied.push(best);
    positions.set(p, best);
  }
  for (const { p, label, rows } of labels) {
    const { x, y, w, h } = positions.get(p)!;
    const cls = p.classList.contains("edge-added")
      ? "is-added"
      : p.classList.contains("edge-removed")
        ? "is-removed"
        : "";
    const group = p.parentElement!.cloneNode(false) as SVGGElement;
    group.classList.replace("svg-edge", "svg-caption");
    svg.querySelector(".flow-layer")!.before(group);
    group.insertAdjacentHTML(
      "beforeend",
      `
      <rect class="edge-label-bg" x="${x - w / 2}" y="${y - h / 2}" width="${w}" height="${h}" rx="6"/>
      <text class="edge-label ${cls}" text-anchor="middle"><title>${esc(label)}</title>${rows.map((s, k) => `<tspan x="${x}" y="${y + spacing / 4 + (k - (rows.length - 1) / 2) * spacing}">${esc(s)}</tspan>`).join("")}</text>`,
    );
  }
}

export function drawDiagram(
  wrap: HTMLElement,
  m: Model,
  diff: Difference | null,
  base?: Model,
) {
  const small = compact.matches;
  const dense = m.transitions.length > m.states.length * 1.5;
  const rowGap = dense ? (small ? 364 : 260) : small ? 246 : 168;
  const states = [
    ...m.states,
    ...(base?.states.filter((s) => diff?.removed_states.includes(s.id)) ?? []),
  ];
  const transitions = [
    ...m.transitions,
    ...(diff?.removed_transitions.map((t) => base!.transitions[t.index]) ?? []),
  ];
  const ids = new Map(states.map((s, i) => [s.id, i]));
  const links = transitions.map((t) => [ids.get(t.from)!, ids.get(t.to)!]);
  // Freeze the published layout before adding any comparison-only nodes.
  const count = m.states.length;
  const current = links.slice(0, m.transitions.length);
  const slots = arrange(count, current, ids.get(m.initial)!, true);
  const used = new Set(slots);
  let next = count < 3 ? 3 : 0;
  while (slots.length < states.length) {
    while (used.has(next)) next++;
    slots.push(next++);
  }
  const padding = (row: number) => {
    const across = current.filter(
      ([a, b]) =>
        Math.floor(slots[a] / 3) === row &&
        Math.floor(slots[b] / 3) === row &&
        Math.abs(slots[a] - slots[b]) === 2,
    ).length;
    const loop = current.some(
      ([a, b]) => a === b && Math.floor(slots[a] / 3) === row,
    );
    return across
      ? (small ? 272 : 200) + (across - 1) * (small ? 64 : 44)
      : loop
        ? small
          ? 172
          : 134
        : small
          ? 120
          : 88;
  };
  const top = padding(0);
  const last = Math.floor(Math.max(...slots) / 3);
  const height = top + last * rowGap + padding(last);
  const boxes = states.map((s, i) => ({
    x:
      width / 2 +
      ((slots[i] % 3) - 1) * 350 +
      (count < 3 && i < count ? (3 - count) * 175 : 0),
    y: top + Math.floor(slots[i] / 3) * rowGap,
    w: small
      ? 218
      : Math.max(150, Math.min(228, Math.ceil(textWidth(s.label) * 15.5) + 48)),
    h: small ? 94 : 58,
  }));
  const nodesHtml = states
    .map((s, i) => {
      const { x, y, w, h } = boxes[i];
      const initial = s.id === m.initial;
      const added =
        diff?.added_states.includes(s.id) ||
        diff?.changed_states.includes(s.id);
      const cls = [
        initial ? "is-initial" : "",
        s.terminal ? "is-terminal" : "",
        i >= m.states.length ? "is-removed" : added ? "is-added" : "",
      ].join(" ");
      const fitted = stateLabel(s.label, w - 20, small ? 25 : 15, 2, 600);
      const rows = fitted?.lines ?? lines(s.label, small ? 8 : 13);
      const font = fitted ? ` style="font-size:${fitted.font}px"` : "";
      return `<g class="svg-node ${cls}" data-node="${esc(s.id)}" tabindex="0" role="button" aria-label="${esc(s.label)}" aria-describedby="floatingTip">
      <rect class="node-box" x="${x - w / 2}" y="${y - h / 2}" width="${w}" height="${h}" rx="13" filter="url(#paper-shadow)"/>
      ${initial ? `<rect class="node-inner" x="${x - w / 2 + 5}" y="${y - h / 2 + 5}" width="${w - 10}" height="${h - 10}" rx="9"/>` : ""}
      <text class="node-label"${font} text-anchor="middle">${rows.map((line, k) => `<tspan x="${x}" y="${y + (small ? 9 : 5.5) + (k - (rows.length - 1) / 2) * (small ? 30 : 19)}">${esc(line)}</tspan>`).join("")}</text></g>`;
    })
    .join("");
  const edgesHtml = links
    .map(([a, b], i) => {
      const group = links.flatMap(([u, v], j) =>
        (u === a && v === b) || (u === b && v === a) ? [j] : [],
      );
      const lane = group.indexOf(i) - (group.length - 1) / 2;
      const added =
        diff?.added_transitions.some((t) => t.index === i) ||
        diff?.changed_transitions.some((t) => t.after_index === i);
      const removed = i >= m.transitions.length;
      const marker = removed ? "-removed" : added ? "-accent" : "";
      const cls = removed
        ? "edge-removed"
        : added
          ? "edge-added"
          : diff
            ? "edge-diff-dim"
            : "";
      return `<g class="svg-edge" data-edge="${i}"><path class="edge-path ${cls}" d="${curve(boxes[a], boxes[b], lane, group.length, rowGap, slots[a] < 3)}" marker-end="url(#craft-arr${marker})"/></g>`;
    })
    .join("");
  wrap.innerHTML = `
    <svg class="diagram-svg" id="diagramSvg" viewBox="0 0 ${width} ${height}" role="group" aria-label="${esc(m.title)} ${t("の流れ図", "flow diagram")}">
      <defs>
        <filter id="paper-shadow" x="-10%" y="-12%" width="120%" height="132%">
          <feDropShadow dx="0" dy="2.5" stdDeviation="3" flood-color="#231914" flood-opacity="0.08" />
        </filter>
        <marker id="craft-arr" viewBox="0 0 12 12" refX="9.5" refY="6" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
          <path d="M 1.5 2 L 10.5 6 L 1.5 10 Q 3.5 6, 1.5 2 Z" fill="var(--edge-stroke)" />
        </marker>
        <marker id="craft-arr-accent" viewBox="0 0 12 12" refX="9.5" refY="6" markerWidth="7.5" markerHeight="7.5" orient="auto-start-reverse">
          <path d="M 1.5 2 L 10.5 6 L 1.5 10 Q 3.5 6, 1.5 2 Z" fill="var(--accent)" />
        </marker>
        <marker id="craft-arr-removed" viewBox="0 0 12 12" refX="9.5" refY="6" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
          <path d="M 1.5 2 L 10.5 6 L 1.5 10 Q 3.5 6, 1.5 2 Z" fill="var(--removed)" />
        </marker>
        <radialGradient id="flow-glow">
          <stop class="flow-glow-core" offset="0.25" />
          <stop class="flow-glow-edge" offset="1" />
        </radialGradient>
      </defs>
      ${edgesHtml}
      <g class="flow-layer" id="flowLayer" aria-hidden="true">
        <g class="flow-ring"></g>
        <path class="flow-trace" />
        <g class="flow-spark"><circle fill="url(#flow-glow)" /><circle /></g>
      </g>
      ${nodesHtml}
    </svg>
  `;

  captions(wrap.querySelector("svg")!, transitions, boxes, height);
  return states;
}
