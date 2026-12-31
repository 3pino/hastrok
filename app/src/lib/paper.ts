// How the paper looks, the same for every memo and kept on this device.

const KEY = 'hastrok.paper';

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

type Store = Pick<Storage, 'getItem' | 'setItem'>;

export function loadPaper(store: Store = localStorage): Paper {
  let saved: Partial<Record<keyof Paper, unknown>> = {};
  try {
    saved = JSON.parse(store.getItem(KEY) ?? '{}') ?? {};
  } catch {
    // Unreadable: as if nothing was kept
  }
  return { id: PAPERS.find((p) => p.id === saved.id)?.id ?? PAPERS[0].id, grid: saved.grid === true };
}

export function savePaper(paper: Paper, store: Store = localStorage): void {
  try {
    store.setItem(KEY, JSON.stringify(paper));
  } catch {
    // Kept only while the app runs
  }
}
