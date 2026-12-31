/**
 * Drag and drop of the list's cards, with pointer events (the HTML drag and drop does not work on Linux). A mouse
 * drags as soon as it moves. A finger or a pen drags after a long press, so that they still scroll the list.
 * The card that follows the pointer is drawn by `drag/dragAnim.ts`.
 */
import { vibrate } from '@3pino/ui-kit-web/haptics';
import { LONG_PRESS_MS } from '@3pino/ui-kit-web/sortable';
import { DragAnimator, measureElementDragMetrics } from './drag/dragAnim';

export type DragItem = { path: string; name: string; folder: boolean; locked: boolean };

/** Where an item can be let go: an element to show it at, and the folder it goes into. */
export type DropTarget = { el: HTMLElement; folder: string };

export type CardDragOptions = {
  /** The item on the card at `pressed`, or `null` where a press is not the start of a drag. */
  item(pressed: Element): { item: DragItem; card: HTMLElement } | null;
  /** Where `item` goes when let go at the point, or `null`. */
  target(x: number, y: number, item: DragItem): DropTarget | null;
  /** Places to mark while something is held, besides the one under the pointer. */
  places(): HTMLElement[];
  /** An item that cannot be moved was dragged. */
  refused(item: DragItem): void;
  /** Moves the item. False when that failed. */
  drop(item: DragItem, folder: string): Promise<boolean>;
  /** What scrolls the list. */
  scroller(): HTMLElement | null;
};

/** How far a mouse moves before it drags, and how far a finger or a pen may move while it is held, px. */
const MOUSE_SLOP = 5;
const HOLD_SLOP = 8;
/** The list scrolls while an item is held this close to its top or bottom, by this much each step, px. */
const EDGE = 48;
const STEP = 12;

type Press = {
  pointer: number;
  type: string;
  x: number;
  y: number;
  item: DragItem;
  card: HTMLElement;
  timer?: ReturnType<typeof setTimeout>;
};

type Drag = {
  pointer: number;
  x: number;
  y: number;
  item: DragItem;
  target: DropTarget | null;
  places: HTMLElement[];
  scroll: ReturnType<typeof setInterval>;
};

const escaped = (text: string) =>
  text.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]!);

/** An attachment for the element that holds the cards. */
export const cardDrag = (options: CardDragOptions) => (node: HTMLElement) => attach(node, options);

