import { describe, expect, test } from 'vitest';
import { earlier, unkept } from './prefs';

const storage = (items: Record<string, string>) => ({ getItem: (key: string) => items[key] ?? null });

describe('what is kept of the pen and the paper', () => {
  test('writes only what changed', () => {
    const kept = { colors: ['#202124'], grid: false, width: 3 };
    expect(unkept(kept, { colors: ['#202124'], grid: true, width: 3, color: '#202124' })).toEqual({
      grid: true,
      color: '#202124',
    });
  });

  test('takes over what an earlier version kept in the WebView', () => {
    expect(earlier(storage({}))).toEqual({});
    expect(earlier(storage({ 'hastrok.pen': 'not json', 'hastrok.paper': 'null' }))).toEqual({});
    const pen = JSON.stringify({ colors: ['#202124'], color: '#202124', width: 6, custom: [] });
    const paper = JSON.stringify({ id: 'cream', grid: true });
    expect(earlier(storage({ 'hastrok.pen': pen, 'hastrok.paper': paper }))).toEqual({
      colors: ['#202124'],
      customColors: [],
      color: '#202124',
      width: 6,
      background: 'cream',
      grid: true,
    });
  });
});
