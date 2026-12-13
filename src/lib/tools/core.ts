// The calculators: buck converters, filters, batteries, trace widths…
// Each one is a list of fields and a pure function from their values to a
// report. The same definition drives notebook cells (`key = value` lines) and
// the Quick tools window (a form).

import { formatSI, parseSI } from "../si";

export interface Field {
  key: string;
  label: string;
  /** As you would type it: `12 V`, `100k`, `buck`. */
  value: string;
  unit?: string;
  options?: string[];
  /** Only shown / listed when this holds, e.g. for one converter type. */
  when?: (get: (key: string) => string) => boolean;
  /** Empty is allowed and means "work it out". */
  optional?: boolean;
}

export interface Row {
  name: string;
  value: string;
  note?: string;
  warn?: boolean;
}

export interface LinePlot {
  kind: "line";
  title: string;
  x: number[];
  series: { name: string; y: number[] }[];
  logX?: boolean;
  xUnit?: string;
  yUnit?: string;
  yLabel?: string;
  height?: number;
}

/** Points and curves on equal or free axes: pole-zero, constellation, I-V, eye. */
export interface XyPlot {
  kind: "xy";
  title: string;
  shapes: {
    name?: string;
    mark: "line" | "dot" | "cross" | "ring";
    points: [number, number][];
    /** Index into the theme's series colours; same name = same colour. */
    colour?: number;
    dash?: boolean;
    faint?: boolean;
  }[];
  equal?: boolean;
  unitCircle?: boolean;
  /** Log y axis: plot positive values by decades. */
  logY?: boolean;
  xLabel?: string;
  yLabel?: string;
  height?: number;
  /** No axis numbers (band diagrams and other sketches). */
  bare?: boolean;
}

/** Radiation patterns: angle in degrees from the top, level in dB (≤ 0). */
export interface PolarPlot {
  kind: "polar";
  title: string;
  traces: { name: string; points: [number, number][] }[];
  floor: number;
}

export type Plot = LinePlot | XyPlot | PolarPlot;

export interface Report {
  rows?: Row[];
  plots?: Plot[];
  tables?: { title: string; header: string[]; rows: string[][] }[];
  /** Generated code, shown with copy and save buttons. */
  files?: { name: string; text: string }[];
  notes?: string[];
}

export interface ToolContext {
  /** A notebook parameter's value, in SI units. */
  param?: (name: string) => number | string | undefined;
  /** Evaluate calc lines (Rust); one result per line. */
  calc?: (lines: string[]) => Promise<(number | null)[]>;
  /** Read a text file of the notebook. */
  read?: (rel: string) => Promise<string>;
}

export interface Tool {
  id: string;
  name: string;
  /** Group in the Quick tools list. */
  group: string;
  fields: Field[];
  compute: (v: Values, ctx: ToolContext) => Report | Promise<Report>;
}

/** Thrown for a value the user can fix. */
export class InputError extends Error {}

/** Typed access to the values of a cell or form. */
export class Values {
  private fields: Field[];
  private raw: Map<string, string>;
  private ctx: ToolContext;
  constructor(fields: Field[], raw: Map<string, string>, ctx: ToolContext = {}) {
    this.fields = fields;
    this.raw = raw;
    this.ctx = ctx;
  }

  private field(key: string): Field {
    const f = this.fields.find((f) => f.key === key);
    if (!f) throw new Error(`unknown field ${key}`);
    return f;
  }

  has(key: string): boolean {
    return this.str(key) !== "";
  }

  str(key: string): string {
    const v = this.raw.get(key)?.trim();
    const f = this.field(key);
    const text = v || (f.optional ? "" : f.value);
    if (f.options && text && !f.options.includes(text.toLowerCase())) {
      throw new InputError(`${key}: pick one of ${f.options.join(", ")}`);
    }
    return f.options ? text.toLowerCase() : text;
  }

  num(key: string): number {
    return this.parse(key, this.str(key));
  }

  /** Must be above zero. */
  pos(key: string): number {
    const n = this.num(key);
    if (!(n > 0)) throw new InputError(`${key} must be more than zero`);
    return n;
  }

  int(key: string, min: number, max: number): number {
    const n = this.num(key);
    if (!Number.isInteger(n) || n < min || n > max) throw new InputError(`${key} must be a whole number from ${min} to ${max}`);
    return n;
  }

