import { STRIDE, bounds, overlaps, widthAt, type Box, type Stroke } from './model';
import type { View } from './view';

type Shape = { path: Path2D; fill: boolean };

const shapes = new WeakMap<Stroke, Shape>();

/**
 * The shape of a finished line: a stroked polyline for a fixed width, or one filled outline for a width that
 * follows the pressure (so that it costs one draw call either way).
 */
function shapeOf(s: Stroke): Shape {
  const cached = shapes.get(s);
  if (cached) return cached;
  const path = new Path2D();
  const p = s.points;
  const single = p.length === STRIDE;
  if (!s.pressure && !single) {
    path.moveTo(p[0], p[1]);
    for (let i = STRIDE; i < p.length; i += STRIDE) path.lineTo(p[i], p[i + 1]);
  } else {
    for (let i = 0; i < p.length; i += STRIDE) {
      const r = widthAt(s.width, s.pressure, p[i + 2]) / 2;
      // Anticlockwise like the quads below: with the nonzero rule, opposite directions would leave holes
      path.moveTo(p[i] + r, p[i + 1]);
      path.arc(p[i], p[i + 1], r, 0, Math.PI * 2, true);
      if (i === 0) continue;
      const ax = p[i - STRIDE];
      const ay = p[i - STRIDE + 1];
      const length = Math.hypot(p[i] - ax, p[i + 1] - ay);
      if (length === 0) continue;
      const nx = -(p[i + 1] - ay) / length;
      const ny = (p[i] - ax) / length;
      const r0 = widthAt(s.width, s.pressure, p[i - STRIDE + 2]) / 2;
      path.moveTo(ax + nx * r0, ay + ny * r0);
      path.lineTo(p[i] + nx * r, p[i + 1] + ny * r);
      path.lineTo(p[i] - nx * r, p[i + 1] - ny * r);
      path.lineTo(ax - nx * r0, ay - ny * r0);
      path.closePath();
    }
  }
  const shape = { path, fill: s.pressure || single };
  shapes.set(s, shape);
  return shape;
}

export function setView(ctx: CanvasRenderingContext2D, view: View, dpr: number): void {
  ctx.setTransform(view.scale * dpr, 0, 0, view.scale * dpr, view.x * dpr, view.y * dpr);
}

export function clear(ctx: CanvasRenderingContext2D): void {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
}

/** Draw the finished lines that are inside `visible` (world coordinates). */
export function drawStrokes(ctx: CanvasRenderingContext2D, strokes: Stroke[], visible: Box): void {
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  for (const s of strokes) {
    if (!overlaps(bounds(s), visible)) continue;
    const shape = shapeOf(s);
    if (shape.fill) {
      ctx.fillStyle = s.color;
      ctx.fill(shape.path);
    } else {
      ctx.strokeStyle = s.color;
      ctx.lineWidth = s.width;
      ctx.stroke(shape.path);
    }
  }
}

/** Draw the segments of a line that is being written, from the point at index `from` of `points`. */
export function drawSegments(ctx: CanvasRenderingContext2D, s: Stroke, from: number): void {
  const p = s.points;
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  ctx.strokeStyle = s.color;
  ctx.fillStyle = s.color;
  if (from === 0) {
    ctx.beginPath();
    ctx.arc(p[0], p[1], widthAt(s.width, s.pressure, p[2]) / 2, 0, Math.PI * 2);
    ctx.fill();
  }
  for (let i = Math.max(from, 1) * STRIDE; i < p.length; i += STRIDE) {
    ctx.lineWidth = widthAt(s.width, s.pressure, p[i + 2]);
    ctx.beginPath();
    ctx.moveTo(p[i - STRIDE], p[i - STRIDE + 1]);
    ctx.lineTo(p[i], p[i + 1]);
    ctx.stroke();
  }
}

/** A small picture of the lines for the list, as a data URL. */
export function thumbnail(strokes: Stroke[], width = 240, height = 160): string {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext('2d')!;
  ctx.fillStyle = '#ffffff';
  ctx.fillRect(0, 0, width, height);
  if (strokes.length > 0) {
    const box = strokes.map(bounds).reduce((a, b) => ({
      minX: Math.min(a.minX, b.minX),
      minY: Math.min(a.minY, b.minY),
      maxX: Math.max(a.maxX, b.maxX),
      maxY: Math.max(a.maxY, b.maxY),
    }));
    const scale = Math.min(1, (width - 16) / (box.maxX - box.minX), (height - 16) / (box.maxY - box.minY));
    setView(ctx, { scale, x: 8 - box.minX * scale, y: 8 - box.minY * scale }, 1);
    drawStrokes(ctx, strokes, box);
  }
  return canvas.toDataURL('image/png');
}
