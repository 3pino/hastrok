// What is kept of the pen and the paper. The app keeps it in its files (`prefs.rs`); the screen holds what it last
// read.

import { prefs } from './native';

export type Kept = Record<string, unknown>;

export type Store = { read(): Kept; write(part: Kept): void };

/** What of `part` is not in `kept` as it is. */
export const unkept = (kept: Kept, part: Kept): Kept =>
  Object.fromEntries(Object.entries(part).filter(([key, value]) => JSON.stringify(kept[key]) !== JSON.stringify(value)));

/** Up to v0.0.2-beta.3 these were kept in the WebView. */
const PEN = 'hastrok.pen';
const PAPER = 'hastrok.paper';

/** What an earlier version kept there, under the names it has in the files. */
export function earlier(storage: Pick<Storage, 'getItem'>): Kept {
  const read = (key: string): Kept => {
    try {
      return JSON.parse(storage.getItem(key) ?? '{}') ?? {};
    } catch {
      return {};
    }
  };
  const pen = read(PEN);
  const paper = read(PAPER);
  const all = {
    colors: pen.colors,
    customColors: pen.custom,
    color: pen.color,
    width: pen.width,
    background: paper.id,
    grid: paper.grid,
  };
  return Object.fromEntries(Object.entries(all).filter(([, value]) => value !== undefined));
}

let kept: Kept = {};
let writing: Promise<unknown> = Promise.resolve();

export const keptPrefs: Store = {
  read: () => kept,
  write(part) {
    const changed = unkept(kept, part);
    if (Object.keys(changed).length === 0) return;
    kept = { ...kept, ...changed };
    // One after another, so that the last one stays. What cannot be written is kept while the app runs
    writing = writing.then(() => prefs.set(changed)).catch(() => {});
  },
};

/** Read what is kept. What an earlier version kept in the WebView moves to the files. */
export async function loadPrefs(): Promise<void> {
  await writing;
  try {
    const read = await prefs.get();
    const moved = Object.fromEntries(Object.entries(earlier(localStorage)).filter(([key]) => !(key in read)));
    kept = { ...read, ...moved };
    if (Object.keys(moved).length > 0) await prefs.set(moved);
    localStorage.removeItem(PEN);
    localStorage.removeItem(PAPER);
  } catch {
    // Tried again the next time
  }
}
