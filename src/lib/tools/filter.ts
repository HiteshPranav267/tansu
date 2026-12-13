// Digital filter designer: response, group delay, poles and zeros, and the
// coefficients as Python, C and fixed-point Verilog.

import { abs, add, arg, div, mul, polar, sub, type C } from "../dsp/complex";
import { firWindow, kaiserBeta, remez, type RemezBand, type Window } from "../dsp/fir";
import { designIir, sections, type Band, type Family, type Section } from "../dsp/iir";
import { unwrapPhase } from "../plotmath";
import { eng, InputError, linspace, row, type Plot, type Report, type Row, type Tool } from "./core";

const IIR = ["butterworth", "chebyshev1", "chebyshev2", "elliptic"];
const isFir = (get: (k: string) => string) => get("design").startsWith("fir");
const is = (key: string, ...any: string[]) => (get: (k: string) => string) => any.includes(get(key));

/** b0 + b1 z⁻¹ + … on the unit circle. */
function evalPoly(c: number[], w: number): C {
  return c.reduce<C>((s, v, k) => add(s, polar(v, -w * k)), [0, 0]);
}
/** Delay in samples of one polynomial: Re(Σ k·c_k·z⁻ᵏ / Σ c_k·z⁻ᵏ). */
function polyDelay(c: number[], w: number): number {
  const h = evalPoly(c, w);
  const size = c.reduce((s, v) => s + Math.abs(v), 0);
  if (abs(h) < 1e-6 * size) return NaN; // at a zero on the circle
  return div(evalPoly(c.map((v, k) => v * k), w), h)[0];
}

/** Roots of a real polynomial, highest power first (Aberth's method). */
export function roots(coeffs: number[]): C[] {
  let c = coeffs;
  const top = Math.max(...c.map(Math.abs));
  while (c.length && Math.abs(c[0]) < 1e-14 * top) c = c.slice(1);
  const zeros: C[] = [];
  while (c.length > 1 && Math.abs(c[c.length - 1]) < 1e-14 * top) {
    c = c.slice(0, -1);
    zeros.push([0, 0]);
  }
  const n = c.length - 1;
  if (n < 1) return zeros;
  const value = (z: C, p: number[]) => p.reduce<C>((s, v) => add(mul(s, z), [v, 0]), [0, 0]);
  const slope = c.slice(0, -1).map((v, i) => v * (n - i));
  const radius = Math.abs(c[n] / c[0]) ** (1 / n);
  let z = Array.from({ length: n }, (_, i) => polar(radius, (2 * Math.PI * i) / n + 0.4));
  for (let iter = 0; iter < 200; iter++) {
    let moved = 0;
    z = z.map((zi, i) => {
      const d = value(zi, slope);
      if (abs(d) === 0) return zi;
      const newton = div(value(zi, c), d);
      const push = z.reduce<C>((s, zj, j) => (i === j || abs(sub(zi, zj)) === 0 ? s : add(s, div([1, 0], sub(zi, zj)))), [0, 0]);
      const step = div(newton, sub([1, 0], mul(newton, push)));
      if (!step.every(Number.isFinite)) return zi;
      moved = Math.max(moved, abs(step));
      return sub(zi, step);
    });
    if (moved < 1e-13 * Math.max(radius, 1)) break;
  }
  return [...zeros, ...z];
}

interface Design {
  sos: Section[] | null;
  taps: number[] | null;
}

/** Numerator and denominator of each block in the cascade. */
const blocks = (d: Design): [number[], number[]][] =>
  d.taps ? [[d.taps, [1]]] : d.sos!.map((s) => [[s[0], s[1], s[2]], [1, s[4], s[5]]]);

function response(d: Design, w: number): C {
  return blocks(d).reduce<C>((h, [b, a]) => mul(h, div(evalPoly(b, w), evalPoly(a, w))), [1, 0]);
}

/** Spread the gain evenly over the sections, so no section's coefficients vanish in fixed point. */
function balanced(sos: Section[]): Section[] {
  const peaks = sos.map((s) => Math.max(Math.abs(s[0]), Math.abs(s[1]), Math.abs(s[2])) || 1);
  const each = peaks.reduce((p, v) => p * v, 1) ** (1 / sos.length);
  return sos.map((s, i) => {
    const k = each / peaks[i];
    return [s[0] * k, s[1] * k, s[2] * k, 1, s[4], s[5]];
  });
}

