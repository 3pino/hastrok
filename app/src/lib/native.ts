import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export const isAndroid = /Android/i.test(navigator.userAgent);

export type MemoInfo = {
  /** The path of the file. */
  id: string;
  name: string;
  /** The folder inside the saving folder, empty for the folder itself. */
  folder: string;
  /** ms since 1970. */
  updated: number;
  /** The picture for the list, when this device has made one of the file as it is now. */
  thumb: string | null;
};

export const memos = {
  list: () => invoke<MemoInfo[]>('memos_list'),
  /** The path for a new memo. The file is made when the first line is saved. */
  create: (name: string) => invoke<string>('memo_new', { name }),
  /** The objects of a memo. Fails with `newer` or `unreadable`. */
  open: (id: string) => invoke<unknown[]>('memo_open', { id }),
  change: (id: string, change: string) => invoke<void>('memo_change', { id, change }),
  /** The objects again when the file was changed by something else. */
  check: (id: string) => invoke<unknown[] | null>('memo_check', { id }),
  /** Wait until the changes are in the file. Returns where the memo is saved. */
  flush: (id: string) => invoke<string>('memo_flush', { id }),
  close: (id: string) => invoke<string>('memo_close', { id }),
  /** The objects of a memo, without opening it (for its picture). */
  read: (id: string) => invoke<unknown[]>('memo_read', { id }),
  saveThumb: (id: string, data: string) => invoke<void>('thumb_save', { id, data }),
};

export type MemoEvents = {
  /** The file was changed by something else; these are its objects with this app's changes. */
  reloaded: (id: string, objects: unknown[]) => void;
  /** The file could not be read any more, so the memo is now saved as another one. */
  moved: (id: string, path: string) => void;
  failed: (id: string) => void;
  /** Saving works again after a failure. */
  saved: (id: string) => void;
};

export async function onMemoEvents(events: MemoEvents): Promise<UnlistenFn> {
  const unlisten = await Promise.all([
    listen<{ id: string; objects: unknown[] }>('memo-reloaded', (e) => events.reloaded(e.payload.id, e.payload.objects)),
    listen<{ id: string; path: string }>('memo-moved', (e) => events.moved(e.payload.id, e.payload.path)),
    listen<{ id: string }>('memo-failed', (e) => events.failed(e.payload.id)),
    listen<{ id: string }>('memo-saved', (e) => events.saved(e.payload.id)),
  ]);
  return () => unlisten.forEach((each) => each());
}

export const folder = {
  get: () => invoke<string | null>('folder_get'),
  set: (path: string) => invoke<void>('folder_set', { path }),
  /** The folders of the Obsidian vaults found on this device. */
  vaults: () => invoke<string[]>('folder_vaults'),
  /** The folders inside `path` (the shared storage without it), for choosing one on Android. */
  browse: (path: string | null) => invoke<{ path: string; parent: string | null; folders: string[] }>('folder_browse', { path }),
};

/** Whether the app may read and write the folder (the access to all files on Android). */
export async function allFilesGranted(): Promise<boolean> {
  if (!isAndroid) return true;
  const r = await invoke<{ items: { id: string; ok: boolean }[] }>('plugin:shizuku|check', { items: ['all_files'] });
  return r.items.some((i) => i.id === 'all_files' && i.ok);
}
