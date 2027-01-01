// The popup that changes the pen: the thickness above, the colours to the right, the switch between the pen and the
// eraser in the middle. What a movement picks is counted from where the pen touched.

export const SIZES = [
  { name: '細', value: 1.5, dot: 3 },
  { name: '中', value: 3, dot: 7 },
  { name: '太', value: 6, dot: 13 },
] as const;

/** The first three are the ones there at first. */
export const PALETTE = [
  { name: '黒', value: '#202124' },
  { name: '赤', value: '#d93025' },
  { name: '青', value: '#1a73e8' },
  { name: '緑', value: '#188038' },
  { name: 'オレンジ', value: '#e07400' },
  { name: '紫', value: '#9334e6' },
  { name: 'ピンク', value: '#e52592' },
  { name: '青緑', value: '#12a4af' },
  { name: '茶', value: '#795548' },
  { name: '灰色', value: '#5f6368' },
  { name: '黄緑', value: '#7cb342' },
  { name: '黄', value: '#cb9e01' },
] as const;

/** px between the things of an arm. */
export const STEP = 46;
/** Half the width of an arm. */
export const HALF = 31;
const CORNER = 22;
const INNER_CORNER = 9;
const MARGIN = 6;
const UP = 3 * STEP + 28;

export type Choice =
  | { kind: 'size'; index: number }
  | { kind: 'color'; index: number }
  | { kind: 'tool' }
  | { kind: 'palette' };

/** The right arm. `items`: the colours and then the palette. */
export type Arm = { items: number; columns: number; rows: number };

type Point = { x: number; y: number };

export function rightArm(colors: number, width: number): Arm {
  const items = colors + 1;
  const fit = Math.floor((width - 2 * MARGIN - HALF - (HALF + 4)) / STEP);
  const columns = Math.max(1, Math.min(items, fit));
  return { items, columns, rows: Math.ceil(items / columns) };
}

/** From the middle of the popup. */
export const armPlace = (index: number, arm: Arm): Point => ({
  x: ((index % arm.columns) + 1) * STEP,
  y: Math.floor(index / arm.columns) * STEP,
});

const rightEnd = (arm: Arm) => HALF + arm.columns * STEP + 4;
const bottom = (arm: Arm) => (arm.rows - 1) * STEP + HALF;

export function inSight(at: Point, paper: { width: number; height: number }, arm: Arm): Point {
  return {
    x: Math.max(HALF + MARGIN, Math.min(at.x, paper.width - rightEnd(arm) - MARGIN)),
    y: Math.max(UP + MARGIN, Math.min(at.y, paper.height - bottom(arm) - MARGIN)),
  };
}

const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

/** `dx` and `dy` are from where the pen touched. */
export function pick(dx: number, dy: number, arm: Arm): Choice | null {
  if (Math.hypot(dx, dy) < STEP * 0.55) return { kind: 'tool' };
  // With more rows than one, moving to the right and down reaches the rows below the first
  const inRows = arm.rows > 1 && dx > HALF && dy >= -STEP / 2 && dy < (arm.rows - 0.5) * STEP;
  if (inRows || Math.abs(dx) > Math.abs(dy)) {
    if (dx < 0) return null;
    const column = clamp(Math.round(dx / STEP) - 1, 0, arm.columns - 1);
    const row = clamp(Math.round(dy / STEP), 0, arm.rows - 1);
    const index = Math.min(arm.items - 1, row * arm.columns + column);
    return index === arm.items - 1 ? { kind: 'palette' } : { kind: 'color', index };
  }
  if (dy > 0) return null;
  return { kind: 'size', index: clamp(Math.round(-dy / STEP) - 1, 0, SIZES.length - 1) };
}

/** `dx` and `dy` are counted from the middle of the popup. `null` between and beyond the arms. */
export function under(dx: number, dy: number, arm: Arm): Choice | null {
  const places: [Choice, Point][] = [
    [{ kind: 'tool' }, { x: 0, y: 0 }],
    ...SIZES.map((_, index): [Choice, Point] => [{ kind: 'size', index }, { x: 0, y: -(index + 1) * STEP }]),
    ...Array.from({ length: arm.items }, (_, index): [Choice, Point] => [
      index === arm.items - 1 ? { kind: 'palette' } : { kind: 'color', index },
      armPlace(index, arm),
    ]),
  ];
  return places.find(([, place]) => Math.abs(dx - place.x) <= STEP / 2 && Math.abs(dy - place.y) <= STEP / 2)?.[0] ?? null;
}

export function sameChoice(a: Choice | null, b: Choice | null): boolean {
  if (!a || !b) return a === b;
  return a.kind === b.kind && (!('index' in a) || a.index === (b as { index: number }).index);
}

/** The middle is at (0, 0). */
export function outline(arm: Arm): string {
  const w = HALF;
  const r = CORNER;
  const c = INNER_CORNER;
  const e = rightEnd(arm);
  const b = bottom(arm);
  const top = `M${-w} ${-UP + r}a${r} ${r} 0 0 1 ${r} ${-r}h${2 * (w - r)}a${r} ${r} 0 0 1 ${r} ${r}V${-w - c}q0 ${c} ${c} ${c}H${e - r}a${r} ${r} 0 0 1 ${r} ${r}`;
  // Rows below the first fill the corner between the two arms
  return `${top}V${b - r}a${r} ${r} 0 0 1 ${-r} ${r}H${-w + r}a${r} ${r} 0 0 1 ${-r} ${-r}Z`;
}