  /** `1, 2, 3` or `0..5 step 1` */
  list(key: string): number[] {
    const text = this.str(key);
    const range = text.match(/^(.+?)\s*\.\.\s*(.+?)(?:\s+step\s+(.+))?$/i);
    if (range) {
      const [a, b] = [this.parse(key, range[1]), this.parse(key, range[2])];
      const step = range[3] ? this.parse(key, range[3]) : (b - a) / 4;
      const n = Math.floor((b - a) / step + 1e-9) + 1;
      if (!(n > 0 && n <= 50)) throw new InputError(`${key}: that range has no values, or more than 50`);
      return Array.from({ length: n }, (_, i) => a + i * step);
    }
    return text.split(/[,;]/).filter((s) => s.trim()).map((s) => this.parse(key, s));
  }

  private parse(key: string, text: string): number {
    const t = text.trim();
    if (!t) throw new InputError(`${key} is empty`);
    const p = this.ctx.param?.(t);
    if (typeof p === "number") return p;
    const unit = this.field(key).unit;
    const n = quantity(t, unit);
    if (n === null) throw new InputError(`${key}: can't read "${t}"${unit ? ` as a value in ${unit}` : ""}`);
    return n;
  }
}

/** `4.7 kΩ` with unit "Ω" → 4700. The unit may be left out; a different one is an error. */
export function quantity(text: string, unit?: string): number | null {
  let t = text.trim();
  if (unit && t.endsWith(unit)) {
    t = t.slice(0, -unit.length).trim();
    const bare = parseSI(t);
    if (!bare) return null;
    return bare.unit === "m" ? bare.value * 1e-3 : bare.unit === null ? bare.value : null;
  }
  const si = parseSI(t);
  if (!si) return null;
  // "10m" on its own is milli here, not metres, unless metres are wanted.
  if (si.unit === "m" && unit !== "m") return si.value * 1e-3;
  return si.unit === null || si.unit === (unit ?? null) ? si.value : null;
}

/** `key = value` lines; `#` starts a comment. */
export function parseCell(source: string, fields: Field[]): { raw: Map<string, string>; problems: string[] } {
  const raw = new Map<string, string>();
  const problems: string[] = [];
  for (const line of source.split("\n")) {
    const text = line.replace(/(^|\s)#.*$/, "").trim();
    if (!text) continue;
    const eq = text.indexOf("=");
    const key = (eq < 0 ? text : text.slice(0, eq)).trim();
    const f = fields.find((f) => f.key.toLowerCase() === key.toLowerCase());
    if (eq < 0) problems.push(`"${text}" should look like key = value`);
    else if (!f) problems.push(`"${key}" isn't used here. Fields: ${fields.map((f) => f.key).join(", ")}`);
    else raw.set(f.key, text.slice(eq + 1).trim());
  }
  return { raw, problems };
}

/** Fields that apply to the current values (a flyback has a turns ratio, a buck doesn't). */
export function activeFields(tool: Tool, raw: Map<string, string>): Field[] {
  const get = (key: string) => (raw.get(key) || tool.fields.find((f) => f.key === key)?.value || "").toLowerCase();
  return tool.fields.filter((f) => !f.when || f.when(get));
}

/** The text of a new cell: every field with its default. */
export function starter(tool: Tool, raw = new Map<string, string>()): string {
  const fields = activeFields(tool, raw);
  const w = Math.max(...fields.map((f) => f.key.length));
  return fields
    .map((f) => {
      const value = raw.get(f.key) ?? f.value;
      const hint = f.options ? f.options.join(" | ") : f.label;
      return `${f.key.padEnd(w)} = ${value.padEnd(10)} # ${hint}`;
    })
    .join("\n");
}

// ---- shared formatting ----

export const eng = (v: number, unit = "", digits = 4) => formatSI(v, unit || null, digits);
export const pct = (v: number, digits = 2) => `${+(100 * v).toFixed(digits)} %`;
export const row = (name: string, value: string, note?: string, warn = false): Row => ({ name, value, note, warn });

export function linspace(a: number, b: number, n: number): number[] {
  return Array.from({ length: n }, (_, i) => a + ((b - a) * i) / (n - 1));
}
export function logspace(a: number, b: number, n: number): number[] {
  return linspace(Math.log10(a), Math.log10(b), n).map((e) => 10 ** e);
}