interface Fixed {
  design: Design;
  ints: number[][];
  frac: number;
}

/** Round to `bits`-wide signed integers with as many fraction bits as fit. */
export function toFixed(d: Design, bits: number): Fixed {
  const values = d.taps ? [d.taps] : balanced(d.sos!).map((s) => [s[0], s[1], s[2], s[4], s[5]]);
  const top = Math.max(...values.flat().map(Math.abs));
  const limit = 2 ** (bits - 1) - 1;
  let frac = bits - 1;
  while (frac > 0 && Math.round(top * 2 ** frac) > limit) frac--;
  const ints = values.map((v) => v.map((x) => Math.round(x * 2 ** frac)));
  const back = ints.map((v) => v.map((x) => x / 2 ** frac));
  return {
    ints,
    frac,
    design: d.taps
      ? { taps: back[0], sos: null }
      : { taps: null, sos: back.map((s): Section => [s[0], s[1], s[2], 1, s[3], s[4]]) },
  };
}

const num = (v: number) => {
  const s = v.toPrecision(17).replace(/\.?0+(e|$)/, "$1");
  return /[.e]/.test(s) ? s : `${s}.0`;
};

function pythonCode(d: Design, title: string, fs: number): string {
  const head = `# ${title}\nimport numpy as np\nfrom scipy import signal\n\nfs = ${fs}\n`;
  if (d.taps) return `${head}b = np.array([\n${d.taps.map((v) => `    ${num(v)},`).join("\n")}\n])\ny = signal.lfilter(b, 1.0, x)\n`;
  const rows = d.sos!.map((s) => `    [${s.map(num).join(", ")}],`).join("\n");
  return `${head}# b0, b1, b2, a0, a1, a2 per section\nsos = np.array([\n${rows}\n])\ny = signal.sosfilt(sos, x)\n`;
}

function cCode(d: Design, title: string): string {
  const f = (v: number) => `${+v.toPrecision(9)}`.replace(/^(-?\d+)$/, "$1.0") + "f";
  if (d.taps) {
    return `/* ${title} */\n#define FIR_TAPS ${d.taps.length}\nstatic const float fir_b[FIR_TAPS] = {\n${chunk(d.taps.map(f), 4)}\n};\n`;
  }
  const rows = d.sos!.map((s) => `    { ${[s[0], s[1], s[2], s[4], s[5]].map(f).join(", ")} },`).join("\n");
  return `/* ${title}
 * Second-order sections: { b0, b1, b2, a1, a2 }, a0 = 1.
 * y = b0*x + s1;  s1 = b1*x - a1*y + s2;  s2 = b2*x - a2*y; */
#define IIR_SECTIONS ${d.sos!.length}
static const float iir_sos[IIR_SECTIONS][5] = {\n${rows}\n};\n`;
}

function chunk(items: string[], n: number): string {
  const out: string[] = [];
  for (let i = 0; i < items.length; i += n) out.push(`    ${items.slice(i, i + n).join(", ")}`);
  return out.join(",\n");
}

function verilogCode(x: Fixed, bits: number, title: string): string {
  const lit = (v: number) => `${v < 0 ? "-" : " "}${bits}'sd${Math.abs(v)}`;
  const head = `// ${title}\n// Signed ${bits}-bit coefficients, ${x.frac} fraction bits: value = code / 2^${x.frac}\n`;
  const names = x.design.taps ? null : ["B0", "B1", "B2", "A1", "A2"];
  const lines = x.ints.flatMap((v, i) =>
    v.map((c, k) => `localparam signed [${bits - 1}:0] ${(names ? `S${i}_${names[k]}` : `H${k}`).padEnd(6)} = ${lit(c)};`),
  );
  const tail = x.design.taps ? "" : "// Each section: y = B0*x + B1*x1 + B2*x2 - A1*y1 - A2*y2\n";
  return `${head}${tail}localparam COEF_FRAC = ${x.frac};\n${lines.join("\n")}\n`;
}

