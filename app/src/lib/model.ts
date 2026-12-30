/** A handwritten line in world coordinates (CSS px at 100 %). */
export type Stroke = {
  id: string;
  color: string;
  width: number;
  /** When the line was started, ms since 1970. */
  time: number;
  /** x, y, pressure (0..1), ms from the start of the line: STRIDE numbers per point, rounded as in the file. */
  points: number[];
  /** The object in the file this line was read from, kept with whatever this version does not know of it. */
  source?: object;
};

export const STRIDE = 4;

export type Box = { minX: number; minY: number; maxX: number; maxY: number };

/** A line and the one that was right above it, where it goes back to. */
export type Placed = { stroke: Stroke; before: string | null };

/** Lines added and removed at one time. */
export type Change = { add: Placed[]; remove: Placed[] };

export function newId(): string {
  const random = crypto.getRandomValues(new Uint32Array(2));
  return `${Date.now().toString(36)}-${random[0].toString(36)}${random[1].toString(36)}`;
}

export function pointCount(s: Stroke): number {
  return s.points.length / STRIDE;
}

const boxes = new WeakMap<Stroke, Box>();

/** The area a line covers, its width included. A line is never changed after it is made, so this is cached. */
export function bounds(s: Stroke): Box {
  const cached = boxes.get(s);
  if (cached) return cached;
  const box = { minX: Infinity, minY: Infinity, maxX: -Infinity, maxY: -Infinity };
  const r = s.width / 2;
  for (let i = 0; i < s.points.length; i += STRIDE) {
    box.minX = Math.min(box.minX, s.points[i] - r);
    box.minY = Math.min(box.minY, s.points[i + 1] - r);
    box.maxX = Math.max(box.maxX, s.points[i] + r);
    box.maxY = Math.max(box.maxY, s.points[i + 1] + r);
  }
  boxes.set(s, box);
  return box;
}

export function union(a: Box, b: Box): Box {
  return {
    minX: Math.min(a.minX, b.minX),
    minY: Math.min(a.minY, b.minY),
    maxX: Math.max(a.maxX, b.maxX),
    maxY: Math.max(a.maxY, b.maxY),
  };
}

export function overlaps(a: Box, b: Box): boolean {
  return a.minX <= b.maxX && a.maxX >= b.minX && a.minY <= b.maxY && a.maxY >= b.minY;
}

/**
 * The points of a line that show in a picture where `pixel` world units make one device pixel: x and y for each.
 * A point closer than that to the one before would not show.
 */
export function visiblePoints(s: Stroke, pixel: number): number[] {
  const p = s.points;
  const kept: number[] = [];
  for (let i = 0; i < p.length; i += STRIDE) {
    const n = kept.length;
    const last = i === p.length - STRIDE;
    if (n > 0 && !last && Math.hypot(p[i] - kept[n - 2], p[i + 1] - kept[n - 1]) < pixel) continue;
    kept.push(p[i], p[i + 1]);
  }
  return kept;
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

/** The removal of `removed` from `strokes`, each with the line right above it. */
export function removal(strokes: Stroke[], removed: Set<Stroke>): Placed[] {
  const placed: Placed[] = [];
  for (let i = 0; i < strokes.length; i++) {
    if (removed.has(strokes[i])) placed.push({ stroke: strokes[i], before: strokes[i + 1]?.id ?? null });
  }
  return placed;
}

/** The change that takes `change` back. Removed lines go back from the last one, so that each finds its place. */
export function invert(change: Change): Change {
  return { add: [...change.remove].reverse(), remove: change.add };
}

/**
 * The lines with a change: the removed ones taken out, then each added one put right below its `before`, or on
 * top. A line that is there already is replaced. The file is changed in the same way (src-tauri/src/document.rs).
 */
export function applyChange(strokes: Stroke[], change: Change): Stroke[] {
  const gone = new Set(change.remove.map((p) => p.stroke.id));
  const result = gone.size > 0 ? strokes.filter((s) => !gone.has(s.id)) : strokes.slice();
  if (change.add.length === 0) return result;
  const present = new Set(result.map((s) => s.id));
  for (const { stroke, before } of change.add) {
    const at = present.has(stroke.id) ? result.findIndex((s) => s.id === stroke.id) : -1;
    if (at >= 0) {
      result[at] = stroke;
      continue;
    }
    const above = before !== null && present.has(before) ? result.findIndex((s) => s.id === before) : -1;
    if (above >= 0) result.splice(above, 0, stroke);
    else result.push(stroke);
    present.add(stroke.id);
  }
  return result;
}
