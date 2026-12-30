<script lang="ts">
  import { onMount } from 'svelte';
  import Editor from './components/Editor.svelte';
  import Folder from './components/Folder.svelte';
  import List from './components/List.svelte';
  import { allFilesGranted, folder } from './lib/native';
  import type { Stroke } from './lib/model';

  let ready = $state(false);
  let saveFolder = $state<string | null>(null);
  /** Choosing the folder to save in: at first, and when asked for from the list. */
  let choosing = $state(false);
  /** The list cannot be shown until the access to the files is given. */
  let blocked = $state(false);
  let opened = $state.raw<{ id: string; strokes: Stroke[] } | null>(null);
  let editor = $state<ReturnType<typeof Editor>>();
  let error = $state('');

  function open(id: string, strokes: Stroke[]) {
    // So that the back button of Android returns to the list
    history.pushState({ memo: id }, '');
    error = '';
    opened = { id, strokes };
  }

  /** The folder screen opened from the list is a page back can leave. */
  let pushed = false;

  function chooseFolder() {
    history.pushState({ folder: true }, '');
    pushed = true;
    choosing = true;
  }

  function leaveFolder() {
    blocked = false;
    if (pushed) history.back();
    else choosing = false;
  }

  function chosen(path: string) {
    saveFolder = path;
    leaveFolder();
  }

  onMount(() => {
    void (async () => {
      saveFolder = await folder.get().catch(() => null);
      // Without the folder or the access to it there is nothing to list
      blocked = !(await allFilesGranted().catch(() => false));
      choosing = saveFolder === null || blocked;
      ready = true;
    })();
    const popped = () => {
      // The list is shown after the memo is saved, so that it has the new picture
      if (opened) void editor?.close();
      else if (saveFolder !== null) {
        pushed = false;
        choosing = false;
      }
    };
    window.addEventListener('popstate', popped);
    return () => window.removeEventListener('popstate', popped);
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
      onback={() => history.back()}
      onstay={() => history.pushState({ memo: opened?.id }, '')}
      onclosed={(failed) => {
        error = failed;
        opened = null;
      }}
    />
  {/key}
{:else if choosing}
  <div class="screen">
    <Folder
      current={saveFolder}
      onchosen={chosen}
      onaccess={() => blocked && saveFolder !== null && leaveFolder()}
      onback={saveFolder === null || blocked ? undefined : leaveFolder}
    />
  </div>
{:else}
  <div class="screen">
    <List {error} onopen={open} onfolder={chooseFolder} />
  </div>
{/if}
