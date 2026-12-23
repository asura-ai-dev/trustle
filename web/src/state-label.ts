// Keep state boxes fixed. Fit whole words first, reducing the font only if
// the available rows cannot hold them at the normal size.
const context = document.createElement("canvas").getContext("2d")!;
export function stateLabel(
  label: string,
  width: number,
  font: number,
  maxRows: number,
  weight: number,
) {
  if (!/\S\s+\S/.test(label) || !/[a-zA-Z]/.test(label)) return;
  const words = label.trim().split(/\s+/);
  context.font = `${weight} ${font}px ${getComputedStyle(document.body).fontFamily}`;
  const measure = (s: string) =>
    context.measureText(s).width + s.length * font * 0.01;
  const sizes = words.map(measure);
  const space = measure(" ");
  function wrap(limit: number) {
    const lines: string[] = [];
    let used = 0;
    for (let i = 0; i < words.length; i++) {
      if (sizes[i] > limit) return;
      if (!i || used + space + sizes[i] > limit) {
        if (lines.length === maxRows) return;
        lines.push(words[i]);
        used = sizes[i];
      } else {
        lines[lines.length - 1] += " " + words[i];
        used += space + sizes[i];
      }
    }
    return lines;
  }
  for (let size = font; size > 0; size--) {
    const lines = wrap((width * font) / size);
    if (lines) return { lines, font: size };
  }
}
