// Phasor arithmetic for `phasor` cells:
//   V = 230 V ∠ 0          (∠, @ or <, angle in degrees; magnitudes are rms)
//   Z = 10 + j5 Ω
//   I = V / Z
//   S = V * conj(I)
//   Vabc = balanced(230 V)     → Vabc_a, Vabc_b, Vabc_c
//   seq(Va, Vb, Vc)            → zero, positive and negative sequence

import { abs, add, arg, conj, div, mul, polar, sub, type C } from "../dsp/complex";
import { parseSI } from "../si";

export interface Phasor {
  z: C;
  /** "V", "A", "Ω", "VA", "S" or "" when unknown. */
  unit: string;
}

export interface PhasorLine {
  line: number;
  name: string | null;
  value: Phasor | null;
  error: string | null;
}

const DEG = Math.PI / 180;
const A: C = polar(1, 120 * DEG);

const UNIT_MUL: Record<string, string> = { "V*A": "VA", "A*Ω": "V", "V*S": "A", "Ω*S": "" };
const UNIT_DIV: Record<string, string> = { "V/A": "Ω", "V/Ω": "A", "A/V": "S", "VA/V": "A", "VA/A": "V", "A/S": "V" };

function times(a: string, b: string): string {
  if (!a || !b) return a || b;
  return UNIT_MUL[`${a}*${b}`] ?? UNIT_MUL[`${b}*${a}`] ?? "?";
}
function over(a: string, b: string): string {
  if (a === b) return "";
  if (!b) return a;
  if (!a) return { Ω: "S", S: "Ω" }[b] ?? "?";
  return UNIT_DIV[`${a}/${b}`] ?? "?";
}

