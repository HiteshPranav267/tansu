// Numbers with SI prefixes and units, as engineers write them:
// "10k", "4.7µF", "100 nF", "1meg", "2.2kΩ". Same rules as the Rust calc:
// an exact unit name wins, so "m" is metres and "10m" is 10 metres.

const PREFIXES: [string, number][] = [
  ["meg", 1e6],
  ["f", 1e-15],
  ["p", 1e-12],
  ["n", 1e-9],
  ["u", 1e-6],
  ["µ", 1e-6],
  ["μ", 1e-6],
  ["m", 1e-3],
  ["k", 1e3],
  ["M", 1e6],
  ["G", 1e9],
  ["T", 1e12],
];

const UNITS = new Set([
  "Ω", "ohm", "F", "H", "Hz", "s", "V", "A", "W", "J", "C", "S", "N", "Pa", "T", "Wb", "m", "g", "K",
  "mol", "cd", "eV", "min", "rad", "deg", "°", "rpm",
]);

export interface SiValue {
  value: number;
  /** Unit without prefix ("Ω", "F"), or null for a plain number. */
  unit: string | null;
}

export function parseSI(text: string): SiValue | null {
  const m = text.trim().match(/^([+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?)\s*(\S*)$/u);
  if (!m) return null;
  const n = Number(m[1]);
  const suffix = m[2];
  if (!Number.isFinite(n)) return null;
  if (!suffix) return { value: n, unit: null };
  if (UNITS.has(suffix)) return { value: n, unit: suffix === "ohm" ? "Ω" : suffix };
  for (const [p, f] of PREFIXES) {
    if (!suffix.startsWith(p)) continue;
    const rest = suffix.slice(p.length);
    if (rest === "") return { value: n * f, unit: null };
    if (UNITS.has(rest)) return { value: n * f, unit: rest === "ohm" ? "Ω" : rest };
  }
  return null;
}

const ENG: [number, string][] = [
  [-15, "f"], [-12, "p"], [-9, "n"], [-6, "µ"], [-3, "m"], [0, ""], [3, "k"], [6, "M"], [9, "G"], [12, "T"],
];

/** Four significant digits, trailing zeros trimmed. */
export function sig(v: number, digits = 4): string {
  if (!Number.isFinite(v)) return String(v);
  if (v === 0) return "0";
  const a = Math.abs(v);
  if (a >= 1e6 || a < 1e-3) return v.toExponential(digits - 1).replace(/\.?0+e/, "e");
  return String(Number(v.toPrecision(digits)));
}

/** 0.047, "s" → "47 ms"; 22000, null → "22k". */
export function formatSI(v: number, unit: string | null = null, digits = 4): string {
  if (!Number.isFinite(v) || v === 0) return unit ? `${sig(v)} ${unit}` : sig(v);
  const e3 = Math.floor(Math.log10(Math.abs(v)) / 3) * 3;
  const hit = ENG.find(([e]) => e === e3);
  if (!hit) return unit ? `${sig(v, digits)} ${unit}` : sig(v, digits);
  let m = Number((v / 10 ** e3).toPrecision(digits));
  let p = hit[1];
  if (Math.abs(m) >= 1000 && e3 < 12) {
    m /= 1000;
    p = ENG.find(([e]) => e === e3 + 3)?.[1] ?? p;
  }
  return unit ? `${m} ${p}${unit}` : `${m}${p}`;
}
