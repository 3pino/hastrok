<script lang="ts">
  import { onMount } from 'svelte';
  import List from './components/List.svelte';
  import Editor from './components/Editor.svelte';
  import type { Stroke } from './lib/model';

  let opened = $state.raw<{ id: string; strokes: Stroke[]; openedAt: number } | null>(null);

  function open(id: string, strokes: Stroke[], openedAt: number) {
    // So that the back button of Android returns to the list
    history.pushState({ memo: id }, '');
    opened = { id, strokes, openedAt };
  }

  onMount(() => {
    const popped = () => (opened = null);
    window.addEventListener('popstate', popped);
    return () => window.removeEventListener('popstate', popped);
  });
</script>

{#if opened}
  {#key opened.id}
    <Editor id={opened.id} initial={opened.strokes} openedAt={opened.openedAt} onback={() => history.back()} />
  {/key}
{:else}
  <List onopen={open} />
{/if}
