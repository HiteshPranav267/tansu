// LTspice schematics (.asc) → a drawing. The symbol library isn't part of the
// file, so common parts are drawn here and any other symbol is a labelled box.

type P = [number, number];

export interface AscSymbol {
  kind: string;
  x: number;
  y: number;
  /** 0, 90, 180, 270; `mirror` flips left to right first. */
  rot: number;
  mirror: boolean;
  name: string;
  value: string;
}
export interface Schematic {
  wires: [P, P][];
  flags: { at: P; name: string }[];
  symbols: AscSymbol[];
  texts: { at: P; text: string; directive: boolean }[];
}

/** LTspice writes UTF-16, Windows-1252 or UTF-8 depending on its age. */
export function decodeAsc(bytes: Uint8Array): string {
  if (bytes[0] === 0xff && bytes[1] === 0xfe) return new TextDecoder("utf-16le").decode(bytes);
  if (bytes[1] === 0 && bytes[3] === 0) return new TextDecoder("utf-16le").decode(bytes);
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return new TextDecoder("windows-1252").decode(bytes);
  }
}

export function parseAsc(text: string): Schematic {
  const s: Schematic = { wires: [], flags: [], symbols: [], texts: [] };
  for (const line of text.split(/\r?\n/)) {
    const w = line.trim().split(/\s+/);
    const n = (i: number) => Number(w[i]);
    if (w[0] === "WIRE" && w.length >= 5) s.wires.push([[n(1), n(2)], [n(3), n(4)]]);
    else if (w[0] === "FLAG") s.flags.push({ at: [n(1), n(2)], name: w.slice(3).join(" ") });
    else if (w[0] === "SYMBOL") {
      const r = w[4] ?? "R0";
      s.symbols.push({ kind: w[1].replace(/\\\\?/g, "/").split("/").pop()!.toLowerCase(), x: n(2), y: n(3), rot: Number(r.slice(1)) || 0, mirror: r[0] === "M", name: "", value: "" });
    } else if (w[0] === "SYMATTR" && s.symbols.length) {
      const last = s.symbols[s.symbols.length - 1];
      if (w[1] === "InstName") last.name = w.slice(2).join(" ");
      if (w[1] === "Value") last.value = w.slice(2).join(" ");
    } else if (w[0] === "TEXT") {
      const t = line.trim().split(/\s+/).slice(5).join(" ");
      s.texts.push({ at: [n(1), n(2)], text: t.replace(/^[!;]/, "").replace(/\\n/g, "\n"), directive: t.startsWith("!") });
    }
  }
  if (!s.wires.length && !s.symbols.length) throw new Error("this doesn't look like an LTspice schematic");
  return s;
}

interface Glyph {
  /** Strokes as polylines in the symbol's own coordinates (R0). */
  lines: P[][];
  circles?: [number, number, number][];
  /** Where the name goes. */
  label: P;
}

const zigzag: P[] = [[16, 16], [16, 24], [24, 28], [8, 36], [24, 44], [8, 52], [24, 60], [8, 68], [24, 76], [8, 84], [16, 88], [16, 96]];
const coil = (): P[] => {
  const p: P[] = [[16, 16]];
  for (let k = 0; k < 4; k++) for (let a = 0; a <= 8; a++) p.push([16 + 12 * Math.sin((Math.PI * a) / 8), 20 + 18 * k + (18 * (1 - Math.cos((Math.PI * a) / 8))) / 2]);
  return [...p, [16, 96]];
};
const DIODE: Glyph = { lines: [[[16, 0], [16, 20]], [[0, 20], [32, 20], [16, 44], [0, 20]], [[0, 44], [32, 44]], [[16, 44], [16, 64]]], label: [40, 24] };
const ZENER: Glyph = { ...DIODE, lines: [...DIODE.lines, [[0, 44], [-4, 50]], [[32, 44], [36, 38]]] };
const source = (extra: P[][]): Glyph => ({ lines: [[[0, 16], [0, 24]], [[0, 88], [0, 96]], ...extra], circles: [[0, 56, 32]], label: [40, 48] });
const V = source([[[-6, 40], [6, 40]], [[0, 34], [0, 46]], [[-6, 72], [6, 72]]]);
const I: Glyph = { lines: [[[0, 0], [0, 8]], [[0, 72], [0, 80]], [[0, 20], [0, 60]], [[-6, 50], [0, 60], [6, 50]]], circles: [[0, 40, 32]], label: [40, 32] };
const npn = (p: boolean): Glyph => ({
  lines: [[[0, 48], [16, 48]], [[16, 24], [16, 72]], [[16, 36], [64, 12], [64, 0]], [[16, 60], [64, 84], [64, 96]], p ? [[36, 78], [26, 65], [42, 66]] : [[46, 68], [56, 80], [40, 80]]],
  label: [72, 40],
});
const mos = (p: boolean): Glyph => ({
  lines: [[[0, 80], [8, 80], [8, 16]], [[16, 8], [16, 24]], [[16, 40], [16, 56]], [[16, 72], [16, 88]], [[16, 16], [48, 16], [48, 0]], [[16, 80], [48, 80], [48, 96]], [[16, 48], [48, 48], [48, 80]], p ? [[32, 42], [44, 48], [32, 54]] : [[30, 42], [18, 48], [30, 54]]],
  label: [56, 40],
});

