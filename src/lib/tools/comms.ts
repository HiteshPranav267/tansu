// Communication plots (constellation, eye diagram, bit error rate) and
// antenna patterns.

import { eng, InputError, linspace, row, type Report, type Tool, type ToolContext, type Values } from "./core";

const is = (...any: string[]) => (get: (k: string) => string) => any.includes(get("type"));

/** Repeatable noise: the same cell always draws the same picture. */
function rng(seed: number) {
  let a = seed >>> 0;
  const uniform = () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const gauss = () => Math.sqrt(-2 * Math.log(1 - uniform())) * Math.cos(2 * Math.PI * uniform());
  return { uniform, gauss };
}

/** Gaussian tail probability. */
export function qfunc(x: number): number {
  if (x < 0) return 1 - qfunc(-x);
  // Craig's form: accurate over the whole range with a plain midpoint sum.
  const n = 400;
  let s = 0;
  for (let i = 0; i < n; i++) {
    const t = ((i + 0.5) / n) * (Math.PI / 2);
    s += Math.exp((-x * x) / (2 * Math.sin(t) ** 2));
  }
  return s / (2 * n);
}

const BITS: Record<string, number> = { bpsk: 1, qpsk: 2, "8psk": 3, "16qam": 4, "64qam": 6 };

/** Points with an average energy of 1, Gray coded. Index = the symbol's bits. */
export function constellation(mod: string): [number, number][] {
  const gray = (n: number) => n ^ (n >> 1);
  if (mod === "bpsk") return [[-1, 0], [1, 0]];
  const m = 2 ** BITS[mod];
  const out: [number, number][] = [];
  if (mod === "8psk") {
    for (let i = 0; i < 8; i++) out[gray(i)] = [Math.cos((i * Math.PI) / 4), Math.sin((i * Math.PI) / 4)];
    return out;
  }
  const side = Math.sqrt(m);
  const k = Math.sqrt((2 * (m - 1)) / 3);
  for (let i = 0; i < side; i++)
    for (let q = 0; q < side; q++) out[gray(i) * side + gray(q)] = [(2 * i - side + 1) / k, (2 * q - side + 1) / k];
  return out;
}

/** Bit error rate in white noise, Eb/N0 as a ratio. 8-PSK and QAM: the usual nearest-neighbour approximation. */
export function ber(mod: string, g: number): number {
  const k = BITS[mod];
  if (k <= 2) return qfunc(Math.sqrt(2 * g));
  if (mod === "8psk") return (2 / 3) * qfunc(Math.sqrt(6 * g) * Math.sin(Math.PI / 8));
  const m = 2 ** k;
  return (4 / k) * (1 - 1 / Math.sqrt(m)) * qfunc(Math.sqrt((3 * k * g) / (m - 1)));
}

/** Raised-cosine pulse, one symbol per unit of t. */
export function raisedCosine(t: number, a: number): number {
  const s = t === 0 ? 1 : Math.sin(Math.PI * t) / (Math.PI * t);
  const d = 1 - (2 * a * t) ** 2;
  if (Math.abs(d) < 1e-9) return (Math.PI / 4) * (Math.sin(Math.PI / (2 * a)) / (Math.PI / (2 * a)));
  return (s * Math.cos(Math.PI * a * t)) / d;
}

/** Two numbers per line: comma, semicolon, tab or space. Lines without them are skipped. */
export function pairs(text: string): [number, number][] {
  const out: [number, number][] = [];
  for (const line of text.split("\n")) {
    const p = line.trim().split(/[,;\s]+/).map(Number);
    if (p.length >= 2 && Number.isFinite(p[0]) && Number.isFinite(p[1]) && line.trim()) out.push([p[0], p[1]]);
  }
  return out;
}

async function readPairs(v: Values, ctx: ToolContext): Promise<[number, number][]> {
  const rel = v.str("data");
  if (!ctx.read) throw new InputError("reading a data file needs a notebook: use this in a cell");
  const p = pairs(await ctx.read(rel));
  if (p.length < 2) throw new InputError(`${rel} has no rows with two numbers`);
  return p;
}

