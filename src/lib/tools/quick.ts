// Quick bench tools: PCB traces, dividers, resistor values and colours,
// wire gauge, unit conversion.

import { parseSI } from "../si";
import { eng, InputError, quantity, row, type Report, type Row, type Tool } from "./core";

const E24 = [10, 11, 12, 13, 15, 16, 18, 20, 22, 24, 27, 30, 33, 36, 39, 43, 47, 51, 56, 62, 68, 75, 82, 91];

/** Values of a series within one decade, 1 ≤ v < 10. */
export function eseries(name: string): number[] {
  if (name === "e96") return Array.from({ length: 96 }, (_, i) => +(10 ** (i / 96)).toFixed(2));
  const every = name === "e12" ? 2 : 1;
  return E24.filter((_, i) => i % every === 0).map((v) => v / 10);
}

/** Nearest standard values: below, above, and the closer one (by ratio). */
export function nearest(v: number, name: string): { below: number; above: number; best: number } {
  const dec = 10 ** Math.floor(Math.log10(v) + 1e-12);
  const all = [...eseries(name), 10].map((e) => +(e * dec).toPrecision(6));
  const above = all.find((e) => e >= v * (1 - 1e-9))!;
  const below = [...all].reverse().find((e) => e <= v * (1 + 1e-9)) ?? +(eseries(name).at(-1)! * (dec / 10)).toPrecision(6);
  return { below, above, best: v / below <= above / v ? below : above };
}

/** IPC-2221 trace width in metres. `inner` layers carry half as much. */
export function traceWidth(i: number, rise: number, copper: number, inner: boolean): number {
  const mil2 = (i / ((inner ? 0.024 : 0.048) * rise ** 0.44)) ** (1 / 0.725);
  return (mil2 * 25.4e-6 ** 2) / copper;
}

const RHO_CU = 1.724e-8;

export const trace: Tool = {
  id: "trace",
  name: "PCB trace width (IPC-2221)",
  group: "Quick",
  fields: [
    { key: "current", label: "Current", value: "2 A", unit: "A" },
    { key: "rise", label: "Temperature rise, °C", value: "10" },
    { key: "copper", label: "Copper weight, oz", value: "1" },
    { key: "length", label: "Trace length", value: "50 mm", unit: "m" },
  ],
  compute(v): Report {
    const [i, rise, len] = ["current", "rise", "length"].map((k) => v.pos(k));
    const t = v.pos("copper") * 34.8e-6;
    const side = (inner: boolean, name: string): Row[] => {
      const w = traceWidth(i, rise, t, inner);
      const r = (RHO_CU * (1 + 0.00393 * (5 + rise)) * len) / (w * t);
      return [
        row(`Width, ${name}`, eng(w, "m"), `${(w / 25.4e-6).toFixed(1)} mil`),
        row(`Drop, ${name}`, eng(i * r, "V"), `${eng(r, "Ω")}, ${eng(i * i * r, "W")}`),
      ];
    };
    const notes = ["IPC-2221 is fitted up to 35 A, 100 °C of rise and 10 mm of width."];
    return { rows: [...side(false, "outer layer"), ...side(true, "inner layer")], notes };
  },
};

/** Characteristic impedance and effective permittivity of a microstrip (Hammerstad–Jensen). */
export function microstripZ(w: number, h: number, t: number, er: number): { z: number; eeff: number } {
  const u0 = w / h;
  // Finite copper thickness makes the strip look wider.
  const T = t / h;
  const widen = (e: number) => {
    if (T <= 0) return u0;
    const d1 = (T / Math.PI) * Math.log(1 + (4 * Math.E) / (T * (1 / Math.tanh(Math.sqrt(6.517 * u0))) ** 2));
    return u0 + (e === 1 ? d1 : (d1 * (1 + 1 / Math.cosh(Math.sqrt(e - 1)))) / 2);
  };
  const z1 = (u: number) => {
    const f = 6 + (2 * Math.PI - 6) * Math.exp(-((30.666 / u) ** 0.7528));
    return 59.96 * Math.log(f / u + Math.sqrt(1 + (2 / u) ** 2));
  };
  const eff = (u: number) => {
    const a = 1 + Math.log((u ** 4 + (u / 52) ** 2) / (u ** 4 + 0.432)) / 49 + Math.log(1 + (u / 18.1) ** 3) / 18.7;
    const b = 0.564 * ((er - 0.9) / (er + 3)) ** 0.053;
    return (er + 1) / 2 + ((er - 1) / 2) * (1 + 10 / u) ** (-a * b);
  };
  const ur = widen(er);
  const e = eff(ur);
  return { z: z1(ur) / Math.sqrt(e), eeff: e * (z1(widen(1)) / z1(ur)) ** 2 };
}

