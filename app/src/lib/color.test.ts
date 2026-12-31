import { describe, expect, test } from 'vitest';
import { hexToLch, lchToHex, shown } from './color';
import { PALETTE } from './penMenu';

describe('colours', () => {
  test('come back from OKLCH as they were', () => {
    for (const { value } of PALETTE) expect(lchToHex(hexToLch(value))).toBe(value);
    expect(lchToHex({ l: 1, c: 0, h: 0 })).toBe('#ffffff');
    expect(lchToHex({ l: 0, c: 0, h: 0 })).toBe('#000000');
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
