// The colours to write with, and the colour and thickness in use, kept on this device for the next memo.

import { PALETTE, SIZES } from './penMenu';

const KEY = 'hastrok.pen';

export type Pen = { colors: string[]; color: string; width: number };

type Store = Pick<Storage, 'getItem' | 'setItem'>;

export function loadPen(store: Store = localStorage): Pen {
  let saved: Partial<Record<keyof Pen, unknown>> = {};
  try {
    saved = JSON.parse(store.getItem(KEY) ?? '{}') ?? {};
  } catch {
    // Unreadable: as if nothing was kept
  }
  const known: string[] = PALETTE.map((c) => c.value);
  let colors = Array.isArray(saved.colors) ? [...new Set(saved.colors as string[])].filter((c) => known.includes(c)) : [];
  if (colors.length === 0) colors = known.slice(0, 3);
  return {
    colors,
    color: colors.includes(saved.color as string) ? (saved.color as string) : colors[0],
    width: SIZES.some((s) => s.value === saved.width) ? (saved.width as number) : SIZES[1].value,
  };
}

export function savePen(pen: Pen, store: Store = localStorage): void {
  try {
    store.setItem(KEY, JSON.stringify(pen));
  } catch {
    // Kept only while the app runs
  }
}
