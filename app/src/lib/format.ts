// The objects of a memo file (docs/format.md). A line's coordinates are whole numbers of 0.01 px and pressures of
// 0.001, each point written as the difference from the one before. A text's are px.

import { isText, STRIDE, type Change, type Item, type TextBox } from './model';

const SCALE = [100, 100, 1000, 1];

/** A value as the file holds it, so that a line looks the same before and after it is saved. */
export const round = {
  position: (v: number) => Math.round(v * SCALE[0]) / SCALE[0],
  pressure: (v: number) => Math.round(Math.min(Math.max(v, 0), 1) * SCALE[2]) / SCALE[2],
  time: (v: number) => Math.round(Math.max(v, 0)),
};

function encodePoints(points: number[]): number[] {
  const out = new Array<number>(points.length);
  const last = [0, 0, 0, 0];
  for (let i = 0; i < points.length; i++) {
    const field = i % STRIDE;
    const value = Math.round(points[i] * SCALE[field]);
    out[i] = value - last[field];
    last[field] = value;
  }
  return out;
}

function decodePoints(encoded: number[]): number[] {
  const out = new Array<number>(encoded.length);
  const sum = [0, 0, 0, 0];
  for (let i = 0; i < encoded.length; i++) {
    const field = i % STRIDE;
    sum[field] += encoded[i];
    out[i] = sum[field] / SCALE[field];
  }
  return out;
}

export function toObject(s: Item): object {
  if (isText(s)) {
    const { id, time, color, x, y, width, size, text, source } = s;
    // A text is changed, unlike a line: what this version does not know of it stays
    return { ...source, id, type: 'text', time, color, x, y, width, size, text };
  }
  return (
    s.source ?? {
      id: s.id,
      type: 'stroke',
      time: s.time,
      color: s.color,
      width: s.width,
      points: encodePoints(s.points),
    }
  );
}

const finite = (value: unknown): value is number => typeof value === 'number' && Number.isFinite(value);

function textOf(o: Record<string, unknown>, id: string): TextBox | null {
  const { x, y, width, size, text } = o;
  if (!finite(x) || !finite(y) || !finite(width) || width <= 0 || typeof text !== 'string') return null;
  return {
    id,
    color: typeof o.color === 'string' ? o.color : '#202124',
    time: finite(o.time) ? o.time : 0,
    x,
    y,
    width,
    size: finite(size) && size > 0 ? size : 20,
    text,
    source: o,
  };
}

/** `null` for other kinds of objects, which stay in the file untouched. */
export function fromObject(object: unknown): Item | null {
  const o = object as Record<string, unknown> | null;
  if (!o || typeof o.id !== 'string') return null;
  if (o.type === 'text') return textOf(o, o.id);
  if (o.type !== 'stroke') return null;
  const points = o.points;
  if (!Array.isArray(points) || points.length === 0 || points.length % STRIDE !== 0) return null;
  if (!points.every((v) => typeof v === 'number' && Number.isFinite(v))) return null;
  return {
    id: o.id,
    color: typeof o.color === 'string' ? o.color : '#202124',
    width: typeof o.width === 'number' && o.width > 0 ? o.width : 3,
    time: typeof o.time === 'number' ? o.time : 0,
    points: decodePoints(points),
    source: o,
  };
}

export function fromObjects(objects: unknown[]): Item[] {
  return objects.map(fromObject).filter((s) => s !== null);
}

export function encodeChange(change: Change): string {
  return JSON.stringify({
    add: change.add.map(({ item, before }) => ({ object: toObject(item), before })),
    remove: change.remove.map((p) => p.item.id),
  });
}
