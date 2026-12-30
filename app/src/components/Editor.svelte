<script lang="ts">
  import { onMount } from 'svelte';
  import { STRIDE, hits, pointCount, widthAt, type Stroke } from '../lib/model';
  import { pinch, toWorld, zoomAt, type Point, type View } from '../lib/view';
  import { clear, drawSegments, setView, thumbnail } from '../lib/render';
  import { LinePicture, type Camera } from '../lib/picture';
  import { sampleStrokes } from '../lib/sample';
  import { ink, isAndroid, isWindows, memos, perf } from '../lib/native';
  import type { WriteEntry } from '../lib/report';

  let {
    id,
    initial,
    openedAt,
    onback,
    onclosed,
  }: {
    id: string;
    initial: Stroke[];
    openedAt: number;
    /** Ask to go back to the list, which ends in `close()`. */
    onback: () => void;
    onclosed: () => void;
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
  /** How far ahead the next points are guessed, ms. */
  const AHEAD_MS = 16;
  const INPUT_NAMES: Record<string, string> = { pen: 'ペン', touch: '指', mouse: 'マウス' };

  let tool = $state<'pen' | 'eraser' | 'move'>('pen');
  let color = $state(COLORS[0].value);
  let width = $state(WIDTHS[1].value);
  let pressure = $state(true);
  let predict = $state(false);
  /** Windows draws the tip of the line itself, ahead of the page (delegated ink). */
  let assist = $state(false);
  type Presenter = { updateInkTrailStartPoint(e: PointerEvent, style: { color: string; diameter: number }): void };
  let presenter = $state.raw<Presenter | null>(null);
  let line = $state<'web' | 'native'>('web');
  let canUndo = $state(false);
  let canRedo = $state(false);
  let status = $state('');

  let area: HTMLDivElement;
  let base: HTMLCanvasElement;
  let live: HTMLCanvasElement;
  let ahead: HTMLCanvasElement;

  // The lines and the view are not reactive: the canvas is drawn by hand
  // svelte-ignore state_referenced_locally
  let strokes: Stroke[] = initial;
  /** Lines added and removed at one time. `strokes` stays in the order the lines were written, that of their ids. */
  type Change = { add: Stroke[]; remove: Stroke[] };
  let past: Change[] = [];
  let future: Change[] = [];
  // svelte-ignore state_referenced_locally
  const picture = new LinePicture(initial);
  let view: View = { scale: 1, x: 0, y: 0 };
  let dpr = 1;
  let rect: DOMRect;
  // svelte-ignore state_referenced_locally
  let kept = initial.length > 0;
  let nextId = Date.now();

  type Drag =
    | { kind: 'draw'; pointer: number; stroke: Stroke; start: number }
    | { kind: 'erase'; pointer: number; removed: Stroke[] }
    | { kind: 'pan'; pointer: number; last: Point };
  let drag: Drag | null = null;
  const touches = new Map<number, Point>();
  let beforeTouch: View | null = null;
  /** A pen is on the screen or hovering over it; touches are then the hand holding it. */
  let penNear = false;

  // ---- measurement ----

  type Stats = Omit<WriteEntry, 'type' | 'line' | 'predict' | 'pressure' | 'memoStrokes'>;
  const emptyStats = (): Stats => ({
    inputs: [],
    pressureMin: 1,
    pressureMax: 0,
    strokes: 0,
    rates: [],
    handler: [],
    redraw: [],
    frames: [],
    sharp: [],
  });
  let stats = emptyStats();
  /** The settings the collected values belong to. */
  let measured = { line: 'web' as 'web' | 'native', predict: false, pressure: true };
  let statsTimer: ReturnType<typeof setTimeout> | undefined;

  function flushStats() {
    clearTimeout(statsTimer);
    if (stats.strokes > 0 || stats.frames.length > 0) {
      void perf.log({ type: 'write', ...measured, ...stats, memoStrokes: strokes.length });
      stats = emptyStats();
    }
  }

  function flushStatsLater() {
    clearTimeout(statsTimer);
    statsTimer = setTimeout(flushStats, 1000);
  }

  function noteLine(stroke: Stroke, input: string, ms: number) {
    const points = pointCount(stroke);
    stats.strokes++;
    if (!stats.inputs.includes(input)) stats.inputs.push(input);
    for (let i = 2; i < stroke.points.length; i += STRIDE) {
      const p = Math.round(stroke.points[i] * 100) / 100;
      stats.pressureMin = Math.min(stats.pressureMin, p);
      stats.pressureMax = Math.max(stats.pressureMax, p);
    }
    const rate = ms > 100 ? Math.round((points * 1000) / ms) : 0;
    if (rate) stats.rates.push(rate);
    const last = stroke.points[stroke.points.length - 2];
    status = `入力: ${input}　筆圧: ${last.toFixed(2)}${rate ? `　受信: ${rate} 回/秒` : ''}　線: ${strokes.length} 本`;
    flushStatsLater();
  }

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
  let moved = false;
  /** When the view last changed, until the picture is sharp again. */
  let movedAt = 0;

  function schedule() {
    if (!frame) frame = requestAnimationFrame(tick);
  }

  function tick(time: number) {
    frame = 0;
    const interval = time - lastTick;
    lastTick = time;
    // The time between two frames of one movement, not the pause between two movements
    if (moved && interval < 200) stats.frames.push(interval);
    if (worked) picture.tune(interval, displayMs);
    if (interval > 4) displayMs = Math.min(displayMs, interval);
    moved = false;
    const start = performance.now();
    // Not while a line is being written: drawing the picture would delay it
    const writing = drag?.kind === 'draw';
    worked = !writing && picture.work(camera(), base);
    compose();
    stats.redraw.push(performance.now() - start);
    if (worked) schedule();
    else if (movedAt && !writing) {
      stats.sharp.push(performance.now() - movedAt);
      movedAt = 0;
    }
  }

  /** The view changed: show it in the next frame. */
  function redrawSoon() {
    moved = true;
    movedAt = performance.now();
    schedule();
  }

  function resize() {
    rect = area.getBoundingClientRect();
    dpr = window.devicePixelRatio;
    for (const canvas of [base, live, ahead]) {
      canvas.width = Math.round(rect.width * dpr);
      canvas.height = Math.round(rect.height * dpr);
    }
    // Draw at once what fits in a frame, so that a small memo appears whole
    picture.work(camera(), base);
    compose();
    schedule();
    configureInk();
  }

  // ---- changes, undo and saving ----

  /** Add and remove lines, and show it. */
  function commit({ add, remove }: Change) {
    const last = strokes[strokes.length - 1]?.id ?? -Infinity;
    const appended = remove.length === 0 && add.every((s) => s.id > last);
    if (remove.length > 0) {
      const gone = new Set(remove);
      strokes = strokes.filter((s) => !gone.has(s));
    }
    if (appended) strokes = strokes.concat(add);
    else if (add.length > 0) strokes = strokes.concat(add).sort((a, b) => a.id - b.id);
    picture.update(strokes, remove.concat(add), appended);
    compose();
    schedule();
  }

  /** A change the user made: it can be undone. */
  function remember(change: Change) {
    past.push(change);
    future = [];
    changed(change);
  }

  function add(added: Stroke[]) {
    const change = { add: added, remove: [] };
    commit(change);
    remember(change);
  }

  function undo() {
    const change = past.pop();
    if (!change) return;
    const back = { add: change.remove, remove: change.add };
    commit(back);
    future.push(change);
    changed(back);
  }

  function redo() {
    const change = future.pop();
    if (!change) return;
    commit(change);
    past.push(change);
    changed(change);
  }

  function changed(change: Change) {
    canUndo = past.length > 0;
    canRedo = future.length > 0;
    pictureStale = true;
    pending.push(change);
    save();
  }

  let pending: Change[] = [];
  let saving: Promise<void> = Promise.resolve();
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  let unsaved = false;
  let pictureStale = false;
  function save() {
    unsaved = true;
    clearTimeout(saveTimer);
    // Not while the next line is being written
    saveTimer = setTimeout(() => void write(null), 500);
  }

  /** Save what changed: only that, so that a large memo takes no longer than a small one. */
  function write(thumb: string | null): Promise<void> {
    clearTimeout(saveTimer);
    unsaved = false;
    // A blank page that was never written on is not kept
    if (strokes.length === 0 && !kept) return saving;
    const changes = pending;
    pending = [];
    if (thumb) pictureStale = false;
    let send: () => Promise<void>;
    if (kept) {
      const lines = changes.map((c) => JSON.stringify({ add: c.add, remove: c.remove.map((s) => s.id) }));
      send = () => memos.append(id, lines.join('\n') || null, thumb);
    } else {
      // The first save of a new memo holds the whole of it
      kept = true;
      const data = JSON.stringify({ strokes });
      send = () => memos.save(id, data, thumb);
    }
    // One after another, in the order of the changes
    saving = saving.then(send).catch((error) => void (status = String(error)));
    return saving;
  }

  let closing = false;
  /** Save, with the picture for the list, and then leave. */
  export async function close() {
    if (closing) return;
    closing = true;
    flushStats();
    if (isAndroid) await ink.configure({ ...inkConfig(), enabled: false });
    await write(pictureStale ? thumbnail(strokes) : null);
    onclosed();
  }

  // ---- the Android front-buffer pen ----

  function inkConfig() {
    return {
      enabled: line === 'native' && tool === 'pen',
      color,
      size: width * view.scale * dpr,
      pressure,
      left: rect.left * dpr,
      top: rect.top * dpr,
      right: rect.right * dpr,
      bottom: rect.bottom * dpr,
    };
  }

  function configureInk() {
    if (isAndroid && rect) void ink.configure(inkConfig());
  }

  /** A line the native pen finished: x, y (px of the web view), pressure, ms for each point. */
  function nativeStroke(done: { token: number; points: number[] }) {
    const stroke: Stroke = { id: nextId++, color, width, pressure, points: [] };
    for (let i = 0; i < done.points.length; i += STRIDE) {
      const at = toWorld(view, { x: done.points[i] / dpr - rect.left, y: done.points[i + 1] / dpr - rect.top });
      stroke.points.push(at.x, at.y, done.points[i + 2], done.points[i + 3]);
    }
    add([stroke]);
    noteLine(stroke, 'ペン', done.points[done.points.length - 1]);
    // Take the native line away only after this one is on the screen
    requestAnimationFrame(() => requestAnimationFrame(() => void ink.remove(done.token)));
  }

  // ---- input ----

  const position = (e: MouseEvent): Point => ({ x: e.clientX - rect.left, y: e.clientY - rect.top });

  function addPoint(stroke: Stroke, e: PointerEvent, start: number) {
    const at = toWorld(view, position(e));
    stroke.points.push(at.x, at.y, e.pressure, Math.max(0, e.timeStamp - start));
  }

  /** Remove the lines the eraser touched at any of the points. Returns them. */
  function erase(at: Point[]): Stroke[] {
    const radius = ERASER_RADIUS / view.scale;
    const world = at.map((p) => toWorld(view, p));
    const hit = strokes.filter((s) => world.some((p) => hits(s, p.x, p.y, radius)));
    if (hit.length > 0) commit({ add: [], remove: hit });
    return hit;
  }

  /** Draw where the line will probably be by the time it is on the screen. */
  function drawAhead(stroke: Stroke, e: PointerEvent) {
    const ctx = context(ahead);
    clear(ctx);
    const p = stroke.points;
    const n = p.length;
    if (n < STRIDE * 3) return;
    const points = p.slice(n - STRIDE);
    const predicted = e.getPredictedEvents?.() ?? [];
    if (predicted.length > 0) {
      for (const next of predicted) {
        const at = toWorld(view, position(next));
        points.push(at.x, at.y, e.pressure, 0);
      }
    } else {
      const from = n - STRIDE * 3;
      const ms = p[n - 1] - p[from + 3];
      if (ms <= 0) return;
      const k = AHEAD_MS / ms;
      points.push(p[n - 4] + (p[n - 4] - p[from]) * k, p[n - 3] + (p[n - 3] - p[from + 1]) * k, p[n - 2], 0);
    }
    setView(ctx, view, dpr);
    drawSegments(ctx, { ...stroke, points }, 1);
  }

  function down(e: PointerEvent) {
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
    clearTimeout(saveTimer);
    area.setPointerCapture(e.pointerId);
    const eraserEnd = e.pointerType === 'pen' && (e.buttons & (2 | 32)) !== 0;
    if (e.button === 1 || tool === 'move') {
      drag = { kind: 'pan', pointer: e.pointerId, last: at };
    } else if (tool === 'eraser' || eraserEnd) {
      drag = { kind: 'erase', pointer: e.pointerId, removed: erase([at]) };
    } else if (e.button === 0) {
      const stroke: Stroke = { id: nextId++, color, width, pressure, points: [] };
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
      redrawSoon();
      return;
    }
    if (!drag || drag.pointer !== e.pointerId) return;
    const start = performance.now();
    const coalesced = e.getCoalescedEvents?.() ?? [];
    const events = coalesced.length > 0 ? coalesced : [e];
    if (drag.kind === 'draw') {
      const from = pointCount(drag.stroke);
      for (const each of events) addPoint(drag.stroke, each, drag.start);
      const ctx = context(live);
      setView(ctx, view, dpr);
      drawSegments(ctx, drag.stroke, from);
      if (predict) drawAhead(drag.stroke, e);
      if (assist) {
        const diameter = Math.max(1, widthAt(width, pressure, e.pressure) * view.scale);
        presenter?.updateInkTrailStartPoint(e, { color, diameter });
      }
      stats.handler.push(performance.now() - start);
    } else if (drag.kind === 'erase') {
      drag.removed.push(...erase(events.map(position)));
    } else {
      const at = position(e);
      view = { ...view, x: view.x + at.x - drag.last.x, y: view.y + at.y - drag.last.y };
      drag.last = at;
      redrawSoon();
    }
  }

  function up(e: PointerEvent) {
    if (touches.delete(e.pointerId)) {
      if (touches.size === 0) {
        configureInk();
        flushStatsLater();
      }
      return;
    }
    if (!drag || drag.pointer !== e.pointerId) return;
    const done = drag;
    drag = null;
    if (done.kind === 'draw') {
      add([done.stroke]);
      clear(context(live));
      clear(context(ahead));
      noteLine(done.stroke, INPUT_NAMES[e.pointerType] ?? e.pointerType, e.timeStamp - done.start);
    } else if (done.kind === 'erase') {
      if (done.removed.length > 0) remember({ add: [], remove: done.removed });
    } else {
      configureInk();
      flushStatsLater();
    }
    if (unsaved) save();
    schedule();
  }

  function cancel(e: PointerEvent) {
    if (touches.delete(e.pointerId)) {
      // Taken away (the native pen landed, or the system saw a palm): put the page back
      if (beforeTouch) view = beforeTouch;
      compose();
      schedule();
      configureInk();
      return;
    }
    if (drag?.pointer !== e.pointerId) return;
    const done = drag;
    drag = null;
    clear(context(live));
    clear(context(ahead));
    if (done.kind === 'erase' && done.removed.length > 0) remember({ add: [], remove: done.removed });
    if (unsaved) save();
    schedule();
  }

  function leave(e: PointerEvent) {
    if (e.pointerType === 'pen' && !drag) penNear = false;
  }

  function wheel(e: WheelEvent) {
    e.preventDefault();
    if (e.ctrlKey) view = zoomAt(view, position(e), Math.exp(-e.deltaY * 0.002));
    else if (e.shiftKey) view = { ...view, x: view.x - e.deltaY };
    else view = { ...view, x: view.x - e.deltaX, y: view.y - e.deltaY };
    redrawSoon();
    configureInk();
    flushStatsLater();
  }

  function keys(e: KeyboardEvent) {
    if (!e.ctrlKey) return;
    if (e.key === 'z' && !e.shiftKey) undo();
    else if (e.key === 'y' || (e.key === 'Z' && e.shiftKey)) redo();
    else return;
    e.preventDefault();
  }

  function load() {
    const top = toWorld(view, { x: 40, y: 40 });
    add(sampleStrokes(3000, strokes.length + 1, top.x, top.y).map((s) => ({ ...s, id: nextId++ })));
    status = `線: ${strokes.length} 本`;
  }

  $effect(() => {
    const next = { line, predict, pressure };
    flushStats();
    measured = next;
  });

  $effect(() => {
    void [line, tool, color, width, pressure];
    configureInk();
  });

  onMount(() => {
    // Fires once right away, which sizes the canvases and draws the memo
    const observer = new ResizeObserver(resize);
    observer.observe(area);
    rect = area.getBoundingClientRect();
    const inkApi = (navigator as { ink?: { requestPresenter(o: { presentationArea: Element }): Promise<Presenter> } }).ink;
    if (isWindows) void inkApi?.requestPresenter({ presentationArea: area }).then((p) => (presenter = p));
    area.addEventListener('wheel', wheel, { passive: false });
    const hidden = () => {
      if (document.visibilityState !== 'hidden') return;
      flushStats();
      // With the picture for the list: the app may be closed from here without coming back to the memo
      if (unsaved || pictureStale) void write(pictureStale ? thumbnail(strokes) : null);
    };
    document.addEventListener('visibilitychange', hidden);
    const global = window as unknown as { __hastrokInk?: typeof nativeStroke };
    global.__hastrokInk = nativeStroke;
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        void perf.log({ type: 'open', readyMs: Math.round(performance.now() - openedAt), strokes: strokes.length });
      }),
    );
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      area.removeEventListener('wheel', wheel);
      document.removeEventListener('visibilitychange', hidden);
      delete global.__hastrokInk;
    };
  });
