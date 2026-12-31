<script lang="ts">
  import { onMount } from 'svelte';
  import { updateRestart } from '@3pino/app-kit-web/core/updateRestart';
  import { startAppShell } from '@3pino/app-kit-web/shell';
  import Editor from './components/Editor.svelte';
  import List from './components/List.svelte';
  import Settings from './components/Settings.svelte';
  import { fromObjects } from './lib/format';
  import { allFilesGranted, folder, memos, onShortcut, takeShortcut, type Shortcut } from './lib/native';
  import type { Stroke } from './lib/model';
  import { loadPrefs } from './lib/prefs';
  import { depthOf, memoName, parentOf } from './lib/tree';

  let ready = $state(false);
  let saveFolder = $state<string | null>(null);
  /** The settings: at first, to choose the folder to save in, and when asked for from the list. */
  let choosing = $state(false);
  /** The page opened from the settings. */
  let sub = $state<'theme' | 'diag' | null>(null);
  /** The list cannot be shown until the access to the files is given. */
  let blocked = $state(false);
  /** The folder shown while the one for new memos is picked. */
  let picking = $state<string | null>(null);
  /** The folder the list shows, inside the saving folder. */
  let path = $state('');
  let opened = $state.raw<{ id: string; strokes: Stroke[] } | null>(null);
  /** The open memo is being saved, to leave it. */
  let closing = $state(false);
  let editor = $state<ReturnType<typeof Editor>>();
  let list = $state<ReturnType<typeof List>>();
  /** What went wrong while leaving or opening a memo, and which one. */
  let error = $state.raw<{ memo: string | null; text: string } | null>(null);
  const failed = (text: string, memo: string | null = null) => (error = { memo, text });
  /** What a shortcut asked for, until it can be done. */
  let pending: Shortcut | null = null;

  const canLeaveChoosing = () => choosing && saveFolder !== null && !blocked;

  /** How often back can be used. */
  const depth = () =>
    depthOf(path) +
    (canLeaveChoosing() ? 1 : 0) +
    (choosing && sub ? 1 : 0) +
    (picking === null ? 0 : 1 + depthOf(picking)) +
    (opened && !closing ? 1 + (editor?.depth() ?? 0) : 0) +
    (!opened ? (list?.depth() ?? 0) : 0);

  function back(): boolean {
    if (picking !== null) picking = picking ? parentOf(picking) : null;
    else if (!opened && list?.depth()) list.back();
    else if (opened) {
      if (closing) return false;
      // The popup of the pen closes first
      if (editor?.depth()) {
        editor.back();
        return true;
      }
      closing = true;
      // The list is shown after the memo is saved, so that it has the new picture
      void editor?.close();
    } else if (choosing && sub) sub = null;
    else if (canLeaveChoosing()) choosing = false;
    else if (path) path = parentOf(path);
    else return false;
    return true;
  }

  function show(id: string, strokes: Stroke[]) {
    error = null;
    choosing = false;
    opened = { id, strokes };
  }

  async function open(id: string) {
    try {
      show(id, fromObjects(await memos.open(id)));
    } catch (e) {
      if (e === 'folder') failed('保存先を開けません');
      else failed(e === 'newer' ? '新しい版の Hastrok が必要です' : 'このメモは読めません', id);
    }
  }

  async function create(into: string | null) {
    try {
      show(await memos.create(memoName(), into), []);
    } catch {
      failed('保存先を開けません');
    }
  }

  async function previous() {
    try {
      const id = await memos.previous();
      if (id) await open(id);
    } catch {
      failed('保存先を開けません');
    }
  }

  /** Do what a shortcut asked for, after leaving the open memo. */
  function follow() {
    if (!pending || !ready || saveFolder === null || blocked) return;
    if (opened) {
      editor?.back();
      back();
      return;
    }
    const asked = pending;
    pending = null;
    picking = null;
    sub = null;
    list?.close();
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

  /** What is on the screen, brought back after an update. */
  type Shown = { path: string; memo: string | null; settings: boolean; sub: 'theme' | 'diag' | null };
  let restored: Shown | null = null;
  const shownNow = (): Shown => ({ path, memo: opened?.id ?? null, settings: choosing, sub });
  updateRestart.screen('view', shownNow, (value) => (restored = value), shownNow);
  // Lines which are not taken yet go with the update; the app does not quit while they cannot be saved
  updateRestart.keep<{ id: string; changes: string[] }>(
    'lines',
    async () => {
      await editor?.hold();
      return null;
    },
    async ({ id, changes }) => {
      for (const change of changes) await memos.change(id, change);
    },
    () => editor?.unsaved() ?? null,
  );

  async function bringBack({ path: at, memo, settings, sub: page }: Shown) {
    path = at;
    if (settings) {
      choosing = true;
      sub = page;
    } else if (memo) await open(memo);
  }

  // Viewport (the app is as tall as what the keyboard leaves in sight), context menu, developer tools and back
  startAppShell({ nav: { depth, back }, depthKey: 'hastrokDepth', backNav: 'always' });

  onMount(() => {
    const off = onShortcut(() => void shortcut());
    void (async () => {
      // Before the memo is opened: it gets what was not saved before an update
      await updateRestart.start().catch(() => false);
      const kept = loadPrefs();
      saveFolder = await folder.get().catch(() => null);
      // Without the folder or the access to it there is nothing to list
      blocked = !(await allFilesGranted().catch(() => false));
      if (saveFolder === null || blocked) choosing = true;
      else {
        await enter();
        if (restored) await bringBack(restored);
      }
      // The writing screen reads it as it appears
      await kept;
      ready = true;
      await shortcut();
    })();
    return off;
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
      onclosed={(text) => {
        // Saving failed: shown above the list, so that it is not missed
        error = text ? { memo: null, text } : null;
        opened = null;
        closing = false;
        // The settings may have changed since they were read
        void loadPrefs();
        follow();
      }}
    />
  {/key}
{:else if choosing}
  <div class="screen">
    <Settings
      current={saveFolder}
      {picking}
      onpicking={(value) => (picking = value)}
      {sub}
      onsub={(value) => (sub = value)}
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
        error = null;
        path = next;
      }}
      onback={back}
      onopen={(id) => void open(id)}
      onnew={() => void create(path || null)}
      onprevious={() => void previous()}
      onsettings={() => (choosing = true)}
      onreload={() => (error = null)}
    />
  </div>
{/if}
