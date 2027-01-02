<script module lang="ts">
  /** With a pen and no touch screen, moving the page takes a button. */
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
  import TypeIcon from '@lucide/svelte/icons/type';
  import Undo2 from '@lucide/svelte/icons/undo-2';
  import IconButton from '@3pino/ui-kit-web/IconButton.svelte';
  import Palette from './Palette.svelte';
  import PenMenu from './PenMenu.svelte';
  import ReloadButton from './ReloadButton.svelte';
  import TextField from './TextField.svelte';
  import ViewMenu from './ViewMenu.svelte';
  import {
    applyChange,
    bounds,
    hits,
    invert,
    isText,
    newId,
    pointCount,
    removal,
    STRIDE,
    union,
    type Box,
    type Change,
    type Item,
    type Placed,
    type Stroke,
    type TextBox,
  } from '../lib/model';
  import { encodeChange, fromObjects, round } from '../lib/format';
  import { fit, pinch, toWorld, zoomAt, type Point, type View } from '../lib/view';
  import { clear, contentOf, drawSegments, drawText, setView, thumbnail } from '../lib/render';
  import { FONT_SIZES, LINE_HEIGHT, textBounds } from '../lib/text';
  import { LinePicture, type Camera } from '../lib/picture';
  import { onColor, shown, type Lch } from '../lib/color';
  import { drawGrid } from '../lib/grid';
  import { inkOf, joined, splitLines, textOf, type Line } from '../lib/ink';
  import { loadPaper, paperOf, savePaper, type PaperId } from '../lib/paper';
  import { inSight, pick, rightArm, sameChoice, SIZES, under, type Choice } from '../lib/penMenu';
  import { LATEST, signalled } from '../lib/penSignal';
  import { loadPen, nextColor, savePen } from '../lib/penState';
  import { isAndroid, memos, onKeyboard, onMemoEvents, onPenAway, onPenButton, onPenPress, recognizer, setBars, watch } from '../lib/native';

  let {
    id,
    initial,
    onback,
    onclosed,
    onstay,
  }: {
    id: string;
    initial: Item[];
    /** The parent is to call `close()` then. */
    onback: () => void;
    /** `error` is '' when the file is written, else what to tell the user. */
    onclosed: (error: string) => void;
    onstay: () => void;
  } = $props();

  const ERASER_RADIUS = 8;
  /** The same as the animation in the style. */
  const SHOWN_MS = 600;
  /** px; the toolbar lies over the top of the paper. */
  const TOOLBAR = 52;
  const ZOOM_STEP = 1.25;
  const SAVE_FAILED = '保存できませんでした';
  const READ_FAILED = '文字にできませんでした';
  const DOWNLOAD_FAILED = 'ダウンロードできませんでした。接続を確認してください';
  /** CSS px between what is being written and the frame around it. */
  const AROUND = 8;
  /** CSS px; the least height of an open box, which is room to write in. */
  const BOX_HEIGHT = 120;
  /** px a finger may move and still have tapped; the pen is steadier. */
  const FINGER_TAP = 8;
  const PEN_TAP = 4;

  type Tool = 'pen' | 'eraser' | 'move' | 'text';
  let tool = $state<Tool>('pen');
  const kept = loadPen();
  let colors = $state.raw(kept.colors);
  let color = $state(kept.color);
  let width = $state(kept.width);
  let fontSize = $state(kept.fontSize);
  let oklch = $state.raw(kept.oklch);
  type Menu = { from: Point; onPaper: boolean; hovered: Choice | null };
  let menu = $state.raw<Menu | null>(null);
  let palette = $state.raw<Point | null>(null);
  let viewMenu = $state.raw<Point | null>(null);
  const looks = loadPaper();
  let groundId = $state<PaperId>(looks.id);
  let grid = $state(looks.grid);
  const ground = $derived(paperOf(groundId));
  $effect(() => setBars(ground.dark));
  const ink = $derived(shown(color, ground.dark));
  let percent = $state(100);
  /** A quick tap hardly shows the popup, so what it took is shown. */
  let taken = $state.raw<{ at: Point; tool: 'pen' | 'eraser'; count: number } | null>(null);
  let takenTimer = 0;
  let paper = $state.raw({ width: 0, height: 0 });
  const arm = $derived(rightArm(colors.length, paper.width));
  /** On the paper, not moved into sight: picks are counted from where the pen touched. */
  const placeOf = (m: Menu) => (m.onPaper ? m.from : inSight(m.from, paper, arm));
  let penSeen = $state(penUsed);
  const needsMove = $derived(navigator.maxTouchPoints === 0 && penSeen);
  let canUndo = $state(false);
  let canRedo = $state(false);
  let message = $state('');
  /** The button that reads handwriting, CSS px on the paper: its right end and its top. */
  let offer = $state.raw<Point | null>(null);
  let busy = $state<'' | 'download' | 'read'>('');
  /** %, of the model being downloaded; 0 when that is not known. */
  let downloaded = $state(0);

  let area: HTMLDivElement;
  let squares: HTMLCanvasElement;
  let base: HTMLCanvasElement;
  let live: HTMLCanvasElement;
  let field: TextField;

  // What is on the paper and the view are not reactive: the canvas is drawn by hand
  // svelte-ignore state_referenced_locally
  let items: Item[] = initial;
  let past: Change[] = [];
  let future: Change[] = [];
  // svelte-ignore state_referenced_locally
  const picture = new LinePicture(initial);
  picture.setDark(paperOf(looks.id).dark);
  let view: View = { scale: 1, x: 0, y: 0 };
  let placed = false;
  let dpr = 1;
  let rect: DOMRect;

  type Drag =
    | {
        kind: 'draw';
        pointer: number;
        stroke: Stroke;
        start: number;
        from: Point;
        /** It has moved too far to be a tap. */
        far: boolean;
        /** In `text`: a tap may open a box or the keyboard instead of leaving a dot. */
        tap: { mouse: boolean; inside: boolean; empty: boolean } | null;
        /** The area the stroke covers, for the frame around what is written. */
        area: Box;
      }
    | { kind: 'erase'; pointer: number; removed: Placed[] }
    | { kind: 'pan'; pointer: number; last: Point }
    | { kind: 'menu'; pointer: number }
    /** The pen or the mouse on a text: a tap opens it, a movement carries it. */
    | { kind: 'box'; pointer: number; item: TextBox; from: Point; mouse: boolean };
  let drag: Drag | null = null;

  /** The text being typed. Its changes are sent as they are typed, and taken back as one. */
  let writing: { item: TextBox; original: TextBox | null; before: string | null } | null = null;
  /** A text being carried, drawn on the live canvas meanwhile. */
  let carried: { item: TextBox; now: TextBox; from: Point } | null = null;
  /** A finger in `text` that may turn out to be a tap or to carry a text. */
  let poke: { pointer: number; from: Point; item: TextBox | null; inside: boolean; far: boolean } | null = null;
  /** The id of the text that the picture leaves out, being typed or carried. */
  let hidden: string | null = null;

  /** Strokes written in `text` that are to become letters. Kept after that, so that undo brings them back as such. */
  const pending = new Set<string>();
  /** Those being read now. */
  const reading = new Set<string>();
  /** The area of the pending strokes on the paper, and how many are not being read. */
  let inked: { area: Box | null; unread: number } = { area: null, unread: 0 };
  /** One reading after another, in the order asked for. */
  let conversions: Promise<unknown> = Promise.resolve();
  /** The model that reads is on the device. */
  let modelThere = false;
  let destroyed = false;
  /** The frame last shown around the stroke being drawn, world px. */
  let framed: Box | null = null;

  /** A touch of the pen, to take back what it did when its button turns out to have been held. */
  type Touch = {
    downAt: number;
    /** CSS px on the paper, not in the lines' coordinates. */
    from: Point;
    at: Point;
    view: View;
    /** `future`: what could be redone before `change`. */
    change?: Change | null;
    future?: Change[];
  };
  let contact: Touch | null = null;
  let ended: Touch | null = null;
  const touches = new Map<number, Point>();
  let beforeTouch: View | null = null;
  let penNear = false;
  /** When the pen left, on the clock of `event.timeStamp`. */
  let penGone = 0;
  let penAt: Point = { x: 0, y: 0 };

  const context = (canvas: HTMLCanvasElement) => canvas.getContext('2d')!;

  const camera = (): Camera => ({ scale: view.scale * dpr, x: Math.round(view.x * dpr), y: Math.round(view.y * dpr) });

  let squared = '';

  function drawSquares() {
    const key = grid ? `${view.scale},${view.x},${view.y},${dpr},${squares.width},${squares.height},${ground.id}` : '';
    if (key === squared) return;
    squared = key;
    if (grid) drawGrid(context(squares), view, dpr, ground.grid);
    else clear(context(squares));
  }

  const drawn = () => (hidden === null ? items : items.filter((i) => i.id !== hidden));

  const strokesPending = () => items.filter((i): i is Stroke => !isText(i) && pending.has(i.id));

  function reckon() {
    const strokes = pending.size > 0 ? strokesPending() : [];
    inked = {
      area: strokes.length > 0 ? strokes.map(bounds).reduce(union) : null,
      unread: strokes.filter((s) => !reading.has(s.id)).length,
    };
  }

  /** The place being written in `text`: the open box and the handwriting, world px; with `live`, being drawn. */
  function placeArea(live?: Box): Box | null {
    if (tool !== 'text') return null;
    let area = inked.area;
    if (writing) {
      const { x, y, width } = writing.item;
      const bottom = Math.max(textBounds(writing.item).maxY, y + BOX_HEIGHT / view.scale);
      const box = { minX: x, minY: y, maxX: x + width, maxY: bottom };
      area = area ? union(area, box) : box;
    }
    if (live) area = area ? union(area, live) : live;
    return area;
  }

  /** CSS px on the paper, the room around it included. */
  const framing = (area: Box) => ({
    left: area.minX * view.scale + view.x - AROUND,
    top: area.minY * view.scale + view.y - AROUND,
    right: area.maxX * view.scale + view.x + AROUND,
    bottom: area.maxY * view.scale + view.y + AROUND,
  });

  /** The frame around the place, and the button below it. */
  function showPlace() {
    const drawing = drag?.kind === 'draw' ? drag : null;
    const area = placeArea(drawing?.tap && drawing.far ? drawing.area : undefined);
    const f = area && framing(area);
    field.around(f && { left: f.left, top: f.top, width: f.right - f.left, height: f.bottom - f.top });
    offer =
      f && !drawing && (busy !== '' || inked.unread > 0)
        ? {
            // The label with the share downloaded is the widest
            x: Math.max(busy === 'download' ? 180 : 130, Math.min(f.right, paper.width - 6)),
            y: Math.max(TOOLBAR, Math.min(f.bottom + 8, (aboveKeyboard ? aboveKeyboard - rect.top : paper.height) - 40)),
          }
        : null;
  }

  function hint() {
    return inked.area || drag?.kind === 'draw' ? '' : 'ペンで書くか、タップして入力';
  }

  function placeText() {
    if (writing) field.place(writing.item, view, shown(writing.item.color, ground.dark), hint());
    showPlace();
  }

  function compose() {
    drawSquares();
    picture.compose(context(base), camera());
    placeText();
    percent = Math.round(view.scale * 100);
  }

  let frame = 0;
  let lastTick = 0;
  /** The display's frame time: the shortest seen. */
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
    worked = drag?.kind !== 'draw' && !carried && picture.work(camera(), base);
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
      view = fit(contentOf(items), rect.width, rect.height);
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
    drawCarried();
    schedule();
  }

  function apply(change: Change) {
    items = applyChange(items, change);
    const appended = change.remove.length === 0 && change.add.every((p) => p.before === null);
    const changed = [...change.remove, ...change.add].map((p) => p.item).filter((i) => i.id !== hidden);
    picture.update(drawn(), changed, appended);
    reckon();
    compose();
    schedule();
  }

  /** Leave `item` out of the picture, and put back the one left out before. */
  function hide(item: TextBox | null) {
    const changed = [items.find((i) => i.id === hidden), item].filter((i) => i != null);
    hidden = item?.id ?? null;
    picture.update(drawn(), changed, false);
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

  /** `change` is already applied. It is saved not before `until`. */
  function remember(change: Change, until = 0) {
    release();
    past.push(change);
    future = [];
    history();
    const wait = until - performance.now();
    if (wait > 0) held = { change, timer: window.setTimeout(release, wait) };
    else send(change);
  }

  /** Before undoing or redoing. Handwriting waiting to be read keeps its box open. */
  function settle() {
    if (inked.area) checkpoint();
    else commitText();
    release();
  }

  /** The open box takes what undoing or redoing made of its text. */
  function follow(change: Change) {
    if (!writing) return;
    const { id } = writing.item;
    if (![...change.remove, ...change.add].some((p) => p.item.id === id)) return;
    const now = (items.find((i) => i.id === id) as TextBox | undefined) ?? null;
    writing = { item: now ?? { ...writing.item, text: '' }, original: now, before: writing.before };
    field.fill(writing.item.text);
    placeText();
  }

  function undo() {
    settle();
    const change = past.pop();
    if (!change) return;
    const back = invert(change);
    apply(back);
    follow(back);
    future.push(change);
    history();
    send(back);
  }

  function redo() {
    settle();
    const change = future.pop();
    if (!change) return;
    apply(change);
    follow(change);
    past.push(change);
    history();
    send(change);
  }

  let unsent: Change[] = [];
  let sending: Promise<void> | null = null;
  /** The list's picture is out of date. */
  let stale = false;

  async function sendAll() {
    while (unsent.length > 0) {
      await memos.change(id, encodeChange(unsent[0]));
      unsent.shift();
    }
  }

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

  /** The path the memo is saved at, or `null` when saving failed. */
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

  let watched = false;
  async function watchFile() {
    watched = await watch(null, id).catch(() => false);
  }

  async function savePicture(path: string) {
    if (!stale || items.length === 0) return;
    stale = false;
    await memos.saveThumb(path, thumbnail(items)).catch(() => {});
  }

  function reloaded(objects: unknown[]): boolean {
    let next = fromObjects(objects);
    for (const change of held ? [...unsent, held.change] : unsent) next = applyChange(next, change);
    if (drag?.kind === 'erase') next = applyChange(next, { add: [], remove: drag.removed });
    const known = new Map(items.map((s) => [s.id, s]));
    const changed: Item[] = [];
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
    items = next;
    stale = true;
    picture.update(
      drawn(),
      changed.filter((i) => i.id !== hidden),
      false,
    );
    reckon();
    // A text changed or removed elsewhere while it is open: that version is kept, and the box closed
    if (changed.some((i) => i.id === writing?.item.id)) {
      writing = null;
      field.hide();
      hide(null);
    }
    if (changed.some((i) => i.id === carried?.item.id)) drop();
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

  function same(a: Item, b: Item): boolean {
    if (isText(a) || isText(b)) {
      if (!isText(a) || !isText(b)) return false;
      return (['text', 'color', 'size', 'x', 'y', 'width'] as const).every((key) => a[key] === b[key]);
    }
    return (
      a.color === b.color &&
      a.width === b.width &&
      a.points.length === b.points.length &&
      a.points.every((v, i) => v === b.points[i])
    );
  }

  async function check() {
    if (document.visibilityState !== 'visible') return;
    void pump();
    const objects = await memos.check(id).catch(() => null);
    if (objects) reloaded(objects);
  }

  let closing = false;
  export async function close() {
    if (closing) return;
    closing = true;
    commitText();
    // Not while the model is still being downloaded: the lines stay as they are then
    if (modelThere) await conversions;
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

  /** Hands every line to the core; throws when it cannot, as the app must not quit then. */
  export async function hold() {
    commitText();
    if (modelThere) await conversions;
    await saved(memos.flush);
    if (unsent.length > 0) throw new Error('lines not saved');
  }

  /** Waits for and changes nothing: the app may be in the background. */
  export function unsaved() {
    const changes = held ? [...unsent, held.change] : unsent;
    return changes.length > 0 ? { id, changes: changes.map(encodeChange) } : null;
  }

  const position = (e: MouseEvent): Point => ({ x: e.clientX - rect.left, y: e.clientY - rect.top });

  function addPoint(stroke: Stroke, e: PointerEvent, start: number) {
    const at = toWorld(view, position(e));
    stroke.points.push(round.position(at.x), round.position(at.y), round.pressure(e.pressure), round.time(e.timeStamp - start));
  }

  function erase(at: Point[]): Placed[] {
    const radius = ERASER_RADIUS / view.scale;
    const world = at.map((p) => toWorld(view, p));
    const hit = new Set(items.filter((s) => s.id !== writing?.item.id && world.some((p) => hits(s, p.x, p.y, radius))));
    if (hit.size === 0) return [];
    const removed = removal(items, hit);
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
      closeMenus();
      ended = null;
      return;
    }
    if (finger) {
      // Keeps the focus, and so the on-screen keyboard, in the field
      if (tool === 'text') e.preventDefault();
      if (touches.size === 0) {
        beforeTouch = view;
        poke =
          tool === 'text' && !penNear
            ? { pointer: e.pointerId, from: at, item: textAt(at), inside: inPlace(at), far: false }
            : null;
      } else {
        // Two fingers move the page
        drop();
      }
      touches.set(e.pointerId, at);
      area.setPointerCapture(e.pointerId);
      return;
    }
    if (touches.size > 0) {
      // The hand landed before the pen: put the page back
      touches.clear();
      drop();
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
      // The other end of the pen, over handwriting waiting to be read, leaves the box open
      if (inked.area) checkpoint();
      else commitText();
      drag = { kind: 'erase', pointer: e.pointerId, removed: erase([at]) };
    } else if (e.button === 0) {
      const mouse = e.pointerType === 'mouse';
      let tap = null;
      if (tool === 'text') {
        const inside = inPlace(at);
        const item = inside || inked.area ? null : textAt(at);
        if (item) {
          drag = { kind: 'box', pointer: e.pointerId, item, from: at, mouse };
          return;
        }
        // Writing elsewhere closes the box, unless there is handwriting waiting to be read into it
        if (!inside && !inked.area) commitText();
        else checkpoint();
        tap = { mouse, inside, empty: !writing && !inked.area };
      }
      const stroke: Stroke = { id: newId(), color, width, time: Date.now(), points: [] };
      addPoint(stroke, e, e.timeStamp);
      const nowhere = { minX: Infinity, minY: Infinity, maxX: -Infinity, maxY: -Infinity };
      const area = grown(nowhere, stroke, 0);
      drag = { kind: 'draw', pointer: e.pointerId, stroke, start: e.timeStamp, from: at, far: false, tap, area };
      const ctx = context(live);
      setView(ctx, view, dpr);
      drawSegments(ctx, stroke, 0, ground.dark);
      framed = null;
      // The hint in the box and the button would be in the way of the stroke
      if (tool === 'text') placeText();
    }
  }

  /** `area` with the points of `stroke` from the `from`th on. */
  function grown(area: Box, stroke: Stroke, from: number): Box {
    const around = stroke.width / 2;
    for (let i = from * STRIDE; i < stroke.points.length; i += STRIDE) {
      const [x, y] = [stroke.points[i], stroke.points[i + 1]];
      area = union(area, { minX: x - around, minY: y - around, maxX: x + around, maxY: y + around });
    }
    return area;
  }

  /** The frame follows the stroke out of it. */
  function frameStroke(area: Box) {
    const f = framed;
    if (f && area.minX >= f.minX && area.minY >= f.minY && area.maxX <= f.maxX && area.maxY <= f.maxY) return;
    framed = placeArea(area);
    showPlace();
  }

  function move(e: PointerEvent) {
    const touch = touches.get(e.pointerId);
    if (touch) {
      const at = position(e);
      if (poke?.pointer === e.pointerId) {
        if (!poke.far) {
          if (Math.hypot(at.x - poke.from.x, at.y - poke.from.y) <= FINGER_TAP) return;
          poke.far = true;
          if (poke.item && !poke.inside) pickUp(poke.item, poke.from);
        }
        if (carried) {
          carry(at);
          return;
        }
      }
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
    if (drag.kind === 'box') {
      const at = position(e);
      if (!carried) {
        if (Math.hypot(at.x - drag.from.x, at.y - drag.from.y) <= (drag.mouse ? PEN_TAP : FINGER_TAP)) return;
        pickUp(drag.item, drag.from);
      }
      carry(at);
      return;
    }
    const coalesced = e.getCoalescedEvents?.() ?? [];
    const events = coalesced.length > 0 ? coalesced : [e];
    if (drag.kind === 'draw') {
      const at = position(e);
      if (Math.hypot(at.x - drag.from.x, at.y - drag.from.y) > PEN_TAP) drag.far = true;
      const from = pointCount(drag.stroke);
      for (const each of events) addPoint(drag.stroke, each, drag.start);
      const ctx = context(live);
      setView(ctx, view, dpr);
      drawSegments(ctx, drag.stroke, from, ground.dark);
      drag.area = grown(drag.area, drag.stroke, from);
      if (drag.tap && drag.far) frameStroke(drag.area);
    } else if (drag.kind === 'erase') {
      drag.removed.push(...erase(events.map(position)));
    } else {
      const at = position(e);
      view = { ...view, x: view.x + at.x - drag.last.x, y: view.y + at.y - drag.last.y };
      drag.last = at;
      schedule();
    }
  }

  function finish(done: Drag, until = 0): Change | null {
    let change: Change | null = null;
    if (done.kind === 'draw') {
      change = { add: [{ item: done.stroke, before: null }], remove: [] };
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
    if (touches.delete(e.pointerId)) {
      if (poke?.pointer !== e.pointerId) return;
      const tapped = poke;
      poke = null;
      if (carried) setDown(true);
      else if (!tapped.far) tapText(tapped.from, tapped.inside, tapped.item, true);
      return;
    }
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
    if (done.kind === 'box') {
      if (carried) setDown(true);
      else openText(done.item, true, done.mouse);
      return;
    }
    if (done.kind === 'draw' && done.tap) {
      const { mouse, inside, empty } = done.tap;
      // A tap on nothing opens a box, and one of the mouse in the open box brings up the keyboard; else it is a dot
      if (!done.far && (empty || (mouse && inside && writing))) {
        clear(context(live));
        tapText(done.from, inside, null, mouse);
        return;
      }
      pending.add(done.stroke.id);
      // Downloaded, or loaded, while the writing goes on
      void recognizer.prepare().then(
        () => (modelThere = true),
        (error) => {
          console.warn(`[ink] no model: ${error}`);
          downloaded = 0;
        },
      );
    }
    const redoable = future;
    const change = finish(done, isAndroid && touched ? touched.downAt + LATEST : 0);
    if (ended) Object.assign(ended, { change, future: redoable });
  }

  function cancel(e: PointerEvent) {
    if (touches.delete(e.pointerId)) {
      if (poke?.pointer === e.pointerId) drop();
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
    else if (done.kind === 'box') drop();
    else finish(done);
  }

  /** The text under a point, other than the one being typed. */
  function textAt(at: Point): TextBox | null {
    const p = toWorld(view, at);
    for (let i = items.length - 1; i >= 0; i--) {
      const item = items[i];
      if (isText(item) && item.id !== writing?.item.id && hits(item, p.x, p.y, 6 / view.scale)) return item;
    }
    return null;
  }

  /** In the frame of the place being written. */
  function inPlace(at: Point): boolean {
    const area = placeArea();
    if (!area) return false;
    const f = framing(area);
    return at.x >= f.left && at.x <= f.right && at.y >= f.top && at.y <= f.bottom;
  }

  /** Open a box to type in. `soft` brings up the on-screen keyboard: not for the pen. */
  function openText(item: TextBox, existing: boolean, soft: boolean) {
    commitText();
    const at = existing ? items.findIndex((i) => i.id === item.id) : -1;
    const now = at >= 0 ? (items[at] as TextBox) : item;
    writing = { item: now, original: at >= 0 ? now : null, before: at >= 0 ? (items[at + 1]?.id ?? null) : null };
    hide(now);
    field.show(now.text);
    placeText();
    field.focus(soft);
    if (soft) keepInSight();
  }

  function newText(at: Point, soft: boolean) {
    const from = toWorld(view, at);
    openText(
      {
        id: newId(),
        color,
        time: Date.now(),
        x: round.position(from.x),
        y: round.position(from.y - (fontSize * LINE_HEIGHT) / 2),
        // To near the right edge of the screen, the frame included, and wide enough for some letters
        width: round.position(Math.max(240, paper.width - at.x - 12) / view.scale),
        size: fontSize,
        text: '',
      },
      false,
      soft,
    );
  }

  function tapText(at: Point, inside: boolean, item: TextBox | null, soft: boolean) {
    if (inside) {
      if (soft && writing) {
        field.focus(true);
        keepInSight();
      }
      return;
    }
    leaveInk();
    if (item) openText(item, true, soft);
    else newText(at, soft);
  }

  /** The box as the memo is to have it now: sent at once, and taken back as one (`commitText`). */
  function put(next: TextBox | null) {
    const { id } = writing!.item;
    const at = items.findIndex((i) => i.id === id);
    const now = at >= 0 ? items[at] : null;
    if (now === next || (now && next && same(now, next))) return;
    release();
    const before = at >= 0 ? (items[at + 1]?.id ?? null) : writing!.before;
    const change = { remove: now ? [{ item: now, before }] : [], add: next ? [{ item: next, before }] : [] };
    apply(change);
    send(change);
  }

  /** Take what the field holds. */
  function typed(text: string) {
    if (!writing) return;
    writing.item = { ...writing.item, text };
    put(text ? writing.item : null);
  }

  function input(text: string, composing: boolean) {
    if (!composing) typed(text);
    placeText();
    keepInSight();
  }

  function restyle(part: Partial<Pick<TextBox, 'color' | 'size'>>) {
    if (!writing) return;
    writing.item = { ...writing.item, ...part };
    typed(field.value());
    placeText();
  }

  function commitText() {
    if (!writing) return;
    const { original, before } = writing;
    const text = field.value().replace(/\s+$/, '');
    const final = text ? { ...writing.item, text } : null;
    put(final);
    writing = null;
    field.hide();
    hide(null);
    record(original, final, before);
  }

  /** One to take back: what an open box was and what it has become. */
  function record(original: TextBox | null, final: TextBox | null, before: string | null) {
    if (original ? final && same(original, final) : !final) return;
    past.push({ remove: original ? [{ item: original, before }] : [], add: final ? [{ item: final, before }] : [] });
    future = [];
    history();
  }

  /** What was typed so far is taken back apart from what comes after it. */
  function checkpoint() {
    if (!writing) return;
    const { item, original, before } = writing;
    const now = (items.find((i) => i.id === item.id) as TextBox | undefined) ?? null;
    record(original, now, before);
    writing = { item, original: now, before };
  }

  /** Turns the handwriting not yet read into letters: of the open box, or of a new one where it is. */
  function convert() {
    const strokes = strokesPending().filter((s) => !reading.has(s.id));
    if (strokes.length === 0) return;
    // That of the last attempt
    if (message === READ_FAILED || message === DOWNLOAD_FAILED) message = '';
    const lines = splitLines(strokes);
    const letters = lines.flat(2);
    // What is no part of the writing, such as an underline, stays as lines
    for (const s of strokes) if (!letters.includes(s)) pending.delete(s.id);
    if (letters.length > 0) {
      for (const s of letters) reading.add(s.id);
      const box = writing ? { ...writing.item, text: field.value() } : boxFor(strokes, letters);
      const ink = inkOf(strokes, lines);
      conversions = conversions
        .then(() => readInk(ink, box.text))
        .then((read) => takeRead(box, letters, textOf(lines, read)))
        .catch((error) => {
          console.error(`[ink] not read: ${error}`);
          message = busy === 'download' ? DOWNLOAD_FAILED : READ_FAILED;
          downloaded = 0;
        })
        .finally(() => {
          for (const s of letters) reading.delete(s.id);
          busy = '';
          if (destroyed) return;
          reckon();
          placeText();
        });
    }
    reckon();
    placeText();
  }

  /** The box for handwriting that has none: at its top left, wrapping near the right edge of the screen. */
  function boxFor(strokes: Stroke[], letters: Stroke[]): TextBox {
    const area = letters.map(bounds).reduce(union);
    const room = paper.width - (area.minX * view.scale + view.x) - 12;
    return {
      id: newId(),
      color: strokes[strokes.length - 1].color,
      time: Date.now(),
      x: round.position(area.minX),
      y: round.position(area.minY),
      width: round.position(Math.max(area.maxX - area.minX, Math.max(240, room) / view.scale)),
      size: fontSize,
      text: '',
    };
  }

  async function readInk(lines: Line[], before: string): Promise<string[]> {
    if (!modelThere) {
      busy = 'download';
      showPlace();
      await recognizer.prepare();
      modelThere = true;
    }
    busy = 'read';
    showPlace();
    return recognizer.read(lines, before);
  }

  /** Put what was read of `letters` into `box`, and take the lines off the paper: one change to take back. */
  function takeRead(box: TextBox, letters: Stroke[], text: string) {
    if (destroyed) return;
    const ids = new Set(letters.map((s) => s.id));
    const strokes = items.filter((i) => ids.has(i.id));
    // Erased or undone meanwhile: what was read is no longer on the paper
    if (strokes.length < letters.length) return;
    if (!text) throw new Error('nothing read');
    if (carried?.item.id === box.id) drop();
    const open = writing?.item.id === box.id;
    if (open) checkpoint();
    const saved = (items.find((i) => i.id === box.id) as TextBox | undefined) ?? null;
    const current = open ? { ...writing!.item, text: field.value() } : (saved ?? box);
    const ink = strokes.map(bounds).reduce(union);
    const below = { top: ink.minY, bottom: textBounds(current).maxY, size: current.size };
    const next = { ...current, text: joined(current.text, text, below) };
    const gone = new Set<Item>(strokes);
    if (saved) gone.add(saved);
    const change = { remove: removal(items, gone), add: [{ item: next, before: null }] };
    apply(change);
    remember(change);
    if (open) {
      writing = { item: next, original: next, before: null };
      field.fill(next.text);
      placeText();
    } else if (tool === 'text' && !writing && !drag && !carried && !poke) openText(next, true, false);
  }

  /** The place is left: its handwriting is read, and what cannot be stays as lines. */
  function leaveInk() {
    convert();
    pending.clear();
    reckon();
  }

  /** How much of the page is above the on-screen keyboard, as Android tells; 0 without a keyboard. */
  let aboveKeyboard = 0;

  /** The on-screen keyboard covers the bottom of the screen: the box being typed in is moved above it. */
  function keepInSight() {
    if (!writing || !window.visualViewport || drag) return;
    const { offsetTop, height } = window.visualViewport;
    const under = field.bottom() + 12 - Math.min(offsetTop + height, aboveKeyboard || Infinity);
    if (under > 0) look({ ...view, y: view.y - under });
  }

  function drawCarried() {
    if (!carried) return;
    const ctx = context(live);
    clear(ctx);
    setView(ctx, view, dpr);
    drawText(ctx, carried.now, ground.dark);
  }

  function pickUp(item: TextBox, from: Point) {
    commitText();
    const now = items.find((i) => i.id === item.id);
    if (!now || !isText(now)) return;
    carried = { item: now, now, from };
    hide(now);
    drawCarried();
  }

  function carry(at: Point) {
    if (!carried) return;
    const { item, from } = carried;
    carried.now = {
      ...item,
      x: round.position(item.x + (at.x - from.x) / view.scale),
      y: round.position(item.y + (at.y - from.y) / view.scale),
    };
    drawCarried();
  }

  function setDown(there: boolean) {
    if (!carried) return;
    const { item, now } = carried;
    carried = null;
    clear(context(live));
    hide(null);
    const at = items.findIndex((i) => i.id === item.id);
    if (!there || at < 0 || same(item, now)) return;
    const before = items[at + 1]?.id ?? null;
    const change = { remove: [{ item, before }], add: [{ item: now, before }] };
    apply(change);
    remember(change);
  }

  /** Give up the tap or the carrying of a finger. */
  function drop() {
    poke = null;
    setDown(false);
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

  function openMenu(from: Point, onPaper: boolean) {
    // A pen on the paper is on the middle until it moves
    menu = { from, onPaper, hovered: onPaper ? { kind: 'tool' } : null };
    palette = viewMenu = null;
    ended = null;
  }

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

  /** With nothing under the pen the popup stays, to be pressed. */
  function lift(at: Point) {
    hover(at);
    if (menu?.hovered) choose(menu.hovered);
  }

  const keep = () => savePen({ colors, color, width, fontSize, oklch });

  function setTool(next: Tool) {
    // Leaving `text` to write or erase turns the handwriting into letters; `move` is only on the way
    if (next === 'pen' || next === 'eraser') leaveInk();
    if (next !== 'text') commitText();
    tool = next;
    showPlace();
  }

  /** What the pen or the eraser in the popup or on the button turns the tool into. */
  const other = (): 'pen' | 'eraser' => (tool === 'eraser' || tool === 'text' ? 'pen' : 'eraser');

  function toggleText() {
    closeMenus();
    if (tool === 'text') setTool('pen');
    else {
      tool = 'text';
      // A box at once, so that there is a place to type in; not apart from handwriting that is waiting
      if (inked.area) showPlace();
      else newText(freeSpot(), false);
    }
  }

  /** The middle of the left end of that box: low on the screen, or the nearest line there that is clear of texts. */
  function freeSpot(): Point {
    const x = 40;
    const height = fontSize * LINE_HEIGHT;
    const start = paper.height * 0.68;
    const taken = items
      .filter(isText)
      .map(bounds)
      .filter((b) => b.maxX * view.scale + view.x > x && b.minX * view.scale + view.x < paper.width)
      .map((b) => ({ top: b.minY * view.scale + view.y - 12, bottom: b.maxY * view.scale + view.y + 12 }));
    const free = (y: number) =>
      y > TOOLBAR + height && y < paper.height - height && !taken.some((t) => y + height / 2 > t.top && y - height / 2 < t.bottom);
    for (let away = 0; away < paper.height; away += height) {
      if (free(start + away)) return { x, y: start + away };
      if (free(start - away)) return { x, y: start - away };
    }
    return { x, y: start };
  }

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
      const taking = other();
      setTool(taking);
      if (asked?.onPaper) showTaken(asked.from, taking);
    } else if (choice.kind === 'color') takeColor(colors[choice.index]);
    else if (tool === 'text') {
      fontSize = FONT_SIZES[choice.index].value;
      restyle({ size: fontSize });
    } else {
      width = SIZES[choice.index].value;
      tool = 'pen';
    }
    keep();
  }

  /** For what is written next, and for the text being typed. */
  function takeColor(value: string) {
    color = value;
    if (tool === 'text') restyle({ color });
    else tool = 'pen';
  }

  function selectColor(index: number) {
    takeColor(colors[index]);
    keep();
  }

  /** Not saved here, but once the editing is done (`keep`). */
  function editColor(index: number, value: string, made: Lch) {
    colors = colors.map((each, i) => (i === index ? value : each));
    oklch = { ...oklch, [value]: made };
    takeColor(value);
  }

  function addColor() {
    colors = [...colors, nextColor(colors)];
  }

  function removeColor(index: number) {
    if (colors.length > 1) colors = colors.filter((_, i) => i !== index);
  }

  function openFrom(target: EventTarget | null) {
    rect = area.getBoundingClientRect();
    const button = (target as HTMLElement).getBoundingClientRect();
    openMenu({ x: button.x + button.width / 2 - rect.left, y: button.y + button.height / 2 - rect.top }, false);
  }

  // A pointer pressed on the round button or on the popup takes what it is let go on. Not by the click: none comes
  // after a slide, nor at times with the first tap after one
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

  function abandon(done: Drag, touched: Touch) {
    if (done.kind === 'draw') clear(context(live));
    else if (done.kind === 'box') setDown(false);
    else if (done.kind === 'erase' && done.removed.length > 0) apply(invert({ add: [], remove: done.removed }));
    else if (done.kind === 'pan') {
      view = touched.view;
      compose();
      schedule();
    }
  }

  /** Unlike `undo`, leaves nothing to redo. */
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

  /** Android tells of the button late: what the touch did is taken back, and the popup shown. */
  function penButton(age: number) {
    const touching = drag && drag.kind !== 'menu' ? contact : null;
    const before = ended;
    const which = signalled(performance.now() - age, touching, before);
    // For the diagnostic log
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

  /** Each press swaps the pen and the eraser (Android, pressed without a touch). */
  function penPressed(presses: number) {
    console.info(`[pen] button pressed: ${presses}`);
    if (drag || closing) return;
    closeMenus();
    if (presses % 2) setTool(other());
    // Shown where the pen is, while it is near. The round button shows it in any case
    if (penNear && (tool === 'pen' || tool === 'eraser')) showTaken(penAt, tool);
  }

  /** Not while the pen is on the paper: what it does there goes by the view. */
  function look(next: View) {
    if (drag) return;
    view = next;
    schedule();
  }

  const zoomBy = (factor: number) => look(zoomAt(view, { x: rect.width / 2, y: rect.height / 2 }, factor));
  const fitAll = () => look(fit(contentOf(items), rect.width, rect.height, TOOLBAR));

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

  let beforeMove: Exclude<Tool, 'move'> = 'pen';

  function toggleMove() {
    closeMenus();
    if (tool === 'move') {
      tool = beforeMove;
      showPlace();
    } else {
      beforeMove = tool;
      setTool('move');
    }
  }

  function leaveMemo() {
    closeMenus();
    // Going back once from `text` only leaves it
    if (tool === 'text') setTool('pen');
    onback();
  }

  export const depth = () => (menu || palette || viewMenu || tool === 'text' ? 1 : 0);
  export function back() {
    if (menu || palette || viewMenu) closeMenus();
    else setTool('pen');
  }

  function wheel(e: WheelEvent) {
    e.preventDefault();
    if (e.ctrlKey) view = zoomAt(view, position(e), Math.exp(-e.deltaY * 0.002));
    else if (e.shiftKey) view = { ...view, x: view.x - e.deltaY };
    else view = { ...view, x: view.x - e.deltaX, y: view.y - e.deltaY };
    schedule();
  }

  function keys(e: KeyboardEvent) {
    // Also what cancels the letters the input method is composing
    if (e.key === 'Escape' && !e.isComposing) {
      if (menu || palette || viewMenu) closeMenus();
      else commitText();
    }
    // In a field, undo is that of its text
    if (!e.ctrlKey || drag || e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
    if (e.key === 'z' && !e.shiftKey) undo();
    else if (e.key === 'y' || (e.key === 'Z' && e.shiftKey)) redo();
    else return;
    e.preventDefault();
  }

  onMount(() => {
    // Fires once right away, which sizes the canvases and draws the memo
    const observer = new ResizeObserver(resize);
    observer.observe(area);
    void recognizer.ready().then(
      (ready) => (modelThere ||= ready),
      (error) => console.warn(`[ink] no model: ${error}`),
    );
    rect = area.getBoundingClientRect();
    area.addEventListener('wheel', wheel, { passive: false });
    const visibility = () => {
      if (document.visibilityState === 'visible') void check();
      else {
        closeMenus();
        // With the letters still being composed
        if (writing) typed(field.value());
        // The app may be closed from here without coming back to the memo
        void saved(memos.flush).then((path) => (path ? savePicture(path) : undefined));
      }
    };
    const focus = () => void check();
    window.visualViewport?.addEventListener('resize', keepInSight);
    const offButton = onPenButton(penButton);
    const offAway = onPenAway(penAway);
    const offPress = onPenPress(penPressed);
    const offKeyboard = onKeyboard((shown) => {
      aboveKeyboard = shown;
      keepInSight();
      showPlace();
    });
    const offProgress = recognizer.onProgress((percent) => (downloaded = percent));
    void watchFile();
    document.addEventListener('visibilitychange', visibility);
    window.addEventListener('focus', focus);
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
      destroyed = true;
      release();
      setBars(null);
      clearTimeout(takenTimer);
      offButton();
      offAway();
      offPress();
      offKeyboard();
      void offProgress.then((off) => off());
      cancelAnimationFrame(frame);
      observer.disconnect();
      area.removeEventListener('wheel', wheel);
      document.removeEventListener('visibilitychange', visibility);
      window.removeEventListener('focus', focus);
      window.removeEventListener('blur', closeMenus);
      window.visualViewport?.removeEventListener('resize', keepInSight);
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
    onpointerdown={(e) => {
      // What is pressed around the field being typed in does not take the focus, and so the keyboard, from it
      if (writing && !(e.target instanceof HTMLTextAreaElement || e.target instanceof HTMLInputElement)) e.preventDefault();
    }}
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
    <TextField
      bind:this={field}
      oninput={input}
      onpress={(e) => {
        // The pen writes through the field, and a second finger moves the page
        if (e.pointerType === 'pen' || touches.size > 0) {
          e.preventDefault();
          down(e);
        }
      }}
    />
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
      <IconButton label="文字" icon={TypeIcon} iconSize={20} active={tool === 'text'} aria-pressed={tool === 'text'} onclick={toggleText} />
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
    {#if offer}
      <button
        type="button"
        class="convert"
        style:left="{offer.x}px"
        style:top="{offer.y}px"
        aria-busy={busy !== ''}
        onclick={(e: MouseEvent) => {
          // It lies where the writing hand rests
          if ((e as PointerEvent).pointerType === 'touch' && penNear) return;
          closeMenus();
          convert();
        }}
      >
        {busy === 'download' ? `ダウンロード中${downloaded ? ` ${downloaded}%` : ''}` : busy === 'read' ? '変換中' : '文字にする'}
      </button>
    {/if}
    {#if menu}
      <PenMenu
        at={placeOf(menu)}
        {arm}
        {colors}
        {color}
        {width}
        {fontSize}
        mode={tool === 'move' ? 'pen' : tool}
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

  /* Its right end is at `left`, so that it stays on the screen whatever its label */
  .convert {
    position: absolute;
    translate: -100% 0;
    height: 34px;
    padding: 0 var(--space-4);
    border: 1px solid var(--paper-mark);
    border-radius: var(--radius-pill);
    background: var(--paper-panel);
    color: var(--paper-mark);
    font: inherit;
    font-weight: 600;
    white-space: nowrap;
    box-shadow: 0 2px 6px rgb(0 0 0 / 0.18);
    cursor: pointer;
  }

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
