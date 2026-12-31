// The colours to write with, the colour and thickness in use, and the colours the user made, kept for the next
// memo.

import { isHex, renewed } from './color';
import { PALETTE, SIZES } from './penMenu';
import { keptPrefs, type Store } from './prefs';

export type Pen = { colors: string[]; color: string; width: number; custom: string[] };

/** The colours of a kept list that are colours, as they are now, each once. */
const listed = (saved: unknown) =>
  Array.isArray(saved) ? [...new Set(saved.filter(isHex).map((c) => renewed(c).toLowerCase()))] : [];

export function loadPen(store: Store = keptPrefs): Pen {
  const saved = store.read();
  const preset: string[] = PALETTE.map((c) => c.value);
  const custom = listed(saved.customColors).filter((c) => !preset.includes(c));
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

export function savePen({ colors, color, width, custom }: Pen, store: Store = keptPrefs): void {
  store.write({ colors, color, width, customColors: custom });
}
