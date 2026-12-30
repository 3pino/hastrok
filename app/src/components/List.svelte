<script lang="ts">
  import { onMount } from 'svelte';
  import Button from '@3pino/ui-kit-web/Button.svelte';
  import Page from '@3pino/ui-kit-web/Page.svelte';
  import StatusLine from '@3pino/ui-kit-web/StatusLine.svelte';
  import { fromObjects } from '../lib/format';
  import { memos, type MemoInfo } from '../lib/native';
  import { thumbnail } from '../lib/render';
  import type { Stroke } from '../lib/model';

  let {
    error,
    onopen,
    onfolder,
  }: {
    /** What went wrong while leaving the last memo. */
    error: string;
    onopen: (id: string, strokes: Stroke[]) => void;
    onfolder: () => void;
  } = $props();

  let list = $state<MemoInfo[] | null>(null);
  let message = $state('');
  let alive = true;
  let loading = false;

  /** A date and a time, as a file name can hold them on every system. */
  function newName(): string {
    const d = new Date();
    const two = (n: number) => String(n).padStart(2, '0');
    return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}${two(d.getMinutes())}${two(d.getSeconds())}`;
  }

  async function create() {
    try {
      onopen(await memos.create(newName()), []);
    } catch {
      message = '保存先を開けません';
    }
  }

  async function open(id: string) {
    try {
      onopen(id, fromObjects(await memos.open(id)));
    } catch (e) {
      message = e === 'newer' ? '新しい版の Hastrok が必要です' : 'このメモは読めません';
    }
  }

  /** Pictures for the memos that came from elsewhere, one after another so that the list stays usable. */
  async function makePictures() {
    for (const memo of list ?? []) {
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

  async function load() {
    if (loading) return;
    loading = true;
    try {
      list = await memos.list();
      message = '';
      await makePictures();
    } catch {
      message = '保存先を開けません';
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void load();
    // Memos written on another device appear when the app is back in front
    const refresh = () => document.visibilityState === 'visible' && void load();
    document.addEventListener('visibilitychange', refresh);
    window.addEventListener('focus', refresh);
    return () => {
      alive = false;
      document.removeEventListener('visibilitychange', refresh);
      window.removeEventListener('focus', refresh);
    };
  });
</script>

<Page title="Hastrok" class="memo-list">
  {#snippet actions()}
    <Button onclick={onfolder}>保存先</Button>
    <Button disabled={!list?.length} onclick={() => list && void open(list[0].id)}>前回のメモ</Button>
    <Button variant="primary" onclick={create}>新しい白紙</Button>
  {/snippet}
  {#if error || message}<StatusLine kind="error">{error || message}</StatusLine>{/if}
  {#if list === null && !message}
    <StatusLine busy>読み込み中</StatusLine>
  {:else}
    <div class="grid">
      {#each list ?? [] as memo (memo.id)}
        <button class="memo" onclick={() => open(memo.id)}>
          <span class="picture">{#if memo.thumb}<img src={memo.thumb} alt="" />{/if}</span>
          <span class="name">{memo.name}</span>
        </button>
      {/each}
    </div>
  {/if}
</Page>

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

  .memo {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
    padding: 0;
    background: none;
    border: none;
    color: inherit;
    font: inherit;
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

  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--fs-sm);
    color: var(--text-muted);
  }
</style>
