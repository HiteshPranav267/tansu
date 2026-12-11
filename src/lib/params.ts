// Parameter declarations (SPEC "Interactive parameters"), written in a
// `param` cell, one per line, or inline in text as {{R = slider(1k, 100k, 10k, log)}}:
//
//   R = slider(1k, 100k, 10k, log)     min, max, default, options
//   C = number(100nF)                  free number box
//   shape = select(sine, square)       first option is the default
//   ac = toggle(on)                    on / off
//   gain = 2.5                         shorthand for number(2.5)

import { parseSI } from "./si";

export type ParamKind = "slider" | "number" | "select" | "toggle";
export type ParamVal = number | string | boolean;

export interface ParamDecl {
  name: string;
  kind: ParamKind;
  default: ParamVal;
  unit: string | null;
  min?: number;
  max?: number;
  log?: boolean;
  /** Slider step in SI units; 0 means smooth. */
  step?: number;
  options?: string[];
}

export type Parsed = { decl: ParamDecl } | { error: string };

const NAME = /^[A-Za-z_][A-Za-z0-9_]*$/;

function num(text: string, what: string): { value: number; unit: string | null } {
  const v = parseSI(text);
  if (!v) throw new Error(`${what}: "${text}" is not a number`);
  return v;
}

export function parseDecl(line: string): Parsed | null {
  const code = line.replace(/\s+#.*$/, "").trim();
  if (!code || code.startsWith("#")) return null;
  const eq = code.indexOf("=");
  if (eq < 0) return { error: `expected "name = …"` };
  const name = code.slice(0, eq).trim();
  const rhs = code.slice(eq + 1).trim();
  if (!NAME.test(name)) return { error: `"${name}" is not a valid name` };
  try {
    const call = rhs.match(/^(slider|number|select|toggle)\s*\((.*)\)$/s);
    if (!call) {
      const v = num(rhs, name);
      return { decl: { name, kind: "number", default: v.value, unit: v.unit } };
    }
    const kind = call[1] as ParamKind;
    const args = call[2].split(",").map((a) => a.trim()).filter(Boolean);
    if (kind === "select") {
      if (!args.length) throw new Error("select needs options");
      return { decl: { name, kind, default: args[0], unit: null, options: args } };
    }
    if (kind === "toggle") {
      const on = /^(on|true|1|yes)$/i.test(args[0] ?? "off");
      return { decl: { name, kind, default: on, unit: null } };
    }
    if (kind === "number") {
      const v = num(args[0] ?? "0", name);
      return { decl: { name, kind, default: v.value, unit: v.unit } };
    }
    const [lo, hi, def] = args.slice(0, 3).map((a, i) => num(a, `${name} ${["min", "max", "default"][i]}`));
    if (!lo || !hi) throw new Error("slider needs min and max");
    const flags = args.slice(3);
    const log = flags.includes("log");
    if (log && (lo.value <= 0 || hi.value <= 0)) throw new Error("a log slider needs min and max above 0");
    if (lo.value >= hi.value) throw new Error("slider min must be below max");
    const stepFlag = flags.find((f) => f.startsWith("step="));
    const step = stepFlag ? num(stepFlag.slice(5), `${name} step`).value : 0;
    const d = def?.value ?? (log ? Math.sqrt(lo.value * hi.value) : (lo.value + hi.value) / 2);
    return {
      decl: {
        name,
        kind,
        min: lo.value,
        max: hi.value,
        default: Math.min(hi.value, Math.max(lo.value, d)),
        log,
        step,
        unit: lo.unit ?? hi.unit ?? def?.unit ?? null,
      },
    };
  } catch (e) {
    return { error: e instanceof Error ? e.message : String(e) };
  }
}

/** Inline declarations in a text cell: {{name = kind(...)}}. */
export const INLINE_DECL = /\{\{\s*([A-Za-z_][A-Za-z0-9_]*\s*=[^{}]*?)\s*\}\}/g;

/** All declarations of a notebook, in order. The first one of a name wins. */
export function collectDecls(cells: { kind: string; lang?: string; source: string }[]): ParamDecl[] {
  const out = new Map<string, ParamDecl>();
  const add = (p: Parsed | null) => {
    if (p && "decl" in p && !out.has(p.decl.name)) out.set(p.decl.name, p.decl);
  };
  for (const c of cells) {
    if (c.kind === "code" && (c.lang === "param" || c.lang === "params")) {
      for (const line of c.source.split("\n")) add(parseDecl(line));
    } else if (c.kind === "text") {
      for (const m of c.source.matchAll(INLINE_DECL)) add(parseDecl(m[1]));
    }
  }
  return [...out.values()];
}

/** Does this code use the parameter (as a whole word)? */
export function usesName(source: string, name: string): boolean {
  return new RegExp(`(^|[^A-Za-z0-9_])${name}([^A-Za-z0-9_]|$)`).test(source);
}
