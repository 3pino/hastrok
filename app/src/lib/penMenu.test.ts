import { describe, expect, test } from 'vitest';
import { armPlace, middle, outline, pick, rightArm, STEP } from './penMenu';

// Three colours and the "+", on a tablet and on a narrow phone
const wide = rightArm(3, 692);
const narrow = rightArm(12, 360);

describe('the right arm', () => {
  test('is one row when it fits', () => {
    expect(wide).toEqual({ items: 4, columns: 4, rows: 1 });
    expect(rightArm(12, 692)).toEqual({ items: 13, columns: 13, rows: 1 });
  });

  test('takes as many rows as it needs on a narrow paper', () => {
    expect(narrow).toEqual({ items: 13, columns: 6, rows: 3 });
    expect(armPlace(12, narrow)).toEqual({ x: STEP, y: 2 * STEP });
  });
});

describe('what a movement picks', () => {
  test('nothing near the middle and to the left', () => {
    expect(pick(0, 0, wide)).toBeNull();
    expect(pick(17, 17, wide)).toBeNull();
    expect(pick(-80, 0, wide)).toBeNull();
  });

  test('the thickness above, by how far', () => {
    expect(pick(0, -STEP, wide)).toEqual({ kind: 'size', index: 0 });
    expect(pick(10, -2 * STEP, wide)).toEqual({ kind: 'size', index: 1 });
    expect(pick(0, -500, wide)).toEqual({ kind: 'size', index: 2 });
  });

  test('a colour to the right, then the "+"', () => {
    expect(pick(STEP, 0, wide)).toEqual({ kind: 'color', index: 0 });
    expect(pick(3 * STEP, 20, wide)).toEqual({ kind: 'color', index: 2 });
    expect(pick(4 * STEP, 0, wide)).toEqual({ kind: 'add' });
    expect(pick(600, 0, wide)).toEqual({ kind: 'add' });
  });

  test('the eraser below', () => {
    expect(pick(0, STEP, wide)).toEqual({ kind: 'tool' });
    expect(pick(-20, 90, wide)).toEqual({ kind: 'tool' });
  });

  test('the rows below the first, to the right and down', () => {
    expect(pick(STEP, STEP, narrow)).toEqual({ kind: 'color', index: 6 });
    expect(pick(2 * STEP, STEP, narrow)).toEqual({ kind: 'color', index: 7 });
    // The last row holds only the "+": what is past it is the "+" too
    expect(pick(STEP, 2 * STEP, narrow)).toEqual({ kind: 'add' });
    expect(pick(3 * STEP, 2 * STEP, narrow)).toEqual({ kind: 'add' });
    expect(pick(0, STEP, narrow)).toEqual({ kind: 'tool' });
    expect(pick(3 * STEP, 0, narrow)).toEqual({ kind: 'color', index: 2 });
    expect(pick(0, -STEP, narrow)).toEqual({ kind: 'size', index: 0 });
  });
});

describe('where the popup goes', () => {
  const paper = { width: 692, height: 1060 };

  test('its middle at the touched point', () => {
    expect(middle({ x: 300, y: 500 }, paper, wide)).toEqual({ x: 300, y: 500 });
  });

  test('moved so that all of it is on the paper', () => {
    expect(middle({ x: 2, y: 3 }, paper, wide)).toEqual({ x: 37, y: 172 });
    expect(middle({ x: 690, y: 1058 }, paper, wide)).toEqual({ x: 467, y: 972 });
  });

  test('the frame starts at the top of the upper arm', () => {
    expect(outline(wide).startsWith('M-31 -144')).toBe(true);
    expect(outline(narrow).endsWith('Z')).toBe(true);
  });
});
