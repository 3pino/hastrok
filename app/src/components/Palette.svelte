<script module lang="ts">
  import type { Lch } from '../lib/color';

  /** The colour being made, as it was left. */
  let left: Lch = { l: 0.6, c: 0.15, h: 250 };
</script>

<script lang="ts">
  import Check from '@lucide/svelte/icons/check';
  import { lchToHex, shown } from '../lib/color';
  import { paperOf } from '../lib/paper';
  import { PALETTE } from '../lib/penMenu';

  let {
    at,
    paper,
    colors,
    custom,
    dark,
    ontoggle,
    onadd,
  }: {
    /** The middle of the popup the "+" was in. */
    at: { x: number; y: number };
    paper: { width: number; height: number };
    /** The colours in use, marked here. */
    colors: string[];
    /** The colours made here, listed after the others. */
    custom: string[];
    /** The paper is a dark one. */
    dark: boolean;
    ontoggle: (color: string) => void;
    /** A colour made here is to be written with. */
    onadd: (color: string) => void;
  } = $props();

  let made = $state({ ...left });
  const hex = $derived(lchToHex(made));

  const PARTS = [
    { key: 'l', label: 'L', max: 1, step: 0.01, typed: 0.01 },
    { key: 'c', label: 'C', max: 0.4, step: 0.005, typed: 0.005 },
    { key: 'h', label: 'H', max: 360, step: 1, typed: 1 },
  ] as const;

  /** What is typed is taken when it is a number, kept inside its range. */
  function take(key: keyof Lch, max: number, input: HTMLInputElement) {
    const value = parseFloat(input.value);
    if (Number.isFinite(value)) made[key] = Math.min(max, Math.max(0, value));
    left = { ...made };
  }

  /** Six to a row: 6 × 36 px with 4 px between, 10 px around and a 1 px frame. */
  const WIDTH = 258;
  let height = $state(0);
  const inside = (value: number, size: number, space: number) => Math.max(6, Math.min(value, space - size - 6));
  const nameOf = (value: string) => PALETTE.find((c) => c.value === value)?.name ?? value;
</script>

<div
  class="palette"
  role="group"
  aria-label="色"
  bind:offsetHeight={height}
  style:left="{inside(at.x, WIDTH, paper.width)}px"
  style:top="{inside(at.y - 40, height, paper.height)}px"
>
  <div class="list">
    {#each [...PALETTE.map((c) => c.value), ...custom] as value (value)}
      <button type="button" class="one" aria-label={nameOf(value)} aria-pressed={colors.includes(value)} onclick={() => ontoggle(value)}>
        <span style:background={shown(value, dark)}>
          {#if colors.includes(value)}<Check size={15} strokeWidth={3} />{/if}
        </span>
      </button>
    {/each}
  </div>
  <div class="make">
    {#each PARTS as part (part.key)}
      <span>{part.label}</span>
      <input type="range" aria-label={part.label} min="0" max={part.max} step={part.step} value={made[part.key]} oninput={(e) => take(part.key, part.max, e.currentTarget)} />
      <!-- Taken when the typing is done: taking it at once would rewrite what is being typed -->
      <input type="number" aria-label={part.label} min="0" max={part.max} step={part.typed} value={+made[part.key].toFixed(3)} onchange={(e) => take(part.key, part.max, e.currentTarget)} />
    {/each}
  </div>
  <div class="preview">
    <!-- How the colour comes out on a light and on a dark paper -->
    {#each [paperOf('white'), paperOf('gray')] as ground (ground.id)}
      <span class="sample" style:background={ground.color}><span style:background={shown(hex, ground.dark)}></span></span>
    {/each}
    <button type="button" class="add" onclick={() => onadd(hex)}>追加</button>
  </div>
</div>

<style>
  .palette {
    position: absolute;
    width: 258px;
    box-sizing: border-box;
    max-height: calc(100% - 12px);
    overflow-y: auto;
    padding: 10px;
    border: 1px solid var(--paper-line);
    border-radius: var(--radius-xl);
    background: var(--paper-panel);
    color: var(--paper-text);
    box-shadow: 0 3px 10px rgb(0 0 0 / 0.18);
    touch-action: pan-y;
  }

  .list {
    display: grid;
    grid-template-columns: repeat(6, 36px);
    gap: 4px;
  }

  .one {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-pill);
    background: none;
    color: var(--paper-panel);
  }

  .one span {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: var(--radius-pill);
  }

  .make {
    display: grid;
    grid-template-columns: 14px 1fr 58px;
    align-items: center;
    gap: var(--space-3) var(--space-3);
    margin-top: var(--space-3);
    padding-top: var(--space-3);
    border-top: 1px solid var(--paper-line);
  }

  .make input[type='range'] {
    width: 100%;
    min-width: 0;
    height: 24px;
    margin: 0;
    touch-action: none;
  }

  .make input[type='number'] {
    box-sizing: border-box;
    width: 100%;
    padding: 2px 4px;
    border: 1px solid var(--paper-line);
    border-radius: var(--radius-sm);
    background: none;
    color: inherit;
    font: inherit;
  }

  .preview {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin-top: var(--space-3);
  }

  .sample {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border: 1px solid var(--paper-line);
    border-radius: var(--radius);
  }

  .sample span {
    width: 20px;
    height: 20px;
    border-radius: var(--radius-pill);
  }

  .add {
    margin-left: auto;
    padding: 6px 14px;
    border: 1px solid var(--paper-line);
    border-radius: var(--radius);
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
</style>