export const microstrip: Tool = {
  id: "microstrip",
  name: "Microstrip impedance",
  group: "Quick",
  fields: [
    { key: "er", label: "Relative permittivity", value: "4.3" },
    { key: "h", label: "Height above the plane", value: "0.2 mm", unit: "m" },
    { key: "t", label: "Copper thickness", value: "35 µm", unit: "m" },
    { key: "w", label: "Trace width (empty = find it)", value: "", unit: "m", optional: true },
    { key: "z0", label: "Target impedance", value: "50 Ω", unit: "Ω" },
  ],
  compute(v): Report {
    const [er, h, z0] = ["er", "h", "z0"].map((k) => v.pos(k));
    if (er < 1) throw new InputError("er must be 1 or more");
    const t = v.num("t");
    // Impedance falls steadily with width: bisect on a log scale.
    let [lo, hi] = [h / 100, h * 100];
    for (let i = 0; i < 80; i++) {
      const m = Math.sqrt(lo * hi);
      if (microstripZ(m, h, t, er).z > z0) lo = m;
      else hi = m;
    }
    const reachable = Math.abs(microstripZ(lo, h, t, er).z - z0) < 0.01 * z0;
    const rows: Row[] = [];
    const w = v.has("w") ? v.pos("w") : lo;
    const m = microstripZ(w, h, t, er);
    if (v.has("w")) rows.push(row("Impedance", eng(m.z, "Ω"), `at ${eng(w, "m")} wide`));
    rows.push(
      reachable ? row(`Width for ${eng(z0, "Ω")}`, eng(lo, "m"), `${(lo / 25.4e-6).toFixed(1)} mil`) : row(`Width for ${eng(z0, "Ω")}`, "out of reach", undefined, true),
      row("Effective permittivity", m.eeff.toFixed(3)),
      row("Delay", `${((Math.sqrt(m.eeff) / 299792458) * 1e9).toFixed(2)} ns/m`, `${((Math.sqrt(m.eeff) / 299792458) * 1e12 * 0.0254).toFixed(1)} ps per inch`),
    );
    return { rows, notes: ["Hammerstad–Jensen formulas at low frequency. Solder mask lowers the result by one or two ohms."] };
  },
};

export const divider: Tool = {
  id: "divider",
  name: "Voltage divider",
  group: "Quick",
  fields: [
    { key: "vin", label: "Input voltage", value: "12 V", unit: "V" },
    { key: "vout", label: "Output voltage", value: "3.3 V", unit: "V" },
    { key: "series", label: "Resistor series", value: "e24", options: ["e12", "e24", "e96"] },
    { key: "total", label: "Total resistance, about", value: "20 kΩ", unit: "Ω" },
    { key: "load", label: "Load resistance on the output", value: "", unit: "Ω", optional: true },
  ],
  compute(v): Report {
    const [vin, vout, total] = ["vin", "vout", "total"].map((k) => v.pos(k));
    if (vout >= vin) throw new InputError("vout must be below vin");
    const series = v.str("series");
    const load = v.has("load") ? v.pos("load") : Infinity;
    const e = eseries(series);
    const pairs: { r1: number; r2: number; out: number; err: number; off: number }[] = [];
    const dec0 = Math.floor(Math.log10(total));
    for (let d = dec0 - 4; d <= dec0; d++)
      for (const m of e) {
        const r2 = +(m * 10 ** d).toPrecision(6);
        const low = 1 / (1 / r2 + 1 / load);
        const near = nearest(low * (vin / vout - 1), series);
        for (const r1 of [near.below, near.above]) {
          const sum = r1 + r2;
          if (sum < total / 3 || sum > total * 3) continue;
          const out = (vin * low) / (r1 + low);
          pairs.push({ r1, r2, out, err: out / vout - 1, off: Math.abs(Math.log(sum / total)) });
        }
      }
    if (!pairs.length) throw new InputError("no pair fits: try another total resistance");
    pairs.sort((a, b) => Math.abs(a.err) + 1e-4 * a.off - (Math.abs(b.err) + 1e-4 * b.off));
    const best = pairs.slice(0, 6);
    const p = best[0];
    return {
      rows: [
        row("R1, from the input", eng(p.r1, "Ω")),
        row("R2, to ground", eng(p.r2, "Ω")),
        row("Output", eng(p.out, "V", 5), `${p.err >= 0 ? "+" : ""}${(100 * p.err).toFixed(2)} %`),
        row("Current", eng(vin / (p.r1 + 1 / (1 / p.r2 + 1 / load)), "A")),
      ],
      tables: [{
        title: "Closest pairs", header: ["R1", "R2", "Output", "Error"],
        rows: best.map((b) => [eng(b.r1, "Ω"), eng(b.r2, "Ω"), eng(b.out, "V", 5), `${(100 * b.err).toFixed(2)} %`]),
      }],
    };
  },
};

