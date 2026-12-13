// Plots of the calculator cells as SVG text. The app draws them with the
// theme's colours, exports with print colours.

import { layout, type Register } from "../digital/regmap";
import { formatSI } from "../si";
import type { LinePlot, Plot, PolarPlot, XyPlot } from "../tools/core";
import type { DiagramColors } from "./diagrams";

export interface PlotColors extends DiagramColors {
  hairline: string;
  hairlineStrong: string;
  series: string[];
}

const esc = (t: string) => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const n1 = (v: number) => v.toFixed(1);

/** Line colours in order: ink, the accent, then the subject colours. */
export const strokes = (c: PlotColors): string[] => [c.ink, c.accent, ...c.series.slice(1)];

export function ticks(lo: number, hi: number, n = 5): number[] {
  const raw = (hi - lo) / n;
  if (!(raw > 0)) return [lo];
  const mag = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 5, 10].map((m) => m * mag).find((s) => s >= raw * 0.999) ?? raw;
  const out: number[] = [];
  for (let v = Math.ceil(lo / step - 1e-9) * step; v <= hi + step * 1e-9; v += step) out.push(+v.toPrecision(12) + 0);
  return out;
}

/** Axis labels: plain numbers for everyday ranges, SI prefixes outside them. */
function tickText(t: number, all: number[]): string {
  const top = Math.max(...all.map(Math.abs));
  return top >= 0.1 && top < 1e4 ? `${+t.toPrecision(3)}`.replace("-", "−") : formatSI(t, null, 3).replace("-", "−");
}

function svg(w: number, h: number, body: string, c: PlotColors, label: string): string {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" role="img" aria-label="${esc(label)}" font-family="${esc(c.fontCode)}" font-size="10" fill="${c.muted}">${body}</svg>`;
}

const line = (x1: number, y1: number, x2: number, y2: number, stroke: string, extra = "") =>
  `<line x1="${n1(x1)}" y1="${n1(y1)}" x2="${n1(x2)}" y2="${n1(y2)}" stroke="${stroke}" ${extra}/>`;
const text = (x: number, y: number, t: string, anchor = "start", extra = "") => `<text x="${n1(x)}" y="${n1(y)}" text-anchor="${anchor}" ${extra}>${esc(t)}</text>`;

/** Colour keys under a plot, wrapping as needed. */
function legend(items: { name: string; colour: string; dash?: boolean }[], x0: number, width: number, y: number): { body: string; height: number } {
  let [x, row, body] = [x0, 0, ""];
  for (const it of items) {
    const w = 18 + it.name.length * 6.1 + 16;
    if (x + w > x0 + width && x > x0) [x, row] = [x0, row + 1];
    const yy = y + row * 15;
    body += line(x, yy - 3, x + 12, yy - 3, it.colour, `stroke-width="2"${it.dash ? ' stroke-dasharray="4 2"' : ""}`) + text(x + 18, yy, it.name);
    x += w;
  }
  return { body, height: items.length ? (row + 1) * 15 + 4 : 0 };
}

