import { describe, expect, it } from 'vitest';
import { bounds, hits, widthAt, type Stroke } from './model';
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

  it('makes the same samples every time', () => {
    expect(sampleStrokes(5, 3)).toEqual(sampleStrokes(5, 3));
    expect(sampleStrokes(5, 3)).toHaveLength(5);
  });
});
