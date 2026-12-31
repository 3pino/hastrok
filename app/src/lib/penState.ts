// The colours to write with, the colour and thickness in use, and the colours the user made, kept on this device
// for the next memo.

import { isHex, renewed } from './color';
import { PALETTE, SIZES } from './penMenu';

const KEY = 'hastrok.pen';

export type Pen = { colors: string[]; color: string; width: number; custom: string[] };

type Store = Pick<Storage, 'getItem' | 'setItem'>;

/** The colours of a kept list that are colours, as they are now, each once. */
const listed = (saved: unknown) =>
  Array.isArray(saved) ? [...new Set(saved.filter(isHex).map((c) => renewed(c).toLowerCase()))] : [];

export function loadPen(store: Store = localStorage): Pen {
  let saved: Partial<Record<keyof Pen, unknown>> = {};
  try {
    saved = JSON.parse(store.getItem(KEY) ?? '{}') ?? {};
  } catch {
    // Unreadable: as if nothing was kept
  }
  const preset: string[] = PALETTE.map((c) => c.value);
  const custom = listed(saved.custom).filter((c) => !preset.includes(c));
  let colors = listed(saved.colors).filter((c) => preset.includes(c) || custom.includes(c));
  if (colors.length === 0) colors = preset.slice(0, 3);
  const color = isHex(saved.color) ? renewed(saved.color).toLowerCase() : '';
  return {
    colors,
    color: colors.includes(color) ? color : colors[0],
    width: SIZES.some((s) => s.value === saved.width) ? (saved.width as number) : SIZES[1].value,
    custom,
  };
}

export function savePen(pen: Pen, store: Store = localStorage): void {
  try {
    store.setItem(KEY, JSON.stringify(pen));
  } catch {
    // Kept only while the app runs
  }
}
