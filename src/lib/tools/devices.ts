// Device curves from model parameters: MOSFET, BJT and the pn junction.

import { eng, InputError, linspace, row, type Report, type Tool, type Values } from "./core";

const is = (...any: string[]) => (get: (k: string) => string) => any.includes(get("type"));
const Q = 1.602176634e-19;
const KB = 1.380649e-23;
const EPS0 = 8.8541878128e-12;

/** Level-1 drain current for an n-channel device (source at 0 V). */
export function mosfet(vgs: number, vds: number, vth: number, beta: number, lambda: number): number {
  const ov = vgs - vth;
  if (ov <= 0) return 0;
  const clm = 1 + lambda * vds;
  return vds < ov ? beta * (ov - vds / 2) * vds * clm : 0.5 * beta * ov * ov * clm;
}

/** Collector current at a base current, from the transport (Ebers–Moll) model with Early effect. */
export function bjt(ib: number, vce: number, is_: number, bf: number, br: number, va: number, vt: number): number {
  if (ib <= 0) return 0;
  // Ib = Is/βF·(e^(vbe/Vt) − 1) + Is/βR·(e^((vbe−vce)/Vt) − 1), solved for e^(vbe/Vt).
  const r = Math.exp(-vce / vt);
  const x = (ib + is_ / bf + is_ / br) / (is_ / bf + (is_ / br) * r);
  const ict = is_ * (x - x * r);
  return ict * (1 + vce / va) - (is_ / br) * (x * r - 1);
}

export const device: Tool = {
  id: "device",
  name: "Device curves",
  group: "Devices",
  fields: [
    { key: "type", label: "Device", value: "nmos", options: ["nmos", "pmos", "npn", "pnp", "pn"] },
    { key: "vth", label: "Threshold voltage (size)", value: "0.5 V", unit: "V", when: is("nmos", "pmos") },
    { key: "kp", label: "µCox", value: "200u", when: is("nmos", "pmos") },
    { key: "w", label: "Width", value: "10 µm", unit: "m", when: is("nmos", "pmos") },
    { key: "l", label: "Length", value: "1 µm", unit: "m", when: is("nmos", "pmos") },
    { key: "lambda", label: "Channel-length modulation, 1/V", value: "0.05", when: is("nmos", "pmos") },
    { key: "vgs", label: "Gate voltages (list, or a..b step c)", value: "0.8..1.8 step 0.2", unit: "V", when: is("nmos", "pmos") },
    { key: "vds", label: "Highest drain voltage", value: "1.8 V", unit: "V", when: is("nmos", "pmos") },
    { key: "is", label: "Saturation current", value: "1e-15", unit: "A", when: is("npn", "pnp") },
    { key: "beta", label: "Forward current gain", value: "100", when: is("npn", "pnp") },
    { key: "va", label: "Early voltage", value: "80 V", unit: "V", when: is("npn", "pnp") },
    { key: "ib", label: "Base currents (list, or a..b step c)", value: "10u..50u step 10u", unit: "A", when: is("npn", "pnp") },
    { key: "vce", label: "Highest collector voltage", value: "5 V", unit: "V", when: is("npn", "pnp") },
    { key: "na", label: "Acceptor doping, per cm³", value: "1e17", when: is("pn") },
    { key: "nd", label: "Donor doping, per cm³", value: "1e16", when: is("pn") },
    { key: "bias", label: "Forward bias (negative = reverse)", value: "0 V", unit: "V", when: is("pn") },
    { key: "temp", label: "Temperature, K", value: "300" },
  ],
  compute(v): Report {
    const type = v.str("type");
    if (type === "pn") return junction(v);
    return type === "nmos" || type === "pmos" ? mosCurves(v, type === "pmos") : bjtCurves(v, type === "pnp");
  },
};

