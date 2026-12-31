<script lang="ts">
  import Grid3x3 from '@lucide/svelte/icons/grid-3x3';
  import { PAPERS, type PaperId } from '../lib/paper';

  let {
    at,
    paper,
    ground,
    grid,
    onreset,
    onfit,
    ongrid,
    onground,
  }: {
    /** Under the zoom in the toolbar: the middle of its top. */
    at: { x: number; y: number };
    paper: { width: number; height: number };
    /** The paper in use. */
    ground: PaperId;
    grid: boolean;
    onreset: () => void;
    onfit: () => void;
    ongrid: () => void;
    onground: (id: PaperId) => void;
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
  <div class="row">
    <button type="button" onclick={onreset}>100%</button>
    <button type="button" onclick={onfit}>全体</button>
    <button type="button" aria-label="方眼" aria-pressed={grid} onclick={ongrid}>
      <Grid3x3 size={20} />
    </button>
  </div>
  <div class="row grounds">
    {#each PAPERS as each (each.id)}
      <button type="button" class="ground" aria-label={each.name} aria-pressed={ground === each.id} onclick={() => onground(each.id)}>
        <span style:background={each.color}></span>
      </button>
    {/each}
  </div>
</div>

<style>
  .view-menu {
    position: absolute;
    padding: var(--space-3);
    border: 1px solid var(--paper-line);
    border-radius: var(--radius-xl);
    background: var(--paper-panel);
    box-shadow: 0 3px 10px rgb(0 0 0 / 0.18);
  }

  .row {
    display: flex;
    justify-content: center;
    gap: var(--space-2);
  }

  .grounds {
    margin-top: var(--space-3);
    padding-top: var(--space-3);
    border-top: 1px solid var(--paper-line);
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

  /* The circle is the paper itself; a frame marks the one in use */
  button.ground,
  button.ground[aria-pressed='true'],
  button.ground:hover {
    min-width: 40px;
    width: 40px;
    padding: 0;
    background: none;
  }

  .ground span {
    box-sizing: border-box;
    width: 32px;
    height: 32px;
    border: 1px solid var(--paper-line);
    border-radius: var(--radius-pill);
  }

  .ground[aria-pressed='true'] span {
    border: 3px solid var(--paper-mark);
  }
</style>