export const standard: Tool = {
  id: "eseries",
  name: "Standard values (E12, E24, E96)",
  group: "Quick",
  fields: [{ key: "value", label: "Wanted value", value: "4.8k" }],
  compute(v): Report {
    const text = v.str("value");
    const si = parseSI(text);
    const x = si?.value ?? v.pos("value");
    if (!(x > 0)) throw new InputError("value must be more than zero");
    const unit = si?.unit ?? "";
    const err = (n: number) => `${n >= x ? "+" : "−"}${Math.abs(100 * (n / x - 1)).toFixed(2)} %`;
    return {
      tables: [{
        title: `Around ${eng(x, unit)}`, header: ["Series", "Below", "Above", "Closest", "Error"],
        rows: ["e12", "e24", "e96"].map((s) => {
          const n = nearest(x, s);
          return [s.toUpperCase(), eng(n.below, unit), eng(n.above, unit), eng(n.best, unit), err(n.best)];
        }),
      }],
    };
  },
};

const COLOURS = ["black", "brown", "red", "orange", "yellow", "green", "blue", "violet", "grey", "white"];
const TOLERANCE: Record<string, number> = { brown: 1, red: 2, green: 0.5, blue: 0.25, violet: 0.1, grey: 0.05, gold: 5, silver: 10 };

/** Colour bands → value and tolerance; three to six bands. */
export function readBands(text: string): { value: number; tol: number } {
  const b = text.toLowerCase().replace(/gray/g, "grey").replace(/purple/g, "violet").split(/[\s,-]+/).filter(Boolean);
  if (b.length < 3 || b.length > 6) throw new InputError("give three to six colours");
  const digits = b.length >= 5 ? 3 : 2;
  const digit = (c: string) => {
    const i = COLOURS.indexOf(c);
    if (i < 0) throw new InputError(`"${c}" isn't a digit colour`);
    return i;
  };
  const n = b.slice(0, digits).reduce((s, c) => s * 10 + digit(c), 0);
  const m = b[digits] === "gold" ? -1 : b[digits] === "silver" ? -2 : digit(b[digits]);
  const t = b[digits + 1];
  if (t !== undefined && TOLERANCE[t] === undefined) throw new InputError(`"${t}" isn't a tolerance colour`);
  return { value: n * 10 ** m, tol: t ? TOLERANCE[t] : 20 };
}

/** Value → colour bands (4 bands for two digits, 5 for three). */
export function writeBands(v: number, tol: number): string[] {
  const digits = Number(v.toPrecision(2)) === Number(v.toPrecision(12)) ? 2 : 3;
  let exp = Math.floor(Math.log10(v) + 1e-12) - digits + 1;
  let n = Math.round(v / 10 ** exp);
  if (n === 10 ** digits) [n, exp] = [n / 10, exp + 1];
  if (exp < -2 || exp > 9) throw new InputError("out of range for colour bands");
  const mult = exp === -1 ? "gold" : exp === -2 ? "silver" : COLOURS[exp];
  const t = Object.entries(TOLERANCE).find(([, p]) => p === tol)?.[0];
  return [...String(n)].map((d) => COLOURS[+d]).concat(mult, t ?? []);
}

