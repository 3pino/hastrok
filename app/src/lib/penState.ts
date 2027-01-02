import { isHex, renewed, type Lch } from './color';
import { PALETTE, SIZES } from './penMenu';
import { keptPrefs, type Kept, type Store } from './prefs';
import { FONT_SIZES } from './text';

/** Keyed by `#rrggbb`. */
export type Made = Record<string, Lch>;

export type Pen = { colors: string[]; color: string; width: number; fontSize: number; oklch: Made };

const FIRST: string[] = PALETTE.slice(0, 3).map((c) => c.value);

export const nextColor = (colors: string[]): string => (PALETTE.find((c) => !colors.includes(c.value)) ?? PALETTE[3]).value;

const listed = (saved: unknown) =>
  Array.isArray(saved) ? [...new Set(saved.filter(isHex).map((c) => renewed(c).toLowerCase()))] : [];

const isLch = (value: unknown): value is Lch =>
  typeof value === 'object' && value !== null && (['l', 'c', 'h'] as const).every((key) => Number.isFinite((value as Lch)[key]));

const madeOf = (saved: unknown, colors: string[]): Made =>
  Object.fromEntries(
    colors.flatMap((color) => {
      const made = (saved as Record<string, unknown> | undefined)?.[color];
      return isLch(made) ? [[color, made]] : [];
    }),
  );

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
    fontSize: FONT_SIZES.some((s) => s.value === saved.fontSize) ? (saved.fontSize as number) : FONT_SIZES[1].value,
    oklch: madeOf(saved.oklch, colors),
  };
}

export function savePen({ colors, color, width, fontSize, oklch }: Pen, store: Store = keptPrefs): void {
  const part: Kept = { colors, color, width, fontSize };
  const saved = store.read();
  // No empty entry is added to the settings file before a colour is made
  const made = madeOf(oklch, colors);
  if (Object.keys(made).length > 0 || saved.oklch !== undefined) part.oklch = made;
  // What was listed apart is in `colors` now. Emptied, or a colour that is removed would come back
  if (listed(saved.customColors).length > 0) part.customColors = [];
  store.write(part);
}
