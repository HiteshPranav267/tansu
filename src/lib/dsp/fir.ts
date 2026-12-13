// FIR filter design: windowed sinc, and equiripple (Parks–McClellan).

import type { Band } from "./iir";

export type Window = "rectangular" | "hann" | "hamming" | "blackman" | "kaiser";

/** Modified Bessel function of the first kind, order 0. */
function i0(x: number): number {
  let sum = 1;
  let term = 1;
  for (let k = 1; term > sum * 1e-17; k++) {
    term *= (x / (2 * k)) ** 2;
    sum += term;
  }
  return sum;
}

/** Kaiser's β for a stopband attenuation in dB. */
export function kaiserBeta(a: number): number {
  if (a > 50) return 0.1102 * (a - 8.7);
  if (a > 21) return 0.5842 * (a - 21) ** 0.4 + 0.07886 * (a - 21);
  return 0;
}

export function windowed(n: number, w: Window, beta = 0): number[] {
  return Array.from({ length: n }, (_, i) => {
    const x = n === 1 ? 0.5 : i / (n - 1);
    const c = (k: number) => Math.cos(2 * Math.PI * k * x);
    if (w === "hann") return 0.5 - 0.5 * c(1);
    if (w === "hamming") return 0.54 - 0.46 * c(1);
    if (w === "blackman") return 0.42 - 0.5 * c(1) + 0.08 * c(2);
    if (w === "kaiser") return i0(beta * Math.sqrt(Math.max(1 - (2 * x - 1) ** 2, 0))) / i0(beta);
    return 1;
  });
}

const sinc = (x: number) => (x === 0 ? 1 : Math.sin(Math.PI * x) / (Math.PI * x));

/** Passbands as [from, to] pairs of normalised frequency (1 = Nyquist). */
function passbands(band: Band, e: number[]): [number, number][] {
  if (band === "lowpass") return [[0, e[0]]];
  if (band === "highpass") return [[e[0], 1]];
  if (band === "bandpass") return [[e[0], e[1]]];
  return [[0, e[0]], [e[1], 1]];
}

/** `edges` in Hz. Filters that pass Nyquist need an odd number of taps. */
export function firWindow(taps: number, band: Band, edges: number[], fs: number, w: Window, beta = 0): number[] {
  const pass = passbands(band, edges.map((f) => (2 * f) / fs));
  const mid = (taps - 1) / 2;
  const win = windowed(taps, w, beta);
  const h = win.map((v, i) => {
    const m = i - mid;
    return v * pass.reduce((s, [a, b]) => s + b * sinc(b * m) - a * sinc(a * m), 0);
  });
  // Gain of exactly 1 in the middle of the first passband (or at its DC / Nyquist end).
  const [a, b] = pass[0];
  const f0 = a === 0 ? 0 : b === 1 ? 1 : (a + b) / 2;
  const g = h.reduce((s, v, i) => s + v * Math.cos(Math.PI * (i - mid) * f0), 0);
  return h.map((v) => v / g);
}

export interface RemezBand {
  /** Hz */
  from: number;
  to: number;
  gain: number;
  weight: number;
}

/**
 * Equiripple linear-phase FIR by the Remez exchange. `taps` may be even
 * (then the response is zero at Nyquist) or odd.
 */
