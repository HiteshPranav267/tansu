// IIR filter design: analogue prototype → band transform → bilinear
// transform → second-order sections. Same steps and conventions as
// scipy.signal (the tests compare against it).

import { abs, acos, add, conj, cos, div, mul, prod, scale, sin, sqrt, sub, type C } from "./complex";

export type Band = "lowpass" | "highpass" | "bandpass" | "bandstop";
export type Family = "butterworth" | "chebyshev1" | "chebyshev2" | "elliptic";

/** Zeros, poles and gain. */
export interface Zpk {
  z: C[];
  p: C[];
  k: number;
}

/** [b0, b1, b2, 1, a1, a2] */
export type Section = [number, number, number, number, number, number];

const ONE: C = [1, 0];
const neg = (a: C): C => [-a[0], -a[1]];

function butterworth(n: number): Zpk {
  const p: C[] = [];
  for (let m = -n + 1; m < n; m += 2) {
    const t = (Math.PI * m) / (2 * n);
    p.push([-Math.cos(t), -Math.sin(t)]);
  }
  return { z: [], p, k: 1 };
}

function chebyshev1(n: number, ripple: number): Zpk {
  const eps = Math.sqrt(10 ** (ripple / 10) - 1);
  const mu = Math.asinh(1 / eps) / n;
  const p: C[] = [];
  for (let m = -n + 1; m < n; m += 2) {
    const t = (Math.PI * m) / (2 * n);
    p.push([-Math.sinh(mu) * Math.cos(t), -Math.cosh(mu) * Math.sin(t)]);
  }
  let k = prod(p.map(neg))[0];
  if (n % 2 === 0) k /= Math.sqrt(1 + eps * eps);
  return { z: [], p, k };
}

function chebyshev2(n: number, atten: number): Zpk {
  const de = 1 / Math.sqrt(10 ** (atten / 10) - 1);
  const mu = Math.asinh(1 / de) / n;
  const z: C[] = [];
  const p: C[] = [];
  for (let m = -n + 1; m < n; m += 2) {
    const t = (Math.PI * m) / (2 * n);
    if (m !== 0) z.push([0, 1 / Math.sin(t)]);
    p.push(div(ONE, [-Math.sinh(mu) * Math.cos(t), -Math.cosh(mu) * Math.sin(t)]));
  }
  return { z, p, k: div(prod(p.map(neg)), prod(z.map(neg)))[0] };
}

// ---- Elliptic: Jacobi functions through Landen's transformation, after
// Orfanidis, "Lecture Notes on Elliptic Filter Design" ----

function landen(k: number): number[] {
  const v: number[] = [];
  while (k > 1e-16 && v.length < 12) {
    k = (k / (1 + Math.sqrt(1 - k * k))) ** 2;
    v.push(k);
  }
  return v;
}

/**
 * Complete elliptic integral K, by the arithmetic-geometric mean. Takes the
 * complementary modulus √(1 − k²), which the caller knows exactly. Converges
 * quadratically: a dozen rounds is more than any double needs.
 */
function ellipK(kc: number): number {
  let [a, b] = [1, kc];
  for (let i = 0; i < 12; i++) [a, b] = [(a + b) / 2, Math.sqrt(a * b)];
  return Math.PI / (2 * a);
}

function ascend(w: C, k: number): C {
  for (const v of landen(k).reverse()) w = div(scale(w, 1 + v), add(ONE, scale(mul(w, w), v)));
  return w;
}
/** cd(uK, k) and sn(uK, k) for complex u. */
const cd = (u: C, k: number) => ascend(cos(scale(u, Math.PI / 2)), k);
const sn = (u: C, k: number) => ascend(sin(scale(u, Math.PI / 2)), k);

/** Inverse of sn, in units of K. */
function asn(w: C, k: number): C {
  let prev = k;
  for (const v of landen(k)) {
    const root = sqrt(sub(ONE, scale(mul(w, w), prev * prev)));
    w = scale(div(w, add(ONE, root)), 2 / (1 + v));
    prev = v;
  }
  const acd = scale(acos(w), 2 / Math.PI);
  return sub(ONE, acd);
}

function elliptic(n: number, ripple: number, atten: number): Zpk {
  const ep = Math.sqrt(10 ** (ripple / 10) - 1);
  const es = Math.sqrt(10 ** (atten / 10) - 1);
  if (n === 1) {
    const p = -1 / ep;
    return { z: [], p: [[p, 0]], k: -p };
  }
  // Selectivity k from the degree equation, via the nome: q = q1^(1/n).
  const k1 = ep / es;
  const q1 = Math.exp((-Math.PI * ellipK(k1)) / ellipK(Math.sqrt(1 - k1 * k1)));
  const q = q1 ** (1 / n);
  let top = 1;
  let bottom = 1;
  for (let m = 1; m < 8; m++) {
    top += q ** (m * (m + 1));
    bottom += 2 * q ** (m * m);
  }
  const k = 4 * Math.sqrt(q) * (top / bottom) ** 2;

  const z: C[] = [];
  const p: C[] = [];
  const v0 = asn([0, 1 / ep], k1)[1] / n;
  for (let i = 1; i <= Math.floor(n / 2); i++) {
    const u = (2 * i - 1) / n;
    const zeta = cd([u, 0], k)[0];
    const zero: C = [0, 1 / (k * zeta)];
    const c = cd([u, -v0], k);
    const pole: C = [-c[1], c[0]]; // j · cd(…)
    z.push(zero, conj(zero));
    p.push(pole, conj(pole));
  }
  if (n % 2) {
    const s = sn([0, v0], k);
    p.push([-s[1], 0]);
  }
  let gain = div(prod(p.map(neg)), prod(z.map(neg)))[0];
  if (n % 2 === 0) gain /= Math.sqrt(1 + ep * ep);
  return { z, p, k: gain };
}

