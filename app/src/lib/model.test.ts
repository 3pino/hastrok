import { describe, expect, it } from 'vitest';
import { applyChanges, bounds, hits, visiblePoints, widthAt, type Stroke } from './model';
import { sampleStrokes } from './sample';

const line: Stroke = { id: 1, color: '#000000', width: 2, pressure: false, points: [0, 0, 0.5, 0, 100, 0, 0.5, 10] };

describe('model', () => {
  it('covers the line with its width', () => {
    expect(bounds(line)).toEqual({ minX: -1, minY: -1, maxX: 101, maxY: 1 });
  });

  it('erases only what the circle touches', () => {
    expect(hits(line, 50, 8, 8)).toBe(true);
    expect(hits(line, 50, 10, 8)).toBe(false);
    expect(hits(line, 120, 0, 8)).toBe(false);
  });

  it('erases a dot', () => {
    const dot = { ...line, points: [5, 5, 0.5, 0] };
    expect(hits(dot, 10, 5, 8)).toBe(true);
    expect(hits(dot, 30, 5, 8)).toBe(false);
  });

  it('follows the pressure only when asked to', () => {
    expect(widthAt(2, false, 1)).toBe(2);
    expect(widthAt(2, true, 0.5)).toBeCloseTo(2);
    expect(widthAt(2, true, 1)).toBeCloseTo(3.4);
  });

  it('leaves out what is finer than a pixel, and keeps the ends', () => {
    const fine = { ...line, points: [0, 0, 0.5, 0, 0.4, 0, 0.5, 1, 0.8, 0, 0.5, 2, 1.2, 0, 0.5, 3, 1.3, 0, 0.5, 4] };
    expect(visiblePoints(fine, 1)).toEqual([0, 0, 1, 1.2, 0, 1, 1.3, 0, 1]);
    expect(visiblePoints(fine, 0.1)).toHaveLength(5 * 3);
  });

  it('keeps a point where the width changes visibly', () => {
    const pressed = { ...line, width: 10, pressure: true, points: [0, 0, 0.1, 0, 0.1, 0, 0.9, 1, 0.2, 0, 0.9, 2] };
    expect(visiblePoints(pressed, 1)).toHaveLength(3 * 3);
  });

  it('applies the added and removed lines in order, and skips a cut off line', () => {
    const at = (id: number) => ({ ...line, id });
    const log = [
      JSON.stringify({ add: [at(3), at(4)] }),
      '',
      JSON.stringify({ remove: [2, 3] }),
      JSON.stringify({ add: [at(2)], remove: [] }),
      '{"add":[{"id":9',
    ].join('\n');
    expect(applyChanges([at(1), at(2)], log).map((s) => s.id)).toEqual([1, 2, 4]);
  });

  it('makes the same samples every time', () => {
    expect(sampleStrokes(5, 3)).toEqual(sampleStrokes(5, 3));
    expect(sampleStrokes(5, 3)).toHaveLength(5);
  });
});
