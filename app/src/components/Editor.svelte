<script module lang="ts">
  /** A pen has been used since the app started. Without a touch screen, a button to move the page is needed then. */
  let penUsed = false;
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { updateRestart } from '@3pino/app-kit-web/core/updateRestart';
  import ChevronLeft from '@lucide/svelte/icons/chevron-left';
  import Eraser from '@lucide/svelte/icons/eraser';
  import Minus from '@lucide/svelte/icons/minus';
  import Move from '@lucide/svelte/icons/move';
  import Pen from '@lucide/svelte/icons/pen';
  import Plus from '@lucide/svelte/icons/plus';
  import Redo2 from '@lucide/svelte/icons/redo-2';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import Undo2 from '@lucide/svelte/icons/undo-2';
  import IconButton from '@3pino/ui-kit-web/IconButton.svelte';
  import Palette from './Palette.svelte';
  import PenMenu from './PenMenu.svelte';
  import ReloadButton from './ReloadButton.svelte';
  import ViewMenu from './ViewMenu.svelte';
  import { applyChange, hits, invert, newId, pointCount, removal, type Change, type Placed, type Stroke } from '../lib/model';
  import { encodeChange, fromObjects, round } from '../lib/format';
  import { fit, pinch, toWorld, zoomAt, type Point, type View } from '../lib/view';
  import { clear, contentOf, drawSegments, setView, thumbnail } from '../lib/render';
  import { LinePicture, type Camera } from '../lib/picture';
  import { onColor, shown, type Lch } from '../lib/color';
  import { drawGrid } from '../lib/grid';
  import { loadPaper, paperOf, savePaper, type PaperId } from '../lib/paper';
  import { inSight, pick, rightArm, sameChoice, SIZES, under, type Choice } from '../lib/penMenu';
  import { LATEST, signalled } from '../lib/penSignal';
  import { loadPen, nextColor, savePen } from '../lib/penState';
  import { isAndroid, memos, onMemoEvents, onPenAway, onPenButton, onPenPress, setBars, watch } from '../lib/native';

  let {
    id,
    initial,
    onback,
    onclosed,
    onstay,
  }: {
    id: string;
    initial: Stroke[];
    /** Ask to go back to the list, which ends in `close()`. */
    onback: () => void;
    /** `error` is shown in the list. */
    onclosed: (error: string) => void;
    /** The memo is not left after all. */
    onstay: () => void;
  } = $props();

  const ERASER_RADIUS = 8;
  /** How long the tool taken up is shown, ms. The same in the style. */
  const SHOWN_MS = 600;
  /** How much of the top of the paper the toolbar lies over. */
  const TOOLBAR = 52;
  /** One press of "＋"; "－" goes back by as much. */
  const ZOOM_STEP = 1.25;
  const SAVE_FAILED = '保存できませんでした';

  let tool = $state<'pen' | 'eraser' | 'move'>('pen');
  const kept = loadPen();
  let colors = $state.raw(kept.colors);
  let color = $state(kept.color);
  let width = $state(kept.width);
  let oklch = $state.raw(kept.oklch);
  /** The popup that changes the pen. `from` is where it was asked for: on the paper, or with the button on the screen. */
  type Menu = { from: Point; onPaper: boolean; hovered: Choice | null };
  let menu = $state.raw<Menu | null>(null);
  /** Where the colours are edited: where the popup was. */
  let palette = $state.raw<Point | null>(null);
  /** What changes how the paper is shown, under the zoom in the toolbar. */
  let viewMenu = $state.raw<Point | null>(null);
  const looks = loadPaper();
  let groundId = $state<PaperId>(looks.id);
  let grid = $state(looks.grid);
  /** The paper in use: its colour, and whether lines are turned light on it. */
  const ground = $derived(paperOf(groundId));
  $effect(() => setBars(ground.dark));
  /** The colour in use, as lines come out. */
  const ink = $derived(shown(color, ground.dark));
  /** The zoom, as shown in the toolbar. */
  let percent = $state(100);
  /** The pen or the eraser just taken up on the paper, shown there: a quick tap hardly shows the popup. */
  let taken = $state.raw<{ at: Point; tool: 'pen' | 'eraser'; count: number } | null>(null);
  let takenTimer = 0;
  let paper = $state.raw({ width: 0, height: 0 });
  const arm = $derived(rightArm(colors.length, paper.width));
  /** Where the middle of the popup is shown. */
  const placeOf = (m: Menu) => (m.onPaper ? m.from : inSight(m.from, paper, arm));
  let penSeen = $state(penUsed);
  const needsMove = $derived(navigator.maxTouchPoints === 0 && penSeen);
  let canUndo = $state(false);
  let canRedo = $state(false);
  /** What went wrong, shown in the toolbar: most of it means lines may not be kept. */
  let message = $state('');

  let area: HTMLDivElement;
  let squares: HTMLCanvasElement;
  let base: HTMLCanvasElement;
  let live: HTMLCanvasElement;

  // The lines and the view are not reactive: the canvas is drawn by hand
  // svelte-ignore state_referenced_locally
  let strokes: Stroke[] = initial;
  let past: Change[] = [];
  let future: Change[] = [];
  // svelte-ignore state_referenced_locally
  const picture = new LinePicture(initial);
  picture.setDark(paperOf(looks.id).dark);
  let view: View = { scale: 1, x: 0, y: 0 };
  /** The view is set from the memo once the size of the screen is known. */
  let placed = false;
  let dpr = 1;
  let rect: DOMRect;

  type Drag =
    | { kind: 'draw'; pointer: number; stroke: Stroke; start: number }
    | { kind: 'erase'; pointer: number; removed: Placed[] }
    | { kind: 'pan'; pointer: number; last: Point }
    /** The popup is open and the pen, still down, picks in it. */
    | { kind: 'menu'; pointer: number };
  let drag: Drag | null = null;

  /** A touch of the pen, to take back what it did when its button turns out to have been held. */
  type Touch = {
    downAt: number;
    /** Where it touched and where it is, on the paper. */
    from: Point;
    at: Point;
    view: View;
    /** What it did, once it is up, and what could be redone before that. */
    change?: Change | null;
    future?: Change[];
  };
  /** The touch on the paper now, and the one before it. */
  let contact: Touch | null = null;
  let ended: Touch | null = null;
  const touches = new Map<number, Point>();
  let beforeTouch: View | null = null;
  /** A pen is on the screen or hovering over it; touches are then the hand holding it. */
  let penNear = false;
  /** When the pen last left the screen, on the clock of the events. */
  let penGone = 0;
  /** Where the pen was last seen off the screen. */
  let penAt: Point = { x: 0, y: 0 };

  // ---- drawing ----

  const context = (canvas: HTMLCanvasElement) => canvas.getContext('2d')!;

  const camera = (): Camera => ({ scale: view.scale * dpr, x: Math.round(view.x * dpr), y: Math.round(view.y * dpr) });

  /** What the squares were last drawn for. */
  let squared = '';

  function drawSquares() {
    const key = grid ? `${view.scale},${view.x},${view.y},${dpr},${squares.width},${squares.height},${ground.id}` : '';
    if (key === squared) return;
    squared = key;
    if (grid) drawGrid(context(squares), view, dpr, ground.grid);
    else clear(context(squares));
  }

  /** Show the paper for the view as it is now. */
  function compose() {
    drawSquares();
    picture.compose(context(base), camera());
    percent = Math.round(view.scale * 100);
  }

  let frame = 0;
  let lastTick = 0;
  /** The time of one frame of the display, as the shortest seen, ms. */
  let displayMs = 1000 / 60;
  /** Parts of the picture were drawn in the last frame, so this one's time tells whether that was too much. */
  let worked = false;

  function schedule() {
    if (!frame) frame = requestAnimationFrame(tick);
  }

  function tick(time: number) {
    frame = 0;
    const interval = time - lastTick;
    lastTick = time;
    if (worked) picture.tune(interval, displayMs);
    if (interval > 4) displayMs = Math.min(displayMs, interval);
    // Not while a line is being written: drawing the picture would delay it
    worked = drag?.kind !== 'draw' && picture.work(camera(), base);
    compose();
    if (worked) schedule();
  }

  function resize() {
    rect = area.getBoundingClientRect();
    dpr = window.devicePixelRatio;
    for (const canvas of [squares, base, live]) {
      canvas.width = Math.round(rect.width * dpr);
      canvas.height = Math.round(rect.height * dpr);
    }
    // A canvas of a new size is empty
    squared = '';
    if (!placed && rect.width > 0) {
      view = fit(contentOf(strokes), rect.width, rect.height);
      placed = true;
    }
    paper = { width: rect.width, height: rect.height };
    // Draw at once what fits in a frame, so that a small memo appears whole
    picture.work(camera(), base);
    compose();
    // Draw on the other canvas too: WebKitGTK shows its old picture, stretched, until something is drawn there
    const ctx = context(live);
    clear(ctx);
    if (drag?.kind === 'draw') {
      setView(ctx, view, dpr);
      drawSegments(ctx, drag.stroke, 0, ground.dark);
    }
    schedule();
  }

  // ---- changes, undo and saving ----

  function apply(change: Change) {
    strokes = applyChange(strokes, change);
    const appended = change.remove.length === 0 && change.add.every((p) => p.before === null);
    const changed = [...change.remove, ...change.add].map((p) => p.stroke);
    picture.update(strokes, changed, appended);
    compose();
    schedule();
  }

  function history() {
    canUndo = past.length > 0;
    canRedo = future.length > 0;
  }

  /** A change that may be taken back: it is sent once the signal of the pen's button can no longer come. */
  let held: { change: Change; timer: number } | null = null;

  function release() {
    if (!held) return;
    clearTimeout(held.timer);
    const { change } = held;
    held = null;
    send(change);
  }

  /** A change the user made, already applied: it is saved, not before `until`, and can be undone. */
  function remember(change: Change, until = 0) {
    release();
    past.push(change);
    future = [];
    history();
    const wait = until - performance.now();
    if (wait > 0) held = { change, timer: window.setTimeout(release, wait) };
    else send(change);
  }

  function undo() {
    release();
    const change = past.pop();
    if (!change) return;
    const back = invert(change);
    apply(back);
    future.push(change);
    history();
    send(back);
  }

  function redo() {
    release();
    const change = future.pop();
    if (!change) return;
    apply(change);
    past.push(change);
    history();
    send(change);
  }

  /** Changes the core has not taken yet, oldest first. */
  let unsent: Change[] = [];
  let sending: Promise<void> | null = null;
  /** The memo changed since the picture for the list was made. */
  let stale = false;

  async function sendAll() {
    while (unsent.length > 0) {
      await memos.change(id, encodeChange(unsent[0]));
      unsent.shift();
    }
  }

  /** The core refused a change. */
  let refused = false;

  /** One after another, in the order of the changes. One that fails stays and goes with the next. */
  function pump(): Promise<void> {
    sending ??= sendAll()
      .then(
        () => {
          if (refused && message === SAVE_FAILED) message = '';
          refused = false;
        },
        () => {
          refused = true;
          message = SAVE_FAILED;
        },
      )
      .finally(() => {
        sending = null;
        updateRestart.changed();
      });
    return sending;
  }

  function send(change: Change) {
    stale = true;
    unsent.push(change);
    void pump();
  }

  /** Wait until every change is in the file. Returns where the memo is saved, or `null` when that failed. */
  async function saved(wait: (id: string) => Promise<string>): Promise<string | null> {
    release();
    await pump();
    if (unsent.length > 0) return null;
    try {
      const path = await wait(id);
      // A new memo's folder is made with its file
      if (!watched && !closing) void watchFile();
      return path;
    } catch {
      return null;
    }
  }

  /** Changes to the file by others are shown while the memo is open. */
  let watched = false;
  async function watchFile() {
    watched = await watch(null, id).catch(() => false);
  }

  async function savePicture(path: string) {
    if (!stale || strokes.length === 0) return;
    stale = false;
    await memos.saveThumb(path, thumbnail(strokes)).catch(() => {});
  }

  /** The file was changed by something else: show its lines, with what is not saved yet. */
  function reloaded(objects: unknown[]): boolean {
    let next = fromObjects(objects);
    for (const change of held ? [...unsent, held.change] : unsent) next = applyChange(next, change);
    if (drag?.kind === 'erase') next = applyChange(next, { add: [], remove: drag.removed });
    const known = new Map(strokes.map((s) => [s.id, s]));
    const changed: Stroke[] = [];
    next = next.map((s) => {
      const old = known.get(s.id);
      known.delete(s.id);
      if (old && same(old, s)) {
        // The same line: keep the one whose shape is made already
        old.source = s.source;
        return old;
      }
      changed.push(s);
      if (old) changed.push(old);
      return s;
    });
    changed.push(...known.values());
    if (changed.length === 0) return false;
    strokes = next;
    stale = true;
    picture.update(strokes, changed, false);
    compose();
    schedule();
    return true;
  }

  const UNREADABLE: Record<string, string> = {
    newer: '新しい版の Hastrok が必要です',
    unreadable: 'このメモは読めません',
    missing: 'ファイルがありません',
    folder: '保存先を開けません',
  };

  /** Read the file again, for what was written on another device. */
  async function reload() {
    release();
    await pump();
    try {
      reloaded(await memos.reload(id));
      if (Object.values(UNREADABLE).includes(message)) message = '';
    } catch (e) {
      message = UNREADABLE[String(e)] ?? '読み込めません';
    }
    void watchFile();
  }

  const same = (a: Stroke, b: Stroke) =>
    a.color === b.color &&
    a.width === b.width &&
    a.points.length === b.points.length &&
    a.points.every((v, i) => v === b.points[i]);

  /** Look for changes made elsewhere when the app is back in front. */
  async function check() {
    if (document.visibilityState !== 'visible') return;
    void pump();
    const objects = await memos.check(id).catch(() => null);
    if (objects) reloaded(objects);
  }

  let closing = false;
  /** Save, with the picture for the list, and then leave. */
  export async function close() {
    if (closing) return;
    closing = true;
    const path = await saved(memos.close);
    if (unsent.length > 0) {
      // These are only here, so leaving would lose them. With the others, what was taken is in the journal
      closing = false;
      onstay();
      return;
    }
    if (path) await savePicture(path);
    onclosed(path ? '' : SAVE_FAILED);
  }

  // ---- update ----

  /** For an update: every line is taken, or else the app must not quit. */
  export async function hold() {
    await saved(memos.flush);
    if (unsent.length > 0) throw new Error('lines not saved');
  }

  /** The lines not taken yet, to go with an update. Changes nothing, as the app may be in the background. */
  export function unsaved() {
    const changes = held ? [...unsent, held.change] : unsent;
    return changes.length > 0 ? { id, changes: changes.map(encodeChange) } : null;
  }

  // ---- input ----

  const position = (e: MouseEvent): Point => ({ x: e.clientX - rect.left, y: e.clientY - rect.top });

  function addPoint(stroke: Stroke, e: PointerEvent, start: number) {
    const at = toWorld(view, position(e));
    stroke.points.push(round.position(at.x), round.position(at.y), round.pressure(e.pressure), round.time(e.timeStamp - start));
  }

  /** Remove the lines the eraser touched at any of the points. Returns them. */
  function erase(at: Point[]): Placed[] {
    const radius = ERASER_RADIUS / view.scale;
    const world = at.map((p) => toWorld(view, p));
    const hit = new Set(strokes.filter((s) => world.some((p) => hits(s, p.x, p.y, radius))));
    if (hit.size === 0) return [];
    const removed = removal(strokes, hit);
    apply({ add: [], remove: removed });
    return removed;
  }

  function seePen() {
    penNear = true;
    penUsed = penSeen = true;
  }

  function down(e: PointerEvent) {
    if (closing) return;
    rect = area.getBoundingClientRect();
    const at = position(e);
    const finger = e.pointerType === 'touch';
    if (finger && drag) return;
    if (e.pointerType === 'pen') seePen();
    // While the pen is near, a finger may be of the hand that holds it: alone it changes nothing, two move the page
    const resting = finger && penNear;
    // Never over what is being written
    if (!resting) taken = null;
    if (menu || palette || viewMenu) {
      if (resting) return;
      // A press outside the popup only closes it: it draws nothing
      closeMenus();
      ended = null;
      return;
    }
    if (finger) {
      if (touches.size === 0) beforeTouch = view;
      touches.set(e.pointerId, at);
      area.setPointerCapture(e.pointerId);
      return;
    }
    if (touches.size > 0) {
      // The hand landed before the pen: put the page back
      touches.clear();
      if (beforeTouch) view = beforeTouch;
      compose();
    }
    if (drag) return;
    e.preventDefault();
    area.setPointerCapture(e.pointerId);
    contact = e.pointerType === 'pen' ? { downAt: e.timeStamp, from: at, at, view } : null;
    // The side button of a pen and the right button of a mouse ask for the popup; the other end of a pen erases
    const button = e.button === 2 || (e.pointerType === 'pen' && (e.buttons & 2) !== 0);
    const eraserEnd = e.pointerType === 'pen' && (e.buttons & 32) !== 0;
    if (button) {
      drag = { kind: 'menu', pointer: e.pointerId };
      openMenu(at, true);
    } else if (e.button === 1 || tool === 'move') {
      drag = { kind: 'pan', pointer: e.pointerId, last: at };
    } else if (tool === 'eraser' || eraserEnd) {
      drag = { kind: 'erase', pointer: e.pointerId, removed: erase([at]) };
    } else if (e.button === 0) {
      const stroke: Stroke = { id: newId(), color, width, time: Date.now(), points: [] };
      addPoint(stroke, e, e.timeStamp);
      drag = { kind: 'draw', pointer: e.pointerId, stroke, start: e.timeStamp };
      const ctx = context(live);
      setView(ctx, view, dpr);
      drawSegments(ctx, stroke, 0, ground.dark);
    }
  }

  function move(e: PointerEvent) {
    const touch = touches.get(e.pointerId);
    if (touch) {
      const at = position(e);
      // The latest other one: an earlier one may be the resting hand
      const other = [...touches].filter(([pointer]) => pointer !== e.pointerId).at(-1)?.[1];
      if (other) view = pinch(view, [touch, other], [at, other]);
      else if (!penNear) view = { ...view, x: view.x + at.x - touch.x, y: view.y + at.y - touch.y };
      touches.set(e.pointerId, at);
      schedule();
      return;
    }
    if (!drag || drag.pointer !== e.pointerId) return;
    if (contact) contact.at = position(e);
    if (drag.kind === 'menu') {
      hover(position(e));
      return;
    }
    const coalesced = e.getCoalescedEvents?.() ?? [];
    const events = coalesced.length > 0 ? coalesced : [e];
    if (drag.kind === 'draw') {
      const from = pointCount(drag.stroke);
      for (const each of events) addPoint(drag.stroke, each, drag.start);
      const ctx = context(live);
      setView(ctx, view, dpr);
      drawSegments(ctx, drag.stroke, from, ground.dark);
    } else if (drag.kind === 'erase') {
      drag.removed.push(...erase(events.map(position)));
    } else {
      const at = position(e);
      view = { ...view, x: view.x + at.x - drag.last.x, y: view.y + at.y - drag.last.y };
      drag.last = at;
      schedule();
    }
  }

  /** The pen or the mouse is done: keep what it did. */
  function finish(done: Drag, until = 0): Change | null {
    let change: Change | null = null;
    if (done.kind === 'draw') {
      change = { add: [{ stroke: done.stroke, before: null }], remove: [] };
      apply(change);
      clear(context(live));
    } else if (done.kind === 'erase' && done.removed.length > 0) {
      change = { add: [], remove: done.removed };
    }
    if (change) remember(change, until);
    schedule();
    return change;
  }

  function up(e: PointerEvent) {
    if (touches.delete(e.pointerId)) return;
    if (!drag || drag.pointer !== e.pointerId) return;
    const done = drag;
    drag = null;
    const touched = contact;
    contact = null;
    if (done.kind === 'menu') {
      lift(position(e));
      return;
    }
    // The signal of the pen's button may still come for this touch (Android)
    if (touched) touched.at = position(e);
    ended = touched;
    const redoable = future;
    const change = finish(done, isAndroid && touched ? touched.downAt + LATEST : 0);
    if (ended) Object.assign(ended, { change, future: redoable });
  }

  function cancel(e: PointerEvent) {
    if (touches.delete(e.pointerId)) {
      // Taken away (the system saw a palm): put the page back
      if (beforeTouch) view = beforeTouch;
      compose();
      schedule();
      return;
    }
    if (drag?.pointer !== e.pointerId) return;
    const done = drag;
    drag = null;
    contact = ended = null;
    if (done.kind === 'draw') clear(context(live));
    else if (done.kind === 'menu') closeMenus();
    else finish(done);
  }

  function near(e: PointerEvent) {
    // A movement of the hovering pen may be handed over after the news that it has gone
    if (e.pointerType === 'pen' && e.timeStamp > penGone) {
      seePen();
      penAt = position(e);
    }
  }

  function leave(e: PointerEvent) {
    if (e.pointerType === 'pen' && !drag) penNear = false;
  }

  /** The same, told by Android, whose web view has no event for it. It comes just before each touch as well. */
  function penAway(age: number) {
    if (drag) return;
    penGone = performance.now() - age;
    penNear = false;
  }

  // ---- the popup ----

  function openMenu(from: Point, onPaper: boolean) {
    // A pen on the paper is on the middle until it moves
    menu = { from, onPaper, hovered: onPaper ? { kind: 'tool' } : null };
    palette = viewMenu = null;
    ended = null;
  }

  /** Close the popup, the palette and what the zoom opened. */
  function closeMenus() {
    // A colour may be in the middle of being edited
    if (palette) keep();
    menu = palette = viewMenu = null;
    if (drag?.kind === 'menu') drag = null;
  }

  function hover(at: Point) {
    if (!menu) return;
    const hovered = pick(at.x - menu.from.x, at.y - menu.from.y, arm);
    if (!sameChoice(hovered, menu.hovered)) menu = { ...menu, hovered };
  }

  /** The pen that opened the popup is lifted: what it is on is taken. Nothing there: the popup stays, to be pressed. */
  function lift(at: Point) {
    hover(at);
    if (menu?.hovered) choose(menu.hovered);
  }

  const keep = () => savePen({ colors, color, width, oklch });

  function showTaken(at: Point, taking: 'pen' | 'eraser') {
    clearTimeout(takenTimer);
    taken = { at, tool: taking, count: (taken?.count ?? 0) + 1 };
    takenTimer = window.setTimeout(() => (taken = null), SHOWN_MS);
  }

  function choose(choice: Choice) {
    const asked = menu;
    const at = asked && placeOf(asked);
    closeMenus();
    if (choice.kind === 'palette') {
      palette = at;
      return;
    }
    if (choice.kind === 'tool') {
      const taking = tool === 'eraser' ? 'pen' : 'eraser';
      tool = taking;
      if (asked?.onPaper) showTaken(asked.from, taking);
    } else {
      if (choice.kind === 'size') width = SIZES[choice.index].value;
      else color = colors[choice.index];
      tool = 'pen';
    }
    keep();
  }

  // What the palette does: the colour it is on is the one written with

  function selectColor(index: number) {
    color = colors[index];
    tool = 'pen';
    keep();
  }

  /** Lines already written keep their colour. Saved once it stays as it is. */
  function editColor(index: number, value: string, made: Lch) {
    colors = colors.map((each, i) => (i === index ? value : each));
    oklch = { ...oklch, [value]: made };
    color = value;
    tool = 'pen';
  }

  function addColor() {
    colors = [...colors, nextColor(colors)];
  }

  function removeColor(index: number) {
    if (colors.length > 1) colors = colors.filter((_, i) => i !== index);
  }

  /** The button that shows the pen opens the same popup, to be pressed or slid over. */
  function openFrom(target: EventTarget | null) {
    rect = area.getBoundingClientRect();
    const button = (target as HTMLElement).getBoundingClientRect();
    openMenu({ x: button.x + button.width / 2 - rect.left, y: button.y + button.height / 2 - rect.top }, false);
  }

  // A finger (or the pen, or the mouse) pressed on that button or on the popup may slide over the popup: what it is
  // let go on is taken. Not by the click: none comes after a slide, nor at times with the first tap after one
  /** The pointer pressed on one of the two. */
  let sliding: number | null = null;

  function choiceAt(e: PointerEvent): Choice | null {
    if (!menu) return null;
    rect = area.getBoundingClientRect();
    const at = position(e);
    const middle = placeOf(menu);
    return under(at.x - middle.x, at.y - middle.y, arm);
  }

  function pressMenu(e: PointerEvent) {
    sliding = e.pointerId;
    slideMenu(e);
  }

  function toggleMenu(target: EventTarget | null) {
    if (menu || palette) closeMenus();
    else openFrom(target);
  }

  function pressButton(e: PointerEvent) {
    if (e.button !== 0) return;
    toggleMenu(e.currentTarget);
    sliding = menu ? e.pointerId : null;
  }

  function slideMenu(e: PointerEvent) {
    if (sliding !== e.pointerId || !menu) return;
    const hovered = choiceAt(e);
    if (!sameChoice(hovered, menu.hovered)) menu = { ...menu, hovered };
  }

  function releaseMenu(e: PointerEvent) {
    if (sliding !== e.pointerId) return;
    const chosen = choiceAt(e);
    sliding = null;
    if (chosen) choose(chosen);
  }

  /** Take back what the touch on the paper has done so far, as if it had not touched. */
  function abandon(done: Drag, touched: Touch) {
    if (done.kind === 'draw') clear(context(live));
    else if (done.kind === 'erase' && done.removed.length > 0) apply(invert({ add: [], remove: done.removed }));
    else if (done.kind === 'pan') {
      view = touched.view;
      compose();
      schedule();
    }
  }

  /** The same for a touch that has ended: neither the file nor undo keeps any of it. */
  function retract(done: Touch) {
    if (!done.change) {
      view = done.view;
      compose();
      schedule();
      return;
    }
    const index = past.lastIndexOf(done.change);
    if (index < 0) return;
    past.splice(index, 1);
    // With a later change there is nothing to redo, as that change dropped it
    if (index === past.length) future = done.future ?? [];
    history();
    const back = invert(done.change);
    apply(back);
    if (held?.change === done.change) {
      clearTimeout(held.timer);
      held = null;
    } else send(back);
  }

  /** The pen's button was held as it touched (Android): what that touch did is taken back, and the popup shown. */
  function penButton(age: number) {
    const touching = drag && drag.kind !== 'menu' ? contact : null;
    const before = ended;
    const which = signalled(performance.now() - age, touching, before);
    // For the diagnostic log: whether the signal arrived, and which touch it was taken to be about
    console.info(`[pen] button signal, ${Math.round(age)} ms old: ${which ?? 'no touch'}`);
    if (which === 'now') {
      const pointer = drag!.pointer;
      abandon(drag!, touching!);
      drag = { kind: 'menu', pointer };
      openMenu(touching!.from, true);
      // The pen may have moved on already: then that is picked
      hover(touching!.at);
    } else if (which === 'ended') {
      retract(before!);
      ended = null;
      // The pen is up already: the same as lifting it now. Not over a line that is being written by now
      if (!drag) {
        openMenu(before!.from, true);
        lift(before!.at);
      }
    }
  }

  /** The pen's button was pressed without a touch (Android): each press changes the pen and the eraser places. */
  function penPressed(presses: number) {
    console.info(`[pen] button pressed: ${presses}`);
    // Never over what is being written
    if (drag || closing) return;
    closeMenus();
    if (presses % 2) tool = tool === 'eraser' ? 'pen' : 'eraser';
    // Shown where the pen is, while it is near. The round button shows it in any case
    if (penNear && tool !== 'move') showTaken(penAt, tool);
  }

  // ---- how the paper is shown ----

  /** Change the view, except while the pen is on the paper: what it does there goes by the view. */
  function look(next: View) {
    if (drag) return;
    view = next;
    schedule();
  }

  const zoomBy = (factor: number) => look(zoomAt(view, { x: rect.width / 2, y: rect.height / 2 }, factor));
  const fitAll = () => look(fit(contentOf(strokes), rect.width, rect.height, TOOLBAR));

  function toggleGrid() {
    grid = !grid;
    savePaper({ id: groundId, grid });
    schedule();
  }

  function changeGround(id: PaperId) {
    groundId = id;
    savePaper({ id, grid });
    picture.setDark(ground.dark);
    // Draw at once what fits in a frame, so that a small memo does not blink
    picture.work(camera(), base);
    compose();
    schedule();
  }

  function toggleViewMenu(e: MouseEvent) {
    if (viewMenu) {
      closeMenus();
      return;
    }
    closeMenus();
    rect = area.getBoundingClientRect();
    const button = (e.currentTarget as HTMLElement).getBoundingClientRect();
    viewMenu = { x: button.x + button.width / 2 - rect.left, y: TOOLBAR };
  }

  let beforeMove: 'pen' | 'eraser' = 'pen';

  function toggleMove() {
    closeMenus();
    if (tool === 'move') tool = beforeMove;
    else {
      beforeMove = tool;
      tool = 'move';
    }
  }

  function leaveMemo() {
    closeMenus();
    onback();
  }

  /** How often back can be used here. */
  export const depth = () => (menu || palette || viewMenu ? 1 : 0);
  export const back = () => closeMenus();

  function wheel(e: WheelEvent) {
    e.preventDefault();
    if (e.ctrlKey) view = zoomAt(view, position(e), Math.exp(-e.deltaY * 0.002));
    else if (e.shiftKey) view = { ...view, x: view.x - e.deltaY };
    else view = { ...view, x: view.x - e.deltaX, y: view.y - e.deltaY };
    schedule();
  }

  function keys(e: KeyboardEvent) {
    if (e.key === 'Escape') closeMenus();
    // In a box for a number, undo is that of its text
    if (!e.ctrlKey || drag || e.target instanceof HTMLInputElement) return;
    if (e.key === 'z' && !e.shiftKey) undo();
    else if (e.key === 'y' || (e.key === 'Z' && e.shiftKey)) redo();
    else return;
    e.preventDefault();
  }

  onMount(() => {
    // Fires once right away, which sizes the canvases and draws the memo
    const observer = new ResizeObserver(resize);
    observer.observe(area);
    rect = area.getBoundingClientRect();
    area.addEventListener('wheel', wheel, { passive: false });
    const visibility = () => {
      if (document.visibilityState === 'visible') void check();
      else {
        closeMenus();
        // The app may be closed from here without coming back to the memo
        void saved(memos.flush).then((path) => (path ? savePicture(path) : undefined));
      }
    };
    const focus = () => void check();
    const offButton = onPenButton(penButton);
    const offAway = onPenAway(penAway);
    const offPress = onPenPress(penPressed);
    void watchFile();
    document.addEventListener('visibilitychange', visibility);
    window.addEventListener('focus', focus);
    // Something else came in front: the popup closes, changing nothing
    window.addEventListener('blur', closeMenus);
    const unlisten = onMemoEvents({
      reloaded: (memo, objects) => memo === id && reloaded(objects),
      moved: (memo) => {
        if (memo !== id) return;
        message = '元のメモを読めないため、別のメモに保存しました';
        void watchFile();
      },
      failed: (memo) => memo === id && (message = SAVE_FAILED),
      saved: (memo) => memo === id && message === SAVE_FAILED && (message = ''),
    });
    return () => {
      release();
      setBars(null);
      clearTimeout(takenTimer);
      offButton();
      offAway();
      offPress();
      cancelAnimationFrame(frame);
      observer.disconnect();
      area.removeEventListener('wheel', wheel);
      document.removeEventListener('visibilitychange', visibility);
      window.removeEventListener('focus', focus);
      window.removeEventListener('blur', closeMenus);
      void unlisten.then((off) => off());
    };
  });