export const comms: Tool = {
  id: "comms",
  name: "Modulation, eye, BER",
  group: "Signals",
  fields: [
    { key: "type", label: "Plot", value: "constellation", options: ["constellation", "eye", "ber"] },
    { key: "mod", label: "Modulation", value: "16qam", options: Object.keys(BITS), when: is("constellation", "ber") },
    { key: "levels", label: "Signal levels (2 = NRZ, 4 = PAM-4)", value: "2", when: is("eye") },
    { key: "ebn0", label: "Eb/N0, dB (eye: SNR)", value: "14", when: is("constellation", "eye") },
    { key: "symbols", label: "Symbols to send", value: "1500", when: is("constellation") },
    { key: "rolloff", label: "Raised-cosine roll-off, 0 to 1", value: "0.5", when: is("eye") },
    { key: "jitter", label: "Timing jitter, % of a symbol (rms)", value: "2", when: is("eye") },
    { key: "data", label: "Plot I,Q rows of a CSV file instead", value: "", optional: true, when: is("constellation") },
  ],
  async compute(v, ctx): Promise<Report> {
    const type = v.str("type");
    if (type === "ber") return berCurves(v);
    if (type === "eye") return eye(v);
    return constellationPlot(v, ctx);
  },
};

async function constellationPlot(v: Values, ctx: ToolContext): Promise<Report> {
  const mod = v.str("mod");
  const ideal = constellation(mod);
  const k = BITS[mod];
  let got: [number, number][];
  let sent: number[] | null = null;
  if (v.has("data")) {
    got = (await readPairs(v, ctx)).slice(0, 8000);
    // Scale the capture to unit average energy, like the ideal points.
    const rms = Math.sqrt(got.reduce((s, p) => s + p[0] ** 2 + p[1] ** 2, 0) / got.length) || 1;
    got = got.map((p) => [p[0] / rms, p[1] / rms]);
  } else {
    const n = v.int("symbols", 10, 8000);
    const sigma = Math.sqrt(1 / (2 * k * 10 ** (v.num("ebn0") / 10)));
    const r = rng(1);
    sent = Array.from({ length: n }, () => Math.floor(r.uniform() * ideal.length));
    got = sent.map((s) => [ideal[s][0] + sigma * r.gauss(), ideal[s][1] + sigma * r.gauss()]);
  }
  let err2 = 0;
  let bits = 0;
  got.forEach((p, i) => {
    let best = 0;
    let least = Infinity;
    ideal.forEach((q, s) => {
      const d = (p[0] - q[0]) ** 2 + (p[1] - q[1]) ** 2;
      if (d < least) [least, best] = [d, s];
    });
    const ref = sent ? ideal[sent[i]] : ideal[best];
    err2 += (p[0] - ref[0]) ** 2 + (p[1] - ref[1]) ** 2;
    if (sent) for (let x = sent[i] ^ best; x; x &= x - 1) bits++;
  });
  const evm = Math.sqrt(err2 / got.length);
  const rows = [
    row("Modulation", mod.toUpperCase(), `${k} bit${k > 1 ? "s" : ""} per symbol`),
    row("Error vector magnitude", `${(100 * evm).toFixed(2)} % rms`, `${(20 * Math.log10(evm)).toFixed(1)} dB${sent ? "" : ", from the nearest ideal point"}`),
  ];
  if (sent) {
    const theory = ber(mod, 10 ** (v.num("ebn0") / 10));
    rows.push(row("Bit errors", `${bits} of ${got.length * k}`, `simulated; theory says ${theory.toExponential(2)}`));
  }
  return {
    rows,
    plots: [{
      kind: "xy", title: sent ? "Constellation, simulated" : "Constellation", equal: true, height: 320, xLabel: "I", yLabel: "Q",
      shapes: [
        { name: "Received", mark: "dot", points: got, colour: 0, faint: true },
        { name: "Ideal", mark: "cross", points: ideal, colour: 1 },
      ],
    }],
  };
}

