import { describe, expect, test } from 'vitest';
import { signalled } from './penSignal';

const at = (downAt: number) => ({ downAt });

describe('which touch the signal of the pen button is about', () => {
  test('the one on the screen', () => {
    expect(signalled(1090, at(1000), null)).toBe('now');
    expect(signalled(1120, at(1000), at(200))).toBe('now');
  });

  test('the one just ended, when the pen was up before the signal', () => {
    expect(signalled(1100, null, at(1000))).toBe('ended');
  });

  test('not the next line, begun just before the signal', () => {
    expect(signalled(1100, at(1080), at(1000))).toBe('ended');
  });

  test('the next one, when there is no other it can be', () => {
    expect(signalled(1100, at(1080), null)).toBe('now');
    expect(signalled(1100, at(1080), at(100))).toBe('now');
  });

  test('none: long after a touch, or before it', () => {
    expect(signalled(5000, at(1000), null)).toBeNull();
    expect(signalled(5000, null, at(1000))).toBeNull();
    expect(signalled(900, at(1000), null)).toBeNull();
    expect(signalled(1100, null, null)).toBeNull();
  });
});
