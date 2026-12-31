// How the paper looks, the same for every memo.

import { keptPrefs, type Store } from './prefs';

/** The papers to choose from, with the colour of the squares on each. The names are only read out, not shown. */
export const PAPERS = [
  { id: 'white', name: '白', color: '#ffffff', grid: '#dfe1e5', dark: false },
  { id: 'cream', name: '紙', color: '#faf3e3', grid: '#e4dac5', dark: false },
  { id: 'gray', name: '濃い灰色', color: '#272624', grid: '#3b3a38', dark: true },
  { id: 'black', name: '黒', color: '#000000', grid: '#1f1f1f', dark: true },
] as const;

export type PaperId = (typeof PAPERS)[number]['id'];

export type Paper = { id: PaperId; grid: boolean };

export const paperOf = (id: PaperId) => PAPERS.find((p) => p.id === id) ?? PAPERS[0];

export function loadPaper(store: Store = keptPrefs): Paper {
  const saved = store.read();
  return { id: PAPERS.find((p) => p.id === saved.background)?.id ?? PAPERS[0].id, grid: saved.grid === true };
}

export function savePaper({ id, grid }: Paper, store: Store = keptPrefs): void {
  store.write({ background: id, grid });
}