export function remez(taps: number, bands: RemezBand[], fs: number): number[] {
  const odd = taps % 2 === 1;
  const r = Math.floor((taps + 1) / 2); // cosine terms
  // Dense grid over the bands, in cycles per sample (0…0.5).
  const step = 0.5 / (16 * r);
  const f: number[] = [];
  const want: number[] = [];
  const weight: number[] = [];
  for (const b of bands) {
    const [lo, hi] = [b.from / fs, b.to / fs];
    const n = Math.max(Math.round((hi - lo) / step), 2);
    for (let i = 0; i <= n; i++) {
      const x = lo + ((hi - lo) * i) / n;
      if (!odd && x > 0.5 - step / 2) continue; // the even-length factor is 0 there
      // Even length: H = cos(πf)·P(f), so design P for D / cos(πf).
      const c = odd ? 1 : Math.cos(Math.PI * x);
      f.push(x);
      want.push(b.gain / c);
      weight.push(b.weight * c);
    }
  }
  const x = f.map((v) => Math.cos(2 * Math.PI * v));
  const grid = f.length;
  if (grid < r + 1) throw new Error("the bands are too narrow for this many taps");
  let ext = Array.from({ length: r + 1 }, (_, i) => Math.round((i * (grid - 1)) / r));

  /** Barycentric weights 1 / Π(x_i − x_j), scaled to avoid overflow. */
  const bary = (xs: number[]) =>
    xs.map((xi, i) => 1 / xs.reduce((p, xj, j) => (i === j ? p : p * 2 * (xi - xj)), 1));

  let evaluate = (_x: number) => 0;
  let done = false;
  for (let iter = 0; iter < 60 && !done; iter++) {
    const xs = ext.map((i) => x[i]);
    const ad = bary(xs);
    let num = 0;
    let den = 0;
    ext.forEach((g, i) => {
      num += ad[i] * want[g];
      den += ((i % 2 ? -1 : 1) * ad[i]) / weight[g];
    });
    const delta = num / den;
    // P goes through D ∓ δ/W at the first r extremal points.
    const px = xs.slice(0, r);
    const pw = bary(px);
    const py = px.map((_, i) => want[ext[i]] - ((i % 2 ? -1 : 1) * delta) / weight[ext[i]]);
    evaluate = (v: number) => {
      let n = 0;
      let d = 0;
      for (let i = 0; i < r; i++) {
        const gap = v - px[i];
        if (Math.abs(gap) < 1e-14) return py[i];
        const t = pw[i] / gap;
        n += t * py[i];
        d += t;
      }
      return n / d;
    };
    const err = x.map((v, i) => weight[i] * (want[i] - evaluate(v)));

    // New extremal set: local peaks of the error, alternating in sign.
    const peaks: number[] = [];
    for (let i = 0; i < grid; i++) {
      const e = err[i];
      const up = e > 0;
      const before = i === 0 || f[i] - f[i - 1] > step * 1.6 ? 0 : err[i - 1];
      const after = i === grid - 1 || f[i + 1] - f[i] > step * 1.6 ? 0 : err[i + 1];
      if (up ? e > before && e >= after : e < before && e <= after) {
        const last = peaks[peaks.length - 1];
        if (last !== undefined && err[last] > 0 === up) {
          if (Math.abs(e) > Math.abs(err[last])) peaks[peaks.length - 1] = i;
        } else peaks.push(i);
      }
    }
    if (peaks.length < r + 1) break; // converged to rounding error, or degenerate
    while (peaks.length > r + 1) {
      const extra = peaks.length - (r + 1);
      if (extra === 1) {
        if (Math.abs(err[peaks[0]]) < Math.abs(err[peaks[peaks.length - 1]])) peaks.shift();
        else peaks.pop();
        continue;
      }
      // Drop the smallest neighbouring pair: signs keep alternating.
      let at = 0;
      let least = Infinity;
      for (let i = 0; i + 1 < peaks.length; i++) {
        const m = Math.max(Math.abs(err[peaks[i]]), Math.abs(err[peaks[i + 1]]));
        if (m < least) [least, at] = [m, i];
      }
      const end = peaks.length - 1;
      if (Math.abs(err[peaks[0]]) < least) peaks.shift();
      else if (Math.abs(err[peaks[end]]) < least) peaks.pop();
      else peaks.splice(at, 2);
    }
    const sizes = peaks.map((p) => Math.abs(err[p]));
    done = peaks.every((p, i) => p === ext[i]) || Math.max(...sizes) - Math.min(...sizes) < 1e-9 * Math.max(...sizes);
    ext = peaks;
  }

  // Sample the zero-phase response and transform back to taps.
  const mid = (taps - 1) / 2;
  const a = Array.from({ length: taps }, (_, k) => {
    const v = k / taps;
    const p = evaluate(Math.cos(2 * Math.PI * v));
    return odd ? p : p * Math.cos(Math.PI * v);
  });
  return Array.from({ length: taps }, (_, n) => {
    let s = a[0];
    for (let k = 1; k <= Math.floor((taps - 1) / 2); k++) s += 2 * a[k] * Math.cos((2 * Math.PI * k * (n - mid)) / taps);
    return s / taps;
  });
}