function eye(v: Values): Report {
  const levels = v.int("levels", 2, 8);
  const a = v.num("rolloff");
  if (a < 0 || a > 1) throw new InputError("rolloff must be from 0 to 1");
  const r = rng(2);
  const span = 8; // symbols of pulse on each side
  const traces = 160;
  const symbols = Array.from({ length: traces + 2 * span + 4 }, () => (2 * Math.floor(r.uniform() * levels)) / (levels - 1) - 1);
  const power = symbols.reduce((s, x) => s + x * x, 0) / symbols.length;
  const sigma = Math.sqrt(power / 10 ** (v.num("ebn0") / 10));
  const jitter = v.num("jitter") / 100;
  const at = (t: number) => {
    const c = Math.round(t);
    let y = 0;
    for (let k = c - span; k <= c + span; k++) y += (symbols[k] ?? 0) * raisedCosine(t - k, a);
    return y;
  };
  const x = linspace(-1, 1, 65);
  const shapes: { name?: string; mark: "line"; points: [number, number][]; colour: number; faint: boolean }[] = [];
  // Inner opening at the sampling instant: the gap between neighbouring levels.
  const atCentre: { level: number; y: number }[] = [];
  for (let n = 0; n < traces; n++) {
    const c = n + span + 1;
    const dt = jitter * r.gauss();
    const noise = Array.from({ length: 10 }, () => r.gauss()); // smooth, band-limited noise
    const pts = x.map((t): [number, number] => {
      const p = (t + 1) * 4 + 0.5;
      const i = Math.floor(p);
      const f = (1 - Math.cos((p - i) * Math.PI)) / 2;
      return [t, at(c + t + dt) + sigma * (noise[i] * (1 - f) + noise[i + 1] * f)];
    });
    shapes.push({ name: n ? undefined : "Signal", mark: "line", points: pts, colour: 0, faint: true });
    atCentre.push({ level: symbols[c], y: pts[32][1] });
  }
  const steps = [...new Set(symbols)].sort((p, q) => p - q);
  let opening = Infinity;
  for (let i = 1; i < steps.length; i++) {
    const below = atCentre.filter((p) => p.level === steps[i - 1]).map((p) => p.y);
    const above = atCentre.filter((p) => p.level === steps[i]).map((p) => p.y);
    if (below.length && above.length) opening = Math.min(opening, Math.min(...above) - Math.max(...below));
  }
  const ideal = 2 / (levels - 1);
  return {
    rows: [
      row("Eye opening", `${((100 * Math.max(opening, 0)) / ideal).toFixed(0)} %`, opening <= 0 ? "closed: errors are certain" : `vertical, over ${traces} symbols`, opening <= 0),
      row("Bandwidth", `${((1 + a) / 2).toFixed(2)} × symbol rate`, `roll-off ${a}`),
    ],
    plots: [{ kind: "xy", title: "Eye diagram, simulated", shapes, xLabel: "symbols", yLabel: "level", height: 260 }],
  };
}

function berCurves(v: Values): Report {
  const mod = v.str("mod");
  const db = linspace(0, 20, 101);
  const floor = 1e-8;
  // Eb/N0 for 1e-5, by bisection.
  let [lo, hi] = [0, 30];
  for (let i = 0; i < 50; i++) {
    const m = (lo + hi) / 2;
    if (ber(mod, 10 ** (m / 10)) > 1e-5) lo = m;
    else hi = m;
  }
  const curve = (name: string, f: (g: number) => number, colour: number, dash = false) => ({
    name, colour, dash, mark: "line" as const,
    points: db.map((d): [number, number] => [d, f(10 ** (d / 10))]).filter((p) => p[1] >= floor),
  });
  return {
    rows: [
      row(`${mod.toUpperCase()} needs`, `${lo.toFixed(2)} dB`, "of Eb/N0 for one error in 100 000 bits"),
      row("Shannon limit", `${(10 * Math.log10((2 ** BITS[mod] - 1) / BITS[mod])).toFixed(2)} dB`, `at ${BITS[mod]} bit/s/Hz`),
    ],
    plots: [{
      kind: "xy", title: "Bit error rate in white noise", logY: true, height: 300, xLabel: "Eb/N0, dB", yLabel: "BER",
      shapes: [
        curve("BPSK, QPSK", (g) => ber("qpsk", g), 0),
        curve("8PSK", (g) => ber("8psk", g), 1),
        curve("16QAM", (g) => ber("16qam", g), 2),
        curve("64QAM", (g) => ber("64qam", g), 3),
      ],
    }],
    notes: ["Theory for coherent detection with Gray coding. 8PSK and QAM use the nearest-neighbour approximation, which is close below a BER of 0.01."],
  };
}

// ---- antennas ----

