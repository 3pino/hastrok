<script lang="ts">
  import { onMount } from 'svelte';
  import List from './components/List.svelte';
  import Editor from './components/Editor.svelte';
  import type { Stroke } from './lib/model';

  let opened = $state.raw<{ id: string; strokes: Stroke[]; openedAt: number } | null>(null);
  let editor = $state<ReturnType<typeof Editor>>();

  function open(id: string, strokes: Stroke[], openedAt: number) {
    // So that the back button of Android returns to the list
    history.pushState({ memo: id }, '');
    opened = { id, strokes, openedAt };
  }

  onMount(() => {
    // The list is shown after the memo is saved, so that it has the new picture
    const popped = () => void editor?.close();
    window.addEventListener('popstate', popped);
    return () => window.removeEventListener('popstate', popped);
  });
</script>

{#if opened}
  {#key opened.id}
    <Editor
      bind:this={editor}
      id={opened.id}
      initial={opened.strokes}
      openedAt={opened.openedAt}
      onback={() => history.back()}
      onclosed={() => (opened = null)}
    />
  {/key}
{:else}
  <List onopen={open} />
{/if}