function mosCurves(v: Values, p: boolean): Report {
  const vth = Math.abs(v.num("vth"));
  const beta = (v.pos("kp") * v.pos("w")) / v.pos("l");
  const lambda = v.num("lambda");
  const vmax = Math.abs(v.num("vds"));
  const gates = v.list("vgs").map(Math.abs).slice(0, 10);
  if (!(vmax > 0) || !gates.length) throw new InputError("vds and vgs need values");
  const x = linspace(0, vmax, 200);
  const s = p ? "|" : "";
  const top = Math.max(...gates);
  const id = mosfet(top, vmax, vth, beta, lambda);
  const ov = top - vth;
  const gm = ov > 0 ? (vmax >= ov ? (2 * id) / ov : beta * vmax * (1 + lambda * vmax)) : 0;
  const xg = linspace(0, Math.max(top, vth * 1.5), 200);
  return {
    rows: [
      row("W/L", `${+(v.pos("w") / v.pos("l")).toPrecision(4)}`, `β = ${eng(beta, "A/V²")}`),
      row(`At ${s}VGS${s} = ${eng(top, "V")}`, eng(id, "A"), ov <= 0 ? "off" : vmax >= ov ? `saturation from ${eng(ov, "V")}` : "triode", ov <= 0),
      row("Transconductance", eng(gm, "S"), "same point"),
      ...(lambda > 0 && ov > 0 && vmax >= ov ? [row("Output resistance", eng((1 + lambda * vmax) / (lambda * id), "Ω"), `intrinsic gain ${((gm * (1 + lambda * vmax)) / (lambda * id)).toFixed(0)}`)] : []),
    ],
    plots: [
      {
        kind: "xy", title: "Output curves", xLabel: `${s}VDS${s}, V`, yLabel: `${s}ID${s}, A`, height: 260,
        shapes: [
          ...gates.map((g, i) => ({
            name: `${s}VGS${s} = ${eng(g, "V")}`, mark: "line" as const, colour: i,
            points: x.map((d): [number, number] => [d, mosfet(g, d, vth, beta, lambda)]),
          })),
          {
            name: "edge of saturation", mark: "line", dash: true, colour: 1,
            points: linspace(0, Math.max(Math.min(ov, vmax), 0), 60).map((o): [number, number] => [o, 0.5 * beta * o * o * (1 + lambda * o)]),
          },
        ],
      },
      { kind: "line", title: `Transfer curve at ${s}VDS${s} = ${eng(vmax, "V")}`, x: xg, xUnit: "V", yUnit: "A", height: 170, series: [{ name: "ID", y: xg.map((g) => mosfet(g, vmax, vth, beta, lambda)) }] },
    ],
    notes: ["Level-1 (square-law) model: good for long channels and for hand calculations."],
  };
}

function bjtCurves(v: Values, p: boolean): Report {
  const [is_, bf, va] = ["is", "beta", "va"].map((k) => v.pos(k));
  const vt = (KB * v.pos("temp")) / Q;
  const vmax = Math.abs(v.num("vce"));
  const bases = v.list("ib").map(Math.abs).slice(0, 10);
  if (!(vmax > 0) || !bases.length) throw new InputError("vce and ib need values");
  // Most points near zero, where saturation is.
  const x = [...linspace(0, Math.min(0.5, vmax / 2), 80), ...linspace(Math.min(0.5, vmax / 2), vmax, 60).slice(1)];
  const s = p ? "|" : "";
  const ib = Math.max(...bases);
  const ic = bjt(ib, vmax, is_, bf, 1, va, vt);
  const vbe = linspace(0.4, 0.9, 120);
  return {
    rows: [
      row(`At ${s}IB${s} = ${eng(ib, "A")}`, eng(ic, "A"), `${s}VCE${s} = ${eng(vmax, "V")}`),
      row("Base-emitter voltage", eng(vt * Math.log((ib * bf) / is_ + 1), "V")),
      row("Transconductance", eng(ic / vt, "S"), `Vt = ${eng(vt, "V")}`),
      row("Output resistance", eng((va + vmax) / ic, "Ω")),
      row("Input resistance rπ", eng(vt / ib, "Ω")),
    ],
    plots: [
      {
        kind: "xy", title: "Output curves", xLabel: `${s}VCE${s}, V`, yLabel: `${s}IC${s}, A`, height: 260,
        shapes: bases.map((b, i) => ({
          name: `${s}IB${s} = ${eng(b, "A")}`, mark: "line" as const, colour: i,
          points: x.map((c): [number, number] => [c, bjt(b, c, is_, bf, 1, va, vt)]),
        })),
      },
      {
        kind: "xy", title: "Collector and base current against VBE", xLabel: `${s}VBE${s}, V`, yLabel: "A", logY: true, height: 200,
        shapes: [
          { name: "IC", mark: "line", colour: 0, points: vbe.map((b): [number, number] => [b, is_ * Math.expm1(b / vt)]) },
          { name: "IB", mark: "line", colour: 1, points: vbe.map((b): [number, number] => [b, (is_ / bf) * Math.expm1(b / vt)]) },
        ],
      },
    ],
    notes: ["Transport model with a reverse gain of 1. No high-current or leakage effects."],
  };
}

