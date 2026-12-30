import { STRIDE, bounds, overlaps, visiblePoints, widthAt, type Box, type Stroke } from './model';
import type { View } from './view';

/** `width` is the width to stroke the path with; a filled shape has none. */
type Shape = { path: Path2D; width: number | null };

const shapes = new WeakMap<Stroke, { level: number; shape: Shape }>();

/**
 * How finely a picture of `scale` device pixels per world unit is drawn: what would be smaller than one of its
 * pixels is left out. A power of two, so that lines are shaped again only when the zoom has about doubled.
 */
export function detailLevel(scale: number): number {
  return Math.ceil(Math.log2(scale));
}

/**
 * The shape of a finished line at a level of detail: a stroked polyline for a width that does not visibly change,
 * else one filled outline (so that it costs one draw call either way). The line itself keeps all its points.
 */
function shapeOf(s: Stroke, level: number): Shape {
  const cached = shapes.get(s);
  if (cached?.level === level) return cached.shape;
  const shape = shapeFrom(s, 2 ** -level);
  shapes.set(s, { level, shape });
  return shape;
}

function shapeFrom(s: Stroke, pixel: number): Shape {
  const p = visiblePoints(s, pixel);
  const path = new Path2D();
  let min = Infinity;
  let max = 0;
  for (let i = 2; i < p.length; i += 3) {
    min = Math.min(min, p[i]);
    max = Math.max(max, p[i]);
  }
  if (p.length > 3 && (!s.pressure || (max - min) * 2 < pixel)) {
    path.moveTo(p[0], p[1]);
    for (let i = 3; i < p.length; i += 3) path.lineTo(p[i], p[i + 1]);
    return { path, width: s.pressure ? min + max : s.width };
  }
  // Anticlockwise like the quads below: with the nonzero rule, opposite directions would leave holes
  const circle = (i: number) => {
    path.moveTo(p[i] + p[i + 2], p[i + 1]);
    path.arc(p[i], p[i + 1], p[i + 2], 0, Math.PI * 2, true);
  };
  circle(0);
  // The direction of the segment before
  let dx = 0;
  let dy = 0;
  for (let i = 3; i < p.length; i += 3) {
    const ax = p[i - 3];
    const ay = p[i - 2];
    const length = Math.hypot(p[i] - ax, p[i + 1] - ay);
    if (length === 0) continue;
    const ux = (p[i] - ax) / length;
    const uy = (p[i + 1] - ay) / length;
    const r0 = p[i - 1];
    const r = p[i + 2];
    // Where the line turns, the two quads leave a wedge open on the outer side. A triangle closes it; a circle
    // only where the difference would show, r0 (1 - cos(turn / 2)) at its middle
    if (dx || dy) {
      if (r0 * (1 - Math.sqrt(Math.max(0, (1 + dx * ux + dy * uy) / 2))) > pixel / 2) circle(i - 3);
      else {
        // Which side is outer, and the same winding as the quads
        const side = dx * uy - dy * ux > 0 ? -1 : 1;
        const [fx, fy, sx, sy] = side > 0 ? [dx, dy, ux, uy] : [ux, uy, dx, dy];
        path.moveTo(ax, ay);
        path.lineTo(ax - fy * r0 * side, ay + fx * r0 * side);
        path.lineTo(ax - sy * r0 * side, ay + sx * r0 * side);
        path.closePath();
      }
    }
    dx = ux;
    dy = uy;
    path.moveTo(ax - uy * r0, ay + ux * r0);
    path.lineTo(p[i] - uy * r, p[i + 1] + ux * r);
    path.lineTo(p[i] + uy * r, p[i + 1] - ux * r);
    path.lineTo(ax + uy * r0, ay - ux * r0);
    path.closePath();
  }
  if (p.length > 3) circle(p.length - 3);
  return { path, width: null };
}

export function setView(ctx: CanvasRenderingContext2D, view: View, dpr: number): void {
  ctx.setTransform(view.scale * dpr, 0, 0, view.scale * dpr, view.x * dpr, view.y * dpr);
}

export function clear(ctx: CanvasRenderingContext2D): void {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
}

/** Draw the finished lines that are inside `visible` (world coordinates). */
export function drawStrokes(ctx: CanvasRenderingContext2D, strokes: Stroke[], visible: Box, level: number): void {
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  for (const s of strokes) {
    if (!overlaps(bounds(s), visible)) continue;
    const shape = shapeOf(s, level);
    if (shape.width === null) {
      ctx.fillStyle = s.color;
      ctx.fill(shape.path);
    } else {
      ctx.strokeStyle = s.color;
      ctx.lineWidth = shape.width;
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
    drawStrokes(ctx, strokes, box, detailLevel(scale));
  }
  return canvas.toDataURL('image/png');
}
