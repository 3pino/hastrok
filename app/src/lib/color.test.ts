import { describe, expect, test } from 'vitest';
import { hexToLch, lchOf, lchToHex, onColor, shown } from './color';
import { PALETTE } from './penMenu';

describe('colours', () => {
  test('come back from OKLCH as they were', () => {
    for (const { value } of PALETTE) expect(lchToHex(hexToLch(value))).toBe(value);
    expect(lchToHex({ l: 1, c: 0, h: 0 })).toBe('#ffffff');
    expect(lchToHex({ l: 0, c: 0, h: 0 })).toBe('#000000');
  });

  test('show the numbers they were made with', () => {
    const made = { l: 0.55, c: 0.3, h: 250 };
    expect(lchOf(lchToHex(made), made)).toEqual(made);
    // Kept numbers of another colour are not believed
    expect(lchToHex(lchOf('#d93025', made))).toBe('#d93025');
  });

  test('made before the numbers were kept show round ones that give the same colour', () => {
    let off = 0;
    for (const l of [0.35, 0.5, 0.55, 0.65])
      for (const c of [0.02, 0.05, 0.09])
        for (const h of [30, 145, 250, 320]) {
          const hex = lchToHex({ l, c, h });
          const read = lchOf(hex);
          expect(lchToHex(read)).toBe(hex);
          if (read.l !== l || read.c !== c) off++;
        }
    expect(off).toBe(0);
  });

  test('take black or white on them, whichever shows', () => {
    expect(onColor('#202124')).toBe('#ffffff');
    expect(onColor('#d93025')).toBe('#ffffff');
    expect(onColor('#cb9e01')).toBe('#000000');
  });

  test('that the screen cannot show keep their lightness and hue', () => {
    const lch = hexToLch(lchToHex({ l: 0.67, c: 0.4, h: 55 }));
    expect(lch.l).toBeCloseTo(0.67, 2);
    expect(lch.h).toBeCloseTo(55, 0);
    expect(lch.c).toBeLessThan(0.2);
  });

  test('are as they are on a light paper', () => {
    expect(shown('#d93025', false)).toBe('#d93025');
    expect(shown('red', true)).toBe('red');
  });

  test('turn over their lightness alone on a dark paper', () => {
    for (const color of ['#202124', '#d93025', '#1a73e8']) {
      const before = hexToLch(color);
      const after = hexToLch(shown(color, true));
      expect(after.l).toBeCloseTo(0.25 + (1 - before.l) * 0.75, 2);
      if (before.c > 0.05) expect(Math.abs(after.h - before.h)).toBeLessThan(2);
    }
    expect(hexToLch(shown('#202124', true)).l).toBeGreaterThan(0.75);
  });

  test('that were too light are shown as the new ones', () => {
    expect(shown('#FDD835', false)).toBe(lchToHex({ l: 0.72, c: 0.147, h: 88 }));
    expect(shown('#f29900', false)).toBe(lchToHex({ l: 0.67, c: 0.17, h: 55 }));
  });
});
