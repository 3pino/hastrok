/** A handwritten line in world coordinates (CSS px at 100 %). */
export type Stroke = {
  id: number;
  color: string;
  width: number;
  /** The width follows the pen pressure. */
  pressure: boolean;
  /** x, y, pressure (0..1), time (ms from the start of the line): STRIDE numbers per point. */
  points: number[];
};

export const STRIDE = 4;

export type Box = { minX: number; minY: number; maxX: number; maxY: number };

export function pointCount(s: Stroke): number {
  return s.points.length / STRIDE;
}

/** The width of the line at a point of the given pressure. */
export function widthAt(width: number, pressure: boolean, p: number): number {
  if (!pressure) return width;
  return width * (0.3 + 1.4 * Math.min(Math.max(p, 0), 1));
}

const boxes = new WeakMap<Stroke, Box>();

/** The area a line covers, its width included. A line is never changed after it is made, so this is cached. */
export function bounds(s: Stroke): Box {
  const cached = boxes.get(s);
  if (cached) return cached;
  const box = { minX: Infinity, minY: Infinity, maxX: -Infinity, maxY: -Infinity };
  for (let i = 0; i < s.points.length; i += STRIDE) {
    const r = widthAt(s.width, s.pressure, s.points[i + 2]) / 2;
    box.minX = Math.min(box.minX, s.points[i] - r);
    box.minY = Math.min(box.minY, s.points[i + 1] - r);
    box.maxX = Math.max(box.maxX, s.points[i] + r);
    box.maxY = Math.max(box.maxY, s.points[i + 1] + r);
  }
  boxes.set(s, box);
  return box;
}

/**
 * The points of a line that show in a picture where `pixel` world units make one device pixel: x, y and radius for
 * each. A point closer than that to the one before, with the same width to the pixel, would not show.
 */
export function visiblePoints(s: Stroke, pixel: number): number[] {
  const p = s.points;
  const kept: number[] = [];
  for (let i = 0; i < p.length; i += STRIDE) {
    const r = widthAt(s.width, s.pressure, p[i + 2]) / 2;
    const n = kept.length;
    const last = i === p.length - STRIDE;
    if (n > 0 && !last && Math.hypot(p[i] - kept[n - 3], p[i + 1] - kept[n - 2]) < pixel && Math.abs(r - kept[n - 1]) * 2 < pixel) {
      continue;
    }
    kept.push(p[i], p[i + 1], r);
  }
  return kept;
}

/**
 * What changed in a memo: lines added and the ids of lines removed, one JSON object in each line of the text.
 * The lines are in the order they were written, which is the order of their ids.
 */
export function applyChanges(strokes: Stroke[], log: string): Stroke[] {
  const byId = new Map(strokes.map((s) => [s.id, s]));
  for (const line of log.split('\n')) {
    let change: { add?: Stroke[]; remove?: number[] };
    try {
      change = JSON.parse(line);
    } catch {
      continue; // an empty line, or one cut off by the app being closed
    }
    for (const id of change.remove ?? []) byId.delete(id);
    for (const s of change.add ?? []) byId.set(s.id, s);
  }
  return [...byId.values()].sort((a, b) => a.id - b.id);
}

export function overlaps(a: Box, b: Box): boolean {
  return a.minX <= b.maxX && a.maxX >= b.minX && a.minY <= b.maxY && a.maxY >= b.minY;
}

function segmentDistance(px: number, py: number, ax: number, ay: number, bx: number, by: number): number {
  const dx = bx - ax;
  const dy = by - ay;
  const length = dx * dx + dy * dy;
  const t = length === 0 ? 0 : Math.min(Math.max(((px - ax) * dx + (py - ay) * dy) / length, 0), 1);
  return Math.hypot(px - ax - t * dx, py - ay - t * dy);
}

/** Whether a circle at (x, y) touches the line (the eraser). */
export function hits(s: Stroke, x: number, y: number, radius: number): boolean {
  const reach = radius + s.width / 2;
  if (!overlaps(bounds(s), { minX: x - radius, minY: y - radius, maxX: x + radius, maxY: y + radius })) {
    return false;
  }
  const p = s.points;
  if (p.length === STRIDE) return Math.hypot(x - p[0], y - p[1]) <= reach;
  for (let i = STRIDE; i < p.length; i += STRIDE) {
    if (segmentDistance(x, y, p[i - STRIDE], p[i - STRIDE + 1], p[i], p[i + 1]) <= reach) return true;
  }
  return false;
}
