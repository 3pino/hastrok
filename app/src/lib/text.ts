import type { Box, TextBox } from './model';

export const FONT_SIZES = [
  { name: '小', value: 15 },
  { name: '中', value: 20 },
  { name: '大', value: 30 },
] as const;

/** Of the font size. */
export const LINE_HEIGHT = 1.5;
export const FONT = "system-ui, 'Noto Sans JP', sans-serif";

export type Line = { text: string; width: number };

const measured = new WeakMap<TextBox, Line[]>();

let ruler: HTMLDivElement | null = null;

// The page wraps the lines, so that they break where the box being typed in breaks them (Japanese rules included)
function measure(item: TextBox): Line[] {
  ruler ??= document.createElement('div');
  ruler.style.cssText = `position: absolute; left: -100000px; top: 0; visibility: hidden; margin: 0; padding: 0; border: 0;
    white-space: pre-wrap; overflow-wrap: break-word; letter-spacing: normal; font-family: ${FONT};
    font-size: ${item.size}px; line-height: ${LINE_HEIGHT}; width: ${item.width}px`;
  document.body.append(ruler);
  const range = document.createRange();
  const lines: Line[] = [];
  for (const paragraph of item.text.split('\n')) {
    ruler.textContent = paragraph;
    const node = ruler.firstChild;
    const from = lines.length;
    let top = -Infinity;
    let left = 0;
    let at = 0;
    for (const letter of paragraph) {
      range.setStart(node!, at);
      range.setEnd(node!, (at += letter.length));
      const box = range.getClientRects()[0];
      if (box && box.top > top + item.size / 2) {
        top = box.top;
        left = box.left;
        lines.push({ text: '', width: 0 });
      }
      const line = lines.at(-1)!;
      line.text += letter;
      if (box) line.width = Math.max(line.width, box.right - left);
    }
    if (lines.length === from) lines.push({ text: '', width: 0 });
  }
  ruler.remove();
  return lines;
}

export function linesOf(item: TextBox): Line[] {
  let lines = measured.get(item);
  if (!lines) measured.set(item, (lines = measure(item)));
  return lines;
}

/** The area the letters cover, which may be narrower than where the lines wrap. */
export function textBounds(item: TextBox): Box {
  const lines = linesOf(item);
  return {
    minX: item.x,
    minY: item.y,
    maxX: item.x + Math.max(item.size, ...lines.map((line) => line.width)),
    maxY: item.y + lines.length * item.size * LINE_HEIGHT,
  };
}
