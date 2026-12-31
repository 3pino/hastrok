<script lang="ts">
  import { onMount, tick } from 'svelte';
  import Ellipsis from '@lucide/svelte/icons/ellipsis';
  import FolderIcon from '@lucide/svelte/icons/folder';
  import { onForeground } from '@3pino/app-kit-web/core/foreground';
  import Button from '@3pino/ui-kit-web/Button.svelte';
  import IconButton from '@3pino/ui-kit-web/IconButton.svelte';
  import Menu from '@3pino/ui-kit-web/Menu.svelte';
  import MenuItem from '@3pino/ui-kit-web/MenuItem.svelte';
  import Modal from '@3pino/ui-kit-web/Modal.svelte';
  import Page from '@3pino/ui-kit-web/Page.svelte';
  import StatusLine from '@3pino/ui-kit-web/StatusLine.svelte';
  import TextInput from '@3pino/ui-kit-web/TextInput.svelte';
  import FolderPicker from './FolderPicker.svelte';
  import ReloadButton from './ReloadButton.svelte';
  import { cardDrag, type CardDragOptions, type DragItem } from '../lib/cardDrag';
  import { fromObjects } from '../lib/format';
  import { folder as chosen, items, memos, onVaultChanged, watch, type Listing, type MemoInfo } from '../lib/native';
  import { thumbnail } from '../lib/render';
  import { canMoveInto, depthOf, nameOf, parentOf } from '../lib/tree';

  let {
    path,
    error,
    onfolder,
    onback,
    onopen,
    onnew,
    onprevious,
    onsettings,
    onreload,
  }: {
    /** The folder shown, inside the saving folder. */
    path: string;
    /** What went wrong while leaving or opening a memo; `memo` is the one it happened to. */
    error: { memo: string | null; text: string } | null;
    /** Show another folder. */
    onfolder: (path: string) => void;
    onback: () => void;
    onopen: (id: string) => void;
    onnew: () => void;
    onprevious: () => void;
    onsettings: () => void;
    /** The list is read again because the user asked. */
    onreload: () => void;
  } = $props();

  /** A folder or a memo, by its path inside the saving folder. */
  type Item = DragItem;
  type Dialog =
    | { kind: 'menu'; item: Item | null }
    | { kind: 'folder'; typed: string; error: string }
    | { kind: 'move'; item: Item; at: string }
    | { kind: 'delete'; item: Item };

  const REFUSED: Record<string, string> = {
    exists: '同じ名前があります',
    name: '使えない名前です',
    unsaved: '保存していない線があります',
    folder: '保存先を開けません',
  };
  const reason = (e: unknown) => REFUSED[String(e)] ?? 'できませんでした';

  let listing = $state<Listing | null>(null);
  /** The folder for new memos, inside the saving folder. It may not be there yet. */
  let newMemos = $state('');
  let dialog = $state<Dialog | null>(null);
  /** The name being typed on a card. */
  let editing = $state<{ path: string; name: string; typed: string } | null>(null);
  /** The item being renamed. */
  let renaming = '';
  /** What went wrong with an item, shown on its card. */
  let problem = $state<{ path: string; text: string } | null>(null);
  let message = $state('');
  let alive = true;

  const folders = $derived((listing?.folders ?? []).filter((f) => f.shown && parentOf(f.path) === path));
  const shown = $derived((listing?.memos ?? []).filter((m) => m.folder === path));
  /** The error of a memo that is not on this list goes to the top of it. */
  const atTop = $derived(error && !shown.some((m) => m.id === error.memo) ? error.text : '');

  /** How often back can be used here. */
  export const depth = () =>
    dialog ? 1 + (dialog.kind === 'move' ? depthOf(dialog.at) : 0) : editing ? 1 : 0;

  export function back() {
    if (dialog?.kind === 'move' && dialog.at) dialog.at = parentOf(dialog.at);
    else close();
  }

  export function close() {
    dialog = null;
    editing = null;
  }

  /** Pictures for the memos that came from elsewhere, one after another so that the list stays usable. */
  async function makePictures() {
    for (const memo of listing?.memos ?? []) {
      if (!alive) return;
      if (memo.thumb) continue;
      try {
        const strokes = fromObjects(await memos.read(memo.id));
        if (strokes.length === 0) continue;
        memo.thumb = thumbnail(strokes);
        await memos.saveThumb(memo.id, memo.thumb);
      } catch {
        // Shown without a picture
      }
    }
  }

  let loading: Promise<void> | null = null;
  let again = false;

  /** Show what the Vault holds now. A change seen while loading is loaded right after. */
  function load(): Promise<void> {
    if (loading) {
      again = true;
      return loading;
    }
    loading = (async () => {
      do {
        again = false;
        try {
          const [listed, forNew] = await Promise.all([memos.list(), chosen.newMemos()]);
          listing = listed;
          newMemos = forNew;
          message = '';
          // The folder shown is gone. The one for new memos is shown, empty, before it is made.
          if (path && path !== forNew && !listed.folders.some((f) => f.path === path)) onfolder('');
        } catch {
          message = '保存先を開けません';
        }
      } while (again && alive);
    })().finally(() => {
      loading = null;
      void makePictures();
    });
    return loading;
  }

  function reload() {
    problem = null;
    onreload();
    return load();
  }

  const folderItem = (folder: { path: string; other: boolean }): Item => ({
    path: folder.path,
    name: nameOf(folder.path),
    folder: true,
    locked: folder.other,
  });
  const memoItem = (memo: MemoInfo): Item => ({ path: memo.path, name: memo.name, folder: false, locked: false });

  function ask(next: Dialog) {
    problem = null;
    editing = null;
    dialog = next;
  }

  /** Run an operation on an item. What goes wrong is shown on its card. */
  async function run(item: Item, operation: () => Promise<unknown>): Promise<boolean> {
    dialog = null;
    problem = null;
    try {
      await operation();
      await load();
      return true;
    } catch (e) {
      await load();
      problem = { path: item.path, text: reason(e) };
      return false;
    }
  }

  const move = (item: Item, folder: string) => run(item, () => items.move(item.path, folder));
  const remove = (item: Item) => void run(item, () => items.remove(item.path));

  async function createFolder(event: SubmitEvent) {
    event.preventDefault();
    const asked = dialog;
    if (asked?.kind !== 'folder' || !asked.typed.trim()) return;
    try {
      await items.createFolder(path, asked.typed.trim());
      if (dialog === asked) dialog = null;
      await load();
    } catch (e) {
      asked.error = reason(e);
    }
  }

  function startRename(item: Item) {
    problem = null;
    editing = { path: item.path, name: item.name, typed: item.name };
  }

  /** Give the item on the card the name typed. `stay` keeps the field open when the name is refused. */
  async function rename(stay: boolean) {
    const edit = editing;
    if (!edit || renaming) return;
    const name = edit.typed.trim();
    if (!name || name === edit.name) {
      editing = null;
      return;
    }
    renaming = edit.path;
    problem = null;
    try {
      await items.rename(edit.path, name);
      if (editing === edit) editing = null;
      await load();
    } catch (e) {
      if (!stay && editing === edit) editing = null;
      problem = { path: edit.path, text: reason(e) };
      await load();
      await inSight();
    } finally {
      renaming = '';
    }
  }

  function nameKeys(event: KeyboardEvent) {
    if (event.key !== 'Escape' || event.isComposing) return;
    event.preventDefault();
    editing = null;
  }

  /** The keyboard takes the lower half: keep the card with the name, and what is wrong with it, in sight. */
  async function inSight() {
    await tick();
    const at = editing?.path ?? problem?.path;
    const cards = document.querySelectorAll<HTMLElement>('.memo-list .card');
    [...cards].find((card) => card.dataset.path === at)?.scrollIntoView({ block: 'nearest' });
  }

  const focused = (input: HTMLInputElement) => {
    input.focus({ preventScroll: true });
    input.select();
    // The keyboard comes up later, and the app shrinks with it
    const later = () => requestAnimationFrame(() => void inSight());
    window.visualViewport?.addEventListener('resize', later);
    return () => window.visualViewport?.removeEventListener('resize', later);
  };

  const backButton = () => document.querySelector<HTMLElement>('.memo-list [aria-label="戻る"]');

  const drag: CardDragOptions = {
    item(pressed) {
      // The menu and the name being typed are used by themselves
      if (pressed.closest('.anchor, form')) return null;
      const card = pressed.closest<HTMLElement>('.card');
      const at = card?.dataset.path;
      const folder = folders.find((f) => f.path === at);
      const memo = shown.find((m) => m.path === at);
      const item = folder ? folderItem(folder) : memo ? memoItem(memo) : null;
      return card && item ? { item, card } : null;
    },
    target(x, y, item) {
      const under = document.elementFromPoint(x, y);
      // Back stands for the folder above
      const up = under?.closest<HTMLElement>('.memo-list [aria-label="戻る"]');
      if (up) return canMoveInto(item.path, parentOf(path)) ? { el: up, folder: parentOf(path) } : null;
      const card = under?.closest<HTMLElement>('.card[data-folder]');
      const folder = card?.dataset.folder;
      return card && folder !== undefined && canMoveInto(item.path, folder) ? { el: card, folder } : null;
    },
    places() {
      const up = path ? backButton() : null;
      return up ? [up] : [];
    },
    drop(item, folder) {
      return move(item, folder);
    },
    scroller: () => document.querySelector<HTMLElement>('.memo-list .page-body'),
  };

  $effect(() => {
    // Nothing to watch yet in a folder that is not there
    void watch(path, null).catch(() => {});
  });

  onMount(() => {
    void load();
    const offForeground = onForeground(() => void load());
    const unlisten = onVaultChanged(() => void load());
    return () => {
      alive = false;
      offForeground();
      void unlisten.then((off) => off());
    };
  });
