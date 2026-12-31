// The picture of the finished lines, kept as tiles: moving the view copies tiles instead of drawing the lines
// again, and tiles that are missing are drawn a little in each frame, so that the screen stays responsive
// however many lines there are.

import { bounds, overlaps, pointCount, union, type Box, type Stroke } from './model';
import { detailLevel, drawStrokes } from './render';

/** The side of a tile, device px. */
const SIZE = 512;
// The work of a frame, counted in points of the lines drawn; it follows the time the frames take
const FIRST_BUDGET = 50_000;
const MIN_BUDGET = 2_000;
const MAX_BUDGET = 500_000;

/** Device px: screen = world * scale + (x, y). x and y are whole numbers, so that tiles are copied as they are. */
export type Camera = { scale: number; x: number; y: number };

type Size = { width: number; height: number };
type Job = { canvas: HTMLCanvasElement; next: number };
/** `done` is shown; `job` is the drawing that will replace it. */
type Tile = { tx: number; ty: number; done: HTMLCanvasElement | null; job: Job | null };
/** `whole` once it has covered the screen. */
type Layer = { scale: number; tiles: Map<string, Tile>; whole: boolean };

function newJob(): Job {
  const canvas = document.createElement('canvas');
  canvas.width = SIZE;
  canvas.height = SIZE;
  return { canvas, next: 0 };
}

/** The part of the world a tile shows. */
function areaOf(tile: Tile, scale: number): Box {
  return {
    minX: (tile.tx * SIZE) / scale,
    minY: (tile.ty * SIZE) / scale,
    maxX: ((tile.tx + 1) * SIZE) / scale,
    maxY: ((tile.ty + 1) * SIZE) / scale,
  };
}

function worldContext(canvas: HTMLCanvasElement, tile: Tile, scale: number): CanvasRenderingContext2D {
  const ctx = canvas.getContext('2d')!;
  ctx.setTransform(scale, 0, 0, scale, -tile.tx * SIZE, -tile.ty * SIZE);
  return ctx;
}

/** The tiles on the screen, the middle one first. */
function onScreen(camera: Camera, screen: Size): [number, number][] {
  const found: [number, number][] = [];
  const first = { x: Math.floor(-camera.x / SIZE), y: Math.floor(-camera.y / SIZE) };
  const last = {
    x: Math.floor((screen.width - 1 - camera.x) / SIZE),
    y: Math.floor((screen.height - 1 - camera.y) / SIZE),
  };
  for (let ty = first.y; ty <= last.y; ty++) {
    for (let tx = first.x; tx <= last.x; tx++) found.push([tx, ty]);
  }
  const middle = { x: (screen.width / 2 - camera.x) / SIZE - 0.5, y: (screen.height / 2 - camera.y) / SIZE - 0.5 };
  const far = ([tx, ty]: [number, number]) => Math.hypot(tx - middle.x, ty - middle.y);
  return found.sort((a, b) => far(a) - far(b));
}

/** How much drawing the lines that touch `area` takes. */
function cost(strokes: Stroke[], area: Box): number {
  let points = 0;
  for (const s of strokes) if (overlaps(bounds(s), area)) points += pointCount(s);
  return points;
}

export class LinePicture {
  private strokes: Stroke[];
  /** The tiles of the zoom being shown. */
  private layer: Layer | null = null;
  /** Those of the last zoom that covered the screen, shown scaled while the new ones are being drawn. */
  private older: Layer | null = null;
  /** Lines added while the picture was incomplete, drawn on top until it is complete. */
  private fresh: Stroke[] = [];
  private lastScale = 0;
  private budget = FIRST_BUDGET;
  /** The lines are drawn for a dark paper. */
  private dark = false;

  constructor(strokes: Stroke[]) {
    this.strokes = strokes;
  }

  /** Draw for a dark or a light paper from now on: what is drawn for the other is dropped. */
  setDark(dark: boolean): void {
    if (dark === this.dark) return;
    this.dark = dark;
    this.layer = this.older = null;
    this.fresh = [];
  }

