<script lang="ts">
  import Check from '@lucide/svelte/icons/check';
  import { PALETTE } from '../lib/penMenu';

  let {
    at,
    paper,
    colors,
    ontoggle,
  }: {
    /** The middle of the popup the "+" was in. */
    at: { x: number; y: number };
    paper: { width: number; height: number };
    /** The colours in use, marked here. */
    colors: string[];
    ontoggle: (color: string) => void;
  } = $props();

  /** Six to a row: 6 × 36 px with 4 px between, 10 px around and a 1 px frame. */
  const WIDTH = 258;
  const HEIGHT = 98;
  const inside = (value: number, size: number, space: number) => Math.max(6, Math.min(value, space - size - 6));
</script>

<div
  class="palette"
  role="group"
  aria-label="色"
  style:left="{inside(at.x, WIDTH, paper.width)}px"
  style:top="{inside(at.y - 40, HEIGHT, paper.height)}px"
>
  {#each PALETTE as c (c.value)}
    <button type="button" aria-label={c.name} aria-pressed={colors.includes(c.value)} onclick={() => ontoggle(c.value)}>
      <span style:background={c.value}>
        {#if colors.includes(c.value)}<Check size={15} strokeWidth={3} />{/if}
      </span>
    </button>
  {/each}
</div>

<style>
  .palette {
    position: absolute;
    display: grid;
    grid-template-columns: repeat(6, 36px);
    gap: 4px;
    padding: 10px;
    border: 1px solid var(--paper-line);
    border-radius: var(--radius-xl);
    background: var(--paper);
    box-shadow: 0 3px 10px rgb(0 0 0 / 0.18);
  }

  button {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-pill);
    background: none;
    color: var(--paper);
  }

  span {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: var(--radius-pill);
  }
</style>
