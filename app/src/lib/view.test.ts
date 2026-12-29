import { describe, expect, it } from 'vitest';
import { MAX_SCALE, pinch, toWorld, zoomAt } from './view';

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