export function xySvg(p: XyPlot, c: PlotColors): string {
  const colours = strokes(c);
  const W = p.equal ? 420 : 680;
  const H = p.height ?? 260;
  const m = { l: 58, r: 14, t: 18, b: 30 };
  const fy = (v: number) => (p.logY ? Math.log10(v) : v);
  const pts = p.shapes.flatMap((s) => s.points).filter(([x, y]) => Number.isFinite(x) && Number.isFinite(fy(y)));
  const range = (v: number[]): [number, number] => {
    let [lo, hi] = [Infinity, -Infinity];
    for (const x of v) [lo, hi] = [Math.min(lo, x), Math.max(hi, x)];
    return lo > hi ? [0, 1] : lo === hi ? [lo - 1, hi + 1] : [lo, hi];
  };
  let [x0, x1] = range(pts.map((q) => q[0]));
  let [y0, y1] = range(pts.map((q) => fy(q[1])));
  if (p.logY) [y0, y1] = [Math.floor(y0), Math.ceil(y1)];
  else [y0, y1] = [y0 - (y1 - y0) * 0.05, y1 + (y1 - y0) * 0.05];
  if (p.equal) {
    // Same scale on both axes, centred on the origin.
    const r = Math.max(p.unitCircle ? 1 : 0, ...[x0, x1, y0, y1].map(Math.abs)) * 1.12;
    const k = (W - m.l - m.r) / (H - m.t - m.b);
    [x0, x1, y0, y1] = k > 1 ? [-r * k, r * k, -r, r] : [-r, r, -r / k, r / k];
  }
  const sx = (v: number) => m.l + ((v - x0) / (x1 - x0)) * (W - m.l - m.r);
  const sy = (v: number) => H - m.b - ((fy(v) - y0) / (y1 - y0)) * (H - m.t - m.b);

  let body = "";
  const yt = p.logY ? Array.from({ length: Math.min(y1 - y0, 40) + 1 }, (_, i) => 10 ** (y0 + i)) : ticks(y0, y1);
  const every = p.logY ? Math.ceil((y1 - y0) / 8) : 1;
  yt.forEach((t, i) => {
    if (i % every) return;
    const label = p.logY ? `1e${Math.round(Math.log10(t))}` : tickText(t, yt);
    body += line(m.l, sy(t), W - m.r, sy(t), c.hairline) + text(m.l - 6, sy(t) + 3, label, "end");
  });
  const xt = ticks(x0, x1, p.equal ? 4 : 6);
  for (const t of xt) body += line(sx(t), m.t, sx(t), H - m.b, c.hairline) + text(sx(t), H - m.b + 13, tickText(t, xt), "middle");
  body += line(m.l, H - m.b, W - m.r, H - m.b, c.hairlineStrong) + line(m.l, m.t, m.l, H - m.b, c.hairlineStrong);
  if (p.xLabel) body += text(W - m.r, H - 4, p.xLabel, "end");
  if (p.yLabel) body += text(m.l - 6, 10, p.yLabel, "end");
  if (p.unitCircle) body += `<ellipse cx="${n1(sx(0))}" cy="${n1(sy(0))}" rx="${n1(sx(1) - sx(0))}" ry="${n1(sy(0) - sy(1))}" fill="none" stroke="${c.hairlineStrong}"/>`;

  for (const s of p.shapes) {
    const stroke = colours[(s.colour ?? 0) % colours.length];
    const good = s.points.filter(([x, y]) => Number.isFinite(x) && Number.isFinite(fy(y)));
    const look = `fill="none" stroke="${stroke}"${s.faint ? ` stroke-opacity="${s.mark === "dot" ? 0.4 : 0.28}"` : ""}`;
    const at = good.map(([x, y]): [number, number] => [sx(x), sy(y)]);
    if (s.mark === "line") body += `<path d="${at.map(([x, y], i) => `${i ? "L" : "M"}${n1(x)} ${n1(y)}`).join("")}" ${look} stroke-width="1.3"${s.dash ? ' stroke-dasharray="4 3"' : ""}/>`;
    else if (s.mark === "dot") body += `<path d="${at.map(([x, y]) => `M${n1(x)} ${n1(y)}h0`).join("")}" ${look} stroke-width="2.6" stroke-linecap="round"/>`;
    else if (s.mark === "cross") body += `<path d="${at.map(([x, y]) => `M${n1(x - 4)} ${n1(y - 4)}l8 8m0 -8l-8 8`).join("")}" ${look} stroke-width="1.5"/>`;
    else body += at.map(([x, y]) => `<circle cx="${n1(x)}" cy="${n1(y)}" r="4" ${look} stroke-width="1.3"/>`).join("");
  }
  const key = legend(p.shapes.filter((s) => s.name).map((s) => ({ name: s.name!, colour: colours[(s.colour ?? 0) % colours.length], dash: s.dash })), m.l, W - m.l - m.r, H + 12);
  return svg(W, H + key.height, body + key.body, c, p.title);
}

/** Static version of the app's line plot, for exports. */
export function lineSvg(p: LinePlot, c: PlotColors): string {
  const x = (v: number) => (p.logX ? Math.log10(v) : v);
  return xySvg(
    {
      kind: "xy", title: p.title, height: p.height ?? 220, yLabel: p.yLabel || p.yUnit,
      xLabel: p.logX ? `log10 ${p.xUnit ?? ""}` : p.xUnit,
      shapes: p.series.map((s, i) => ({ name: s.name, mark: "line" as const, colour: i, points: s.y.map((y, k): [number, number] => [x(p.x[k]), y]) })),
    },
    c,
  );
}

export function polarSvg(p: PolarPlot, c: PlotColors): string {
  const colours = strokes(c);
  const [W, H, R] = [420, 360, 150];
  const [cx, cy] = [W / 2, H / 2];
  // 0° at the top, clockwise; the floor sits in the centre.
  const r = (db: number) => (R * (Math.max(Math.min(db, 0), p.floor) - p.floor)) / -p.floor;
  const at = (deg: number, rad: number): [number, number] => [cx + rad * Math.sin((deg * Math.PI) / 180), cy - rad * Math.cos((deg * Math.PI) / 180)];
  let body = "";
  for (const t of ticks(p.floor, 0, 4)) {
    if (t <= p.floor) continue;
    body += `<circle cx="${cx}" cy="${cy}" r="${n1(r(t))}" fill="none" stroke="${t === 0 ? c.hairlineStrong : c.hairline}"/>` + text(cx + 4, cy - r(t) + 11, `${t}`);
  }
  for (let a = 0; a < 360; a += 30) {
    const [x, y] = at(a, R);
    const [lx, ly] = at(a, R + 14);
    body += line(cx, cy, x, y, c.hairline) + text(lx, ly + 3, `${a}°`, "middle");
  }
  p.traces.forEach((t, i) => {
    const full = t.points.length > 2 && Math.abs(t.points[t.points.length - 1][0] - t.points[0][0]) >= 355;
    const d = t.points.map(([a, db], k) => `${k ? "L" : "M"}${at(a, r(db)).map(n1).join(" ")}`).join("") + (full ? "Z" : "");
    body += `<path d="${d}" fill="none" stroke="${colours[(i + 1) % colours.length]}" stroke-width="1.4" stroke-linejoin="round"/>`;
  });
  return svg(W, H, body, c, p.title);
}

