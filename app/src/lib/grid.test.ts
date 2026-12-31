import { describe, expect, test } from 'vitest';
import { gridLines, gridStrength } from './grid';

describe('the squares', () => {
  test('start where the page was moved to, either way', () => {
    expect(gridLines(0, 24, 72)).toEqual([0, 24, 48]);
    expect(gridLines(30, 24, 72)).toEqual([6, 30, 54]);
    expect(gridLines(-30, 24, 72)).toEqual([18, 42, 66]);
  });

  test('stay with the lines of the memo far from the start', () => {
    const lines = gridLines(0, 19.2, 1000);
    expect(lines[50]).toBe(960);
  });

  test('fade away as they get too small', () => {
    expect(gridStrength(1)).toBe(1);
    expect(gridStrength(0.375)).toBe(0.5);
    expect(gridStrength(0.1)).toBe(0);
  });
});
