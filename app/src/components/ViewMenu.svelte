<script lang="ts">
  import Grid3x3 from '@lucide/svelte/icons/grid-3x3';

  let {
    at,
    paper,
    grid,
    onreset,
    onfit,
    ongrid,
  }: {
    /** Under the zoom in the toolbar: the middle of its top. */
    at: { x: number; y: number };
    paper: { width: number; height: number };
    grid: boolean;
    onreset: () => void;
    onfit: () => void;
    ongrid: () => void;
  } = $props();

  let width = $state(0);
</script>

<div
  class="view-menu"
  role="group"
  aria-label="表示"
  bind:offsetWidth={width}
  style:left="{Math.max(6, Math.min(at.x - width / 2, paper.width - width - 6))}px"
  style:top="{at.y}px"
>
  <button type="button" onclick={onreset}>100%</button>
  <button type="button" onclick={onfit}>全体</button>
  <button type="button" aria-label="方眼" aria-pressed={grid} onclick={ongrid}>
    <Grid3x3 size={20} />
  </button>
</div>

<style>
  .view-menu {
    position: absolute;
    display: flex;
    gap: var(--space-2);
    padding: var(--space-3);
    border: 1px solid var(--paper-line);
    border-radius: var(--radius-xl);
    background: var(--paper);
    box-shadow: 0 3px 10px rgb(0 0 0 / 0.18);
  }

  button {
    display: grid;
    place-items: center;
    min-width: 52px;
    height: 40px;
    padding: 0 var(--space-3);
    border: 0;
    border-radius: var(--radius);
    background: none;
    color: var(--paper-text);
    font: inherit;
    cursor: pointer;
  }

  button[aria-pressed='true'] {
    color: var(--paper-mark);
    background: var(--paper-hover);
  }

  @media (hover: hover) {
    button:hover {
      background: var(--paper-hover);
    }
  }
</style>