/** Corner or edge where the response crosses −3 dB, by bisection between two grid points. */
function crossings(d: Design, w: number[], db: number[], fs: number): number[] {
  const out: number[] = [];
  const level = Math.max(...db) - 3.0103;
  for (let i = 1; i < w.length; i++) {
    if (db[i] >= level === db[i - 1] >= level) continue;
    let [a, b] = [w[i - 1], w[i]];
    const up = db[i] >= level;
    for (let k = 0; k < 40; k++) {
      const m = (a + b) / 2;
      if (20 * Math.log10(abs(response(d, m))) >= level === up) b = m;
      else a = m;
    }
    out.push((a * fs) / (2 * Math.PI));
  }
  return out;
}

export const filter: Tool = {
  id: "filter",
  name: "Filter designer",
  group: "Signals",
  fields: [
    { key: "design", label: "Design method", value: "butterworth", options: [...IIR, "fir-window", "fir-equiripple"] },
    { key: "band", label: "Band", value: "lowpass", options: ["lowpass", "highpass", "bandpass", "bandstop"] },
    { key: "fs", label: "Sample rate", value: "48 kHz", unit: "Hz" },
    { key: "f1", label: "Corner, or lower band edge", value: "5 kHz", unit: "Hz" },
    { key: "f2", label: "Upper band edge", value: "9 kHz", unit: "Hz", when: is("band", "bandpass", "bandstop") },
    { key: "order", label: "Order", value: "4", when: (g) => !isFir(g) },
    { key: "taps", label: "Number of taps", value: "51", when: isFir },
    { key: "window", label: "Window", value: "hamming", options: ["rectangular", "hann", "hamming", "blackman", "kaiser"], when: is("design", "fir-window") },
    { key: "transition", label: "Transition width", value: "1.5 kHz", unit: "Hz", when: is("design", "fir-equiripple") },
    { key: "ripple", label: "Passband ripple, dB", value: "0.5", when: is("design", "chebyshev1", "elliptic") },
    { key: "atten", label: "Stopband attenuation, dB", value: "60", when: (g) => ["chebyshev2", "elliptic"].includes(g("design")) || (g("design") === "fir-window" && g("window") === "kaiser") },
    { key: "bits", label: "Fixed-point width, bits", value: "16" },
  ],
  compute(v): Report {
    const method = v.str("design");
    const band = v.str("band") as Band;
    const fs = v.pos("fs");
    const two = band === "bandpass" || band === "bandstop";
    const edges = two ? [v.pos("f1"), v.pos("f2")] : [v.pos("f1")];
    if (edges.some((f) => f >= fs / 2)) throw new InputError(`the edges must be below half the sample rate (${eng(fs / 2, "Hz")})`);
    if (two && edges[0] >= edges[1]) throw new InputError("f1 must be below f2");
    const bits = v.int("bits", 4, 32);

    const d: Design = { sos: null, taps: null };
    let size: string;
    if (method.startsWith("fir")) {
      const taps = v.int("taps", 3, 1001);
      if (taps % 2 === 0 && (band === "highpass" || band === "bandstop"))
        throw new InputError("a filter that passes high frequencies needs an odd number of taps");
      if (method === "fir-window") {
        const win = v.str("window") as Window;
        d.taps = firWindow(taps, band, edges, fs, win, win === "kaiser" ? kaiserBeta(v.pos("atten")) : 0);
      } else d.taps = remez(taps, bandsFor(band, edges, v.pos("transition"), fs), fs);
      size = `${taps} taps`;
    } else {
      const order = v.int("order", 1, 20);
      const z = designIir({ family: method as Family, band, order, fs, edges, ripple: v.num("ripple"), atten: v.num("atten") });
      d.sos = sections(z);
      size = `order ${order}${two ? ` (${2 * order} poles)` : ""}`;
    }

    const w = linspace(0, Math.PI, 1024);
    const hz = w.map((x) => (x * fs) / (2 * Math.PI));
    const db = (x: Design) => w.map((k) => Math.max(20 * Math.log10(abs(response(x, k)) || 1e-12), -140));
    const mag = db(d);
    const fixed = toFixed(d, bits);
    const magFixed = db(fixed.design);
    const poles = d.sos ? d.sos.flatMap((s) => roots([1, s[4], s[5]])).filter((p) => abs(p) > 0) : [];
    const fixedPoles = fixed.design.sos?.flatMap((s) => roots([1, s[4], s[5]])) ?? [];
    const unstable = fixedPoles.some((p) => abs(p) >= 1);
    const zeros = d.sos
      ? d.sos.flatMap((s) => roots([s[0], s[1], s[2]])).filter((z) => abs(z) > 0)
      : d.taps!.length <= 81 ? roots(d.taps!) : [];
    const phase = unwrapPhase(w.map((k) => (arg(response(d, k)) * 180) / Math.PI)).map((p, i) => (mag[i] > -120 ? p : NaN));
    const delay = w.map((k) => blocks(d).reduce((s, [b, a]) => s + polyDelay(b, k) - polyDelay(a, k), 0));

    const rows: Row[] = [row("Filter", `${method} ${band}`, size)];
    const cut = crossings(d, w, mag, fs).slice(0, 4);
    if (cut.length) rows.push(row(cut.length > 1 ? "−3 dB points" : "−3 dB point", cut.map((f) => eng(f, "Hz")).join(", ")));
    if (d.taps) rows.push(row("Delay", `${(d.taps.length - 1) / 2} samples`, `${eng((d.taps.length - 1) / 2 / fs, "s")}, the same at every frequency`));
    else {
      const r = Math.max(...poles.map(abs), 0);
      rows.push(row("Largest pole radius", r.toFixed(6), r >= 1 ? "unstable" : "stable", r >= 1));
    }
    const worst = mag.reduce((m, v, i) => (v > -40 ? Math.max(m, Math.abs(magFixed[i] - v)) : m), 0);
    rows.push(
      row(
        "Fixed point",
        `Q${bits - fixed.frac}.${fixed.frac}`,
        unstable ? `unstable at ${bits} bits: use more bits` : `${bits}-bit coefficients move the response by up to ${worst.toFixed(2)} dB (above −40 dB)`,
        unstable || worst > 1,
      ),
    );

    const plots: Plot[] = [
      {
        kind: "line", title: "Magnitude", x: hz, xUnit: "Hz", yUnit: "dB",
        series: [{ name: "Ideal", y: mag }, { name: `${bits}-bit`, y: magFixed }],
      },
      { kind: "line", title: "Phase", x: hz, xUnit: "Hz", yUnit: "°", series: [{ name: "Phase", y: phase }], height: 150 },
    ];
    if (d.sos) plots.push({ kind: "line", title: "Group delay", x: hz, xUnit: "Hz", yLabel: "samples", series: [{ name: "Delay", y: delay }], height: 150 });
    if (poles.length || zeros.length) {
      plots.push({
        kind: "xy", title: d.taps ? "Zeros" : "Poles and zeros", equal: true, unitCircle: true, height: 260, xLabel: "Re", yLabel: "Im",
        shapes: [
          { name: "Zeros", mark: "ring", points: zeros, colour: 0 },
          ...(poles.length ? [{ name: "Poles", mark: "cross" as const, points: poles, colour: 1 }] : []),
        ],
      });
    }
    const title = `${method} ${band}, ${size}, ${edges.map((f) => eng(f, "Hz")).join(" to ")}, fs ${eng(fs, "Hz")}`;
    return {
      rows,
      plots,
      files: [
        { name: "filter.py", text: pythonCode(d, title, fs) },
        { name: "filter.h", text: cCode(d, title) },
        { name: "filter_coefs.vh", text: verilogCode(fixed, bits, title) },
      ],
    };
  },
};

/** Pass and stop bands for an equiripple design, the transition centred on each edge. */
function bandsFor(band: Band, e: number[], width: number, fs: number): RemezBand[] {
  const half = width / 2;
  const passFirst = band === "lowpass" || band === "bandstop";
  const cuts = [0, ...e.flatMap((f) => [f - half, f + half]), fs / 2];
  if (cuts.some((c, i) => i > 0 && c <= cuts[i - 1])) throw new InputError("the transition is too wide for these edges");
  const out: RemezBand[] = [];
  for (let i = 0; i < cuts.length; i += 2) {
    const pass = (i / 2) % 2 === 0 ? passFirst : !passFirst;
    out.push({ from: cuts[i], to: cuts[i + 1], gain: pass ? 1 : 0, weight: pass ? 1 : 10 });
  }
  return out;
}
