import type { Stroke } from './model';

/** A small repeatable random generator (mulberry32), so that the samples are the same on every run. */
function random(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Lines that look like rows of handwriting, `count` of them, starting at (left, top). */
export function sampleStrokes(count: number, seed: number, left = 40, top = 40): Stroke[] {
  const next = random(seed);
  const perRow = 40;
  const strokes: Stroke[] = [];
  for (let n = 0; n < count; n++) {
    const x0 = left + (n % perRow) * 30 + next() * 6;
    const y0 = top + Math.floor(n / perRow) * 44 + next() * 6;
    const points: number[] = [];
    const length = 20 + Math.floor(next() * 30);
    const turns = 1 + next() * 2.5;
    for (let i = 0; i < length; i++) {
      const t = i / (length - 1);
      const x = x0 + t * 22 + Math.sin(t * turns * Math.PI * 2) * 5;
      const y = y0 + Math.cos(t * turns * Math.PI * 2) * 9 + next();
      points.push(Math.round(x * 10) / 10, Math.round(y * 10) / 10, 0.2 + 0.6 * Math.sin(Math.PI * t), i * 4);
    }
    strokes.push({ id: seed * 100_000 + n, color: '#202124', width: 2, pressure: true, points });
  }
  return strokes;
}
