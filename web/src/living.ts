import { diagram, diagramViewport } from "./diagram";

const canvas = document.getElementById("figure-canvas")!;
const hide = () => document.getElementById("state-tip")?.remove();
function show(e: Event) {
  const node = e.target instanceof Element && e.target.closest<SVGGElement>("[data-tip]");
  hide();
  if (!node) return;
  const tip = document.createElement("div");
  tip.id = "state-tip";
  tip.setAttribute("role", "tooltip");
  // diagram() escapes the label, note and every filename before embedding.
  tip.innerHTML = node.dataset.tip!;
  document.body.append(tip);
  const box = node.getBoundingClientRect();
  const { width, height } = tip.getBoundingClientRect();
  tip.style.left = Math.max(8, Math.min(innerWidth - width - 8, box.left + (box.width - width) / 2)) + "px";
  tip.style.top = Math.max(8, box.bottom + height + 18 <= innerHeight ? box.bottom + 10 : box.top - height - 10) + "px";
}
canvas.addEventListener("pointerover", e => {if (e.pointerType !== "touch") show(e)});
canvas.addEventListener("pointerout", e => {if (e.pointerType !== "touch") hide()});
canvas.addEventListener("focusin", show);
canvas.addEventListener("focusout", hide);
document.addEventListener("pointerdown", show);
document.addEventListener("scroll", hide, true);
document.addEventListener("keydown", e => {if (e.key === "Escape") hide()});
export { diagram, diagramViewport };
