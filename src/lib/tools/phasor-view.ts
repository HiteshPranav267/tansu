// Phasor results as text and arrows, shared by the cell and the exports.

import { eng } from "./core";
import { degrees, magnitude, type PhasorLine } from "./phasors";
import type { Arrow } from "../render/plots";

/** Values that make sense as an arrow: voltages and currents with a name. */
export function arrows(lines: PhasorLine[]): Arrow[] {
  const last = new Map(lines.filter((l) => l.name && l.value && ["V", "A", ""].includes(l.value.unit)).map((l) => [l.name!, l.value!]));
  let all = [...last].filter(([, p]) => magnitude(p) > 1e-12);
  // Plain numbers (impedances without a unit, ratios) only when nothing else is there.
  if (all.some(([, p]) => p.unit)) all = all.filter(([, p]) => p.unit);
  const top = new Map<string, number>();
  for (const [, p] of all) top.set(p.unit, Math.max(top.get(p.unit) ?? 0, magnitude(p)));
  // Volts first: they set the main scale.
  return all
    .map(([name, p]) => ({ name, unit: p.unit, size: magnitude(p) / top.get(p.unit)!, deg: degrees(p) }))
    .sort((a, b) => Number(b.unit === "V") - Number(a.unit === "V"));
}

export function phasorRows(source: string, lines: PhasorLine[]) {
  const src = source.split("\n");
  return lines.map((l) => {
    const name = l.name ?? src[l.line].replace(/#.*/, "").trim();
    if (!l.value) return { name, polar: "", rect: "", error: l.error };
    const u = l.value.unit;
    const [re, im] = l.value.z;
    const tiny = 1e-12 * magnitude(l.value);
    const part = (v: number) => eng(Math.abs(v) <= tiny ? 0 : Math.abs(v), "");
    return {
      name,
      polar: `${eng(magnitude(l.value), u)} ∠ ${+degrees(l.value).toFixed(2)}°`,
      rect: `${re < -tiny ? "−" : ""}${part(re)} ${im < -tiny ? "−" : "+"} j${part(im)}${u ? ` ${u}` : ""}`,
      error: null,
    };
  });
}
