import { describe, expect, it } from 'vitest';
import { fit, MAX_SCALE, pinch, toWorld, zoomAt } from './view';

const view = { scale: 1, x: 10, y: 20 };

describe('view', () => {
  it('keeps what is under the pointer while zooming', () => {
    const at = { x: 100, y: 50 };
    const zoomed = zoomAt(view, at, 2);
    expect(toWorld(zoomed, at)).toEqual(toWorld(view, at));
    expect(zoomed.scale).toBe(2);
  });

  it('stops at the largest scale', () => {
    expect(zoomAt(view, { x: 0, y: 0 }, 1000).scale).toBe(MAX_SCALE);
  });

  it('shows a memo as it is when all of it is on the screen', () => {
    expect(fit({ minX: 5, minY: 5, maxX: 100, maxY: 100 }, 800, 600)).toEqual({ scale: 1, x: 0, y: 0 });
    expect(fit(null, 800, 600)).toEqual({ scale: 1, x: 0, y: 0 });
  });

  it('shows all of a larger memo in the middle', () => {
    const content = { minX: -100, minY: 0, maxX: 1500, maxY: 200 };
    const shown = fit(content, 832, 632);
    expect(shown.scale).toBe(0.5);
    expect(toWorld(shown, { x: 416, y: 316 })).toEqual({ x: 700, y: 100 });
  });

  it('leaves the top free when asked', () => {
    expect(fit({ minX: 5, minY: 5, maxX: 100, maxY: 100 }, 800, 600, 52)).toEqual({ scale: 1, x: 347.5, y: 273.5 });
    const shown = fit({ minX: 0, minY: 0, maxX: 100, maxY: 1096 }, 800, 600, 52);
    expect(shown.scale).toBeCloseTo(516 / 1096);
    expect(shown.y).toBeCloseTo(68);
  });

  it('does not enlarge a small memo away from the screen', () => {
    expect(fit({ minX: -20, minY: 0, maxX: 0, maxY: 20 }, 800, 600).scale).toBe(1);
  });

  it('keeps what is between two fingers between them', () => {
    const from: [{ x: number; y: number }, { x: number; y: number }] = [
      { x: 0, y: 0 },
      { x: 100, y: 0 },
    ];
    const to: typeof from = [
      { x: 10, y: 40 },
      { x: 210, y: 40 },
    ];
    const next = pinch(view, from, to);
    expect(next.scale).toBe(2);
    expect(toWorld(next, { x: 110, y: 40 })).toEqual(toWorld(view, { x: 50, y: 0 }));
  });
});
