// Oscilloscope CSV exports: Rigol, Siglent, Tektronix, Keysight, and plain
// `time,ch1,ch2` files. They all end in a block of number columns, so find
// that block from the bottom up, then read names and units from the rows above.

export interface Trace {
  name: string;
  unit: string;
  y: Float64Array;
}

export interface ScopeCapture {
  /** Seconds. */
  t: Float64Array;
  traces: Trace[];
}

const isNum = (s: string | undefined) => !!s && s.trim() !== "" && Number.isFinite(Number(s));

function split(text: string): string[][] {
  const lines = text.replace(/^﻿/, "").split(/\r?\n/);
  while (lines.length && !lines[lines.length - 1].trim()) lines.pop();
  const last = lines[lines.length - 1] ?? "";
  const delim = last.includes("\t") ? "\t" : last.includes(";") ? ";" : ",";
  // Decimal commas ("0,5;1,2") come with semicolons or tabs.
  const decimalComma = delim !== "," && /\d,\d/.test(last) && !last.includes(".");
  return lines.map((l) =>
    l.split(delim).map((c) => {
      const v = c.trim().replace(/^"|"$/g, "").trim();
      return decimalComma && /^[-+]?\d+,\d+(e[-+]?\d+)?$/i.test(v) ? v.replace(",", ".") : v;
    }),
  );
}

const UNIT: [RegExp, string][] = [
  [/^(v|volts?)$/i, "V"],
  [/^(a|amps?|ampere)$/i, "A"],
  [/^(w|watts?)$/i, "W"],
  [/^(s|sec|seconds?)$/i, "s"],
  [/^(ms|µs|us|ns)$/i, ""],
];

function unitOf(s: string): string {
  // "CH1(V)", "Volt", "Time (ms)"
  const inner = s.match(/[([]\s*([^)\]]+)\s*[)\]]/)?.[1] ?? s;
  return UNIT.find(([re]) => re.test(inner.trim()))?.[1] ?? "";
}

function timeScale(s: string): number {
  const u = (s.match(/[([]\s*([^)\]]+)\s*[)\]]/)?.[1] ?? s).trim().toLowerCase();
  return { ms: 1e-3, us: 1e-6, "µs": 1e-6, ns: 1e-9 }[u] ?? 1;
}

export function parseScope(text: string): ScopeCapture {
  const rows = split(text);
  const last = rows[rows.length - 1] ?? [];
  // Columns that are numbers on the last row, and on (nearly) every row above.
  let cols = last.map((_, i) => i).filter((i) => isNum(last[i]));
  let first = rows.length - 1;
  while (first > 0 && cols.every((c) => isNum(rows[first - 1][c]))) first--;
  if (cols.length < 2) throw new Error("no block of time and voltage columns found");

  const head = rows.slice(0, first);
  const above = (c: number) => head.map((r) => r[c] ?? "").filter((v) => v && !isNum(v));
  const n = rows.length - first;
  if (n < 2) throw new Error("the capture has fewer than two samples");
  const column = (c: number) => Float64Array.from({ length: n }, (_, i) => Number(rows[first + i][c]));

  let t = column(cols[0]);
  const tHead = above(cols[0]);
  // Rigol: a running sample number, with start time and step in the header.
  if (tHead.some((h) => /^(sequence|x)$/i.test(h)) && t[0] === 0 && t[1] === 1) {
    const names = head.find((r) => r.some((c) => /^increment$/i.test(c)));
    const values = names && head[head.indexOf(names) + 1];
    const at = (re: RegExp) => Number(values?.[names?.findIndex((c) => re.test(c)) ?? -1]);
    const [start, step] = [at(/^start$/i), at(/^increment$/i)];
    if (Number.isFinite(step) && step > 0) t = t.map((i) => (Number.isFinite(start) ? start : 0) + i * step);
  } else {
    const k = timeScale(tHead[tHead.length - 1] ?? "");
    if (k !== 1) t = t.map((v) => v * k);
  }

  cols = cols.slice(1);
  const traces = cols.map((c, i) => {
    const heads = above(c);
    const unit = heads.map(unitOf).find(Boolean) ?? "V";
    // "Motor current (A)" → "Motor current"; a heading that is only a unit isn't a name.
    const names = heads.map((h) => h.replace(/\s*[([].*$/, "")).filter((h) => h && !unitOf(h));
    const name =
      names.find((h) => /^(ch|channel|math|ref)\s*\d+/i.test(h)) ??
      names.find((h) => !/^(sequence|value|ampl)/i.test(h)) ??
      `CH${i + 1}`;
    return { name, unit, y: column(c) };
  });
  return { t, traces };
}

export interface Measurements {
  min: number;
  max: number;
  vpp: number;
  mean: number;
  rms: number;
  /** Hz, from rising crossings of the middle level; null when not periodic. */
  freq: number | null;
}

/** The usual scope read-outs over samples i0…i1 (inclusive). */
export function measure(t: Float64Array, y: Float64Array, i0 = 0, i1 = y.length - 1): Measurements {
  let min = Infinity;
  let max = -Infinity;
  let sum = 0;
  let sq = 0;
  for (let i = i0; i <= i1; i++) {
    const v = y[i];
    if (v < min) min = v;
    if (v > max) max = v;
    sum += v;
    sq += v * v;
  }
  const n = Math.max(i1 - i0 + 1, 1);
  // Hysteresis (10 % of the swing) so noise on an edge isn't counted twice.
  const mid = (min + max) / 2;
  const band = (max - min) * 0.1;
  let armed = y[i0] < mid - band;
  let firstEdge: number | null = null;
  let lastEdge = 0;
  let edges = 0;
  for (let i = i0 + 1; i <= i1; i++) {
    if (armed && y[i] >= mid) {
      const f = (mid - y[i - 1]) / (y[i] - y[i - 1] || 1);
      lastEdge = t[i - 1] + f * (t[i] - t[i - 1]);
      firstEdge ??= lastEdge;
      edges++;
      armed = false;
    } else if (y[i] < mid - band) armed = true;
  }
  const freq = edges >= 2 && firstEdge !== null && lastEdge > firstEdge ? (edges - 1) / (lastEdge - firstEdge) : null;
  return { min, max, vpp: max - min, mean: sum / n, rms: Math.sqrt(sq / n), freq };
}

/** Index of the last sample at or before time `x` (t is ascending). */
export function indexAt(t: ArrayLike<number>, x: number): number {
  let lo = 0;
  let hi = t.length - 1;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (t[mid] <= x) lo = mid;
    else hi = mid - 1;
  }
  return lo;
}
