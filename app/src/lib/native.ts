import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export const isAndroid = /Android/i.test(navigator.userAgent);

export type MemoInfo = {
  /** The path of the file. */
  id: string;
  /** The path inside the saving folder, with `/`. */
  path: string;
  name: string;
  /** The folder inside the saving folder, empty for the folder itself. */
  folder: string;
  /** ms since 1970. */
  updated: number;
  /** The picture for the list, when this device has made one of the file as it is now. */
  thumb: string | null;
};

export type FolderInfo = {
  /** The path inside the saving folder, with `/`. */
  path: string;
  /** Listed: it has a memo somewhere below, or nothing at all but folders. */
  shown: boolean;
  /** It has something besides memos, so it cannot be renamed, moved or removed. */
  other: boolean;
};

export type Listing = { memos: MemoInfo[]; folders: FolderInfo[] };

export const memos = {
  list: () => invoke<Listing>('memos_list'),
  /** The path for a new memo, in `folder` or else the one for new memos. The file is made with the first line. */
  create: (name: string, folder: string | null) => invoke<string>('memo_new', { name, folder }),
  /** The memo open last, or else the one changed last. */
  previous: () => invoke<string | null>('memo_previous'),
  /** The objects of a memo. Fails with `folder`, `newer` or `unreadable`. */
  open: (id: string) => invoke<unknown[]>('memo_open', { id }),
  change: (id: string, change: string) => invoke<void>('memo_change', { id, change }),
  /** The objects again when the file was changed by something else. */
  check: (id: string) => invoke<unknown[] | null>('memo_check', { id }),
  /** The objects with what the file holds now. Fails with `folder`, `newer`, `unreadable` or `missing`. */
  reload: (id: string) => invoke<unknown[]>('memo_reload', { id }),
  /** Wait until the changes are in the file. Returns where the memo is saved. */
  flush: (id: string) => invoke<string>('memo_flush', { id }),
  close: (id: string) => invoke<string>('memo_close', { id }),
  /** The objects of a memo, without opening it. */
  read: (id: string) => invoke<unknown[]>('memo_read', { id }),
  saveThumb: (id: string, data: string) => invoke<void>('thumb_save', { id, data }),
};

/**
 * Operations on a memo or a folder of memos, told by their paths inside the saving folder. They fail with
 * `exists`, `name`, `other` (something besides memos is in it) or `unsaved`.
 */
export const items = {
  createFolder: (parent: string, name: string) => invoke<string>('item_create', { parent, name }),
  rename: (path: string, name: string) => invoke<string>('item_rename', { path, name }),
  move: (path: string, folder: string) => invoke<string>('item_move', { path, folder }),
  /** Into the saving folder's `.trash`. */
  remove: (path: string) => invoke<void>('item_delete', { path }),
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

/**
 * Watch the open memo, or else a folder of the saving folder, for changes made by others (`vault-changed`, or
 * `memo-reloaded` for a memo). False when there is nothing there to watch yet.
 */
export const watch = (folder: string | null, memo: string | null) => invoke<boolean>('watch', { folder, memo });

export const onVaultChanged = (changed: () => void) => listen('vault-changed', changed);

export const folder = {
  get: () => invoke<string | null>('folder_get'),
  set: (path: string) => invoke<void>('folder_set', { path }),
  /** The system's folder picker on Android. `null` when left; fails with `unsupported`. */
  pick: () => invoke<string | null>('folder_pick'),
  /** The folder new memos go to, inside the saving folder. */
  newMemos: () => invoke<string>('new_folder_get'),
  setNewMemos: (path: string) => invoke<void>('new_folder_set', { folder: path }),
};

export type Shortcut = 'new' | 'previous';

/** What a shortcut of the app asked for since the last call. */
export const takeShortcut = () => invoke<Shortcut | null>('launch_take');

/** A shortcut was used while the app runs. */
export function onShortcut(used: () => void): () => void {
  // Android tells the page itself; the desktops send an event
  window.addEventListener('hastrok-launch', used);
  const unlisten = listen('launch', used);
  return () => {
    window.removeEventListener('hastrok-launch', used);
    void unlisten.then((off) => off());
  };
}

/** The pen's button was held as the pen touched the screen (the Lenovo Tab Pen Plus on Android). `age` is how long ago the system got it, ms. */
export function onPenButton(used: (age: number) => void): () => void {
  const listener = (e: Event) => used((e as CustomEvent<number>).detail);
  window.addEventListener('hastrok-pen-button', listener);
  return () => window.removeEventListener('hastrok-pen-button', listener);
}

/** The pen's button was pressed without a touch, once or more in a row (Android). */
export function onPenPress(pressed: (presses: number) => void): () => void {
  const listener = (e: Event) => pressed((e as CustomEvent<number>).detail);
  window.addEventListener('hastrok-pen-press', listener);
  return () => window.removeEventListener('hastrok-pen-press', listener);
}

/** The pen has left the screen, `age` ms ago (Android, where the page's own events do not tell). */
export function onPenAway(left: (age: number) => void): () => void {
  const listener = (e: Event) => left((e as CustomEvent<number>).detail);
  window.addEventListener('hastrok-pen-away', listener);
  return () => window.removeEventListener('hastrok-pen-away', listener);
}

/** What is kept of the pen and the paper, by name (`prefs.ts`). */
export const prefs = {
  get: () => invoke<Record<string, unknown>>('prefs_get'),
  set: (changed: Record<string, unknown>) => invoke<void>('prefs_set', { changed }),
};

let bars: Promise<unknown> = Promise.resolve();

/**
 * The icons of Android's status and navigation bars: light ones over a dark screen (`dark`), dark ones over a light
 * one. `null` puts back what goes with the system's own theme. One after another, so that the last one asked stays.
 */
export function setBars(dark: boolean | null): void {
  if (!isAndroid) return;
  bars = bars.then(() => invoke('bars_set', { dark })).catch(() => {});
}

/** Whether the app may read and write the folder (the access to all files on Android). */
export async function allFilesGranted(): Promise<boolean> {
  if (!isAndroid) return true;
  const r = await invoke<{ items: { id: string; ok: boolean }[] }>('plugin:shizuku|check', { items: ['all_files'] });
  return r.items.some((i) => i.id === 'all_files' && i.ok);
}