</script>

<svelte:window onkeydown={keys} />

<div class="screen">
  <div class="bar">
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
    <span class="spacer"></span>
    {#if isAndroid}
      <div class="group">
        <button class={['btn', { primary: line === 'web' }]} onclick={() => (line = 'web')}>画面の線</button>
        <button class={['btn', { primary: line === 'native' }]} onclick={() => (line = 'native')}>ネイティブの線</button>
      </div>
    {/if}
    <button class={['btn', { primary: pressure }]} aria-pressed={pressure} onclick={() => (pressure = !pressure)}>筆圧</button>
    {#if line === 'web'}
      <button class={['btn', { primary: predict }]} aria-pressed={predict} onclick={() => (predict = !predict)}>先読み</button>
      {#if presenter}
        <button class={['btn', { primary: assist }]} aria-pressed={assist} onclick={() => (assist = !assist)}>OS の補助</button>
      {/if}
    {/if}
    <button class="btn" onclick={load}>線を 3000 本追加</button>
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
    <canvas bind:this={ahead}></canvas>
  </div>
  <div class="status">{status}</div>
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

  .swatch.chosen {
    outline: 2px solid var(--accent);
  }

  .status {
    min-height: 1.5em;
    padding: var(--space-1) var(--space-4);
    font-size: var(--fs-sm);
    color: var(--text-muted);
    border-top: 1px solid var(--border);
  }
</style>
