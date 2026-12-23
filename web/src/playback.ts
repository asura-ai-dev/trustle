import { t } from "./i18n";
import { esc } from "./escape";

type Step = {
  node: string;
  label: string;
  action: string;
  actionEn?: string;
  noteEn: string;
  note: string;
  via?: number;
};
export type Flow = { labelEn: string; label: string; steps: Step[] };

export function playback() {
  const el = (id: string) => document.getElementById(id)!;
  const plate = document.querySelector(".figure-plate")!;
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const guide = el("flowGuide");
  const routes = el("flowRoutes");
  const prev = el("flowPrevBtn") as HTMLButtonElement;
  const next = el("flowNextBtn") as HTMLButtonElement;
  let flows: Flow[] = [];
  let prepare: () => void;
  let route = -1,
    step = 0,
    elapsed = 0,
    frame = 0,
    last = 0;
  let moving = false,
    playing = false,
    held = false,
    stepping = false;
  const steps = () => flows[route]?.steps ?? [];
  const atEnd = () => !moving && step === steps().length - 1;
  const trace = () => document.querySelector<SVGPathElement>(".flow-trace")!;
  const spark = () => document.querySelector<SVGGElement>(".flow-spark")!;
  const moveMs = (length: number) =>
    Math.min(1150, Math.max(560, 420 + length * 0.75));
  const restMs = (note: string) =>
    Math.min(2900, 1100 + note.length * 55) + (reduced.matches ? 600 : 0);

  function drawSpark() {
    const path = trace(),
      length = path.getTotalLength();
    const x = Math.min(1, elapsed / moveMs(length));
    const distance =
      length * (x < 0.5 ? 4 * x ** 3 : 1 - (-2 * x + 2) ** 3 / 2);
    const p = path.getPointAtLength(distance);
    path.setAttribute("stroke-dasharray", `${distance} ${length + 10}`);
    spark().setAttribute("transform", `translate(${p.x} ${p.y})`);
  }
  function tick(now: number) {
    elapsed += Math.min(64, Math.max(0, now - last));
    last = now;
    if (moving) {
      if (elapsed >= moveMs(trace().getTotalLength())) return go(step, false);
      drawSpark();
    } else if (elapsed >= restMs(t(steps()[step].note, steps()[step].noteEn)))
      return go(step + 1, true);
    frame = requestAnimationFrame(tick);
  }
  function go(i: number, animate: boolean) {
    step = i;
    elapsed = 0;
    moving = animate && !reduced.matches;
    if (!moving) stepping = false;
    if (atEnd()) playing = false;
    paint();
  }
  function start(i: number) {
    prepare();
    route = i;
    playing = true;
    go(0, false);
  }
  function pause() {
    if (route < 0) return false;
    playing = stepping = false;
    paint();
    return true;
  }
  function end() {
    route = -1;
    playing = moving = stepping = false;
    paint();
  }
  function paint() {
    cancelAnimationFrame(frame);
    const svg = el("diagramSvg");
    const active = route >= 0,
      lit = active && !held;
    plate.classList.toggle("is-flowing", active);
    plate.classList.toggle("is-held", active && held);
    svg.classList.toggle("is-flowing", lit);
    const path = steps();
    const reached = step - Number(moving);
    const nodes = path.map((s) => s.node);
    const edges = path.map((s) => s.via);
    svg
      .querySelectorAll<SVGGElement>(".svg-node,.svg-edge,.svg-caption")
      .forEach((g) => {
        const first =
          g.dataset.node !== undefined
            ? nodes.indexOf(g.dataset.node)
            : edges.indexOf(Number(g.dataset.edge));
        const passed = lit && first >= 0 && first <= reached;
        g.classList.toggle("is-passed", passed);
        g.classList.toggle("is-ahead", lit && first > reached);
        g.classList.toggle("is-off", lit && first < 0);
        g.classList.toggle("is-now", lit && nodes[reached] === g.dataset.node);
      });
    if (lit) paintLayer(svg, path, reached);
    el("flowPlayBtn").classList.toggle("is-playing", playing);
    el("flowPlayLabel").textContent = playing
      ? t("一時停止", "Pause")
      : !active
        ? t("流れを再生", "Play flow")
        : atEnd()
          ? t("もう一度", "Replay")
          : t("続きを再生", "Resume");
    prev.disabled = !active || step === 0;
    next.disabled = !active || atEnd();
    for (const btn of [prev, next])
      btn.setAttribute("aria-disabled", String(btn.disabled));
    routes
      .querySelectorAll("button")
      .forEach((btn, i) =>
        btn.setAttribute("aria-pressed", String(route === i)),
      );
    const key = active ? `${route}:${step}` : "";
    if (guide.dataset.key !== key) {
      guide.dataset.key = key;
      const s = path[step];
      guide.innerHTML = active
        ? `<span class="flow-count">${step + 1} / ${path.length}</span>
        <span class="flow-move">${esc(t(s.action, s.actionEn ?? s.action))}<i>${step ? "→" : "·"}</i>${esc(s.label)}</span>
        <span class="flow-note">${esc(t(s.note, s.noteEn))}</span>`
        : "";
    }
    if (lit && (playing || stepping)) {
      last = performance.now();
      frame = requestAnimationFrame(tick);
    }
  }
  function paintLayer(svg: HTMLElement, path: Step[], reached: number) {
    const ring = svg.querySelector<SVGGElement>(".flow-ring")!;
    const scale =
      ring.ownerSVGElement!.getBoundingClientRect().width /
      ring.ownerSVGElement!.viewBox.baseVal.width;
    const key = `${route}:${reached}`;
    if (ring.dataset.key !== key) {
      ring.dataset.key = key;
      const n = svg
        .querySelector<SVGRectElement>(".is-now .node-box")!
        .getBBox();
      const w = 3 * Math.min(2, Math.max(1, 0.6 / scale));
      ring.innerHTML = [0.26, 0.17, 0.1, 0.055, 0.025]
        .map((opacity, i) => {
          const gap = w * (i + 0.9);
          return `<rect x="${n.x - gap}" y="${n.y - gap}" width="${n.width + gap * 2}" height="${n.height + gap * 2}" rx="${13 + gap}" stroke-width="${w}" opacity="${opacity}"/>`;
        })
        .join("");
      ring.classList.remove("is-in");
      void ring.getBoundingClientRect();
      ring.classList.add("is-in");
    }
    trace().style.display = spark().style.display = moving ? "" : "none";
    if (!moving) return;
    const edge = svg.querySelector(
      `[data-edge="${path[step].via}"] .edge-path`,
    )!;
    trace().setAttribute("d", edge.getAttribute("d")!);
    const r = Math.max(5, 3.2 / scale);
    spark().children[0].setAttribute("r", String(r * 2.7));
    spark().children[1].setAttribute("r", String(r));
    drawSpark();
  }
  el("flowPlayBtn").onclick = () => {
    if (route < 0 || atEnd()) start(Math.max(route, 0));
    else if (playing) pause();
    else {
      playing = true;
      paint();
    }
  };
  prev.onclick = () => {
    playing = false;
    go(step - 1, false);
  };
  next.onclick = () => {
    playing = false;
    stepping = step < steps().length - 1;
    go(step + Number(stepping), stepping);
  };
  el("flowExitBtn").onclick = () => {
    end();
    el("flowPlayBtn").focus({ preventScroll: true });
  };
  reduced.onchange = () => {
    if (moving && reduced.matches) go(step, false);
  };
  return {
    pause,
    end,
    hold(value: boolean) {
      held = value;
      paint();
    },
    reset(data: Flow[], beforeStart: () => void) {
      prepare = beforeStart;
      flows = data;
      held = false;
      end();
      document.querySelector<HTMLElement>(".flow-controls")!.hidden =
        !flows.length;
      routes.replaceChildren(
        ...flows.map((f, i) => {
          const btn = document.createElement("button");
          btn.className = "flow-route";
          btn.textContent = t(f.label, f.labelEn);
          btn.onclick = () => start(i);
          return btn;
        }),
      );
    },
  };
}
