import { describe, expect, test } from 'vitest';
import { loadPen, savePen } from './penState';

function store(text: string | null = null) {
  let value = text;
  return { getItem: () => value, setItem: (_: string, next: string) => void (value = next) };
}

const FIRST = { colors: ['#202124', '#d93025', '#1a73e8'], color: '#202124', width: 3, custom: [] };

describe('the pen kept on the device', () => {
  test('black, red and blue, black in use, the middle thickness at first', () => {
    expect(loadPen(store())).toEqual(FIRST);
    expect(loadPen(store('not json'))).toEqual(FIRST);
    expect(loadPen(store('null'))).toEqual(FIRST);
  });

  test('comes back as it was saved', () => {
    const kept = store();
    const pen = { colors: ['#d93025', '#123456'], color: '#123456', width: 6, custom: ['#123456', '#abcdef'] };
    savePen(pen, kept);
    expect(loadPen(kept)).toEqual(pen);
  });

  test('leaves out what is not one of the choices', () => {
    const text = JSON.stringify({ colors: ['#123456', '#d93025', '#d93025', 5], color: '#123456', width: 9, custom: ['red', '#d93025'] });
    expect(loadPen(store(text))).toEqual({ colors: ['#d93025'], color: '#d93025', width: 3, custom: [] });
  });

  test('takes the new yellow and orange for the old ones', () => {
    const text = JSON.stringify({ colors: ['#f29900', '#fdd835'], color: '#fdd835' });
    expect(loadPen(store(text))).toEqual({ colors: ['#e07400', '#cb9e01'], color: '#cb9e01', width: 3, custom: [] });
  });
});