export const antenna: Tool = {
  id: "antenna",
  name: "Antenna pattern",
  group: "Signals",
  fields: [
    { key: "type", label: "Antenna", value: "dipole", options: ["dipole", "array", "formula", "data"] },
    { key: "freq", label: "Frequency", value: "2.4 GHz", unit: "Hz" },
    { key: "length", label: "Dipole length, wavelengths", value: "0.5", when: is("dipole") },
    { key: "n", label: "Number of elements", value: "8", when: is("array") },
    { key: "spacing", label: "Element spacing, wavelengths", value: "0.5", when: is("array") },
    { key: "steer", label: "Steer to this angle from the array's line, °", value: "90", when: is("array") },
    { key: "formula", label: "Field against theta (a calc formula)", value: "abs(sin(theta))", when: is("formula") },
    { key: "data", label: "CSV of angle (°), level (dB)", value: "assets/pattern.csv", when: is("data") },
    { key: "floor", label: "Centre of the plot, dB", value: "-30" },
  ],
  async compute(v, ctx): Promise<Report> {
    const type = v.str("type");
    const lambda = 299792458 / v.pos("freq");
    const floor = v.num("floor");
    if (floor >= 0) throw new InputError("floor must be below 0 dB");
    const rows = [row("Wavelength", eng(lambda, "m"))];
    let points: [number, number][]; // angle in degrees, field or dB
    if (type === "data") {
      const p = await readPairs(v, ctx);
      const top = Math.max(...p.map((q) => q[1]));
      rows.push(row("Peak", `${top.toFixed(2)} dB`, `at ${p.find((q) => q[1] === top)![0]}°`));
      points = p.map(([a, d]) => [a, Math.max(d - top, floor)]);
    } else {
      const deg = linspace(0, 360, 721);
      let field: number[];
      if (type === "formula") {
        if (!ctx.calc) throw new InputError("a formula needs the calculator: use this in a cell");
        const res = await ctx.calc(deg.map((d) => v.str("formula").replace(/\btheta\b/g, `(${(d * Math.PI) / 180})`)));
        if (res.some((r) => r === null)) throw new InputError(`can't work out "${v.str("formula")}": use theta and calc functions`);
        field = res.map((r) => Math.abs(r as number));
      } else if (type === "dipole") {
        const kl = Math.PI * v.pos("length");
        field = deg.map((d) => dipoleField(kl, (d * Math.PI) / 180));
        rows.push(row("Length", eng(v.pos("length") * lambda, "m"), `${v.pos("length")} λ`));
      } else {
        const n = v.int("n", 2, 256);
        const kd = 2 * Math.PI * v.pos("spacing");
        const beta = -kd * Math.cos((v.num("steer") * Math.PI) / 180);
        field = deg.map((d) => arrayFactor(n, kd * Math.cos((d * Math.PI) / 180) + beta));
        rows.push(
          row("Element spacing", eng(v.pos("spacing") * lambda, "m"), `array ${eng((n - 1) * v.pos("spacing") * lambda, "m")} long`),
          row("Phase step", `${(((((beta * 180) / Math.PI + 180) % 360) + 360) % 360 - 180).toFixed(1)}°`, "between neighbours"),
        );
        if (kd * (1 + Math.abs(Math.cos((v.num("steer") * Math.PI) / 180))) >= 2 * Math.PI * (1 - 1e-9))
          rows.push(row("Grating lobes", "yes", "spacing is too wide for this angle", true));
      }
      const top = Math.max(...field);
      if (!(top > 0)) throw new InputError("the pattern is zero everywhere");
      const g = field.map((f) => f / top);
      // Same all the way round the axis: integrate sin θ over 0…180°.
      let sum = 0;
      for (let i = 0; i < 360; i++) sum += ((g[i] ** 2 * Math.sin((deg[i] * Math.PI) / 180) + g[i + 1] ** 2 * Math.sin((deg[i + 1] * Math.PI) / 180)) / 2) * (Math.PI / 360);
      const d = 2 / sum;
      rows.push(row("Directivity", `${(10 * Math.log10(d)).toFixed(2)} dBi`, "for a pattern that is symmetric about its axis"));
      const bw = beamwidth(g);
      if (bw) rows.push(row("Half-power beamwidth", `${bw.toFixed(1)}°`));
      points = deg.map((a, i) => [a, Math.max(20 * Math.log10(g[i] || 1e-12), floor)]);
    }
    return { rows, plots: [{ kind: "polar", title: "Pattern, dB below the peak", floor, traces: [{ name: "Pattern", points }] }] };
  },
};

/** Far field of a thin dipole; kl = half its length in radians. */
export function dipoleField(kl: number, theta: number): number {
  const s = Math.sin(theta);
  return Math.abs(s) < 1e-9 ? 0 : Math.abs((Math.cos(kl * Math.cos(theta)) - Math.cos(kl)) / s);
}

/** |array factor| of n equal elements, 1 at its peak. */
export function arrayFactor(n: number, psi: number): number {
  const s = Math.sin(psi / 2);
  return Math.abs(s) < 1e-9 ? 1 : Math.abs(Math.sin((n * psi) / 2) / (n * s));
}

/** Width of the main lobe at half power, in degrees; null when there is no clear lobe. */
export function beamwidth(g: number[]): number | null {
  const half = Math.SQRT1_2;
  // Look for the peak in 0…180° (the other half mirrors it).
  let top = 0;
  for (let i = 0; i <= 360; i++) if (g[i] > g[top] + 1e-9) top = i;
  const walk = (dir: 1 | -1) => {
    for (let k = 0; k < 720; k++) {
      const i = (((top + dir * k) % 720) + 720) % 720;
      const j = (((top + dir * (k + 1)) % 720) + 720) % 720;
      if (g[j] <= half) return (k + (g[i] - half) / (g[i] - g[j])) * 0.5;
    }
    return null;
  };
  const [a, b] = [walk(-1), walk(1)];
  return a === null || b === null || a + b >= 360 ? null : a + b;
}
