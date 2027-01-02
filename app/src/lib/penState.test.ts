import { describe, expect, test } from 'vitest';
import { loadPen, nextColor, savePen } from './penState';
import type { Kept } from './prefs';

function store(kept: Kept = {}) {
  return { read: () => kept, write: (part: Kept) => void (kept = { ...kept, ...part }) };
}

const FIRST = { colors: ['#202124', '#d93025', '#1a73e8'], color: '#202124', width: 3, fontSize: 20, oklch: {} };

describe('the pen that is kept', () => {
  test('black, red and blue, black in use, the middle thickness at first', () => {
    expect(loadPen(store())).toEqual(FIRST);
    expect(loadPen(store({ colors: 'red', color: 5, width: '3' }))).toEqual(FIRST);
  });

  test('comes back as it was saved', () => {
    const kept = store();
    const pen = { colors: ['#d93025', '#123456'], color: '#123456', width: 6, fontSize: 30, oklch: {} };
    savePen(pen, kept);
    expect(loadPen(kept)).toEqual(pen);
    expect(kept.read()).toEqual({ colors: pen.colors, color: pen.color, width: 6, fontSize: 30 });
  });

  test('keeps the numbers of the colours there are', () => {
    const kept = store();
    const made = { l: 0.55, c: 0.13, h: 250 };
    savePen({ colors: ['#123456'], color: '#123456', width: 3, fontSize: 20, oklch: { '#123456': made, '#abcdef': made } }, kept);
    expect(kept.read().oklch).toEqual({ '#123456': made });
    expect(loadPen(kept).oklch).toEqual({ '#123456': made });
    expect(loadPen(store({ colors: ['#123456'], oklch: { '#123456': { l: 'x' } } })).oklch).toEqual({});
  });

  test('leaves out what is not a colour or a thickness', () => {
    const kept = store({ colors: ['#123456', '#d93025', '#d93025', 'red', 5], color: '#abcdef', width: 9 });
    expect(loadPen(kept)).toEqual({ colors: ['#123456', '#d93025'], color: '#123456', width: 3, fontSize: 20, oklch: {} });
  });

  test('has all the colours that were made, also those that were out of use', () => {
    const kept = store({ colors: ['#d93025', '#123456'], color: '#123456', customColors: ['#123456', '#abcdef'] });
    const pen = loadPen(kept);
    expect(pen.colors).toEqual(['#d93025', '#123456', '#abcdef']);
    // Once saved, one that is removed stays removed
    savePen({ ...pen, colors: ['#d93025'], color: '#d93025' }, kept);
    expect(loadPen(kept).colors).toEqual(['#d93025']);
    expect(kept.read().customColors).toEqual([]);
  });

  test('takes the new yellow and orange for the old ones', () => {
    const kept = store({ colors: ['#f29900', '#fdd835'], color: '#fdd835' });
    expect(loadPen(kept)).toEqual({ colors: ['#e07400', '#cb9e01'], color: '#cb9e01', width: 3, fontSize: 20, oklch: {} });
  });
});

describe('a new colour', () => {
  test('starts as a usual one that is not there yet', () => {
    expect(nextColor(FIRST.colors)).toBe('#188038');
    expect(nextColor([...FIRST.colors, '#188038'])).toBe('#e07400');
    expect(nextColor(['#123456'])).toBe('#202124');
  });
});
