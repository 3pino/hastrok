import { shown } from './color';
import { STRIDE, bounds, overlaps, union, visiblePoints, type Box, type Stroke } from './model';
import { fit, type View } from './view';

/** A dot is drawn as a line this long (world units): a line of no length may not be drawn at all. */
const DOT = 1e-3;

const paths = new WeakMap<Stroke, { level: number; path: Path2D }>();

/**
 * How finely a picture of `scale` device pixels per world unit is drawn: what would be smaller than one of its
 * pixels is left out. A power of two, so that lines are shaped again only when the zoom has about doubled.
 */
export function detailLevel(scale: number): number {
  return Math.ceil(Math.log2(scale));
}

/** The path of a finished line at a level of detail. The line itself keeps all its points. */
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

/** Draw the finished lines that are inside `visible` (world coordinates). `dark` for a dark paper. */
export function drawStrokes(
  ctx: CanvasRenderingContext2D,
  strokes: Stroke[],
  visible: Box,
  level: number,
  dark = false,
): void {
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  for (const s of strokes) {
    if (!overlaps(bounds(s), visible)) continue;
    ctx.strokeStyle = shown(s.color, dark);
    ctx.lineWidth = s.width;
    ctx.stroke(pathOf(s, level));
  }
}

/** Draw the segments of a line that is being written, from the point at index `from`. */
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

export function contentOf(strokes: Stroke[]): Box | null {
  return strokes.length > 0 ? strokes.map(bounds).reduce(union) : null;
}

/** A small picture of the lines for the list, as a data URL. */
export function thumbnail(strokes: Stroke[], width = 240, height = 160): string {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext('2d')!;
  ctx.fillStyle = '#ffffff';
  ctx.fillRect(0, 0, width, height);
  const content = contentOf(strokes);
  if (content) {
    const view = fit(content, width, height);
    setView(ctx, view, 1);
    drawStrokes(ctx, strokes, content, detailLevel(view.scale));
  }
  return canvas.toDataURL('image/png');
}
