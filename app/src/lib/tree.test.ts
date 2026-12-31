import { describe, expect, it } from 'vitest';
import { canMoveInto, childrenOf, depthOf, isWithin, memoName, nameOf, parentOf } from './tree';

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

  it('goes through folders one level at a time', () => {
    const folders = ['a', 'a/b', 'a/b/c', 'ab'];
    expect(childrenOf(folders, '')).toEqual(['a', 'ab']);
    expect(childrenOf(folders, 'a')).toEqual(['a/b']);
    expect(childrenOf(folders, 'ab')).toEqual([]);
    expect(childrenOf(['', 'a'], '')).toEqual(['a']);
  });

  it('tells where something can move to', () => {
    // Not where it is already, nor into itself or below it
    expect(canMoveInto('a/b', 'a')).toBe(false);
    expect(canMoveInto('a/b', 'a/b')).toBe(false);
    expect(canMoveInto('a/b', 'a/b/c')).toBe(false);
    expect(canMoveInto('a/b', '')).toBe(true);
    expect(canMoveInto('a/b', 'ab')).toBe(true);
    expect(canMoveInto('a/m.hastrok.md', 'a/b')).toBe(true);
    expect(canMoveInto('m.hastrok.md', '')).toBe(false);
  });

  it('names new memos by the time', () => {
    expect(memoName(new Date(2026, 0, 2, 3, 4, 5))).toBe('2026-01-02 030405');
  });
});