const GLYPHS: Record<string, Glyph> = {
  res: { lines: [zigzag], label: [32, 48] },
  cap: { lines: [[[16, 0], [16, 28]], [[0, 28], [32, 28]], [[0, 36], [32, 36]], [[16, 36], [16, 64]]], label: [40, 24] },
  ind: { lines: [coil()], label: [36, 48] },
  diode: DIODE, schottky: ZENER, zener: ZENER, led: DIODE,
  voltage: V, current: I, bv: V, bi: I,
  npn: npn(false), pnp: npn(true), nmos: mos(false), pmos: mos(true),
};
GLYPHS.polcap = GLYPHS.cap;
GLYPHS.ind2 = GLYPHS.ind;
GLYPHS.res2 = GLYPHS.res;

/** Symbol coordinates → sheet coordinates (y grows downwards). */
export function place(s: AscSymbol, [px, py]: P): P {
  const x = s.mirror ? -px : px;
  const turn: Record<number, P> = { 0: [x, py], 90: [-py, x], 180: [-x, -py], 270: [py, -x] };
  const [dx, dy] = turn[s.rot] ?? turn[0];
  return [s.x + dx, s.y + dy];
}

const esc = (t: string) => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

export function schematicSvg(s: Schematic, ink: string, muted: string, accent: string): string {
  const seen: P[] = [];
  const see = (p: P) => (seen.push(p), p);
  const line = (pts: P[]) => `<polyline points="${pts.map((p) => see(p).map((v) => +v.toFixed(1)).join(",")).join(" ")}"/>`;
  const label = (at: P, t: string, fill = ink, anchor = "start") => {
    see([at[0] + (anchor === "start" ? t.length * 9 : 0), at[1]]);
    return `<text x="${at[0]}" y="${at[1]}" fill="${fill}" text-anchor="${anchor}" stroke="none">${esc(t)}</text>`;
  };
  let body = s.wires.map((w) => line(w)).join("");
  // A dot where three or more wire ends or wire middles meet.
  const ends = new Map<string, number>();
  for (const p of s.wires.flat()) ends.set(p.join(), (ends.get(p.join()) ?? 0) + 1);
  for (const [key, count] of ends) {
    const [x, y] = key.split(",").map(Number);
    const through = s.wires.some(([a, b]) => {
      const on = (a[0] === b[0] && x === a[0] && (y - a[1]) * (y - b[1]) < 0) || (a[1] === b[1] && y === a[1] && (x - a[0]) * (x - b[0]) < 0);
      return on;
    });
    if (count >= 3 || through) body += `<circle cx="${x}" cy="${y}" r="4" fill="${ink}"/>`;
  }
  for (const y of s.symbols) {
    const g = GLYPHS[y.kind];
    if (g) {
      body += g.lines.map((l) => line(l.map((p) => place(y, p)))).join("");
      for (const [cx, cy, r] of g.circles ?? []) {
        const [a, b] = place(y, [cx, cy]);
        see([a - r, b - r]);
        see([a + r, b + r]);
        body += `<circle cx="${a}" cy="${b}" r="${r}"/>`;
      }
    } else {
      const box = ([[-32, 0], [32, 0], [32, 64], [-32, 64], [-32, 0]] as P[]).map((p) => place(y, p));
      body += `<g stroke-dasharray="6 4">${line(box)}</g>` + label(place(y, [0, 34]), y.kind, muted, "middle");
    }
    // Lying down: name above the part, value below. Upright: both beside it.
    if (g && (y.rot === 90 || y.rot === 270)) {
      const [x, c] = place(y, [GLYPHS.voltage === g || GLYPHS.current === g ? 0 : 16, g.label[1]]);
      const half = g.circles ? 32 : 16;
      body += label([x, c - half - 4], y.name, ink, "middle") + label([x, c + half + 14], y.value, muted, "middle");
    } else {
      const [x, c] = place(y, g?.label ?? [40, 24]);
      const anchor = x < y.x ? "end" : "start";
      body += label([x, c], y.name, ink, anchor) + label([x, c + 20], y.value, muted, anchor);
    }
  }
  for (const f of s.flags) {
    const [x, y] = f.at;
    if (f.name === "0") body += line([[x - 16, y], [x + 16, y], [x, y + 16], [x - 16, y]]);
    else body += `<circle cx="${x}" cy="${y}" r="3" fill="${accent}" stroke="none"/>` + label([x + 8, y - 8], f.name, accent);
  }
  for (const t of s.texts) t.text.split("\n").forEach((l, i) => (body += label([t.at[0], t.at[1] + 20 * i], l, muted)));
  const xs = seen.map((p) => p[0]);
  const ys = seen.map((p) => p[1]);
  const [x0, y0] = [Math.min(...xs) - 24, Math.min(...ys) - 30];
  const [w, h] = [Math.max(...xs) - x0 + 24, Math.max(...ys) - y0 + 24];
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${x0} ${y0} ${w} ${h}" width="${w}" height="${h}" fill="none" stroke="${ink}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" font-family="monospace" font-size="16" role="img" aria-label="Schematic">${body}</svg>`;
}