// ---- Band transforms (on zeros and poles, so high orders stay accurate) ----

function transform(f: Zpk, band: Band, w0: number, bw: number): Zpk {
  const extra = f.p.length - f.z.length;
  const ratio = div(prod(f.z.map(neg)), prod(f.p.map(neg)))[0];
  if (band === "lowpass") {
    return { z: f.z.map((r) => scale(r, w0)), p: f.p.map((r) => scale(r, w0)), k: f.k * w0 ** extra };
  }
  if (band === "highpass") {
    const inv = (r: C) => div([w0, 0], r);
    return { z: [...f.z.map(inv), ...Array.from({ length: extra }, (): C => [0, 0])], p: f.p.map(inv), k: f.k * ratio };
  }
  // Every root splits in two: r ± sqrt(r² − w0²)
  const split = (r: C): C[] => {
    const root = sqrt(sub(mul(r, r), [w0 * w0, 0]));
    return [add(r, root), sub(r, root)];
  };
  if (band === "bandpass") {
    const half = (r: C) => scale(r, bw / 2);
    return {
      z: [...f.z.map(half).flatMap(split), ...Array.from({ length: extra }, (): C => [0, 0])],
      p: f.p.map(half).flatMap(split),
      k: f.k * bw ** extra,
    };
  }
  const inv = (r: C) => div([bw / 2, 0], r);
  const notch = Array.from({ length: extra }, (): C[] => [[0, w0], [0, -w0]]).flat();
  return { z: [...f.z.map(inv).flatMap(split), ...notch], p: f.p.map(inv).flatMap(split), k: f.k * ratio };
}

/** s → z with sample rate 2, so a digital corner f (0…1, 1 = Nyquist) maps to 4·tan(πf/2). */
function bilinear(f: Zpk): Zpk {
  const fs2: C = [4, 0];
  const map = (r: C) => div(add(fs2, r), sub(fs2, r));
  const extra = f.p.length - f.z.length;
  const k = div(prod(f.z.map((r) => sub(fs2, r))), prod(f.p.map((r) => sub(fs2, r))))[0];
  return {
    z: [...f.z.map(map), ...Array.from({ length: extra }, (): C => [-1, 0])],
    p: f.p.map(map),
    k: f.k * k,
  };
}

export interface IirSpec {
  family: Family;
  band: Band;
  order: number;
  fs: number;
  /** Corner frequency, or the two band edges. */
  edges: number[];
  /** Passband ripple in dB (Chebyshev I, elliptic). */
  ripple: number;
  /** Stopband attenuation in dB (Chebyshev II, elliptic). */
  atten: number;
}

export function designIir(s: IirSpec): Zpk {
  const proto =
    s.family === "butterworth"
      ? butterworth(s.order)
      : s.family === "chebyshev1"
        ? chebyshev1(s.order, s.ripple)
        : s.family === "chebyshev2"
          ? chebyshev2(s.order, s.atten)
          : elliptic(s.order, s.ripple, s.atten);
  const warp = s.edges.map((f) => 4 * Math.tan((Math.PI * f) / s.fs));
  const two = s.band === "bandpass" || s.band === "bandstop";
  const w0 = two ? Math.sqrt(warp[0] * warp[1]) : warp[0];
  return bilinear(transform(proto, s.band, w0, two ? warp[1] - warp[0] : 0));
}

/** Pair roots into second-order sections, poles nearest the unit circle last. */
export function sections(f: Zpk): Section[] {
  const tol = 1e-9;
  /** Quadratic factors [1, c1, c2] with their most "dangerous" root. */
  const pairs = (roots: C[]): { c: [number, number]; at: C }[] => {
    const complex = roots.filter((r) => r[1] > tol).map((r) => ({ c: [-2 * r[0], r[0] ** 2 + r[1] ** 2] as [number, number], at: r }));
    const real = roots.filter((r) => Math.abs(r[1]) <= tol).map((r) => r[0]).sort((a, b) => Math.abs(b) - Math.abs(a));
    const out = [...complex];
    for (let i = 0; i < real.length; i += 2) {
      const [a, b] = [real[i], real[i + 1]];
      out.push({ c: b === undefined ? [-a, 0] : [-(a + b), a * b], at: [a, 0] });
    }
    return out;
  };
  const poles = pairs(f.p).sort((a, b) => abs(b.at) - abs(a.at));
  const zeros = pairs(f.z);
  const out: Section[] = poles.map(({ c, at }) => {
    // The zeros closest to a resonant pole tame it best.
    let best = -1;
    zeros.forEach((z, i) => {
      if (best < 0 || abs(sub(z.at, at)) < abs(sub(zeros[best].at, at))) best = i;
    });
    const z = best < 0 ? ([0, 0] as [number, number]) : zeros.splice(best, 1)[0].c;
    return [1, z[0], z[1], 1, c[0], c[1]];
  });
  out.reverse();
  if (out.length) for (let i = 0; i < 3; i++) out[0][i] *= f.k;
  return out;
}
