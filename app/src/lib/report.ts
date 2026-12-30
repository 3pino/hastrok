import { summarize } from './stats';

export type LaunchEntry = {
  type: 'launch';
  first: boolean;
  firstRun: boolean;
  listMs: number;
  memoryMb: number;
  processes: number;
  vault: { files: number; dirs: number; memos: number; ms: number } | null;
};

export type OpenEntry = { type: 'open'; readyMs: number; strokes: number };

export type WriteEntry = {
  type: 'write';
  line: 'web' | 'native';
  predict: boolean;
  pressure: boolean;
  inputs: string[];
  pressureMin: number;
  pressureMax: number;
  strokes: number;
  /** Points per second of each line. */
  rates: number[];
  /** Time spent in each pointer event, ms. */
  handler: number[];
  /** Time spent on the picture of the finished lines in each frame, ms. */
  redraw: number[];
  /** Time between frames while moving or zooming, ms. */
  frames: number[];
  /** Time from a move or zoom until the picture was sharp again, ms. */
  sharp: number[];
  memoStrokes: number;
};

/** The lines written in the plain native window (desktop), one entry each time it is closed. */
export type WindowEntry = {
  type: 'window';
  source: string;
  lines: number;
  pressureMin: number | null;
  pressureMax: number;
  rates: number[];
};

export type Entry = LaunchEntry | OpenEntry | WriteEntry | WindowEntry;

export function parseEntries(log: string): Entry[] {
  const entries: Entry[] = [];
  for (const line of log.split('\n')) {
    try {
      const entry = JSON.parse(line);
      if (entry?.type) entries.push(entry);
    } catch {
      // a line cut off by the app being closed
    }
  }
  return entries;
}

/** A short text of the measured values, to paste into a chat. */
export function report(entries: Entry[]): string {
  const out: string[] = [];
  const launches = entries.filter((e): e is LaunchEntry => e.type === 'launch' && e.first && !e.firstRun);
  if (launches.length > 0) {
    const s = summarize(launches.map((e) => e.listMs));
    out.push(`起動から一覧: 中央 ${s.median} ms / 最大 ${s.max} ms（${s.count} 回）`);
    const last = launches[launches.length - 1];
    out.push(`メモリ: ${last.memoryMb} MB（プロセス ${last.processes} 個）`);
    const vault = launches.map((e) => e.vault).filter((v) => v !== null);
    if (vault.length > 0) {
      const v = vault[vault.length - 1];
      const ms = summarize(vault.map((x) => x.ms));
      out.push(`Vault: ${v.files} ファイル・${v.dirs} フォルダ・メモ ${v.memos} 件、中央 ${ms.median} ms / 最大 ${ms.max} ms`);
    }
  }
  const opens = entries.filter((e): e is OpenEntry => e.type === 'open');
  if (opens.length > 0) {
    const s = summarize(opens.map((e) => e.readyMs));
    out.push(`一覧から書けるまで: 中央 ${s.median} ms / 最大 ${s.max} ms（${s.count} 回）`);
  }
  const writes = entries.filter((e): e is WriteEntry => e.type === 'write');
  for (const line of ['web', 'native'] as const) {
    const w = writes.filter((e) => e.line === line);
    if (w.length === 0) continue;
    const rate = summarize(w.flatMap((e) => e.rates));
    const handler = summarize(w.flatMap((e) => e.handler));
    const redraw = summarize(w.flatMap((e) => e.redraw));
    const frames = summarize(w.flatMap((e) => e.frames));
    const inputs = [...new Set(w.flatMap((e) => e.inputs))].join('・');
    const min = Math.min(...w.map((e) => e.pressureMin));
    const max = Math.max(...w.map((e) => e.pressureMax));
    out.push(`[${line === 'web' ? '画面の線' : 'ネイティブの線'}] 線 ${w.reduce((n, e) => n + e.strokes, 0)} 本`);
    if (inputs) out.push(`  入力: ${inputs}、筆圧 ${min}〜${max}`);
    if (rate.count) out.push(`  受信: 中央 ${rate.median} 回/秒`);
    if (handler.count) out.push(`  線の処理: 中央 ${handler.median} ms / 95% ${handler.p95} ms`);
    if (redraw.count) out.push(`  再描画: 中央 ${redraw.median} ms / 最大 ${redraw.max} ms`);
    if (frames.count) out.push(`  移動中の間隔: 中央 ${frames.median} ms / 95% ${frames.p95} ms`);
    out.push(`  メモの線の数: 最大 ${Math.max(...w.map((e) => e.memoStrokes))}`);
  }
  const native = entries.filter((e): e is WindowEntry => e.type === 'window');
  if (native.length > 0) {
    const rate = summarize(native.flatMap((e) => e.rates));
    const sources = [...new Set(native.map((e) => e.source))].join('・');
    const pressed = native.filter((e) => e.pressureMin !== null);
    const two = (p: number) => Math.round(p * 100) / 100;
    const pressure = pressed.length
      ? `${two(Math.min(...pressed.map((e) => e.pressureMin!)))}〜${two(Math.max(...pressed.map((e) => e.pressureMax)))}`
      : 'なし';
    out.push(`[別の窓のネイティブの線] 線 ${native.reduce((n, e) => n + e.lines, 0)} 本`);
    out.push(`  入力: ${sources}、筆圧 ${pressure}`);
    if (rate.count) out.push(`  受信: 中央 ${rate.median} 回/秒`);
  }
  return out.join('\n');
}
