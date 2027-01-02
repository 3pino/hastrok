<script lang="ts">
  import type { TextBox } from '../lib/model';
  import { FONT, LINE_HEIGHT } from '../lib/text';
  import type { View } from '../lib/view';

  // The box being written, laid over the paper. Handled by hand, as the paper is: it has to be in place and focused
  // within the touch that opens it, or the on-screen keyboard does not come up
  let {
    oninput,
    onpress,
  }: {
    /** `composing` while the input method has not settled the last letters. */
    oninput: (text: string, composing: boolean) => void;
    onpress: (e: PointerEvent) => void;
  } = $props();

  let field: HTMLTextAreaElement;
  let frame: HTMLDivElement;

  export function show(text: string): void {
    field.hidden = false;
    field.value = text;
  }

  /** Change what an open box holds, leaving the focus as it is. */
  export function fill(text: string): void {
    field.value = text;
  }

  export function hide(): void {
    field.blur();
    field.hidden = true;
  }

  /** The dashed line around the place being written, CSS px on the paper. */
  export function around(area: { left: number; top: number; width: number; height: number } | null): void {
    frame.hidden = area === null;
    if (!area) return;
    Object.assign(frame.style, {
      left: `${area.left}px`,
      top: `${area.top}px`,
      width: `${area.width}px`,
      height: `${area.height}px`,
    });
  }

  export const value = () => field.value;
  /** The bottom of the box, CSS px in the window. */
  export const bottom = () => field.getBoundingClientRect().bottom;

  export function place(item: TextBox, view: View, color: string, hint: string): void {
    field.placeholder = hint;
    // Sized as at 100 % and scaled, so that the lines break at every zoom where they break in the picture
    Object.assign(field.style, {
      left: `${item.x * view.scale + view.x}px`,
      top: `${item.y * view.scale + view.y}px`,
      width: `${item.width}px`,
      fontSize: `${item.size}px`,
      transform: `scale(${view.scale})`,
      color,
      caretColor: color,
      height: '0',
    });
    field.style.height = `${Math.max(field.scrollHeight, item.size * LINE_HEIGHT)}px`;
  }

  /** Focus for typing; `soft` brings up the on-screen keyboard, which a focused field only does when focused anew. */
  export function focus(soft: boolean): void {
    field.blur();
    field.inputMode = soft ? 'text' : 'none';
    // Taps in the field then place the caret
    field.classList.toggle('soft', soft);
    field.focus({ preventScroll: true });
    field.setSelectionRange(field.value.length, field.value.length);
  }
</script>

<div bind:this={frame} class="frame" hidden></div>
<textarea
  bind:this={field}
  hidden
  rows="1"
  spellcheck="false"
  aria-label="文字"
  style:font-family={FONT}
  style:line-height={LINE_HEIGHT}
  oninput={(e) => oninput(field.value, e instanceof InputEvent && e.isComposing)}
  oncompositionend={() => oninput(field.value, false)}
  onpointerdown={onpress}
></textarea>

<style>
  .frame {
    position: absolute;
    box-sizing: border-box;
    border: 1px dashed var(--paper-mark);
    pointer-events: none;
  }

  textarea {
    position: absolute;
    box-sizing: content-box;
    min-height: 0;
    margin: 0;
    padding: 0;
    border: 0;
    border-radius: 0;
    outline: 0;
    background: transparent;
    box-shadow: none;
    letter-spacing: normal;
    white-space: pre-wrap;
    overflow-wrap: break-word;
    overflow: hidden;
    resize: none;
    touch-action: none;
    transform-origin: 0 0;
    pointer-events: none;
  }

  textarea:global(.soft) {
    pointer-events: auto;
  }

  textarea::placeholder {
    color: var(--paper-text);
    opacity: 0.5;
  }

  .frame[hidden],
  textarea[hidden] {
    display: none;
  }
</style>
