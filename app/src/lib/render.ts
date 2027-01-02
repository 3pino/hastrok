import { shown } from './color';
import { STRIDE, bounds, isText, overlaps, union, visiblePoints, type Box, type Item, type Stroke, type TextBox } from './model';
import { FONT, LINE_HEIGHT, linesOf } from './text';
import { fit, type View } from './view';

/** A dot is drawn as a line this long (world units): a line of no length may not be drawn at all. */
const DOT = 1e-3;

const paths = new WeakMap<Stroke, { level: number; path: Path2D }>();

/** `scale` is device pixels per world unit. Powers of two: lines are shaped again only as the zoom doubles. */
export function detailLevel(scale: number): number {
  return Math.ceil(Math.log2(scale));
}

function pathOf(s: Stroke, level: number): Path2D {
  const cached = paths.get(s);
  if (cached?.level === level) return cached.path;
  const p = visiblePoints(s, 2 ** -level);
  const path = new Path2D();
  path.moveTo(p[0], p[1]);
  for (let i = 2; i < p.length; i += 2) path.lineTo(p[i], p[i + 1]);
  // A tap is shown as a dot, made by the round caps
  if (p.length === 2 || (p.length === 4 && p[0] === p[2] && p[1] === p[3])) path.lineTo(p[0] + DOT, p[1]);
  paths.set(s, { level, path });
  return path;
}

export function setView(ctx: CanvasRenderingContext2D, view: View, dpr: number): void {
  ctx.setTransform(view.scale * dpr, 0, 0, view.scale * dpr, view.x * dpr, view.y * dpr);
}

export function clear(ctx: CanvasRenderingContext2D): void {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
}

/** Placed as the page places the letters of a box, so that a text does not move when its box is closed. */
export function drawText(ctx: CanvasRenderingContext2D, t: TextBox, dark = false): void {
  ctx.fillStyle = shown(t.color, dark);
  ctx.font = `${t.size}px ${FONT}`;
  ctx.textBaseline = 'alphabetic';
  const { fontBoundingBoxAscent: up = t.size * 0.88, fontBoundingBoxDescent: down = t.size * 0.12 } = ctx.measureText('あ');
  const height = t.size * LINE_HEIGHT;
  const baseline = t.y + (height - up - down) / 2 + up;
  linesOf(t).forEach((line, i) => ctx.fillText(line.text, t.x, baseline + i * height));
}

/** `visible` is in world coordinates. */
export function drawItems(
  ctx: CanvasRenderingContext2D,
  items: Item[],
  visible: Box,
  level: number,
  dark = false,
): void {
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  for (const s of items) {
    if (!overlaps(bounds(s), visible)) continue;
    if (isText(s)) {
      drawText(ctx, s, dark);
      continue;
    }
    ctx.strokeStyle = shown(s.color, dark);
    ctx.lineWidth = s.width;
    ctx.stroke(pathOf(s, level));
  }
}

/** `from` counts points, not numbers of `points`. */
export function drawSegments(ctx: CanvasRenderingContext2D, s: Stroke, from: number, dark = false): void {
  const p = s.points;
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  ctx.strokeStyle = shown(s.color, dark);
  ctx.lineWidth = s.width;
  ctx.beginPath();
  if (from === 0) {
    ctx.moveTo(p[0], p[1]);
    ctx.lineTo(p[0] + DOT, p[1]);
  }
  for (let i = Math.max(from, 1) * STRIDE; i < p.length; i += STRIDE) {
    ctx.moveTo(p[i - STRIDE], p[i - STRIDE + 1]);
    ctx.lineTo(p[i], p[i + 1]);
  }
  ctx.stroke();
}

export function contentOf(items: Item[]): Box | null {
  return items.length > 0 ? items.map(bounds).reduce(union) : null;
}

export function thumbnail(items: Item[], width = 240, height = 160): string {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext('2d')!;
  ctx.fillStyle = '#ffffff';
  ctx.fillRect(0, 0, width, height);
  const content = contentOf(items);
  if (content) {
    const view = fit(content, width, height);
    setView(ctx, view, 1);
    drawItems(ctx, items, content, detailLevel(view.scale));
  }
  return canvas.toDataURL('image/png');
}