export const colours: Tool = {
  id: "bands",
  name: "Resistor colour code",
  group: "Quick",
  fields: [
    { key: "bands", label: "Colours, first band first", value: "yellow violet red gold" },
    { key: "value", label: "…or a value to turn into colours", value: "", unit: "Ω", optional: true },
    { key: "tol", label: "Tolerance, %", value: "1" },
  ],
  compute(v): Report {
    if (v.has("value")) {
      const x = v.pos("value");
      return { rows: [row(eng(x, "Ω"), writeBands(x, v.num("tol")).join(" · "), `±${v.num("tol")} %`)] };
    }
    const r = readBands(v.str("bands"));
    const spread = (r.value * r.tol) / 100;
    return { rows: [row("Resistor", `${eng(r.value, "Ω")} ±${r.tol} %`, `${eng(r.value - spread, "Ω")} to ${eng(r.value + spread, "Ω")}`)] };
  },
};

export const wire: Tool = {
  id: "wire",
  name: "Wire gauge",
  group: "Quick",
  fields: [
    { key: "awg", label: "AWG (0 = 1/0, −1 = 2/0 …)", value: "22" },
    { key: "area", label: "…or a cross-section, mm²", value: "", optional: true },
    { key: "length", label: "Wire length, one way", value: "1 m", unit: "m" },
    { key: "current", label: "Current", value: "1 A", unit: "A" },
  ],
  compute(v): Report {
    const d = v.has("area") ? Math.sqrt((4 * v.pos("area")) / Math.PI) : 0.127 * 92 ** ((36 - v.num("awg")) / 39);
    const area = (Math.PI * d * d) / 4;
    const gauge = 36 - 39 * (Math.log(d / 0.127) / Math.log(92));
    const r = RHO_CU / (area * 1e-6);
    const [len, i] = [v.pos("length"), v.num("current")];
    const density = i / area;
    return {
      rows: [
        row("Size", `AWG ${Math.abs(gauge - Math.round(gauge)) < 0.02 ? Math.round(gauge) : gauge.toFixed(1)}`),
        row("Diameter", `${d.toFixed(3)} mm`, `${(d / 0.0254).toFixed(1)} mil, solid copper`),
        row("Cross-section", `${area.toPrecision(4)} mm²`),
        row("Resistance", `${(1000 * r).toPrecision(4)} mΩ/m`, "at 20 °C"),
        row("Drop, there and back", eng(2 * len * r * i, "V"), eng(2 * len * r * i * i, "W")),
        row("Current density", `${density.toFixed(2)} A/mm²`, density > 10 ? "will get hot" : density > 5 ? "fine in free air, not in a bundle" : "comfortable", density > 10),
      ],
    };
  },
};