</script>

{#snippet menuButton(target: Item)}
  <div class="anchor">
    <IconButton label="操作" icon={Ellipsis} onclick={() => ask({ kind: 'menu', item: target })} />
    {#if dialog?.kind === 'menu' && dialog.item?.path === target.path}
      <Menu class="item-menu" onclose={close}>
        <MenuItem disabled={target.locked} onclick={() => ask({ kind: 'move', item: target, at: '' })}>移動</MenuItem>
        <MenuItem danger disabled={target.locked} onclick={() => ask({ kind: 'delete', item: target })}>削除</MenuItem>
      </Menu>
    {/if}
  </div>
{/snippet}

<!-- The name of a card is tapped to change it; the rest of the card opens -->
{#snippet caption(target: Item)}
  <div class="caption">
    {#if editing?.path === target.path}
      <form
        onsubmit={(event) => {
          event.preventDefault();
          void rename(true);
        }}
      >
        <input
          class="input"
          aria-label="名前"
          enterkeyhint="done"
          bind:value={editing.typed}
          {@attach focused}
          onblur={() => void rename(false)}
          onkeydown={nameKeys}
        />
      </form>
    {:else}
      <button class="name" disabled={target.locked} onclick={() => startRename(target)}>{target.name}</button>
    {/if}
    {@render menuButton(target)}
  </div>
  {#if problem?.path === target.path}<StatusLine kind="error">{problem.text}</StatusLine>{/if}
{/snippet}

<Page title={path ? nameOf(path) : 'Hastrok'} onback={path ? onback : undefined} class="memo-list">
  {#snippet actions()}
    <ReloadButton onreload={reload} />
    <Button disabled={!listing?.memos.length} onclick={onprevious}>前回のメモ</Button>
    <Button variant="primary" onclick={onnew}>新しい白紙</Button>
    <div class="anchor">
      <IconButton label="メニュー" icon={Ellipsis} onclick={() => ask({ kind: 'menu', item: null })} />
      {#if dialog?.kind === 'menu' && dialog.item === null}
        <Menu class="item-menu" onclose={close}>
          <MenuItem onclick={() => ask({ kind: 'folder', typed: '', error: '' })}>新しいフォルダ</MenuItem>
          <MenuItem
            onclick={() => {
              dialog = null;
              onsettings();
            }}>保存先</MenuItem
          >
        </Menu>
      {/if}
    </div>
  {/snippet}

  {#if atTop || message}<StatusLine kind="error">{atTop || message}</StatusLine>{/if}
  {#if listing === null && !message}
    <StatusLine busy>読み込み中</StatusLine>
  {:else}
    <!-- From the top of the list straight to where new memos go -->
    {#if !path && newMemos}
      <div class="shortcut">
        <Button icon={FolderIcon} onclick={() => onfolder(newMemos)}>メモの保存先</Button>
      </div>
    {/if}
    <div class="grid" {@attach cardDrag(drag)}>
      {#each folders as folder (folder.path)}
        <div class="card" data-path={folder.path} data-folder={folder.path}>
          <button
            class="open"
            aria-label={nameOf(folder.path)}
            onclick={() => renaming !== folder.path && onfolder(folder.path)}
          >
            <!-- The class is what the drag animation bounces -->
            <span class="picture folder"><span class="file-explorer-icon"><FolderIcon size={48} /></span></span>
          </button>
          {@render caption(folderItem(folder))}
        </div>
      {/each}
      {#each shown as memo (memo.id)}
        <div class="card" data-path={memo.path}>
          <button class="open" aria-label={memo.name} onclick={() => renaming !== memo.path && onopen(memo.id)}>
            <!-- The class is where the drag animation brings a card back to -->
            <span class="picture file-explorer-thumb">
              {#if memo.thumb}<img src={memo.thumb} alt="" draggable="false" />{/if}
            </span>
          </button>
          {@render caption(memoItem(memo))}
          {#if error?.memo === memo.id}<StatusLine kind="error">{error.text}</StatusLine>{/if}
        </div>
      {/each}
    </div>
  {/if}
</Page>

{#if dialog?.kind === 'folder'}
  <Modal title="新しいフォルダ" onclose={close}>
    <form class="modal-form" onsubmit={createFolder}>
      <TextInput bind:value={dialog.typed} aria-label="名前" />
      {#if dialog.error}<StatusLine kind="error">{dialog.error}</StatusLine>{/if}
      <div class="modal-actions">
        <Button onclick={close}>キャンセル</Button>
        <Button variant="primary" type="submit" disabled={!dialog.typed.trim()}>作成</Button>
      </div>
    </form>
  </Modal>
{:else if dialog?.kind === 'move'}
  {const item = $derived(dialog.item)}
  <FolderPicker
    title="移動先"
    folders={(listing?.folders ?? []).map((f) => f.path)}
    at={dialog.at}
    confirm="ここに移動"
    allowed={(folder) => canMoveInto(item.path, folder)}
    hidden={item.folder ? item.path : ''}
    onat={(at) => dialog?.kind === 'move' && (dialog.at = at)}
    onpick={(folder) => void move(item, folder)}
    onclose={close}
  />
{:else if dialog?.kind === 'delete'}
  <Modal title="削除" onclose={close}>
    <p class="question">
      「{dialog.item.name}」{dialog.item.folder ? 'と中のメモ' : ''}を Vault の .trash に移します。
    </p>
    <div class="modal-actions">
      <Button onclick={close}>キャンセル</Button>
      <Button variant="danger" onclick={() => dialog?.kind === 'delete' && remove(dialog.item)}>削除</Button>
    </div>
  </Modal>
{/if}

<style>
  /* Cards use the whole width, unlike the rows of a settings page */
  :global(.memo-list .page-inner) {
    max-width: none;
  }

  .shortcut {
    display: flex;
    margin-bottom: var(--space-6);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    align-items: start;
    gap: var(--space-6);
  }

  .card {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
    -webkit-touch-callout: none;
  }

  /* While it is held */
  .card:global(.is-dragging) {
    opacity: 0.4;
  }

  /* Where it would go */
  .card:global(.drop-target) .picture {
    outline: 3px solid var(--accent);
    background: var(--accent-soft);
  }

  :global(.memo-list .icon-btn.drop-possible) {
    outline: 1px dashed var(--accent);
    color: var(--accent);
  }

  :global(.memo-list .icon-btn.drop-target) {
    outline: 3px solid var(--accent);
    background: var(--accent-soft);
  }

  /* The whole bar too: a finger hides the button */
  :global(.memo-list .panel-bar:has(.drop-target)) {
    background: var(--accent-soft);
  }

  .open {
    padding: 0;
    background: none;
    border: none;
    color: inherit;
    cursor: pointer;
  }

  .picture {
    display: block;
    aspect-ratio: 3 / 2;
    overflow: hidden;
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .picture.folder {
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--surface);
    color: var(--text-muted);
  }

  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
    pointer-events: none;
  }

  .caption {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .caption form,
  .name {
    flex: 1;
    min-width: 0;
  }

  .caption input {
    width: 100%;
    box-sizing: border-box;
  }

  .name {
    min-height: 34px;
    padding: 0;
    background: none;
    border: none;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: left;
    font: inherit;
    font-size: var(--fs-sm);
    color: var(--text-muted);
    cursor: text;
  }

  .name:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .anchor {
    position: relative;
  }

  .anchor :global(.item-menu) {
    position: absolute;
    top: calc(100% + 6px);
    right: 0;
  }

  .question {
    margin: 0 0 var(--space-6);
    overflow-wrap: anywhere;
  }
</style>
