// One bit pattern, many readings: unsigned, signed, fixed point, IEEE-754.
// Everything works on BigInt so 64-bit values stay exact.

export interface NumCell {
  bits: bigint;
  width: number;
  /** Fraction bits for the Qm.n reading. */
  frac: number;
  /** What the typed number became after rounding, when it wasn't a bit pattern. */
  rounded: string | null;
}

const mask = (w: number) => (1n << BigInt(w)) - 1n;

/** [exponent bits, fraction bits] */
export const IEEE: Record<string, [number, number]> = { half: [5, 10], single: [8, 23], double: [11, 52] };

export const toSigned = (b: bigint, w: number): bigint => ((b >> BigInt(w - 1)) & 1n ? b - (1n << BigInt(w)) : b);

/** Round a double to the nearest value of a float format, ties to even. */
export function encodeFloat(x: number, kind: string): bigint {
  const [E, F] = IEEE[kind];
  const view = new DataView(new ArrayBuffer(8));
  view.setFloat64(0, x);
  const raw = view.getBigUint64(0);
  if (kind === "double") return raw;
  const sign = (raw >> 63n) << BigInt(E + F);
  const top = (1n << BigInt(E)) - 1n;
  if (Number.isNaN(x)) return (top << BigInt(F)) | (1n << BigInt(F - 1));
  if (!Number.isFinite(x)) return sign | (top << BigInt(F));
  const bias = 2 ** (E - 1) - 1;
  const exp = Number((raw >> 52n) & 0x7ffn) - 1023;
  const mant = (raw & mask(52)) | (1n << 52n);
  if (x === 0 || exp < -bias - F) return sign;
  // Below the smallest normal, more of the mantissa is shifted out.
  const e = Math.max(exp, 1 - bias);
  const shift = BigInt(52 - F + (e - exp));
  let m = mant >> shift;
  const rest = mant & mask(Number(shift));
  const half = 1n << (shift - 1n);
  if (rest > half || (rest === half && m & 1n)) m++;
  // A carry out of the mantissa moves into the exponent by itself.
  const code = exp < 1 - bias ? m : (BigInt(e + bias - 1) << BigInt(F)) + m;
  return sign | (code >= top << BigInt(F) ? top << BigInt(F) : code);
}

export function decodeFloat(b: bigint, kind: string): number {
  const [E, F] = IEEE[kind];
  const s = (b >> BigInt(E + F)) & 1n ? -1 : 1;
  const e = Number((b >> BigInt(F)) & mask(E));
  const f = Number(b & mask(F));
  const bias = 2 ** (E - 1) - 1;
  if (e === 2 ** E - 1) return f ? NaN : s * Infinity;
  if (e === 0) return s * f * 2 ** (1 - bias - F);
  return s * (1 + f / 2 ** F) * 2 ** (e - bias);
}

/** Exact decimal text of a fixed-point value. */
export function fixedText(b: bigint, w: number, frac: number): string {
  const v = toSigned(b, w);
  const neg = v < 0n;
  const a = neg ? -v : v;
  const whole = a >> BigInt(frac);
  let rest = a & mask(frac);
  let digits = "";
  while (rest) {
    rest *= 10n;
    digits += rest >> BigInt(frac);
    rest &= mask(frac);
  }
  return `${neg ? "−" : ""}${whole}${digits ? `.${digits}` : ""}`;
}

const clean = (t: string) => t.replace(/_/g, "").trim();

