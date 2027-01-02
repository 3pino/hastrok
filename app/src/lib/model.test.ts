import { describe, expect, it } from 'vitest';
import { applyChange, hits, invert, removal, visiblePoints, type Change, type Item, type Stroke, type TextBox } from './model';

const line = (id: string, points = [0, 0, 0.5, 0, 10, 0, 0.5, 4]): Stroke => ({
  id,
  color: '#000000',
  width: 2,
  time: 0,
  points,
});
const [a, b, c, d] = ['a', 'b', 'c', 'd'].map((id) => line(id));
const ids = (items: Item[]) => items.map((s) => s.id).join('');
const erase = (items: Item[], ...gone: Item[]): Change => ({ add: [], remove: removal(items, new Set(gone)) });

describe('changes', () => {
  it('adds on top', () => {
    expect(ids(applyChange([a], { add: [{ item: b, before: null }], remove: [] }))).toBe('ab');
  });

  it('puts removed lines back where they were', () => {
    const all = [a, b, c, d];
    const change = erase(all, b, c);
    const without = applyChange(all, change);
    expect(ids(without)).toBe('ad');
    const back = applyChange(without, invert(change));
    expect(ids(back)).toBe('abcd');
    expect(ids(applyChange(back, invert(invert(change))))).toBe('ad');
  });

  it('puts back the lines of one eraser drag, removed one after another', () => {
    const all = [a, b, c];
    const first = erase(all, b);
    const second = erase(applyChange(all, first), a);
    const drag = { add: [], remove: [...first.remove, ...second.remove] };
    expect(ids(applyChange(applyChange(all, drag), invert(drag)))).toBe('abc');
  });

  it('changes nothing when applied again', () => {
    const change: Change = { add: [{ item: b, before: null }], remove: [] };
    expect(ids(applyChange(applyChange([a], change), change))).toBe('ab');
  });

  it('changes a text where it is, and takes the change back', () => {
    const old: TextBox = { id: 't', color: '#000000', time: 0, x: 0, y: 0, width: 100, size: 20, text: 'one' };
    const all = [a, old, b];
    const change: Change = { remove: [{ item: old, before: 'b' }], add: [{ item: { ...old, text: 'two' }, before: 'b' }] };
    const changed = applyChange(all, change);
    expect(ids(changed)).toBe('atb');
    expect(changed[1]).toMatchObject({ text: 'two' });
    const back = applyChange(changed, invert(change));
    expect(ids(back)).toBe('atb');
    expect(back[1]).toMatchObject({ text: 'one' });
  });
});

describe('lines', () => {
  it('is hit by the eraser near it', () => {
    expect(hits(a, 5, 3, 2)).toBe(true);
    expect(hits(a, 5, 4, 2)).toBe(false);
    expect(hits(line('dot', [1, 1, 0.5, 0]), 2, 2, 1)).toBe(true);
  });

  it('leaves out points that would not show', () => {
    const s = line('s', [0, 0, 0, 0, 0.1, 0, 0, 1, 5, 0, 0, 2, 5.1, 0, 0, 3]);
    expect(visiblePoints(s, 1)).toEqual([0, 0, 5, 0, 5.1, 0]);
  });
});
