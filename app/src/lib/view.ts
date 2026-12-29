/** screen = world * scale + (x, y), in CSS px of the canvas area. */
export type View = { scale: number; x: number; y: number };

export type Point = { x: number; y: number };

export const MIN_SCALE = 0.1;
export const MAX_SCALE = 8;

export function toWorld(view: View, p: Point): Point {
  return { x: (p.x - view.x) / view.scale, y: (p.y - view.y) / view.scale };
}

/** Zoom by `factor`, keeping what is under `at` where it is. */
export function zoomAt(view: View, at: Point, factor: number): View {
  const scale = Math.min(Math.max(view.scale * factor, MIN_SCALE), MAX_SCALE);
  const k = scale / view.scale;
  return { scale, x: at.x - (at.x - view.x) * k, y: at.y - (at.y - view.y) * k };
}

/** Two fingers moved from `from` to `to`: zoom by their distance and follow their middle. */
export function pinch(view: View, from: [Point, Point], to: [Point, Point]): View {
  const middle = (a: Point, b: Point) => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });
  const length = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);
  const m0 = middle(...from);
  const m1 = middle(...to);
  const d0 = length(...from);
  const d1 = length(...to);
  const zoomed = zoomAt(view, m0, d0 > 0 && d1 > 0 ? d1 / d0 : 1);
  return { scale: zoomed.scale, x: zoomed.x + m1.x - m0.x, y: zoomed.y + m1.y - m0.y };
}
