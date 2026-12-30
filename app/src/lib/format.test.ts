/// <reference types="node" />
import { readFileSync } from 'node:fs';
import Ajv2020 from 'ajv/dist/2020';
import { describe, expect, it } from 'vitest';
import { encodeChange, fromObject, fromObjects, round, toObject } from './format';
import type { Stroke } from './model';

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
    expect(strokes[0].points).toEqual([10, 20, 0.5, 0, 11.5, 20.5, 0.52, 4, 12.7, 21.3, 0.51, 8]);
  });

  it('gets back a line as it was written', () => {
    const object = JSON.parse(JSON.stringify(toObject(stroke)));
    expect(fromObject(object)?.points).toEqual(stroke.points);
  });

  it('keeps what it does not know of a line', () => {
    const object = { ...sample.objects[0], tags: ['idea'] };
    expect(toObject(fromObject(object)!)).toEqual(object);
  });

  it('passes over what is not a line', () => {
    expect(fromObjects([{ id: 't', type: 'text' }, { id: 's', type: 'stroke', points: [1, 2] }, null])).toEqual([]);
  });

  it('writes what the schema describes', () => {
    expect(validate(sample)).toBe(true);
    expect(validate({ objects: [toObject(stroke), { id: 't', type: 'text', more: 1 }] })).toBe(true);
    expect(validate({ objects: [{ id: 's', type: 'stroke' }] })).toBe(false);
  });

  it('sends removed lines by their ids', () => {
    const change = encodeChange({ add: [{ stroke, before: 'y' }], remove: [{ stroke, before: null }] });
    expect(JSON.parse(change)).toEqual({ add: [{ object: toObject(stroke), before: 'y' }], remove: ['x-1'] });
  });
});
