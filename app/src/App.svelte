<script lang="ts">
  import { onMount } from 'svelte';
  import { startBackNav, type BackNav } from '@3pino/app-kit-web/core/backNav';
  import Editor from './components/Editor.svelte';
  import Folder from './components/Folder.svelte';
  import List from './components/List.svelte';
  import { fromObjects } from './lib/format';
  import { allFilesGranted, folder, memos, onShortcut, takeShortcut, type Shortcut } from './lib/native';
  import type { Stroke } from './lib/model';
  import { depthOf, memoName, parentOf } from './lib/tree';

  let ready = $state(false);
  let saveFolder = $state<string | null>(null);
  /** Choosing the folders to save in: at first, and when asked for from the list. */
  let choosing = $state(false);
  /** The list cannot be shown until the access to the files is given. */
  let blocked = $state(false);
  /** The folder for new memos is being picked. */
  let picking = $state(false);
  /** The folder the list shows, inside the saving folder. */
  let path = $state('');
  let opened = $state.raw<{ id: string; strokes: Stroke[] } | null>(null);
  /** The open memo is being saved, to leave it. */
  let closing = $state(false);
  let editor = $state<ReturnType<typeof Editor>>();
  let list = $state<ReturnType<typeof List>>();
  let error = $state('');
  /** What a shortcut asked for, until it can be done. */
  let pending: Shortcut | null = null;

  const canLeaveChoosing = () => choosing && saveFolder !== null && !blocked;

  /** How often back can be used. */
  const depth = () =>
    depthOf(path) +
    (canLeaveChoosing() ? 1 : 0) +
    (picking ? 1 : 0) +
    (opened && !closing ? 1 : 0) +
    (!opened && list?.hasDialog() ? 1 : 0);

  function back(): boolean {
    if (picking) picking = false;
    else if (!opened && list?.hasDialog()) list.closeDialog();
    else if (opened) {
      if (closing) return false;
      closing = true;
      // The list is shown after the memo is saved, so that it has the new picture
      void editor?.close();
    } else if (canLeaveChoosing()) choosing = false;
    else if (path) path = parentOf(path);
    else return false;
    return true;
  }

  function show(id: string, strokes: Stroke[]) {
    error = '';
    choosing = false;
    opened = { id, strokes };
  }

  async function open(id: string) {
    try {
      show(id, fromObjects(await memos.open(id)));
    } catch (e) {
      if (e === 'folder') error = '保存先を開けません';
      else error = e === 'newer' ? '新しい版の Hastrok が必要です' : 'このメモは読めません';
    }
  }

  async function create(into: string | null) {
    try {
      show(await memos.create(memoName(), into), []);
    } catch {
      error = '保存先を開けません';
    }
  }

  async function previous() {
    try {
      const id = await memos.previous();
      if (id) await open(id);
    } catch {
      error = '保存先を開けません';
    }
  }

  /** Do what a shortcut asked for, after leaving the open memo. */
  function follow() {
    if (!pending || !ready || saveFolder === null || blocked) return;
    if (opened) {
      back();
      return;
    }
    const asked = pending;
    pending = null;
    picking = false;
    list?.closeDialog();
    if (asked === 'new') void create(null);
    else void previous();
  }

  async function shortcut() {
    pending = (await takeShortcut().catch(() => null)) ?? pending;
    follow();
  }

  /** Show the list, at the folder for new memos. */
  async function enter() {
    path = await folder.newMemos().catch(() => '');
    blocked = false;
    choosing = false;
    follow();
  }

  function chosen(chosenFolder: string) {
    saveFolder = chosenFolder;
    void enter();
  }

  let nav: BackNav | undefined;
  $effect(() => {
    depth();
    nav?.sync();
  });

  onMount(() => {
    nav = startBackNav({ depth, back });
    const off = onShortcut(() => void shortcut());
    void (async () => {
      saveFolder = await folder.get().catch(() => null);
      // Without the folder or the access to it there is nothing to list
      blocked = !(await allFilesGranted().catch(() => false));
      if (saveFolder === null || blocked) choosing = true;
      else await enter();
      ready = true;
      await shortcut();
    })();
    return () => {
      nav?.stop();
      off();
    };
  });
</script>

{#if !ready}
  <!-- Shown in a moment -->
{:else if opened}
  {#key opened.id}
    <Editor
      bind:this={editor}
      id={opened.id}
      initial={opened.strokes}
      onback={back}
      onstay={() => {
        closing = false;
        pending = null;
      }}
      onclosed={(failed) => {
        error = failed;
        opened = null;
        closing = false;
        follow();
      }}
    />
  {/key}
{:else if choosing}
  <div class="screen">
    <Folder
      current={saveFolder}
      {picking}
      onpicking={(value) => (picking = value)}
      onchosen={chosen}
      onaccess={() => blocked && saveFolder !== null && void enter()}
      onback={canLeaveChoosing() ? back : undefined}
    />
  </div>
{:else}
  <div class="screen">
    <List
      bind:this={list}
      {path}
      {error}
      onfolder={(next) => {
        error = '';
        path = next;
      }}
      onback={back}
      onopen={(id) => void open(id)}
      onnew={() => void create(path || null)}
      onprevious={() => void previous()}
      onsettings={() => (choosing = true)}
      onreload={() => (error = '')}
    />
  </div>
{/if}
