// Drawing helpers for the waveform viewer (canvas). Kept apart from the
// component so the Svelte file stays about interaction, not geometry.

import type { VcdSignal } from "../../api";

export type Radix = "hex" | "bin" | "dec";

export const ROW = 26;
export const AXIS = 24;

/** Index of the last change at or before time t (binary search). */
export function changeAt(s: VcdSignal, t: number): number {
  let lo = 0;
  let hi = s.changes.length - 1;
  let ans = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (s.changes[mid][0] <= t) {
      ans = mid;
      lo = mid + 1;
    } else hi = mid - 1;
  }
  return ans;
}

export function valueAt(s: VcdSignal, t: number): string | null {
  const i = changeAt(s, t);
  return i < 0 ? null : s.changes[i][1];
}

/** Show a VCD value: vectors in the chosen radix, x/z kept as letters. */
export function formatValue(s: VcdSignal, v: string | null, radix: Radix): string {
  if (v === null) return "";
  if (s.kind === "real") return Number(v).toPrecision(6);
  if (s.width === 1) return v;
  if (/[xz]/.test(v)) return /^[x]+$/.test(v) ? "x" : /^[z]+$/.test(v) ? "z" : v;
  const bits = v.padStart(s.width, v[0] === "1" ? "0" : v[0]);
  if (radix === "bin") return bits;
  const n = BigInt(`0b${bits}`);
  return radix === "hex" ? n.toString(16).toUpperCase() : n.toString(10);
}

/** 1, 2, 5 × 10^n tick step for a span in pixels. */
export function tickStep(span: number, px: number): number {
  const raw = span / Math.max(px / 90, 1);
  const mag = 10 ** Math.floor(Math.log10(raw || 1));
  return [1, 2, 5, 10].map((m) => m * mag).find((s) => s >= raw) ?? raw;
}

export interface DrawOpts {
  ctx: CanvasRenderingContext2D;
  width: number;
  signals: VcdSignal[];
  t0: number;
  t1: number;
  end: number;
  cursor: number | null;
  /** Second cursor, for measuring intervals. */
  cursorB?: number | null;
  /** Axis label for a time (in ticks). */
  label?: (t: number) => string;
  selected: number;
  radix: Radix;
  colors: { ink: string; muted: string; grid: string; accent: string; warning: string; paper: string; font: string };
}

export function draw(o: DrawOpts) {
  const { ctx, width, signals, t0, t1, colors: c } = o;
  const height = AXIS + signals.length * ROW;
  const x = (t: number) => ((t - t0) / (t1 - t0)) * width;
  ctx.clearRect(0, 0, width, height);
  ctx.font = `11px ${c.font}`;
  ctx.textBaseline = "middle";

  // Time axis with grid lines
  const step = tickStep(t1 - t0, width);
  ctx.fillStyle = c.muted;
  ctx.strokeStyle = c.grid;
  ctx.lineWidth = 1;
  for (let t = Math.ceil(t0 / step) * step; t <= t1; t += step) {
    const px = Math.round(x(t)) + 0.5;
    ctx.beginPath();
    ctx.moveTo(px, AXIS - 6);
    ctx.lineTo(px, height);
    ctx.stroke();
    ctx.fillText(o.label ? o.label(t) : String(+t.toPrecision(10)), px + 3, AXIS / 2);
  }

  signals.forEach((s, row) => {
    const top = AXIS + row * ROW + 5;
    const bot = AXIS + (row + 1) * ROW - 5;
    const mid = (top + bot) / 2;
    const ink = row === o.selected ? c.accent : c.ink;
    const first = Math.max(changeAt(s, t0), 0);
    ctx.lineWidth = row === o.selected ? 1.6 : 1.2;
    for (let i = first; i < s.changes.length; i++) {
      const [ts, v] = s.changes[i];
      if (ts > t1) break;
      const te = i + 1 < s.changes.length ? s.changes[i + 1][0] : o.end;
      const xa = Math.max(x(ts), -2);
      const xb = Math.min(x(Math.max(te, ts)), width + 2);
      if (xb < 0) continue;
      const unknown = /[xz]/.test(v);
      if (s.width === 1 && s.kind !== "real") {
        if (unknown) {
          ctx.fillStyle = v === "z" ? "transparent" : c.warning + "40";
          ctx.fillRect(xa, top, xb - xa, bot - top);
          ctx.strokeStyle = v === "z" ? c.muted : c.warning;
          ctx.beginPath();
          ctx.moveTo(xa, mid);
          ctx.lineTo(xb, mid);
          ctx.stroke();
          continue;
        }
        const y = v === "1" ? top : bot;
        ctx.strokeStyle = ink;
        ctx.beginPath();
        // Vertical edge from the previous level
        if (i > 0 && s.changes[i - 1][1] !== v && !/[xz]/.test(s.changes[i - 1][1])) {
          ctx.moveTo(Math.round(xa) + 0.5, v === "1" ? bot : top);
          ctx.lineTo(Math.round(xa) + 0.5, y);
        } else ctx.moveTo(xa, y);
        ctx.lineTo(xb, y);
        ctx.stroke();
      } else {
        // Bus: a long hexagon per value, label centred if it fits
        const slant = Math.min(4, (xb - xa) / 2);
        ctx.strokeStyle = unknown ? c.warning : ink;
        if (unknown) {
          ctx.fillStyle = c.warning + "30";
        }
        ctx.beginPath();
        ctx.moveTo(xa, mid);
        ctx.lineTo(xa + slant, top);
        ctx.lineTo(xb - slant, top);
        ctx.lineTo(xb, mid);
        ctx.lineTo(xb - slant, bot);
        ctx.lineTo(xa + slant, bot);
        ctx.closePath();
        if (unknown) ctx.fill();
        ctx.stroke();
        const label = formatValue(s, v, o.radix);
        const w = ctx.measureText(label).width;
        if (w + 10 < xb - xa) {
          ctx.fillStyle = unknown ? c.warning : ink;
          ctx.fillText(label, (Math.max(xa, 0) + Math.min(xb, width)) / 2 - w / 2, mid + 0.5);
        }
      }
    }
  });

  [o.cursor, o.cursorB ?? null].forEach((at, i) => {
    if (at === null || at < t0 || at > t1) return;
    const px = Math.round(x(at)) + 0.5;
    ctx.strokeStyle = c.accent;
    ctx.lineWidth = 1;
    ctx.setLineDash(i ? [4, 3] : []);
    ctx.beginPath();
    ctx.moveTo(px, 0);
    ctx.lineTo(px, height);
    ctx.stroke();
    ctx.setLineDash([]);
  });
}