// A small recursive-descent parser: sum → product → angle → unary → atom.
class Parser {
  private tokens: string[];
  private i = 0;
  private vars: Map<string, Phasor>;
  constructor(text: string, vars: Map<string, Phasor>) {
    this.vars = vars;
    const re = /\s*((?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?(?:\s*[fpnuµμmkMGT]?(?:VAr|VA|V|A|Ω|ohm|S|H|F|W)(?![A-Za-z0-9_])|[kmMGuµnp](?![A-Za-z0-9_]))?|[A-Za-z_][A-Za-z0-9_]*|Ω|[-+*/(),∠@<°])/gy;
    this.tokens = [];
    let at = 0;
    while (at < text.length && text.slice(at).trim()) {
      re.lastIndex = at;
      const m = re.exec(text);
      if (!m) throw new Error(`can't read "${text.slice(at).trim()}"`);
      this.tokens.push(m[1]);
      at = re.lastIndex;
    }
  }

  parse(): Phasor {
    const v = this.sum();
    if (this.i < this.tokens.length) throw new Error(`unexpected "${this.tokens[this.i]}"`);
    return v;
  }

  private peek = () => this.tokens[this.i];
  private take(...any: string[]): string | null {
    return any.includes(this.tokens[this.i]) ? this.tokens[this.i++] : null;
  }

  private sum(): Phasor {
    let a = this.product();
    for (let op = this.take("+", "-"); op; op = this.take("+", "-")) {
      const b = this.product();
      if (a.unit && b.unit && a.unit !== b.unit) throw new Error(`can't add ${a.unit} and ${b.unit}`);
      a = { z: (op === "+" ? add : sub)(a.z, b.z), unit: a.unit || b.unit };
    }
    return a;
  }

  private product(): Phasor {
    let a = this.angle();
    for (let op = this.take("*", "/"); op; op = this.take("*", "/")) {
      const b = this.angle();
      if (op === "/" && abs(b.z) === 0) throw new Error("division by zero");
      a = op === "*" ? { z: mul(a.z, b.z), unit: times(a.unit, b.unit) } : { z: div(a.z, b.z), unit: over(a.unit, b.unit) };
    }
    return a;
  }

  private angle(): Phasor {
    const a = this.unary();
    if (!this.take("∠", "@", "<")) return a;
    const b = this.unary();
    this.take("°", "deg");
    return { z: mul(a.z, polar(1, b.z[0] * DEG)), unit: a.unit };
  }

  private unary(): Phasor {
    if (this.take("-")) {
      const a = this.unary();
      return { ...a, z: [-a.z[0], -a.z[1]] };
    }
    this.take("+");
    return this.atom();
  }

  private atom(): Phasor {
    const t = this.peek();
    if (t === undefined) throw new Error("something is missing at the end");
    this.i++;
    if (t === "(") {
      const v = this.sum();
      if (!this.take(")")) throw new Error("missing )");
      // "(3 + j4) Ω"
      const u = this.peek();
      if (u && /^(V|A|Ω|ohm|S|VA)$/.test(u) && !this.vars.has(u)) {
        this.i++;
        return { z: v.z, unit: u === "ohm" ? "Ω" : u };
      }
      return v;
    }
    if (/^[\d.]/.test(t)) {
      const unit = t.match(/(VAr|VA|V|A|Ω|ohm|S|H|F|W)$/)?.[1] ?? "";
      const text = unit ? t.slice(0, -unit.length).trim() : t;
      const n = parseSI(text);
      if (!n) throw new Error(`can't read "${t}"`);
      return { z: [n.unit === "m" ? n.value * 1e-3 : n.value, 0], unit: { ohm: "Ω", VAr: "VA", W: "VA" }[unit] ?? unit };
    }
    // j, j5, or 5 * j
    if (/^[ij]$/.test(t)) {
      const next = this.peek();
      if (next && /^[\d.(]/.test(next)) {
        const v = this.atom();
        return { z: mul(v.z, [0, 1]), unit: v.unit };
      }
      return { z: [0, 1], unit: "" };
    }
    const jn = t.match(/^[ij](\d+)$/);
    if (jn && !this.vars.has(t)) {
      // "j5" reads as a name; a decimal part or unit follows as more tokens.
      const rest = this.peek();
      let unit = "";
      let value = Number(jn[1]);
      if (rest && /^\.\d/.test(rest)) {
        this.i++;
        const m = rest.match(/^(\.\d+)\s*(.*)$/)!;
        value = Number(jn[1] + m[1]);
        unit = m[2];
      } else if (rest && /^(V|A|Ω|ohm|S|VA)$/.test(rest)) {
        this.i++;
        unit = rest;
      }
      return { z: [0, value], unit: unit === "ohm" ? "Ω" : unit };
    }
    if (this.peek() === "(") {
      this.i++;
      const args = [this.sum()];
      while (this.take(",")) args.push(this.sum());
      if (!this.take(")")) throw new Error("missing )");
      return this.call(t, args);
    }
    const v = this.vars.get(t);
    if (!v) throw new Error(`"${t}" isn't defined`);
    return v;
  }

  private call(name: string, args: Phasor[]): Phasor {
    const [a] = args;
    const real = (n: number, unit = a.unit): Phasor => ({ z: [n, 0], unit });
    switch (name) {
      case "conj": return { ...a, z: conj(a.z) };
      case "abs": return real(abs(a.z));
      case "re": return real(a.z[0]);
      case "im": return real(a.z[1]);
      case "angle": return real(arg(a.z) / DEG, "");
      // Line and phase quantities of a balanced star (positive sequence).
      case "line": return { ...a, z: mul(a.z, polar(Math.sqrt(3), 30 * DEG)) };
      case "phase": return { ...a, z: mul(a.z, polar(1 / Math.sqrt(3), -30 * DEG)) };
      case "par": {
        const y = args.reduce<C>((s, p) => add(s, div([1, 0], p.z)), [0, 0]);
        return { ...a, z: div([1, 0], y) };
      }
    }
    throw new Error(`unknown function ${name}()`);
  }
}

/** `3 + j4`, `5 ∠ 53.13`; numbers may have SI prefixes. */
export function parseComplex(text: string): C {
  return new Parser(text, new Map()).parse().z;
}

/** Symmetrical components: zero, positive, negative. */
export function sequence(a: C, b: C, c: C): [C, C, C] {
  const a2 = mul(A, A);
  const third = (z: C): C => [z[0] / 3, z[1] / 3];
  return [
    third(add(a, add(b, c))),
    third(add(a, add(mul(A, b), mul(a2, c)))),
    third(add(a, add(mul(a2, b), mul(A, c)))),
  ];
}

export function evaluate(source: string, param?: (name: string) => number | string | undefined): PhasorLine[] {
  const vars = new Map<string, Phasor>();
  const out: PhasorLine[] = [];
  // Parameters are ordinary names; declared ones win.
  const lookup = new Proxy(vars, {
    get(target, prop) {
      if (prop === "get")
        return (k: string) => {
          const p = target.get(k) ?? param?.(k);
          return typeof p === "number" ? ({ z: [p, 0], unit: "" } satisfies Phasor) : typeof p === "string" ? undefined : p;
        };
      const v = Reflect.get(target, prop);
      return typeof v === "function" ? v.bind(target) : v;
    },
  });
  source.split("\n").forEach((raw, line) => {
    const text = raw.replace(/#.*$/, "").trim();
    if (!text) return;
    const put = (name: string | null, value: Phasor) => {
      if (name) vars.set(name, value);
      out.push({ line, name, value, error: null });
    };
    try {
      const m = text.match(/^([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.+)$/);
      const [name, body] = m ? [m[1], m[2]] : [null, text];
      const set = body.match(/^(balanced|seq)\s*\((.*)\)$/);
      if (set?.[1] === "balanced") {
        const v = new Parser(set[2], lookup).parse();
        const base = name ?? "V";
        ["a", "b", "c"].forEach((p, i) => put(`${base}_${p}`, { ...v, z: mul(v.z, polar(1, -120 * i * DEG)) }));
      } else if (set) {
        const parts = set[2].split(",").map((t) => new Parser(t, lookup).parse());
        if (parts.length !== 3) throw new Error("seq() takes three phasors");
        const s = sequence(parts[0].z, parts[1].z, parts[2].z);
        s.forEach((z, i) => put(`${name ?? "seq"}_${i}`, { z, unit: parts[0].unit }));
      } else put(name, new Parser(body, lookup).parse());
    } catch (e) {
      out.push({ line, name: null, value: null, error: (e as Error).message });
    }
  });
  return out;
}

export const magnitude = (p: Phasor) => abs(p.z);
/** Degrees, −180…180, with rounding noise removed. */
export function degrees(p: Phasor): number {
  if (abs(p.z) < 1e-12) return 0;
  const d = +(arg(p.z) / DEG).toFixed(6);
  return d === -180 ? 180 : d + 0;
}
