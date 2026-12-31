// The squares under the lines. They are drawn on their own canvas: the lines' canvases are clear between the lines.

import type { View } from './view';

/** The side of a square, world units. */
export const GRID = 24;

/** How strong the squares are shown: they fade away as they get too small to tell apart. */
export const gridStrength = (scale: number) => Math.min(1, Math.max(0, (GRID * scale - 3) / 12));

/** Where the lines of the squares are along one side, device px: from `offset` on, every `gap`, up to `length`. */
export function gridLines(offset: number, gap: number, length: number): number[] {
  const lines: number[] = [];
  // Counted from the first one, so that rounding does not add up
  const first = ((offset % gap) + gap) % gap;
  for (let i = 0; first + i * gap < length; i++) lines.push(Math.round(first + i * gap));
  return lines;
}

/** Draw the squares on a canvas of the paper's size. */
export function drawGrid(ctx: CanvasRenderingContext2D, view: View, dpr: number, color: string): void {
  const { width, height } = ctx.canvas;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, width, height);
  const strength = gridStrength(view.scale);
  if (strength === 0) return;
  const gap = GRID * view.scale * dpr;
  const thick = Math.max(1, Math.round(dpr));
  const before = Math.floor(thick / 2);
  ctx.globalAlpha = strength;
  ctx.fillStyle = color;
  // Placed as the lines' picture is, in whole device px
  for (const x of gridLines(Math.round(view.x * dpr), gap, width)) ctx.fillRect(x - before, 0, thick, height);
  for (const y of gridLines(Math.round(view.y * dpr), gap, height)) ctx.fillRect(0, y - before, width, thick);
  ctx.globalAlpha = 1;
}