</script>

<svelte:window onkeydown={keys} />

<div class="screen writing" data-paper={ground.id} style:--paper={ground.color}>
  <div
    class="sheet"
    onpointermove={(e) => {
      near(e);
      slideMenu(e);
    }}
    onpointerup={releaseMenu}
    onpointercancel={() => (sliding = null)}
    onpointerleave={leave}
    oncontextmenu={(e) => e.preventDefault()}
    role="presentation"
  >
    <div
      class="paper"
      bind:this={area}
      onpointerdown={down}
      onpointermove={move}
      onpointerup={up}
      onpointercancel={cancel}
      role="application"
      aria-label="手書き"
    >
      <canvas bind:this={squares}></canvas>
      <canvas bind:this={base}></canvas>
      <canvas bind:this={live}></canvas>
    </div>
    <div class="bar">
      <IconButton label="一覧" icon={ChevronLeft} iconSize={20} onclick={leaveMemo} />
      <ReloadButton
        onreload={() => {
          closeMenus();
          return reload();
        }}
      />
      <div class="fill">
        {#if message}
          <div class="failure" role="alert"><TriangleAlert size={14} />{message}</div>
        {/if}
      </div>
      {#if needsMove || tool === 'move'}
        <IconButton label="移動" icon={Move} iconSize={20} active={tool === 'move'} aria-pressed={tool === 'move'} onclick={toggleMove} />
      {/if}
      <div class="zoom">
        <IconButton label="縮小" icon={Minus} iconSize={20} onclick={() => { closeMenus(); zoomBy(1 / ZOOM_STEP); }} />
        <button type="button" class="percent" aria-label="表示" aria-expanded={viewMenu !== null} onclick={toggleViewMenu}>{percent}%</button>
        <IconButton label="拡大" icon={Plus} iconSize={20} onclick={() => { closeMenus(); zoomBy(ZOOM_STEP); }} />
      </div>
      <IconButton label="元に戻す" icon={Undo2} iconSize={20}
        disabled={!canUndo}
        onclick={() => {
          closeMenus();
          undo();
        }}
      />
      <IconButton label="やり直す" icon={Redo2} iconSize={20}
        disabled={!canRedo}
        onclick={() => {
          closeMenus();
          redo();
        }}
      />
      <IconButton label={tool === 'eraser' ? '消しゴム' : 'ペン'} class="now" onpointerdown={pressButton} ontouchend={(e: TouchEvent) => e.preventDefault()} onclick={(e: MouseEvent) => e.detail === 0 && toggleMenu(e.currentTarget)}> <!-- check-typos:ignore (the eraser) -->
        {#if tool === 'eraser'}
          <Eraser size={20} />
        {:else}
          <span class="ink" style:width="{(SIZES.find((s) => s.value === width)?.dot ?? SIZES[1].dot) * 2}px" style:background={shown(color, ground.dark)}></span>
        {/if}
      </IconButton>
    </div>
    {#if menu}
      <PenMenu
        at={placeOf(menu)}
        {arm}
        {colors}
        {color}
        {width}
        erasing={tool === 'eraser'}
        dark={ground.dark}
        hovered={menu.hovered}
        onpick={choose}
        onpress={pressMenu}
      />
    {/if}
    {#if palette}
      <Palette
        at={palette}
        {paper}
        {colors}
        {color}
        dark={ground.dark}
        onselect={selectColor}
        kept={oklch}
        onedit={editColor}
        onedited={keep}
        onadd={addColor}
        onremove={removeColor}
      />
    {/if}
    {#if viewMenu}
      <ViewMenu
        at={viewMenu}
        {paper}
        ground={groundId}
        {grid}
        onreset={() => zoomBy(1 / view.scale)}
        onfit={fitAll}
        ongrid={toggleGrid}
        onground={changeGround}
      />
    {/if}
    {#if taken}
      {#key taken.count}
        <div class="taken" style:left="{taken.at.x}px" style:top="{taken.at.y}px" style:background={ink} style:color={onColor(ink)} role="status" aria-label={taken.tool === 'eraser' ? '消しゴム' : 'ペン'}> <!-- check-typos:ignore (the eraser) -->
          {#if taken.tool === 'eraser'}<Eraser size={28} />{:else}<Pen size={28} />{/if}
        </div>
      {/key}
    {/if}
  </div>
</div>

<style>
  /* The space around the system's bars is paper too */
  .writing {
    background: var(--paper);
  }

  /* The paper with the buttons and the popup on it */
  .sheet {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
    touch-action: none;
  }

  .paper {
    position: absolute;
    inset: 0;
    background: var(--paper);
    cursor: crosshair;
  }

  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }

  /* On the paper, whatever the theme: in the paper's colours */
  .bar {
    position: absolute;
    top: var(--space-3);
    left: var(--space-3);
    right: var(--space-3);
    display: flex;
    align-items: center;
    gap: 2px;
    pointer-events: none;
  }

  .bar :global(.icon-btn) {
    width: 40px;
    height: 40px;
    border-radius: var(--radius);
    color: var(--paper-text);
    pointer-events: auto;
  }

  .bar :global(.icon-btn:disabled) {
    opacity: 0.3;
  }

  @media (hover: hover) {
    .bar :global(.icon-btn:hover:not(:disabled)) {
      color: var(--paper-text);
      background: var(--paper-hover);
    }
  }

  .bar :global(.icon-btn.active) {
    color: var(--paper-mark);
    background: var(--paper-hover);
  }

  .bar :global(.icon-btn.now) {
    border: 1px solid var(--paper-line);
    border-radius: var(--radius-pill);
    background: var(--paper);
  }

  .ink {
    display: block;
    aspect-ratio: 1;
    border-radius: var(--radius-pill);
  }

  .zoom {
    display: flex;
    align-items: center;
    margin-right: var(--space-2);
  }

  .zoom :global(.icon-btn) {
    width: 34px;
  }

  .percent {
    width: 52px;
    height: 40px;
    padding: 0;
    border: 0;
    border-radius: var(--radius);
    background: none;
    color: var(--paper-text);
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    cursor: pointer;
    pointer-events: auto;
  }

  @media (hover: hover) {
    .percent:hover {
      background: var(--paper-hover);
    }
  }

  /* A narrow window keeps the number; two fingers or Ctrl and the wheel zoom */
  @media (max-width: 420px) {
    .zoom :global(.icon-btn) {
      display: none;
    }
  }

  /* Where the pen touched, for a moment */
  .taken {
    position: absolute;
    display: grid;
    place-items: center;
    width: 56px;
    height: 56px;
    margin: -28px 0 0 -28px;
    border-radius: var(--radius-pill);
    box-shadow: 0 0 0 1px var(--paper-line);
    pointer-events: none;
    animation: taken 0.6s forwards;
  }

  @keyframes taken {
    70% {
      opacity: 1;
    }

    to {
      opacity: 0;
    }
  }

  .fill {
    display: flex;
    flex: 1;
    justify-content: center;
    min-width: 0;
  }

  .failure {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-4);
    border-radius: var(--radius);
    background: color-mix(in srgb, #d93025 14%, var(--paper));
    color: var(--paper-danger);
    font-weight: 600;
  }
</style>
