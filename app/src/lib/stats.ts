export type Summary = { count: number; median: number; p95: number; max: number };

/** Median, 95th percentile and maximum, rounded to 0.1. */
export function summarize(values: number[]): Summary {
  if (values.length === 0) return { count: 0, median: 0, p95: 0, max: 0 };
  const sorted = [...values].sort((a, b) => a - b);
  const at = (q: number) => sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))];
  const round = (v: number) => Math.round(v * 10) / 10;
  return { count: sorted.length, median: round(at(0.5)), p95: round(at(0.95)), max: round(sorted[sorted.length - 1]) };
}