  /** Put on the canvas what there is for `camera` now. */
  compose(ctx: CanvasRenderingContext2D, camera: Camera): void {
    const screen = ctx.canvas;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, screen.width, screen.height);
    const complete = this.complete(camera, screen);
    if (!complete && this.older) this.paint(ctx, this.older, camera);
    if (this.layer) this.paint(ctx, this.layer, camera);
    if (!complete && this.fresh.length > 0) {
      ctx.setTransform(camera.scale, 0, 0, camera.scale, camera.x, camera.y);
      const visible = {
        minX: -camera.x / camera.scale,
        minY: -camera.y / camera.scale,
        maxX: (screen.width - camera.x) / camera.scale,
        maxY: (screen.height - camera.y) / camera.scale,
      };
      drawStrokes(ctx, this.fresh, visible, detailLevel(camera.scale), this.dark);
    }
  }

  /** Draw some more of the tiles the screen lacks. True while some are still lacking. */
  work(camera: Camera, screen: Size): boolean {
    if (this.layer && this.layer.scale !== camera.scale) {
      // While the zoom is changing, show what there is; draw anew once it holds still for a frame
      if (camera.scale !== this.lastScale) {
        this.lastScale = camera.scale;
        return true;
      }
      // One left unfinished does not take the place of one that covers more of the screen
      if (this.layer.whole || !this.older) this.older = this.layer;
      this.layer = null;
    }
    this.lastScale = camera.scale;
    this.layer ??= { scale: camera.scale, tiles: new Map(), whole: false };
    this.forget(camera, screen);
    let left = this.budget;
    for (const [tx, ty] of onScreen(camera, screen)) {
      const key = `${tx},${ty}`;
      let tile = this.layer.tiles.get(key);
      if (!tile) {
        tile = { tx, ty, done: null, job: null };
        this.layer.tiles.set(key, tile);
      }
      if (tile.done && !tile.job) continue;
      tile.job ??= newJob();
      left = this.draw(tile, this.layer.scale, left);
      if (left <= 0) return true;
    }
    this.layer.whole = true;
    this.older = null;
    this.fresh = [];
    return false;
  }

  /** Less work in a frame when the last one was late, more when it was on time. */
  tune(frameMs: number, displayMs: number): void {
    this.budget =
      frameMs > displayMs * 1.5 ? Math.max(MIN_BUDGET, this.budget / 2) : Math.min(MAX_BUDGET, this.budget * 1.5);
  }

  /**
   * The lines are now `strokes`: `changed` were added or removed. `appended` when they were only added on top
   * of the others.
   */
  update(strokes: Stroke[], changed: Stroke[], appended: boolean): void {
    this.strokes = strokes;
    if (changed.length === 0) return;
    const area = changed.map(bounds).reduce(union);
    for (const layer of [this.older, this.layer]) {
      if (!layer) continue;
      for (const [key, tile] of layer.tiles) {
        // A drawing in progress goes on when lines were only added; else its place in the lines is lost
        if (tile.job && !appended) tile.job = newJob();
        if (!tile.done || !overlaps(area, areaOf(tile, layer.scale))) continue;
        if (this.patch(tile, layer.scale, area, appended ? changed : null)) continue;
        // Too much for one frame: draw the tile again over the next ones. Old tiles are only dropped
        if (layer === this.older) layer.tiles.delete(key);
        else tile.job = newJob();
      }
    }
    if (appended) this.fresh.push(...changed);
    else {
      const present = new Set(strokes);
      this.fresh = this.fresh.filter((s) => present.has(s));
    }
  }

  /** Draw a change into a finished tile, unless that is more than the work of a frame. */
  private patch(tile: Tile, scale: number, area: Box, added: Stroke[] | null): boolean {
    const own = areaOf(tile, scale);
    if (added) {
      if (cost(added, own) > this.budget) return false;
      drawStrokes(worldContext(tile.done!, tile, scale), added, own, detailLevel(scale), this.dark);
      return true;
    }
    // Clear the changed part, in whole pixels, and draw the lines that touch it
    const left = Math.max(0, Math.floor(area.minX * scale - tile.tx * SIZE) - 1);
    const top = Math.max(0, Math.floor(area.minY * scale - tile.ty * SIZE) - 1);
    const right = Math.min(SIZE, Math.ceil(area.maxX * scale - tile.tx * SIZE) + 1);
    const bottom = Math.min(SIZE, Math.ceil(area.maxY * scale - tile.ty * SIZE) + 1);
    const part = {
      minX: (tile.tx * SIZE + left) / scale,
      minY: (tile.ty * SIZE + top) / scale,
      maxX: (tile.tx * SIZE + right) / scale,
      maxY: (tile.ty * SIZE + bottom) / scale,
    };
    if (cost(this.strokes, part) > this.budget) return false;
    const ctx = tile.done!.getContext('2d')!;
    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.beginPath();
    ctx.rect(left, top, right - left, bottom - top);
    ctx.clip();
    ctx.clearRect(left, top, right - left, bottom - top);
    drawStrokes(worldContext(tile.done!, tile, scale), this.strokes, part, detailLevel(scale), this.dark);
    ctx.restore();
    return true;
  }

  /** Go on with a tile's drawing for `left` points. Returns what is left of them. */
  private draw(tile: Tile, scale: number, left: number): number {
    const job = tile.job!;
    const area = areaOf(tile, scale);
    const batch: Stroke[] = [];
    for (; job.next < this.strokes.length && left > 0; job.next++) {
      const s = this.strokes[job.next];
      if (!overlaps(bounds(s), area)) continue;
      batch.push(s);
      left -= pointCount(s);
    }
    drawStrokes(worldContext(job.canvas, tile, scale), batch, area, detailLevel(scale), this.dark);
    if (job.next >= this.strokes.length) {
      tile.done = job.canvas;
      tile.job = null;
    }
    return left;
  }

  private complete(camera: Camera, screen: Size): boolean {
    if (this.layer?.scale !== camera.scale) return false;
    return onScreen(camera, screen).every(([tx, ty]) => {
      const tile = this.layer!.tiles.get(`${tx},${ty}`);
      return tile?.done != null && !tile.job;
    });
  }

  private paint(ctx: CanvasRenderingContext2D, layer: Layer, camera: Camera): void {
    const k = camera.scale / layer.scale;
    const side = SIZE * k;
    for (const tile of layer.tiles.values()) {
      if (!tile.done) continue;
      const x = camera.x + tile.tx * side;
      const y = camera.y + tile.ty * side;
      if (x + side <= 0 || y + side <= 0 || x >= ctx.canvas.width || y >= ctx.canvas.height) continue;
      // At its own zoom a tile replaces what is under it, so that no line is drawn twice
      if (k === 1) ctx.clearRect(x, y, side, side);
      ctx.drawImage(tile.done, x, y, side, side);
    }
  }

  /** Free the tiles away from the screen, one tile around it kept for moving. */
  private forget(camera: Camera, screen: Size): void {
    const around = { width: screen.width + SIZE * 2, height: screen.height + SIZE * 2 };
    const keep = new Set(
      onScreen({ ...camera, x: camera.x + SIZE, y: camera.y + SIZE }, around).map(([tx, ty]) => `${tx},${ty}`),
    );
    for (const key of this.layer!.tiles.keys()) if (!keep.has(key)) this.layer!.tiles.delete(key);
  }
}
