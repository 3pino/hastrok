import { describe, expect, it } from 'vitest';
import { depthOf, destinations, isWithin, memoName, nameOf, parentOf } from './tree';

describe('paths inside the saving folder', () => {
  it('splits them', () => {
    expect(parentOf('a/b/c.hastrok.md')).toBe('a/b');
    expect(parentOf('a')).toBe('');
    expect(nameOf('a/b')).toBe('b');
    expect(nameOf('a')).toBe('a');
    expect(depthOf('')).toBe(0);
    expect(depthOf('a/b')).toBe(2);
    expect(isWithin('ab', 'a')).toBe(false);
    expect(isWithin('a/b', 'a')).toBe(true);
    expect(isWithin('a', '')).toBe(true);
  });

  it('offers the places something can move to', () => {
    const folders = ['a', 'a/b', 'a/b/c', 'ab'];
    expect(destinations(folders, 'a/b')).toEqual(['', 'ab']);
    expect(destinations(folders, 'a/m.hastrok.md')).toEqual(['', 'a/b', 'a/b/c', 'ab']);
    expect(destinations(folders, 'm.hastrok.md')).toEqual(['a', 'a/b', 'a/b/c', 'ab']);
  });

  it('names new memos by the time', () => {
    expect(memoName(new Date(2026, 0, 2, 3, 4, 5))).toBe('2026-01-02 030405');
  });
});
