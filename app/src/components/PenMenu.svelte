<script lang="ts">
  import Eraser from '@lucide/svelte/icons/eraser';
  import PaletteIcon from '@lucide/svelte/icons/palette';
  import Pen from '@lucide/svelte/icons/pen';
  import { onColor, shown } from '../lib/color';
  import { armPlace, outline, PALETTE, sameChoice, SIZES, STEP, type Arm, type Choice } from '../lib/penMenu';
  import { FONT, FONT_SIZES } from '../lib/text';

  let {
    at,
    arm,
    colors,
    color,
    width,
    fontSize,
    mode,
    dark,
    hovered,
    onpick,
    onpress,
  }: {
    /** The middle of the popup, on the paper. */
    at: { x: number; y: number };
    arm: Arm;
    colors: string[];
    color: string;
    width: number;
    fontSize: number;
    /** What is done on the paper now: the sizes are of letters in `text`. */
    mode: 'pen' | 'eraser' | 'text';
    dark: boolean;
    hovered: Choice | null;
    /** Only for the keyboard: a pointer goes through `onpress`. */
    onpick: (choice: Choice) => void;
    onpress: (e: PointerEvent) => void;
  } = $props();

  const ink = $derived(shown(color, dark));

  const nameOf = (value: string) => PALETTE.find((c) => c.value === value)?.name ?? value;
  /** The palette comes after the colours. */
  const palette = $derived(armPlace(arm.items - 1, arm));
</script>

{#snippet item(choice: Choice, x: number, y: number, label: string, current: boolean)}
  <button
    type="button"
    class={['item', { tool: choice.kind === 'tool', hovered: sameChoice(hovered, choice), current }]}
    style:left="{x}px"
    style:top="{y}px"
    aria-label={label}
    aria-pressed={choice.kind === 'size' || choice.kind === 'color' ? current : undefined}
    style:background={choice.kind === 'tool' ? ink : null}
    style:color={choice.kind === 'tool' ? onColor(ink) : null}
    onclick={(e) => e.detail === 0 && onpick(choice)}
  >
    {#if choice.kind === 'size' && mode === 'text'}
      <!-- Smaller than the letters they stand for, which would not fit -->
      <span class="letter" style:font-family={FONT} style:font-size="{[13, 18, 25][choice.index]}px" style:color={ink}>あ</span>
    {:else if choice.kind === 'size'}
      <span class="dot" style:width="{SIZES[choice.index].dot * 2}px" style:background={ink}></span>
    {:else if choice.kind === 'color'}
      <span class="dot" style:width="24px" style:background={shown(colors[choice.index], dark)}></span>
    {:else if choice.kind === 'palette'}
      <PaletteIcon size={28} strokeWidth={1.6} />
    {:else if mode === 'pen'}
      <Eraser size={24} />
    {:else}
      <Pen size={24} />
    {/if}
  </button>
{/snippet}

<!-- No click after a touch: by then the popup may be gone, and the click would go to what is under it. Listened on
     the node itself, as a delegated handler does not see the event once the node is out of the page -->
<div
  class="pen-menu"
  role="group"
  aria-label="ペン"
  style:left="{at.x}px"
  style:top="{at.y}px"
  onpointerdown={onpress}
  {@attach (node) => node.addEventListener('touchend', (e) => e.preventDefault())}
>
  <svg width="1" height="1" aria-hidden="true"><path d={outline(arm)} /></svg>
  {#each SIZES as size, index (size.value)}
    {#if mode === 'text'}
      {@render item({ kind: 'size', index }, 0, -(index + 1) * STEP, FONT_SIZES[index].name, fontSize === FONT_SIZES[index].value)}
    {:else}
      {@render item({ kind: 'size', index }, 0, -(index + 1) * STEP, size.name, mode === 'pen' && width === size.value)}
    {/if}
  {/each}
  {#each colors as value, index (index)}
    {const place = $derived(armPlace(index, arm))}
    {@render item({ kind: 'color', index }, place.x, place.y, nameOf(value), mode !== 'eraser' && color === value)}
  {/each}
  {@render item({ kind: 'palette' }, palette.x, palette.y, '色を編集', false)}
  {@render item({ kind: 'tool' }, 0, 0, mode === 'pen' ? '消しゴム' : 'ペン', false)} <!-- check-typos:ignore (the eraser) -->
</div>

<style>
  .pen-menu {
    position: absolute;
    width: 0;
    height: 0;
  }

  svg {
    position: absolute;
    left: 0;
    top: 0;
    overflow: visible;
  }

  path {
    fill: var(--paper-panel);
    stroke: var(--paper-line);
    stroke-width: 1;
    filter: drop-shadow(0 3px 10px rgb(0 0 0 / 0.18));
  }

  .item {
    position: absolute;
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    margin: -22px 0 0 -22px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-pill);
    background: none;
    color: var(--paper-text);
    isolation: isolate;
  }

  .item.hovered::before {
    content: '';
    position: absolute;
    inset: 2px;
    z-index: -1;
    border-radius: inherit;
    background: var(--paper-hover);
  }

  .item.current::after {
    content: '';
    position: absolute;
    inset: 2.5px;
    border: 2px solid var(--paper-mark);
    border-radius: inherit;
  }

  .dot {
    display: block;
    aspect-ratio: 1;
    border-radius: var(--radius-pill);
  }

  /* Filled with the colour in use, which may be the paper's own */
  .item.tool {
    width: 40px;
    height: 40px;
    margin: -20px 0 0 -20px;
    box-shadow: 0 0 0 1px var(--paper-line);
  }

  .item.tool.hovered {
    outline: 2px solid var(--paper-mark);
    outline-offset: 3px;
  }

  .item.tool.hovered::before {
    content: none;
  }
</style>
