// Handwriting as the recognizers take it: one run of writing at a time, with its strokes in the order written

import { bounds, STRIDE, union, type Box, type Stroke } from './model';

/** px; `points` of each stroke are x, y and ms, from the top left of the line and the start of its first stroke. */
export type Line = { width: number; height: number; strokes: number[][] };

/** px; the least taken as the size of a character, for writing that is only dots. */
const SMALLEST = 12;

/** The size of a character as written: most strokes are nearly that long, across or down. */
function characterSize(strokes: Stroke[]): number {
  const sizes = strokes
    .map((s) => {
      const b = bounds(s);
      return Math.max(b.maxX - b.minX, b.maxY - b.minY);
    })
    .sort((a, b) => a - b);
  return Math.max(sizes[Math.floor(sizes.length * 0.8)], SMALLEST);
}

const boxOf = (strokes: Stroke[]): Box => strokes.map(bounds).reduce(union);
const middle = (s: Stroke) => (bounds(s).minY + bounds(s).maxY) / 2;

/** Two lines written so close that they touch are cut where the fewest strokes cross. */
function cut(band: Stroke[], size: number): Stroke[][] {
  const { minY, maxY } = boxOf(band);
  if (maxY - minY <= size * 1.8) return [band];
  // Between two ends of strokes next to each other
  const ends = band.flatMap((s) => [bounds(s).minY, bounds(s).maxY]).sort((a, b) => a - b);
  const middles = band.map(middle);
  // A cut must leave strokes on both sides
  const from = Math.max(minY + size * 0.5, Math.min(...middles));
  const to = Math.min(maxY - size * 0.5, Math.max(...middles));
  let best: { at: number; crossed: number; gap: number } | null = null;
  for (let i = 1; i < ends.length; i++) {
    const at = (ends[i - 1] + ends[i]) / 2;
    if (at <= from || at > to) continue;
    const crossed = band.filter((s) => bounds(s).minY < at && bounds(s).maxY > at).length;
    const gap = ends[i] - ends[i - 1];
    if (!best || crossed < best.crossed || (crossed === best.crossed && gap > best.gap)) best = { at, crossed, gap };
  }
  if (!best || best.crossed > Math.max(1, band.length * 0.1)) return [band];
  const { at } = best;
  return [band.filter((s) => middle(s) < at), band.filter((s) => middle(s) >= at)].flatMap((part) => cut(part, size));
}

/** Far longer than a character, up and down or flat across: a brace, an underline, a part of a drawing. */
function isRule(s: Stroke, size: number): boolean {
  const b = bounds(s);
  const height = b.maxY - b.minY;
  return height > size * 2.5 || (b.maxX - b.minX > size * 2 && height < size * 0.4);
}

/**
 * A line apart where it is wide open: words set far from each other are read far better on their own.
 */
function runs(line: Stroke[], size: number): Stroke[][] {
  const found: { strokes: Set<Stroke>; right: number }[] = [];
  for (const s of [...line].sort((a, b) => bounds(a).minX - bounds(b).minX)) {
    const { minX, maxX } = bounds(s);
    const run = found.at(-1);
    if (run && minX - run.right <= size * 1.5) {
      run.strokes.add(s);
      run.right = Math.max(run.right, maxX);
    } else found.push({ strokes: new Set([s]), right: maxX });
  }
  return found.map((run) => line.filter((s) => run.strokes.has(s)));
}

/**
 * The lines of writing, from the top, each as its runs from the left; a run keeps the order its strokes were
 * written in. Strokes that are no part of the writing are in none of them.
 */
export function splitLines(strokes: Stroke[]): Stroke[][][] {
  if (strokes.length === 0) return [];
  const size = characterSize(strokes);
  const letters = strokes.filter((s) => !isRule(s, size));
  const bands: { strokes: Set<Stroke>; top: number; bottom: number }[] = [];
  for (const s of [...letters].sort((a, b) => bounds(a).minY - bounds(b).minY)) {
    const { minY, maxY } = bounds(s);
    const band = bands.at(-1);
    // Strokes whose heights overlap, and those apart that still fit in one character, such as the two of 二
    const joins =
      band &&
      (minY <= band.bottom || (minY - band.bottom < size * 0.5 && Math.max(band.bottom, maxY) - band.top <= size * 1.3));
    if (joins) {
      band.strokes.add(s);
      band.bottom = Math.max(band.bottom, maxY);
    } else bands.push({ strokes: new Set([s]), top: minY, bottom: maxY });
  }
  return bands.flatMap((band) => cut(letters.filter((s) => band.strokes.has(s)), size)).map((line) => runs(line, size));
}

const tenth = (value: number) => Math.round(value * 10) / 10;

/** The runs of `splitLines(strokes)`, as the recognizers take them. */
export function inkOf(strokes: Stroke[], lines: Stroke[][][]): Line[] {
  const size = strokes.length > 0 ? characterSize(strokes) : SMALLEST;
  return lines.flat().map((line) => {
    const box = boxOf(line);
    const start = Math.min(...line.map((s) => s.time));
    return {
      width: tenth(box.maxX - box.minX),
      height: tenth(Math.max(box.maxY - box.minY, size)),
      strokes: line.map((s) => {
        const points: number[] = [];
        for (let i = 0; i < s.points.length; i += STRIDE) {
          points.push(tenth(s.points[i] - box.minX), tenth(s.points[i + 1] - box.minY), s.time - start + s.points[i + 3]);
        }
        return points;
      }),
    };
  });
}

/** What was `read`, a string for each run, put together as it lies in `lines`. */
export function textOf(lines: Stroke[][][], read: string[]): string {
  let next = 0;
  return lines
    .map((line) => line.map(() => read[next++] ?? '').filter(Boolean).join(' '))
    .filter(Boolean)
    .join('\n');
}

/**
 * What a text holds once `read` is added to it: on a new line when the writing is below the text, which ends at
 * `bottom` and has letters of `size`, and else right after it.
 */
export function joined(text: string, read: string, below: { top: number; bottom: number; size: number }): string {
  if (!text) return read;
  if (below.top <= below.bottom - below.size * 0.75) return text + read;
  return `${text.replace(/\n$/, '')}\n${read}`;
}