export function plotSvg(p: Plot, c: PlotColors): string {
  return p.kind === "xy" ? xySvg(p, c) : p.kind === "polar" ? polarSvg(p, c) : lineSvg(p, c);
}

export interface Arrow {
  name: string;
  /** Length relative to the longest of its unit, 0…1. */
  size: number;
  deg: number;
  unit: string;
}

/** Phasors from a common origin; each unit (volts, amps…) has its own scale and colour. */
export function phasorSvg(arrows: Arrow[], c: PlotColors): string {
  const colours = strokes(c);
  const units = [...new Set(arrows.map((a) => a.unit))];
  const [W, H, R] = [420, 340, 140];
  const [cx, cy] = [W / 2, H / 2];
  let body = `<circle cx="${cx}" cy="${cy}" r="${R}" fill="none" stroke="${c.hairline}"/>` + line(cx - R - 12, cy, cx + R + 12, cy, c.hairline) + line(cx, cy - R - 12, cx, cy + R + 12, c.hairline);
  const labels: [number, number][] = [];
  for (const a of arrows) {
    const k = units.indexOf(a.unit);
    const rad = (a.deg * Math.PI) / 180;
    // Voltages reach the circle; other units are drawn shorter so they don't hide them.
    const len = a.size * R * (k === 0 ? 1 : 0.72);
    const [dx, dy] = [Math.cos(rad), -Math.sin(rad)];
    const [x, y] = [cx + len * dx, cy + len * dy];
    const colour = colours[k % colours.length];
    body += line(cx, cy, x, y, colour, 'stroke-width="1.5"');
    if (len > 6) {
      const [bx, by] = [x - 8 * dx, y - 8 * dy];
      body += `<path d="M${n1(x)} ${n1(y)}L${n1(bx - 3 * dy)} ${n1(by + 3 * dx)}L${n1(bx + 3 * dy)} ${n1(by - 3 * dx)}Z" fill="${colour}"/>`;
    }
    const lx = x + 12 * dx;
    let ly = y + 12 * dy + 3;
    while (labels.some(([px, py]) => Math.abs(px - lx) < 40 && Math.abs(py - ly) < 11)) ly += 11;
    labels.push([lx, ly]);
    body += text(lx, ly, a.name, dx > 0.3 ? "start" : dx < -0.3 ? "end" : "middle", `fill="${c.ink}" font-size="11"`);
  }
  return svg(W, H, body, c, `Phasors: ${arrows.map((a) => a.name).join(", ")}`);
}

/** One register as boxes of bits, 16 to a row. */
export function registerSvg(r: Register, width: number, c: PlotColors): string {
  const per = Math.min(width, 16);
  const rows = width / per;
  const [W, cell, top, rowH] = [680, 680 / per, 14, 50];
  let body = "";
  for (let row = 0; row < rows; row++) {
    const hi = width - 1 - row * per;
    const lo = hi - per + 1;
    const y = top + row * rowH;
    for (const s of layout(r, width)) {
      const [a, b] = [Math.min(s.hi, hi), Math.max(s.lo, lo)];
      if (a < b) continue;
      const x = (hi - a) * cell;
      const w = (a - b + 1) * cell;
      body += `<rect x="${n1(x + 0.5)}" y="${y}" width="${n1(w - 1)}" height="26" fill="${s.field ? c.surface : c.inset}" stroke="${c.hairlineStrong}"/>`;
      body += text(x + w - 3, y - 4, `${b}`, "end", 'font-size="9"');
      if (a !== b) body += text(x + 3, y - 4, `${a}`, "start", 'font-size="9"');
      if (!s.field) continue;
      const room = Math.floor((w - 6) / 6.7);
      const name = s.field.name.length > room ? `${s.field.name.slice(0, Math.max(room - 1, 1))}…` : s.field.name;
      body += `<g><title>${esc(`${s.field.name} ${s.field.access} ${s.field.text}`)}</title>${text(x + w / 2, y + 17, name, "middle", `fill="${c.ink}" font-size="11"`)}</g>`;
    }
  }
  return svg(W, top + rows * rowH - 20, body, c, `Bits of ${r.name}`);
}