/** `0x3f`, `0b1010`, `16'hBEEF`, `8'sd-3`, `-12`; null if it isn't a whole number. */
export function parseInteger(text: string): { value: bigint; width: number | null } | null {
  const t = clean(text);
  const v = t.match(/^(\d+)?'s?([hbdo])\s*([-0-9a-f]+)$/i);
  if (v) {
    const p = { h: "0x", b: "0b", o: "0o", d: "" }[v[2].toLowerCase()]!;
    const neg = v[3].startsWith("-");
    try {
      const n = BigInt(p + v[3].replace("-", ""));
      return { value: neg ? -n : n, width: v[1] ? Number(v[1]) : null };
    } catch {
      return null;
    }
  }
  const m = t.match(/^([-+]?)(0x[0-9a-f]+|0b[01]+|0o[0-7]+|\d+)$/i);
  if (!m) return null;
  const n = BigInt(m[2]);
  return { value: m[1] === "-" ? -n : n, width: null };
}

/**
 * Cell text:
 *   value = 0x3F80        or  -3.25 as q8.8   or  0.1 as single
 *   width = 16
 *   frac  = 8
 */
export function parseNumCell(source: string): NumCell {
  const get = (key: string) => source.match(new RegExp(`^[ \\t]*${key}[ \\t]*=[ \\t]*([^#\\n]*)`, "im"))?.[1].trim();
  const text = get("value") ?? source.split("\n").find((l) => l.trim() && !/^\s*(#|width|frac)/i.test(l))?.replace(/#.*/, "").trim() ?? "0";
  let width = Number(get("width")) || 0;
  let frac = Number(get("frac")) || 0;

  const as = text.match(/^(\S+)\s+as\s+(?:(half|single|double)|q(\d+)\.(\d+))$/i);
  if (as) {
    const x = Number(clean(as[1]));
    if (Number.isNaN(x)) throw new Error(`can't read "${as[1]}" as a number`);
    if (as[2]) {
      const kind = as[2].toLowerCase();
      const b = encodeFloat(x, kind);
      const got = decodeFloat(b, kind);
      const w = IEEE[kind][0] + IEEE[kind][1] + 1;
      return { bits: b, width: w, frac: Math.min(frac, w), rounded: got === x ? null : `nearest ${kind}: ${got}` };
    }
    frac = Number(as[4]);
    width = Number(as[3]) + frac;
    checkWidth(width, frac);
    const scaled = BigInt(Math.round(x * 2 ** frac));
    const [lo, hi] = [-(1n << BigInt(width - 1)), (1n << BigInt(width - 1)) - 1n];
    const v = scaled < lo ? lo : scaled > hi ? hi : scaled;
    const bits = v & mask(width);
    const note = v !== scaled ? "out of range: clipped" : Number(v) / 2 ** frac === x ? null : `rounded, off by ${(Number(v) / 2 ** frac - x).toExponential(2)}`;
    return { bits, width, frac, rounded: note };
  }
  const n = parseInteger(text);
  if (!n) throw new Error(`can't read "${text}". Try 0x3F, 0b1010, 16'hBEEF, -12, 1.5 as single, 1.5 as q8.8`);
  const need = n.value < 0n ? (-n.value - 1n).toString(2).length + 1 : n.value.toString(2).length;
  if (!width) width = n.width ?? [8, 16, 32, 64, 128].find((w) => w >= need) ?? 128;
  checkWidth(width, frac);
  if (need > width) throw new Error(`${text} needs ${need} bits, but width is ${width}`);
  return { bits: n.value & mask(width), width, frac, rounded: null };
}

function checkWidth(w: number, frac: number) {
  if (!Number.isInteger(w) || w < 1 || w > 128) throw new Error("width must be from 1 to 128");
  if (frac < 0 || frac > w) throw new Error("frac must fit in the width");
}

const group = (s: string, n: number) => s.replace(new RegExp(`\\B(?=(.{${n}})+$)`, "g"), "_");

export function readings(c: NumCell): { name: string; value: string }[] {
  const { bits: b, width: w, frac } = c;
  const out = [
    { name: "Hex", value: `0x${group(b.toString(16).toUpperCase().padStart(Math.ceil(w / 4), "0"), 4)}` },
    { name: "Binary", value: group(b.toString(2).padStart(w, "0"), 4) },
    { name: "Unsigned", value: b.toString() },
    { name: "Signed", value: toSigned(b, w).toString().replace("-", "−") },
  ];
  if (frac > 0) out.push({ name: `Q${w - frac}.${frac}`, value: fixedText(b, w, frac) });
  for (const [kind, [e, f]] of Object.entries(IEEE)) {
    if (e + f + 1 !== w) continue;
    const x = decodeFloat(b, kind);
    // Enough digits to name the value, no more.
    const digits = { half: 5, single: 9, double: 17 }[kind]!;
    out.push({ name: `IEEE ${kind}`, value: Number.isFinite(x) ? String(Number(x.toPrecision(digits))) : String(x) });
  }
  return out;
}

/** Rewrite the cell after a bit was clicked. */
export function withBits(source: string, c: NumCell, bits: bigint): string {
  const hex = `0x${bits.toString(16).toUpperCase().padStart(Math.ceil(c.width / 4), "0")}`;
  const lines = source.split("\n").filter((l) => !/^\s*(value|width|frac)\s*=/i.test(l) && (/^\s*#/.test(l) || !l.trim()));
  return [`value = ${hex}`, `width = ${c.width}`, ...(c.frac ? [`frac  = ${c.frac}`] : []), ...lines].join("\n").replace(/\n+$/, "");
}
