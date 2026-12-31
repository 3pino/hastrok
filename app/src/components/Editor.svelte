<script lang="ts">
  import { onMount } from 'svelte';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import StatusLine from '@3pino/ui-kit-web/StatusLine.svelte';
  import ReloadButton from './ReloadButton.svelte';
  import { applyChange, hits, invert, newId, pointCount, removal, type Change, type Placed, type Stroke } from '../lib/model';
  import { encodeChange, fromObjects, round } from '../lib/format';
  import { fit, pinch, toWorld, zoomAt, type Point, type View } from '../lib/view';
  import { clear, contentOf, drawSegments, setView, thumbnail } from '../lib/render';
  import { LinePicture, type Camera } from '../lib/picture';
  import { memos, onMemoEvents, watch } from '../lib/native';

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

  const COLORS = [
    { name: '黒', value: '#202124' },
    { name: '赤', value: '#d93025' },
    { name: '青', value: '#1a73e8' },
  ];
  const WIDTHS = [
    { name: '細', value: 1.5 },
    { name: '中', value: 3 },
    { name: '太', value: 6 },
  ];
  const ERASER_RADIUS = 8;
  const SAVE_FAILED = '保存できませんでした';

  let tool = $state<'pen' | 'eraser' | 'move'>('pen');
  let color = $state(COLORS[0].value);
  let width = $state(WIDTHS[1].value);
  let canUndo = $state(false);
  let canRedo = $state(false);
  /** What went wrong, shown in the toolbar: most of it means lines may not be kept. */
  let message = $state('');

  let area: HTMLDivElement;
  let base: HTMLCanvasElement;
  let live: HTMLCanvasElement;

  // The lines and the view are not reactive: the canvas is drawn by hand
  // svelte-ignore state_referenced_locally
  let strokes: Stroke[] = initial;
  let past: Change[] = [];
  let future: Change[] = [];
  // svelte-ignore state_referenced_locally
  const picture = new LinePicture(initial);
  let view: View = { scale: 1, x: 0, y: 0 };
  /** The view is set from the memo once the size of the screen is known. */
  let placed = false;
  let dpr = 1;
  let rect: DOMRect;

  type Drag =
    | { kind: 'draw'; pointer: number; stroke: Stroke; start: number }
    | { kind: 'erase'; pointer: number; removed: Placed[] }
    | { kind: 'pan'; pointer: number; last: Point };
  let drag: Drag | null = null;
  const touches = new Map<number, Point>();
  let beforeTouch: View | null = null;
  /** A pen is on the screen or hovering over it; touches are then the hand holding it. */
  let penNear = false;

  // ---- drawing ----

  const context = (canvas: HTMLCanvasElement) => canvas.getContext('2d')!;

  const camera = (): Camera => ({ scale: view.scale * dpr, x: Math.round(view.x * dpr), y: Math.round(view.y * dpr) });
  const compose = () => picture.compose(context(base), camera());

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
    for (const canvas of [base, live]) {
      canvas.width = Math.round(rect.width * dpr);
      canvas.height = Math.round(rect.height * dpr);
    }
    if (!placed && rect.width > 0) {
      view = fit(contentOf(strokes), rect.width, rect.height);
      placed = true;
    }
    // Draw at once what fits in a frame, so that a small memo appears whole
    picture.work(camera(), base);
    compose();
    // Draw on the other canvas too: WebKitGTK shows its old picture, stretched, until something is drawn there
    const ctx = context(live);
    clear(ctx);
    if (drag?.kind === 'draw') {
      setView(ctx, view, dpr);
      drawSegments(ctx, drag.stroke, 0);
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

  /** A change the user made, already applied: it is saved and can be undone. */
  function remember(change: Change) {
    past.push(change);
    future = [];
    history();
    send(change);
  }

  function undo() {
    const change = past.pop();
    if (!change) return;
    const back = invert(change);
    apply(back);
    future.push(change);
    history();
    send(back);
  }

  function redo() {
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
      .finally(() => (sending = null));
    return sending;
  }

  function send(change: Change) {
    stale = true;
    unsent.push(change);
    void pump();
  }

  /** Wait until every change is in the file. Returns where the memo is saved, or `null` when that failed. */
  async function saved(wait: (id: string) => Promise<string>): Promise<string | null> {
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
    for (const change of unsent) next = applyChange(next, change);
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

  function down(e: PointerEvent) {
    if (closing) return;
    rect = area.getBoundingClientRect();
    const at = position(e);
    if (e.pointerType === 'touch') {
      if (penNear || drag) return;
      if (touches.size === 0) beforeTouch = view;
      touches.set(e.pointerId, at);
      area.setPointerCapture(e.pointerId);
      return;
    }
    if (e.pointerType === 'pen') penNear = true;
    if (touches.size > 0) {
      // The hand landed before the pen: put the page back
      touches.clear();
      if (beforeTouch) view = beforeTouch;
      compose();
    }
    if (drag) return;
    e.preventDefault();
    area.setPointerCapture(e.pointerId);
    const eraserEnd = e.pointerType === 'pen' && (e.buttons & (2 | 32)) !== 0;
    if (e.button === 1 || tool === 'move') {
      drag = { kind: 'pan', pointer: e.pointerId, last: at };
    } else if (tool === 'eraser' || eraserEnd) {
      drag = { kind: 'erase', pointer: e.pointerId, removed: erase([at]) };
    } else if (e.button === 0) {
      const stroke: Stroke = { id: newId(), color, width, time: Date.now(), points: [] };
      addPoint(stroke, e, e.timeStamp);
      drag = { kind: 'draw', pointer: e.pointerId, stroke, start: e.timeStamp };
      const ctx = context(live);
      setView(ctx, view, dpr);
      drawSegments(ctx, stroke, 0);
    }
  }

  function move(e: PointerEvent) {
    if (e.pointerType === 'pen') penNear = true;
    const touch = touches.get(e.pointerId);
    if (touch) {
      const at = position(e);
      const other = [...touches].find(([pointer]) => pointer !== e.pointerId)?.[1];
      view = other
        ? pinch(view, [touch, other], [at, other])
        : { ...view, x: view.x + at.x - touch.x, y: view.y + at.y - touch.y };
      touches.set(e.pointerId, at);
      schedule();
      return;
    }
    if (!drag || drag.pointer !== e.pointerId) return;
    const coalesced = e.getCoalescedEvents?.() ?? [];
    const events = coalesced.length > 0 ? coalesced : [e];
    if (drag.kind === 'draw') {
      const from = pointCount(drag.stroke);
      for (const each of events) addPoint(drag.stroke, each, drag.start);
      const ctx = context(live);
      setView(ctx, view, dpr);
      drawSegments(ctx, drag.stroke, from);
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
  function finish(done: Drag) {
    if (done.kind === 'draw') {
      const change = { add: [{ stroke: done.stroke, before: null }], remove: [] };
      apply(change);
      clear(context(live));
      remember(change);
    } else if (done.kind === 'erase' && done.removed.length > 0) {
      remember({ add: [], remove: done.removed });
    }
    schedule();
  }

  function up(e: PointerEvent) {
    if (touches.delete(e.pointerId)) return;
    if (!drag || drag.pointer !== e.pointerId) return;
    const done = drag;
    drag = null;
    finish(done);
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
    if (done.kind === 'draw') clear(context(live));
    else finish(done);
  }

  function leave(e: PointerEvent) {
    if (e.pointerType === 'pen' && !drag) penNear = false;
  }

  function wheel(e: WheelEvent) {
    e.preventDefault();
    if (e.ctrlKey) view = zoomAt(view, position(e), Math.exp(-e.deltaY * 0.002));
    else if (e.shiftKey) view = { ...view, x: view.x - e.deltaY };
    else view = { ...view, x: view.x - e.deltaX, y: view.y - e.deltaY };
    schedule();
  }

  function keys(e: KeyboardEvent) {
    if (!e.ctrlKey || drag) return;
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
      // The app may be closed from here without coming back to the memo
      else void saved(memos.flush).then((path) => (path ? savePicture(path) : undefined));
    };
    const focus = () => void check();
    void watchFile();
    document.addEventListener('visibilitychange', visibility);
    window.addEventListener('focus', focus);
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
      cancelAnimationFrame(frame);
      observer.disconnect();
      area.removeEventListener('wheel', wheel);
      document.removeEventListener('visibilitychange', visibility);
      window.removeEventListener('focus', focus);
      void unlisten.then((off) => off());
    };
  });
</script>

<svelte:window onkeydown={keys} />

<div class="screen">
  <div class={['toolbar', { failed: message }]}>
    <button class="btn" onclick={onback}>一覧</button>
    <div class="group">
      <button class={['btn', { primary: tool === 'pen' }]} onclick={() => (tool = 'pen')}>ペン</button>
      <button class={['btn', { primary: tool === 'eraser' }]} onclick={() => (tool = 'eraser')}>消しゴム</button> <!-- check-typos:ignore (the eraser) -->
      <button class={['btn', { primary: tool === 'move' }]} onclick={() => (tool = 'move')}>移動</button>
    </div>
    <div class="group">
      {#each COLORS as c (c.value)}
        <button class={['btn', 'swatch', { chosen: color === c.value }]} title={c.name} aria-label={c.name} onclick={() => (color = c.value)}>
          <span style:background={c.value}></span>
        </button>
      {/each}
    </div>
    <div class="group">
      {#each WIDTHS as w (w.value)}
        <button class={['btn', { primary: width === w.value }]} onclick={() => (width = w.value)}>{w.name}</button>
      {/each}
    </div>
    <div class="group">
      <button class="btn" disabled={!canUndo} onclick={undo}>元に戻す</button>
      <button class="btn" disabled={!canRedo} onclick={redo}>やり直し</button>
    </div>
    <ReloadButton onreload={reload} />
    {#if message}
      <div role="alert"><StatusLine kind="error" icon={TriangleAlert} class="failure">{message}</StatusLine></div>
    {/if}
  </div>
  <div
    class="paper"
    bind:this={area}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={cancel}
    onpointerleave={leave}
    oncontextmenu={(e) => e.preventDefault()}
    role="application"
    aria-label="手書き"
  >
    <canvas bind:this={base}></canvas>
    <canvas bind:this={live}></canvas>
  </div>
</div>

<style>
  .paper {
    position: relative;
    flex: 1;
    min-height: 0;
    background: var(--paper);
    touch-action: none;
    cursor: crosshair;
  }

  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }

  .swatch span {
    display: block;
    width: 16px;
    height: 16px;
    border-radius: var(--radius-pill);
  }

  .toolbar.failed {
    background: color-mix(in srgb, var(--danger) 14%, transparent);
  }

  .toolbar :global(.failure) {
    margin: 0;
    font-weight: 600;
  }

  .swatch.chosen {
    outline: 2px solid var(--accent);
  }
</style>
