// The colours to write with, and the colour and thickness in use, kept for the next memo.

import { isHex, renewed } from './color';
import { PALETTE, SIZES } from './penMenu';
import { keptPrefs, type Kept, type Store } from './prefs';

export type Pen = { colors: string[]; color: string; width: number };

/** The colours there are at first. */
const FIRST: string[] = PALETTE.slice(0, 3).map((c) => c.value);

/** A new colour starts as one of the usual ones that is not there yet. */
export const nextColor = (colors: string[]): string => (PALETTE.find((c) => !colors.includes(c.value)) ?? PALETTE[3]).value;

/** The colours of a kept list that are colours, as they are now, each once. */
const listed = (saved: unknown) =>
  Array.isArray(saved) ? [...new Set(saved.filter(isHex).map((c) => renewed(c).toLowerCase()))] : [];

export function loadPen(store: Store = keptPrefs): Pen {
  const saved = store.read();
  const kept = listed(saved.colors);
  // Up to v0.0.2-beta.4 the colours the user made were listed apart too, and could be out of use
  const colors = [...new Set([...(kept.length > 0 ? kept : FIRST), ...listed(saved.customColors)])];
  const color = isHex(saved.color) ? renewed(saved.color).toLowerCase() : '';
  return {
    colors,
    color: colors.includes(color) ? color : colors[0],
    width: SIZES.some((s) => s.value === saved.width) ? (saved.width as number) : SIZES[1].value,
  };
}

export function savePen({ colors, color, width }: Pen, store: Store = keptPrefs): void {
  const part: Kept = { colors, color, width };
  // What was listed apart is in `colors` now. Emptied, or a colour that is removed would come back
  if (listed(store.read().customColors).length > 0) part.customColors = [];
  store.write(part);
}
