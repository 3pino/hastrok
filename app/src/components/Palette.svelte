<script lang="ts">
  import CirclePlus from '@lucide/svelte/icons/circle-plus';
  import Trash from '@lucide/svelte/icons/trash';
  import { lchOf, lchToHex, shown, type Lch } from '../lib/color';
  import { paperOf } from '../lib/paper';
  import { PALETTE } from '../lib/penMenu';
  import type { Made } from '../lib/penState';

  let {
    at,
    paper,
    colors,
    color,
    kept,
    dark,
    onselect,
    onedit,
    onedited,
    onadd,
    onremove,
  }: {
    /** The middle of the popup the palette was asked for in. */
    at: { x: number; y: number };
    paper: { width: number; height: number };
    /** The colours there are, all of them in the popup. */
    colors: string[];
    /** The colour in use: the one to edit at first. */
    color: string;
    /** The numbers the colours were made with. */
    kept: Made;
    /** The paper is a dark one. */
    dark: boolean;
    /** A colour is to be written with, and is the one being edited. */
    onselect: (index: number) => void;
    /** The colour being edited has changed, and may change again. */
    onedit: (index: number, value: string, made: Lch) => void;
    /** It stays as it is now. */
    onedited: () => void;
    /** One more colour, at the end. */
    onadd: () => void;
    onremove: (index: number) => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let selected = $state(Math.max(0, colors.indexOf(color)));
  /** The one being edited, as the three numbers: kept while it is edited, as `#rrggbb` cannot hold all of them. */
  // svelte-ignore state_referenced_locally
  let made = $state<Lch>(lchOf(colors[selected], kept[colors[selected]]));

  const PARTS = [
    { key: 'l', label: 'L', max: 1, step: 0.01, typed: 0.01, digits: 3 },
    { key: 'c', label: 'C', max: 0.4, step: 0.005, typed: 0.005, digits: 3 },
    { key: 'h', label: 'H', max: 360, step: 1, typed: 1, digits: 0 },
  ] as const;

  /** What is typed is taken when it is a number, kept inside its range. */
  function take(key: keyof Lch, max: number, input: HTMLInputElement) {
    const value = parseFloat(input.value);
    if (!Number.isFinite(value)) return;
    made[key] = Math.min(max, Math.max(0, value));
    onedit(selected, lchToHex(made), { ...made });
  }

  function select(index: number) {
    selected = index;
    made = lchOf(colors[index], kept[colors[index]]);
    onselect(index);
  }

  function add() {
    onadd();
    select(colors.length - 1);
  }

  function remove() {
    onremove(selected);
    select(Math.min(selected, colors.length - 1));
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
    {#each colors as value, index (index)}
      <button type="button" class="one" aria-label={nameOf(value)} aria-pressed={index === selected} onclick={() => select(index)}>
        <span style:background={shown(value, dark)}></span>
      </button>
    {/each}
    <button type="button" class="one more" aria-label="色を追加" onclick={add}>
      <CirclePlus size={28} strokeWidth={1.55} />
    </button>
  </div>
  <div class="make">
    {#each PARTS as part (part.key)}
      <span>{part.label}</span>
      <input type="range" aria-label={part.label} min="0" max={part.max} step={part.step} value={made[part.key]} oninput={(e) => take(part.key, part.max, e.currentTarget)} onchange={onedited} />
      <!-- Taken when the typing is done: taking it at once would rewrite what is being typed -->
      <input
        type="number"
        aria-label={part.label}
        min="0"
        max={part.max}
        step={part.typed}
        value={+made[part.key].toFixed(part.digits)}
        onchange={(e) => {
          take(part.key, part.max, e.currentTarget);
          onedited();
        }}
      />
    {/each}
  </div>
  <div class="preview">
    <!-- How the colour comes out on a light and on a dark paper -->
    {#each [paperOf('white'), paperOf('gray')] as ground (ground.id)}
      <span class="sample" style:background={ground.color}><span style:background={shown(colors[selected] ?? color, ground.dark)}></span></span>
    {/each}
    <button type="button" class="remove" aria-label="色を削除" disabled={colors.length === 1} onclick={remove}>
      <Trash size={20} />
    </button>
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
    position: relative;
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-pill);
    background: none;
    color: var(--paper-text);
    cursor: pointer;
  }

  .one[aria-pressed='true']::after {
    content: '';
    position: absolute;
    inset: 0;
    border: 2px solid var(--paper-mark);
    border-radius: inherit;
  }

  .one span {
    width: 26px;
    height: 26px;
    border-radius: var(--radius-pill);
  }

  .make {
    display: grid;
    grid-template-columns: 14px 1fr 72px;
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
    accent-color: var(--paper-mark);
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

  .remove {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    margin-left: auto;
    padding: 0;
    border: 0;
    border-radius: var(--radius);
    background: none;
    color: inherit;
    cursor: pointer;
  }

  .remove:disabled {
    opacity: 0.3;
    cursor: default;
  }
</style>