function attach(node: HTMLElement, options: CardDragOptions): () => void {
  const animator = new DragAnimator();
  let press: Press | null = null;
  let drag: Drag | null = null;
  /** The click that ends a drag, or a hold that was refused, is not a tap. */
  let eatClick = false;

  function endPress() {
    clearTimeout(press?.timer);
    press = null;
  }

  function begin(x: number, y: number) {
    if (!press) return;
    const { pointer, type, item, card } = press;
    endPress();
    eatClick = true;
    if (item.locked) {
      options.refused(item);
      return;
    }
    try {
      node.setPointerCapture(pointer);
    } catch {
      // The pointer is gone already
      return;
    }
    const name = card.querySelector('.name');
    const mark = card.querySelector('.picture img, .picture svg');
    if (type !== 'mouse') vibrate(15);
    animator.grab({
      x,
      y,
      mode: type === 'mouse' ? 'mouse' : 'touch',
      sources: [card],
      iconHtml: mark?.outerHTML ?? '',
      labelHtml: escaped(item.name),
      many: false,
      metrics: measureElementDragMetrics(name, null),
    });
    const places = options.places();
    for (const el of places) el.classList.add('drop-possible');
    drag = { pointer, x, y, item, target: null, places, scroll: setInterval(scroll, 30) };
    follow(x, y);
  }

  function aim(target: DropTarget | null) {
    if (!drag) return;
    if (drag.target?.el !== target?.el) {
      drag.target?.el.classList.remove('drop-target');
      target?.el.classList.add('drop-target');
    }
    drag.target = target;
  }

  function follow(x: number, y: number) {
    if (!drag) return;
    drag.x = x;
    drag.y = y;
    animator.move(x, y);
    aim(options.target(x, y, drag.item));
  }

  function scroll() {
    const scroller = options.scroller();
    if (!drag || !scroller) return;
    const rect = scroller.getBoundingClientRect();
    if (drag.y < rect.top || drag.y > rect.bottom) return;
    const by = drag.y < rect.top + EDGE ? -STEP : drag.y > rect.bottom - EDGE ? STEP : 0;
    if (!by) return;
    scroller.scrollTop += by;
    aim(options.target(drag.x, drag.y, drag.item));
  }

  /** Let go: move the item when `drop` and it is over a target. */
  async function finish(drop: boolean) {
    if (!drag) return;
    const { item, target, places, x, y } = drag;
    clearInterval(drag.scroll);
    target?.el.classList.remove('drop-target');
    for (const el of places) el.classList.remove('drop-possible');
    drag = null;
    const moved = drop && target ? await options.drop(item, target.folder) : false;
    // A new drag may have begun meanwhile; it has taken the animator over
    if (drag) return;
    if (moved && target) await animator.dropInto(target.el, { x, y });
    else await animator.dropBack({ x, y });
  }

  function down(e: PointerEvent) {
    eatClick = false;
    // A second finger is a different gesture
    if (!e.isPrimary) return endPress();
    if (press || drag || (e.pointerType === 'mouse' && e.button !== 0)) return;
    const found = options.item(e.target as Element);
    if (!found) return;
    press = { pointer: e.pointerId, type: e.pointerType, x: e.clientX, y: e.clientY, ...found };
    if (e.pointerType !== 'mouse') press.timer = setTimeout(() => press && begin(press.x, press.y), LONG_PRESS_MS);
  }

  function move(e: PointerEvent) {
    if (drag?.pointer === e.pointerId) return follow(e.clientX, e.clientY);
    if (press?.pointer !== e.pointerId) return;
    // The button came up outside the list
    if (press.type === 'mouse' && !(e.buttons & 1)) return endPress();
    const moved = Math.hypot(e.clientX - press.x, e.clientY - press.y);
    if (press.type === 'mouse') {
      if (moved > MOUSE_SLOP) begin(e.clientX, e.clientY);
    } else if (moved > HOLD_SLOP) {
      // Scrolling, or a line drawn across the card
      endPress();
    }
  }

  function up(e: PointerEvent) {
    if (press?.pointer === e.pointerId) endPress();
    if (drag?.pointer !== e.pointerId) return;
    drag.x = e.clientX;
    drag.y = e.clientY;
    aim(options.target(e.clientX, e.clientY, drag.item));
    void finish(true);
  }

  function cancel(e: PointerEvent) {
    if (press?.pointer === e.pointerId) endPress();
    if (drag?.pointer === e.pointerId) void finish(false);
  }

  /** Scrolling is stopped once an item is held. */
  function touchmove(e: TouchEvent) {
    if (drag && e.cancelable) e.preventDefault();
  }

  function click(e: MouseEvent) {
    if (!eatClick) return;
    eatClick = false;
    e.preventDefault();
    e.stopPropagation();
  }

  function key(e: KeyboardEvent) {
    if (e.key !== 'Escape' || !drag) return;
    e.preventDefault();
    void finish(false);
  }

  const blur = () => {
    endPress();
    void finish(false);
  };
  // The menu of a long press, and the browser's own drag of a picture
  const none = (e: Event) => e.preventDefault();

  node.addEventListener('pointerdown', down);
  node.addEventListener('pointermove', move);
  node.addEventListener('pointerup', up);
  node.addEventListener('pointercancel', cancel);
  node.addEventListener('touchmove', touchmove, { passive: false });
  node.addEventListener('click', click, true);
  node.addEventListener('contextmenu', none);
  node.addEventListener('dragstart', none);
  window.addEventListener('keydown', key);
  window.addEventListener('blur', blur);

  return () => {
    blur();
    animator.destroy();
    node.removeEventListener('pointerdown', down);
    node.removeEventListener('pointermove', move);
    node.removeEventListener('pointerup', up);
    node.removeEventListener('pointercancel', cancel);
    node.removeEventListener('touchmove', touchmove);
    node.removeEventListener('click', click, true);
    node.removeEventListener('contextmenu', none);
    node.removeEventListener('dragstart', none);
    window.removeEventListener('keydown', key);
    window.removeEventListener('blur', blur);
  };
}
