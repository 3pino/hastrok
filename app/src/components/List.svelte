<script lang="ts">
  import { onMount } from 'svelte';
  import Ellipsis from '@lucide/svelte/icons/ellipsis';
  import FolderIcon from '@lucide/svelte/icons/folder';
  import RefreshCw from '@lucide/svelte/icons/refresh-cw';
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
  import { fromObjects } from '../lib/format';
  import { items, memos, onVaultChanged, watch, type Listing, type MemoInfo } from '../lib/native';
  import { thumbnail } from '../lib/render';
  import { destinations, nameOf, parentOf } from '../lib/tree';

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
    /** What went wrong while leaving or opening a memo. */
    error: string;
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
  type Item = { path: string; name: string; folder: boolean; locked: boolean };
  type Dialog =
    | { kind: 'menu'; item: Item | null }
    | { kind: 'name'; item: Item | null; value: string }
    | { kind: 'move'; item: Item }
    | { kind: 'delete'; item: Item };

  const REFUSED: Record<string, string> = {
    exists: '同じ名前があります',
    name: '使えない名前です',
    other: '他のファイルがあるため、できません',
    unsaved: '保存していない線があります',
    folder: '保存先を開けません',
  };

  let listing = $state<Listing | null>(null);
  let dialog = $state.raw<Dialog | null>(null);
  let typed = $state('');
  let message = $state('');
  let notice = $state('');
  let reloading = $state(false);
  let alive = true;

  const folders = $derived((listing?.folders ?? []).filter((f) => f.shown && parentOf(f.path) === path));
  const shown = $derived((listing?.memos ?? []).filter((m) => m.folder === path));

  export const hasDialog = () => dialog !== null;
  export const closeDialog = () => (dialog = null);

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
          listing = await memos.list();
          message = '';
          // The folder shown is gone, or was never made
          if (path && !listing.folders.some((f) => f.path === path)) onfolder('');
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

  /** What the list shows, to tell whether reloading changed it. */
  const signature = () =>
    JSON.stringify([listing?.folders.map((f) => f.path), listing?.memos.map((m) => [m.path, m.updated])]);

  async function reload() {
    reloading = true;
    onreload();
    const before = signature();
    await load();
    notice = !message && signature() === before ? '受信した変更はありません' : '';
    reloading = false;
  }

  const item = (memo: MemoInfo): Item => ({ path: memo.path, name: memo.name, folder: false, locked: false });

  function ask(next: Dialog) {
    typed = next.kind === 'name' ? next.value : '';
    message = '';
    dialog = next;
  }

  async function run(operation: () => Promise<unknown>) {
    dialog = null;
    try {
      await operation();
      await load();
    } catch (e) {
      await load();
      message = REFUSED[String(e)] ?? 'できませんでした';
    }
  }

  const moveTo = (item: Item, folder: string) => void run(() => items.move(item.path, folder));
  const remove = (item: Item) => void run(() => items.remove(item.path));

  function submitName(event: SubmitEvent) {
    event.preventDefault();
    if (dialog?.kind !== 'name') return;
    const { item, value } = dialog;
    const name = typed.trim();
    if (item && name === value) {
      dialog = null;
      return;
    }
    void run(() => (item ? items.rename(item.path, name) : items.createFolder(path, name)));
  }

  $effect(() => {
    // Nothing to watch yet in a folder that is not there
    void watch(path, null).catch(() => {});
  });

  onMount(() => {
    void load();
    const offForeground = onForeground(() => void load());
    const unlisten = onVaultChanged(() => void load());
    const forget = () => (notice = '');
    window.addEventListener('pointerdown', forget, true);
    return () => {
      alive = false;
      offForeground();
      window.removeEventListener('pointerdown', forget, true);
      void unlisten.then((off) => off());
    };
  });
</script>

