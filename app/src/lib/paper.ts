// How the paper looks, the same for every memo and kept on this device.

const KEY = 'hastrok.paper';

export type Paper = { grid: boolean };

type Store = Pick<Storage, 'getItem' | 'setItem'>;

export function loadPaper(store: Store = localStorage): Paper {
  let saved: Partial<Record<keyof Paper, unknown>> = {};
  try {
    saved = JSON.parse(store.getItem(KEY) ?? '{}') ?? {};
  } catch {
    // Unreadable: as if nothing was kept
  }
  return { grid: saved.grid === true };
}

export function savePaper(paper: Paper, store: Store = localStorage): void {
  try {
    store.setItem(KEY, JSON.stringify(paper));
  } catch {
    // Kept only while the app runs
  }
}
