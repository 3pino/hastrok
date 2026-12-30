import { invoke } from '@tauri-apps/api/core';

export const isAndroid = /Android/i.test(navigator.userAgent);
export const isLinux = !isAndroid && /Linux/i.test(navigator.userAgent);
export const isWindows = /Windows/i.test(navigator.userAgent);

export type MemoInfo = { id: string; thumb: string | null; updated: number };
export type Scan = { files: number; dirs: number; memos: number; unreadable: number; ms: number };
export type Memory = { kb: number; processes: number };
export type Launch = { sinceStartMs: number; first: boolean };

export const memos = {
  list: () => invoke<MemoInfo[]>('memos_list'),
  /** The memo as last saved whole, and the changes saved since. */
  load: (id: string) => invoke<{ base: string; log: string }>('memo_load', { id }),
  save: (id: string, data: string, thumb: string | null) => invoke<void>('memo_save', { id, data, thumb }),
  /** Add changes to a saved memo without writing the whole of it. */
  append: (id: string, changes: string | null, thumb: string | null) =>
    invoke<void>('memo_append', { id, changes, thumb }),
};

export const perf = {
  async launch(): Promise<Launch> {
    const launch = await invoke<Launch>('perf_launch');
    // Android keeps its own start time; /proc is not reliable there
    if (isAndroid) launch.sinceStartMs = (await ink.started()).sinceStartMs;
    return launch;
  },
  memory: () => invoke<Memory>('perf_memory'),
  log: (entry: Record<string, unknown>) => invoke<void>('measure_log', { line: JSON.stringify(entry) }),
  read: () => invoke<string>('measure_read'),
};

export const vault = {
  find: () => invoke<string | null>('vault_find'),
  scan: (path: string) => invoke<Scan>('vault_scan', { path }),
};

export const openNativePen = (pressure: boolean) => invoke<void>('open_native_pen', { pressure });

export type InkConfig = {
  enabled: boolean;
  color: string;
  /** Width in device px. */
  size: number;
  pressure: boolean;
  /** The area the pen writes in, in device px. */
  left: number;
  top: number;
  right: number;
  bottom: number;
};

/** The Android front-buffer pen (Jetpack Ink). */
export const ink = {
  configure: (config: InkConfig) => invoke<void>('plugin:ink|configure', config),
  remove: (token: number) => invoke<void>('plugin:ink|remove', { token }),
  started: () => invoke<{ sinceStartMs: number }>('plugin:ink|started'),
  /** Android's page where the user allows the access to all files. */
  allFilesPage: () => invoke<void>('plugin:ink|all_files_page'),
};

type ShizukuCheck = { state: string; items: { id: string; ok: boolean; error: string | null }[] };

export const allFiles = {
  async granted(): Promise<boolean> {
    if (!isAndroid) return true;
    const r = await invoke<ShizukuCheck>('plugin:shizuku|check', { items: ['all_files'] });
    return r.items.some((i) => i.id === 'all_files' && i.ok);
  },
  /** Grant it through Shizuku. Returns the reason when it was not granted. */
  async fix(): Promise<string | null> {
    const r = await invoke<ShizukuCheck>('plugin:shizuku|fix', { items: ['all_files'] });
    const item = r.items.find((i) => i.id === 'all_files');
    return item?.ok ? null : (item?.error ?? r.state);
  },
};