/** Silicon gap (eV) and intrinsic density (per cm³) at a temperature. */
export function silicon(t: number): { eg: number; ni: number } {
  const eg = 1.17 - (4.73e-4 * t * t) / (t + 636);
  const eg300 = 1.17 - (4.73e-4 * 300 * 300) / 936;
  const k = KB / Q;
  // 1.0e10 at 300 K, scaled by T^1.5 · exp(−Eg/2kT).
  return { eg, ni: 1e10 * (t / 300) ** 1.5 * Math.exp(eg300 / (2 * k * 300) - eg / (2 * k * t)) };
}

function junction(v: Values): Report {
  const [na, nd, t] = ["na", "nd", "temp"].map((k) => v.pos(k));
  const va = v.num("bias");
  const vt = (KB * t) / Q;
  const { eg, ni } = silicon(t);
  if (na <= ni || nd <= ni) throw new InputError(`doping must be above the intrinsic density (${ni.toExponential(1)} per cm³)`);
  const vbi = vt * Math.log((na * nd) / (ni * ni));
  const vj = vbi - va;
  if (vj <= 0) throw new InputError(`forward bias must stay below the built-in voltage (${eng(vbi, "V")})`);
  const eps = 11.7 * EPS0;
  const [NA, ND] = [na * 1e6, nd * 1e6];
  const w = Math.sqrt(((2 * eps * vj) / Q) * (1 / NA + 1 / ND));
  const xp = (w * ND) / (NA + ND);
  const xn = (w * NA) / (NA + ND);

  // Bands: p side on the left at 0, the n side lower by the junction voltage.
  const x = linspace(-2.2 * xp - 0.6 * w, 2.2 * xn + 0.6 * w, 240);
  const drop = (s: number) =>
    s <= -xp ? 0 : s >= xn ? vj : s < 0 ? ((Q * NA) / (2 * eps)) * (s + xp) ** 2 : vj - ((Q * ND) / (2 * eps)) * (xn - s) ** 2;
  const ei = x.map((s) => -drop(s));
  const nm = (s: number) => s * 1e9;
  const line = (f: (i: number) => number) => x.map((s, i): [number, number] => [nm(s), f(i)]);
  const fp = -vt * Math.log(na / ni); // Fermi level below Ei on the p side
  const left = x.findIndex((s) => s >= 0);
  return {
    rows: [
      row("Built-in voltage", eng(vbi, "V"), `ni = ${ni.toExponential(2)} per cm³`),
      row("Depletion width", eng(w, "m"), `${eng(xp, "m")} in p, ${eng(xn, "m")} in n`),
      row("Peak electric field", `${((2 * vj) / w / 1e5).toPrecision(4)} kV/cm`),
      row("Junction capacitance", eng((eps / w) * 1e-4, "F"), "per cm²"),
      row("Band gap", `${eg.toFixed(3)} eV`, "silicon"),
    ],
    plots: [{
      kind: "xy", title: "Energy bands", xLabel: "nm", yLabel: "eV", height: 260,
      shapes: [
        { name: "Conduction band", mark: "line", colour: 0, points: line((i) => ei[i] + eg / 2) },
        { name: "Valence band", mark: "line", colour: 2, points: line((i) => ei[i] - eg / 2) },
        { name: "Intrinsic level", mark: "line", colour: 0, faint: true, dash: true, points: line((i) => ei[i]) },
        { name: va ? "Quasi-Fermi levels" : "Fermi level", mark: "line", colour: 1, dash: true, points: line(() => fp).slice(0, va ? left : undefined) },
        ...(va ? [{ mark: "line" as const, colour: 1, dash: true, points: line(() => fp + va).slice(left) }] : []),
      ],
    }],
    notes: ["Abrupt silicon junction with full ionisation, depletion approximation."],
  };
}