{#snippet menuButton(target: Item)}
  <div class="anchor">
    <IconButton label="操作" icon={Ellipsis} onclick={() => ask({ kind: 'menu', item: target })} />
    {#if dialog?.kind === 'menu' && dialog.item?.path === target.path}
      <Menu class="item-menu" onclose={closeDialog}>
        <MenuItem
          disabled={target.locked}
          reason="他のファイルがあるため"
          onclick={() => ask({ kind: 'name', item: target, value: target.name })}>名前を変更</MenuItem
        >
        <MenuItem disabled={target.locked} reason="他のファイルがあるため" onclick={() => ask({ kind: 'move', item: target })}
          >移動</MenuItem
        >
        <MenuItem
          danger
          disabled={target.locked}
          reason="他のファイルがあるため"
          onclick={() => ask({ kind: 'delete', item: target })}>削除</MenuItem
        >
      </Menu>
    {/if}
  </div>
{/snippet}

<Page title={path ? nameOf(path) : 'Hastrok'} onback={path ? onback : undefined} class="memo-list">
  {#snippet actions()}
    <IconButton label="再読み込み" icon={RefreshCw} busy={reloading} onclick={() => void reload()} />
    <Button disabled={!listing?.memos.length} onclick={onprevious}>前回のメモ</Button>
    <Button variant="primary" onclick={onnew}>新しい白紙</Button>
    <div class="anchor">
      <IconButton label="メニュー" icon={Ellipsis} onclick={() => ask({ kind: 'menu', item: null })} />
      {#if dialog?.kind === 'menu' && dialog.item === null}
        <Menu class="item-menu" onclose={closeDialog}>
          <MenuItem onclick={() => ask({ kind: 'name', item: null, value: '' })}>新しいフォルダ</MenuItem>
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

  {#if error || message}<StatusLine kind="error">{error || message}</StatusLine>{/if}
  {#if notice}<StatusLine kind="muted">{notice}</StatusLine>{/if}
  {#if listing === null && !message}
    <StatusLine busy>読み込み中</StatusLine>
  {:else}
    <div class="grid">
      {#each folders as folder (folder.path)}
        <div class="card">
          <button class="open" aria-label={nameOf(folder.path)} onclick={() => onfolder(folder.path)}>
            <span class="picture folder"><FolderIcon size={48} /></span>
          </button>
          <div class="caption">
            <span class="name">{nameOf(folder.path)}</span>
            {@render menuButton({ path: folder.path, name: nameOf(folder.path), folder: true, locked: folder.other })}
          </div>
        </div>
      {/each}
      {#each shown as memo (memo.id)}
        <div class="card">
          <button class="open" aria-label={memo.name} onclick={() => onopen(memo.id)}>
            <span class="picture">{#if memo.thumb}<img src={memo.thumb} alt="" />{/if}</span>
          </button>
          <div class="caption">
            <span class="name">{memo.name}</span>
            {@render menuButton(item(memo))}
          </div>
        </div>
      {/each}
    </div>
  {/if}
</Page>

{#if dialog?.kind === 'name'}
  <Modal title={dialog.item ? '名前を変更' : '新しいフォルダ'} onclose={closeDialog}>
    <form class="modal-form" onsubmit={submitName}>
      <TextInput bind:value={typed} aria-label="名前" />
      <div class="modal-actions">
        <Button onclick={closeDialog}>キャンセル</Button>
        <Button variant="primary" type="submit" disabled={!typed.trim()}>{dialog.item ? '変更' : '作成'}</Button>
      </div>
    </form>
  </Modal>
{:else if dialog?.kind === 'move'}
  <FolderPicker
    title="移動先"
    folders={destinations((listing?.folders ?? []).map((f) => f.path), dialog.item.path)}
    onclose={closeDialog}
    onpick={(folder) => dialog?.kind === 'move' && moveTo(dialog.item, folder)}
  />
{:else if dialog?.kind === 'delete'}
  <Modal title="削除" onclose={closeDialog}>
    <p class="question">
      「{dialog.item.name}」{dialog.item.folder ? 'と中のメモ' : ''}を Vault の .trash に移します。
    </p>
    <div class="modal-actions">
      <Button onclick={closeDialog}>キャンセル</Button>
      <Button variant="danger" onclick={() => dialog?.kind === 'delete' && remove(dialog.item)}>削除</Button>
    </div>
  </Modal>
{/if}

<style>
  /* Cards use the whole width, unlike the rows of a settings page */
  :global(.memo-list .page-inner) {
    max-width: none;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: var(--space-6);
  }

  .card {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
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
  }

  .caption {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--fs-sm);
    color: var(--text-muted);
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
