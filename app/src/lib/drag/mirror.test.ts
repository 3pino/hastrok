/**
 * `dragAnim.ts` and `drag.css` are copies of Fixplor's `packages/explorer-kit/src/` (as Disnans has them too),
 * so that a drag looks the same in these apps. They are not edited here: take them again from Fixplor and put
 * their hashes in `drag-mirror.sha256`. The one thing added is the mark that keeps the check of words off a
 * line of Fixplor's comments; the hashes are of the files without it.
 */
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const read = (name: string) => readFileSync(new URL(name, import.meta.url));

describe('the drag parts copied from Fixplor', () => {
  it('are as they were copied', () => {
    const lines = read('drag-mirror.sha256').toString().trim().split(/\r?\n/);
    expect(lines).toHaveLength(2);
    for (const line of lines) {
      const [hash, name] = line.split(/\s+/);
      const copied = read(name).toString().replaceAll(' check-typos:ignore', '');
      expect(createHash('sha256').update(copied).digest('hex'), name).toBe(hash);
    }
  });
});
