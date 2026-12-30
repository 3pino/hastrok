import { describe, expect, it } from 'vitest';
import { parseEntries, report, type LaunchEntry, type WriteEntry } from './report';
import { summarize } from './stats';

const launch: LaunchEntry = {
  type: 'launch',
  first: true,
  firstRun: false,
  listMs: 400,
  memoryMb: 200,
  processes: 3,
  vault: { files: 100, dirs: 10, memos: 0, ms: 50 },
};

const write: WriteEntry = {
  type: 'write',
  line: 'web',
  predict: false,
  pressure: true,
  inputs: ['ペン'],
  pressureMin: 0.1,
  pressureMax: 0.9,
  strokes: 2,
  rates: [200, 220],
  handler: [0.2, 0.4],
  redraw: [3],
  frames: [],
  sharp: [],
  memoStrokes: 62,
};

describe('report', () => {
  it('summarizes', () => {
    expect(summarize([3, 1, 2])).toEqual({ count: 3, median: 2, p95: 3, max: 3 });
    expect(summarize([])).toEqual({ count: 0, median: 0, p95: 0, max: 0 });
  });

  it('skips lines that are not complete', () => {
    expect(parseEntries(`${JSON.stringify(launch)}\n{"type":"lau`)).toHaveLength(1);
  });

  it('shows what the native window received', () => {
    const text = report([{ type: 'window', source: 'ペン', lines: 3, pressureMin: 0.1, pressureMax: 0.8, rates: [200] }]);
    expect(text).toContain('入力: ペン、筆圧 0.1〜0.8');
    expect(text).toContain('受信: 中央 200 回/秒');
  });

  it('leaves the first run out of the launch times', () => {
    const text = report([launch, { ...launch, firstRun: true, listMs: 5000 }, write]);
    expect(text).toContain('起動から一覧: 中央 400 ms');
    expect(text).toContain('[画面の線] 線 2 本');
    expect(text).not.toContain('5000');
  });
});
