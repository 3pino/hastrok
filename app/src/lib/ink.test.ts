import { describe, expect, it } from 'vitest';
import { inkOf, joined, splitLines, textOf } from './ink';
import type { Stroke } from './model';

let made = 0;
/** A straight stroke, named so that the order of the lines can be told. */
const line = (id: string, x0: number, y0: number, x1: number, y1: number): Stroke => ({
  id,
  color: '#000000',
  width: 2,
  time: 1000 + 100 * made++,
  points: [x0, y0, 0.5, 0, x1, y1, 0.5, 50],
});
/** Something like a character of 40 px: a cross with a short stroke, from `x`, `y`. */
const character = (id: string, x: number, y: number) => [
  line(`${id}-`, x, y + 20, x + 38, y + 20),
  line(`${id}|`, x + 20, y, x + 20, y + 40),
  line(`${id}.`, x + 30, y + 4, x + 36, y + 10),
];
const read = (strokes: Stroke[]) => splitLines(strokes).map((line) => line.flat().map((s) => s.id).join(' '));

describe('lines of handwriting', () => {
  it('keeps the characters of one line together, in the order written', () => {
    const strokes = [...character('a', 0, 0), ...character('b', 50, 4), ...character('c', 100, -3)];
    expect(read(strokes)).toEqual([strokes.map((s) => s.id).join(' ')]);
  });

  it('parts words set far from each other, each in the order written', () => {
    const strokes = [...character('b', 200, 0), ...character('a', 0, 0)];
    expect(splitLines(strokes).map((line) => line.map((run) => run.map((s) => s.id).join(' ')))).toEqual([
      ['a- a| a.', 'b- b| b.'],
    ]);
  });

  it('parts lines, from the top', () => {
    const second = character('b', 0, 60);
    const first = character('a', 0, 0);
    expect(read([...second, ...first])).toEqual(['a- a| a.', 'b- b| b.']);
  });

  it('keeps the strokes of a character that do not touch together', () => {
    const three = [line('1', 5, 0, 35, 0), line('2', 8, 16, 32, 16), line('3', 0, 34, 40, 34)];
    expect(read(three)).toEqual(['1 2 3']);
  });

  it('keeps a mark above a character with it', () => {
    const strokes = [...character('a', 0, 10), line('mark', 10, 0, 16, 6)];
    expect(read(strokes)).toEqual(['a- a| a. mark']);
  });

  it('parts lines that a long stroke makes touch', () => {
    const strokes = [
      ...character('a', 0, 0),
      ...character('b', 50, 0),
      ...character('c', 0, 46),
      ...character('d', 50, 46),
      line('tail', 90, 30, 92, 50),
    ];
    expect(read(strokes).map((part) => part.replaceAll(/[-|.]/g, ''))).toEqual(['a a a b b b tail', 'c c c d d d']);
  });

  it('leaves out underlines and braces', () => {
    const strokes = [
      ...character('a', 0, 0),
      ...character('b', 50, 0),
      ...character('c', 100, 0),
      line('under', 0, 46, 140, 48),
      line('brace', 160, 0, 162, 160),
    ];
    expect(read(strokes)).toEqual(['a- a| a. b- b| b. c- c| c.']);
  });

  it('gives a line from its own corner, with the time from its first stroke', () => {
    made = 0;
    const strokes = [line('a', 10, 20, 50, 20), line('b', 30, 0, 30, 40)];
    expect(inkOf(strokes, splitLines(strokes))).toEqual([
      { width: 42, height: 42, strokes: [[1, 21, 0, 41, 21, 50], [21, 1, 100, 21, 41, 150]] },
    ]);
  });
});

describe('what is read', () => {
  const below = { top: 40, bottom: 30, size: 20 };

  it('is put together as it lies on the paper', () => {
    const run = [line('x', 0, 0, 1, 1)];
    expect(textOf([[run, run], [run], [run]], ['a', 'b', '', 'c'])).toBe('a b\nc');
  });

  it('goes on a new line when written below the text, and else right after it', () => {
    expect(joined('', 'b', below)).toBe('b');
    expect(joined('a', 'b', below)).toBe('a\nb');
    expect(joined('a\n', 'b', below)).toBe('a\nb');
    expect(joined('a', 'b', { ...below, top: 5 })).toBe('ab');
  });
});