// Unit → [quantity, factor to SI]. Temperatures and levels are handled apart.
const UNITS: Record<string, [string, number]> = {
  m: ["length", 1], mm: ["length", 1e-3], cm: ["length", 1e-2], km: ["length", 1e3], um: ["length", 1e-6], "µm": ["length", 1e-6], nm: ["length", 1e-9],
  in: ["length", 0.0254], mil: ["length", 25.4e-6], ft: ["length", 0.3048], yd: ["length", 0.9144], mi: ["length", 1609.344], nmi: ["length", 1852],
  mm2: ["area", 1e-6], cm2: ["area", 1e-4], m2: ["area", 1], in2: ["area", 6.4516e-4],
  kg: ["mass", 1], g: ["mass", 1e-3], mg: ["mass", 1e-6], lb: ["mass", 0.45359237], oz: ["mass", 0.028349523125],
  N: ["force", 1], kN: ["force", 1e3], kgf: ["force", 9.80665], lbf: ["force", 4.4482216152605],
  Nm: ["torque", 1], "kgf.cm": ["torque", 0.0980665], "lbf.ft": ["torque", 1.3558179483314], "ozf.in": ["torque", 0.00706155181],
  Pa: ["pressure", 1], kPa: ["pressure", 1e3], MPa: ["pressure", 1e6], bar: ["pressure", 1e5], psi: ["pressure", 6894.757293], atm: ["pressure", 101325], mmHg: ["pressure", 133.322387],
  J: ["energy", 1], kJ: ["energy", 1e3], MJ: ["energy", 1e6], Wh: ["energy", 3600], kWh: ["energy", 3.6e6], cal: ["energy", 4.184], kcal: ["energy", 4184], eV: ["energy", 1.602176634e-19], BTU: ["energy", 1055.05585],
  W: ["power", 1], mW: ["power", 1e-3], kW: ["power", 1e3], hp: ["power", 745.699872],
  "m/s": ["speed", 1], "km/h": ["speed", 1 / 3.6], mph: ["speed", 0.44704], kn: ["speed", 1852 / 3600], "ft/min": ["speed", 0.00508],
  rad: ["angle", 1], deg: ["angle", Math.PI / 180], turn: ["angle", 2 * Math.PI],
  "rad/s": ["rotation", 1], rpm: ["rotation", Math.PI / 30], Hz: ["rotation", 2 * Math.PI],
  T: ["flux density", 1], mT: ["flux density", 1e-3], G: ["flux density", 1e-4],
  s: ["time", 1], min: ["time", 60], h: ["time", 3600], day: ["time", 86400],
  B: ["data", 8], bit: ["data", 1], kB: ["data", 8e3], MB: ["data", 8e6], GB: ["data", 8e9], KiB: ["data", 8192], MiB: ["data", 8 * 2 ** 20], GiB: ["data", 8 * 2 ** 30],
};
const TEMP: Record<string, [(x: number) => number, (k: number) => number]> = {
  K: [(x) => x, (k) => k],
  C: [(x) => x + 273.15, (k) => k - 273.15],
  F: [(x) => ((x - 32) * 5) / 9 + 273.15, (k) => ((k - 273.15) * 9) / 5 + 32],
};
// dBm and volts across 50 Ω sit beside watts.
const LEVEL: Record<string, [(x: number) => number, (w: number) => number]> = {
  W: [(x) => x, (w) => w],
  mW: [(x) => x * 1e-3, (w) => w * 1e3],
  dBm: [(x) => 10 ** (x / 10) * 1e-3, (w) => 10 * Math.log10(w * 1e3)],
  dBW: [(x) => 10 ** (x / 10), (w) => 10 * Math.log10(w)],
  "Vrms@50": [(x) => (x * x) / 50, (w) => Math.sqrt(w * 50)],
  "Vpp@50": [(x) => (x * x) / 400, (w) => Math.sqrt(w * 400)],
};

export function convertUnits(x: number, from: string): { kind: string; all: [string, number][] } {
  const clean = from.replace("°", "").replace("²", "2").replace("·", "").replace("μ", "µ");
  if (TEMP[clean]) return { kind: "temperature", all: Object.entries(TEMP).map(([u, [, f]]) => [u === "K" ? u : `°${u}`, f(TEMP[clean][0](x))]) };
  if (LEVEL[clean] && !["W", "mW"].includes(clean)) return { kind: "level", all: Object.entries(LEVEL).map(([u, [, f]]) => [u, f(LEVEL[clean][0](x))]) };
  const u = UNITS[clean];
  if (!u) throw new InputError(`"${from}" isn't in the list. Try ${Object.keys(UNITS).slice(6, 14).join(", ")}, dBm, °C…`);
  const all = Object.entries(UNITS).filter(([n, [k]]) => k === u[0] && n !== "µm").map(([n, [, f]]): [string, number] => [n, (x * u[1]) / f]);
  if (u[0] === "power" && x > 0) all.push(["dBm", LEVEL.dBm[1](x * u[1])]);
  return { kind: u[0], all };
}

export const convert: Tool = {
  id: "convert",
  name: "Unit conversion",
  group: "Quick",
  fields: [{ key: "value", label: "A value with its unit", value: "25.4 mm" }],
  compute(v): Report {
    const m = v.str("value").match(/^([-+]?[\d.]+(?:e[-+]?\d+)?)\s*(\S+)$/i);
    const x = m ? quantity(m[1]) : null;
    if (!m || x === null) throw new InputError("write a number and a unit, such as 3 in or 20 dBm");
    const r = convertUnits(x, m[2]);
    return { rows: r.all.map(([u, n]) => row(u, `${+n.toPrecision(7)}`)), notes: [`Kind: ${r.kind}`] };
  },
};
