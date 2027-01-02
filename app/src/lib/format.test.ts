/// <reference types="node" />
import { readFileSync } from 'node:fs';
import Ajv2020 from 'ajv/dist/2020';
import { describe, expect, it } from 'vitest';
import { encodeChange, fromObject, fromObjects, round, toObject } from './format';
import type { Stroke, TextBox } from './model';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
/** The block of the sample memo, which the Rust tests read too. */
const sample = JSON.parse(read('../../testdata/sample.hastrok.md').split('```hastrok\n')[1].split('\n```')[0]);
const validate = new Ajv2020().compile(JSON.parse(read('../../../docs/hastrok.schema.json')));

const stroke: Stroke = {
  id: 'x-1',
  color: '#1a73e8',
  width: 1.5,
  time: 1767225600000,
  points: [round.position(10.123456), round.position(-3.987), round.pressure(0.12345), 0, 11.5, -2.25, 0.5, 4],
};

describe('the file format', () => {
  it('reads the sample', () => {
    const strokes = fromObjects(sample.objects);
    expect(strokes).toHaveLength(2);
    expect((strokes[0] as Stroke).points).toEqual([10, 20, 0.5, 0, 11.5, 20.5, 0.52, 4, 12.7, 21.3, 0.51, 8]);
  });

  it('gets back a line as it was written', () => {
    const object = JSON.parse(JSON.stringify(toObject(stroke)));
    expect((fromObject(object) as Stroke).points).toEqual(stroke.points);
  });

  it('keeps what it does not know of a line', () => {
    const object = { ...sample.objects[0], tags: ['idea'] };
    expect(toObject(fromObject(object)!)).toEqual(object);
  });

  it('passes over what it cannot read', () => {
    const broken = [{ id: 't', type: 'text' }, { id: 's', type: 'stroke', points: [1, 2] }, { id: 'i', type: 'image' }, null];
    expect(fromObjects(broken)).toEqual([]);
  });

  it('gets back a text, and keeps what it does not know of it when it is changed', () => {
    const object = { id: 't', type: 'text', time: 5, color: '#d93025', x: 10.5, y: -4, width: 240, size: 20, text: '一\n二', tags: ['idea'] };
    const read = fromObject(object) as TextBox;
    expect(read.text).toBe('一\n二');
    expect(toObject({ ...read, text: '三' })).toEqual({ ...object, text: '三' });
  });

  it('writes what the schema describes', () => {
    const text: TextBox = { id: 't', color: '#202124', time: 0, x: 1, y: 2, width: 240, size: 20, text: '' };
    expect(validate(sample)).toBe(true);
    expect(validate({ objects: [toObject(stroke), toObject(text), { id: 'i', type: 'image', more: 1 }] })).toBe(true);
    expect(validate({ objects: [{ id: 's', type: 'stroke' }] })).toBe(false);
    expect(validate({ objects: [{ id: 't', type: 'text' }] })).toBe(false);
  });

  it('sends removed items by their ids', () => {
    const change = encodeChange({ add: [{ item: stroke, before: 'y' }], remove: [{ item: stroke, before: null }] });
    expect(JSON.parse(change)).toEqual({ add: [{ object: toObject(stroke), before: 'y' }], remove: ['x-1'] });
  });
});
