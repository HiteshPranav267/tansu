// Complex numbers as plain [re, im] pairs: light, and easy to print.

export type C = [number, number];

export const add = (a: C, b: C): C => [a[0] + b[0], a[1] + b[1]];
export const sub = (a: C, b: C): C => [a[0] - b[0], a[1] - b[1]];
export const mul = (a: C, b: C): C => [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]];
export const scale = (a: C, k: number): C => [a[0] * k, a[1] * k];
export const conj = (a: C): C => [a[0], -a[1]];
export const abs = (a: C): number => Math.hypot(a[0], a[1]);
export const arg = (a: C): number => Math.atan2(a[1], a[0]);
export const polar = (r: number, rad: number): C => [r * Math.cos(rad), r * Math.sin(rad)];

export function div(a: C, b: C): C {
  const d = b[0] * b[0] + b[1] * b[1];
  return [(a[0] * b[0] + a[1] * b[1]) / d, (a[1] * b[0] - a[0] * b[1]) / d];
}

export function sqrt(a: C): C {
  const r = abs(a);
  const re = Math.sqrt(Math.max((r + a[0]) / 2, 0));
  const im = Math.sqrt(Math.max((r - a[0]) / 2, 0));
  return [re, a[1] < 0 ? -im : im];
}

const ln = (a: C): C => [Math.log(abs(a)), arg(a)];
export const cos = (a: C): C => [Math.cos(a[0]) * Math.cosh(a[1]), -Math.sin(a[0]) * Math.sinh(a[1])];
export const sin = (a: C): C => [Math.sin(a[0]) * Math.cosh(a[1]), Math.cos(a[0]) * Math.sinh(a[1])];

/** acos z = -j ln(z + j sqrt(1 - z²)) */
export function acos(z: C): C {
  const root = sqrt(sub([1, 0], mul(z, z)));
  const l = ln(add(z, [-root[1], root[0]]));
  return [l[1], -l[0]];
}

/** Product of a list. */
export const prod = (list: C[]): C => list.reduce(mul, [1, 0]);

/** Real coefficients (highest power first) of the polynomial with these roots. */
export function poly(roots: C[]): number[] {
  let p: C[] = [[1, 0]];
  for (const r of roots) {
    const next: C[] = [...p, [0, 0]];
    p.forEach((c, i) => (next[i + 1] = sub(next[i + 1], mul(c, r))));
    p = next;
  }
  return p.map((c) => c[0]);
}
