import type { Model } from "./diagram";

type Point = { x: number; y: number };
const col = (slot: number) => slot % 3;
const row = (slot: number) => Math.floor(slot / 3);

// Place hubs first. For up to nine states, search a bounded 3-column grid,
// pruning as soon as a partial arrangement costs more than the best one.
// Beyond that use declaration order, folding each row back on itself.
export function arrange(count: number, links: number[][], initial: number, editorial = false) {
  const rows = Math.ceil(count / 3);
  let best = Array.from({ length: count }, (_, i) =>
    row(i) % 2 ? i + 2 - 2 * col(i) : i,
  );
  if (count > 9) return best;
  const neighbors = best.map(() => new Set<number>());
  for (const [a, b] of links) {
    neighbors[a].add(b);
    neighbors[b].add(a);
  }
  const order = neighbors
    .map((_, i) => i)
    .sort((a, b) => neighbors[b].size - neighbors[a].size);
  const slots = best.map(() => -1);
  const mids = new Uint8Array(25);
  let lowest = Infinity;
  function search(depth: number, used: number, cost: number) {
    if (depth === count) {
      lowest = cost;
      best = slots.slice();
      return;
    }
    const id = order[depth];
    for (let s = 0; s < 3 * rows; s++) {
      if (used & (1 << s)) continue;
      let score = cost + (id === initial ? s * (editorial ? 12 : 0.02) : 0);
      const occupied = [];
      for (const other of neighbors[id]) {
        const t = slots[other];
        if (other === id) {
          if (row(s) !== 0 && (!editorial || row(s) !== rows - 1)) score += 10;
          continue;
        }
        if (t < 0) continue;
        const dx = Math.abs(col(s) - col(t)),
          dy = Math.abs(row(s) - row(t));
        const mid = (row(s) + row(t)) * 5 + col(s) + col(t);
        // Opposite diagonals share a midpoint. Prefer an outside return
        // lane to a crossing or a line through an intervening state.
        if (mids[mid]++) score += 14;
        occupied.push(mid);
        if (dx <= 1 && dy <= 1) score += dx + dy;
        else if (dx === 0 && col(s) !== 1) score += 6;
        else if (dy === 0 && (row(s) === rows - 1 || (editorial && !row(s)))) score += 5;
        else score += 24;
      }
      if (score < lowest) {
        slots[id] = s;
        search(depth + 1, used | (1 << s), score);
        slots[id] = -1;
      }
      for (const mid of occupied) mids[mid]--;
    }
  }
  search(0, 0, 0);
  return best;
}

export function grid(m: Model, small: boolean, edgeCount: number) {
  const indices = new Map(m.states.map((s, i) => [s.id, i]));
  const bundles = new Map<string, number[]>();
  m.transitions.forEach(({ from, to }, i) => {
    const key = from + ":" + to;
    if (!bundles.has(key)) bundles.set(key, []);
    bundles.get(key)!.push(i);
  });
  const groups = [...bundles.values()];
  const links = groups.map(([i]) => {
    const { from, to } = m.transitions[i];
    return [indices.get(from)!, indices.get(to)!];
  });
  const slots = arrange(m.states.length, links, indices.get(m.initial)!);
  const width = small ? 390 : 1000,
    w = small ? 84 : 178,
    h = small ? 74 : 78;
  const mixed = groups.some((group) => group[0] < edgeCount && group.at(-1)! >= edgeCount);
  const margin = small ? 22 : mixed ? 56 : 46,
    step = small ? 160 : 205;
  const top = links.some(([a, b]) => a === b && row(slots[a]) === 0) ? 104 : 56;
  const last = top + (Math.ceil(slots.length / 3) - 1) * step;
  const cards = slots.map((s) => ({
    x: width / 2 + (col(s) - 1) * (width / 2 - margin - w / 2),
    y: top + row(s) * step,
  }));
  let height = last + 56;
  const edges = links.map(([a, b], k) => {
    const start = cards[a],
      end = cards[b];
    const dx = end.x - start.x,
      dy = end.y - start.y;
    const { from, to } = m.transitions[groups[k][0]];
    const both = bundles.has(to + ":" + from);
    const cx = (start.x + end.x) / 2,
      cy = (start.y + end.y) / 2;
    function route(x: number, y: number, ...points: Point[]) {
      return {
        x,
        y,
        points,
        indices: groups[k],
        narrow: both && !dx && !!dy,
        vertical: !!dy && !dx && Math.abs(dy) > step,
      };
    }
    if (a === b) {
      const d = w * 0.3,
        y = cy - h / 2;
      return route(
        cx,
        y - 42,
        { x: cx - d, y },
        { x: cx - d, y: y - 42 },
        { x: cx + d, y: y - 42 },
        { x: cx + d, y },
      );
    }
    if (Math.abs(dy) > step && !dx) {
      const side = cx <= width / 2 ? -1 : 1;
      const x = side < 0 ? margin / 2 : width - margin / 2;
      return route(
        x,
        cy,
        { x: start.x + (side * w) / 2, y: start.y },
        { x, y: start.y },
        { x, y: end.y },
        { x: end.x + (side * w) / 2, y: end.y },
      );
    }
    if (Math.abs(dx) > width / 2 && !dy) {
      const y = start.y + h / 2 + 44;
      height = Math.max(height, y + 30);
      return route(
        cx,
        y,
        { x: start.x, y: start.y + h / 2 },
        { x: start.x, y },
        { x: end.x, y },
        { x: end.x, y: end.y + h / 2 },
      );
    }
    if (!dy) {
      const y = cy + (both ? Math.sign(dx) * (small ? 18 : 21) : 0);
      return route(
        cx,
        y + (both && !small ? Math.sign(dx) * 14 : 0),
        { x: start.x + (Math.sign(dx) * w) / 2, y },
        { x: end.x - (Math.sign(dx) * w) / 2, y },
      );
    }
    if (!dx) {
      const x = cx + (both ? -Math.sign(dy) * (small ? 15 : 47) : 0);
      return route(
        x,
        cy,
        { x, y: start.y + (Math.sign(dy) * h) / 2 },
        { x, y: end.y - (Math.sign(dy) * h) / 2 },
      );
    }
    const sx = Math.sign(dx),
      sy = Math.sign(dy);
    const offset = both ? sx * 22 : 0;
    return route(
      cx,
      cy + offset,
      { x: start.x + sx * w * 0.4, y: start.y + (sy * h) / 2 },
      { x: cx - sx * 0.18 * Math.abs(dx), y: cy + offset - sy * 12 },
      { x: cx + sx * 0.18 * Math.abs(dx), y: cy + offset + sy * 12 },
      { x: end.x - sx * w * 0.4, y: end.y - (sy * h) / 2 },
    );
  });
  return { width, height, w, h, cards, edges };
}
