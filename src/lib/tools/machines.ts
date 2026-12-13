// Motors, transformers and battery packs.

import { abs, add, div, mul, type C } from "../dsp/complex";
import { eng, InputError, linspace, pct, row, type Report, type Tool } from "./core";

const induction = (get: (k: string) => string) => get("type") === "induction";
const dc = (get: (k: string) => string) => get("type") === "dc";
const RPM = 30 / Math.PI;

export const motor: Tool = {
  id: "motor",
  name: "Motor",
  group: "Machines",
  fields: [
    { key: "type", label: "Motor", value: "induction", options: ["induction", "dc"] },
    { key: "v", label: "Line voltage (DC: supply)", value: "400 V", unit: "V" },
    { key: "f", label: "Frequency", value: "50 Hz", unit: "Hz", when: induction },
    { key: "poles", label: "Number of poles", value: "4", when: induction },
    { key: "r1", label: "Stator resistance, per phase", value: "0.6 Ω", unit: "Ω", when: induction },
    { key: "x1", label: "Stator leakage reactance", value: "1.1 Ω", unit: "Ω", when: induction },
    { key: "r2", label: "Rotor resistance, referred", value: "0.33 Ω", unit: "Ω", when: induction },
    { key: "x2", label: "Rotor leakage reactance", value: "0.46 Ω", unit: "Ω", when: induction },
    { key: "xm", label: "Magnetising reactance", value: "26 Ω", unit: "Ω", when: induction },
    { key: "p_rot", label: "Rotational loss", value: "1.1 kW", unit: "W", when: induction },
    { key: "slip", label: "Operating slip, %", value: "2.2", when: induction },
    { key: "ra", label: "Armature resistance", value: "0.5 Ω", unit: "Ω", when: dc },
    { key: "kt", label: "Torque constant, N·m/A", value: "0.5", when: dc },
    { key: "i0", label: "No-load current", value: "1 A", unit: "A", when: dc },
    { key: "load", label: "Load torque, N·m", value: "10", when: dc },
  ],
  compute(v): Report {
    return v.str("type") === "dc" ? dcMotor(v) : inductionMotor(v);
  },
};

function inductionMotor(v: Parameters<Tool["compute"]>[0]): Report {
  const vph = v.pos("v") / Math.sqrt(3);
  const poles = v.int("poles", 2, 48);
  if (poles % 2) throw new InputError("poles must be even");
  const ws = (4 * Math.PI * v.pos("f")) / poles;
  const [r1, x1, r2, x2, xm] = ["r1", "x1", "r2", "x2", "xm"].map((k) => v.pos(k));
  const prot = v.num("p_rot");

  const at = (s: number) => {
    const rotor: C = [r2 / s, x2];
    const zm: C = [0, xm];
    const gap = div(mul(zm, rotor), add(zm, rotor));
    const i1 = div([vph, 0], add([r1, x1], gap));
    const i2 = mul(i1, div(zm, add(zm, rotor)));
    const pgap = 3 * abs(i2) ** 2 * (r2 / s);
    const pout = pgap * (1 - s) - prot;
    const pin = 3 * vph * i1[0];
    return { i1: abs(i1), pf: i1[0] / abs(i1), torque: pgap / ws, shaft: pout / (ws * (1 - s)), pout, pin };
  };
  const s = v.pos("slip") / 100;
  if (s >= 1) throw new InputError("slip must be below 100 %");
  const op = at(s);
  // Thevenin equivalent gives the breakdown slip directly.
  const zth = div(mul([0, xm], [r1, x1]), [r1, x1 + xm]);
  const sMax = r2 / Math.hypot(zth[0], zth[1] + x2);
  const peak = at(sMax);
  const start = at(1);

  const slips = linspace(0.999, 0.0005, 300);
  const rpm = slips.map((k) => ws * RPM * (1 - k));
  return {
    rows: [
      row("Synchronous speed", `${+(ws * RPM).toFixed(1)} rpm`),
      row("Speed", `${+(ws * RPM * (1 - s)).toFixed(1)} rpm`, `slip ${pct(s)}`),
      row("Line current", eng(op.i1, "A"), `power factor ${op.pf.toFixed(3)} lagging`),
      row("Shaft torque", eng(op.shaft, "N·m"), `${eng(op.torque, "N·m")} in the air gap`),
      row("Output power", eng(op.pout, "W"), `${(op.pout / 745.7).toFixed(2)} hp`, op.pout <= 0),
      row("Efficiency", pct(Math.max(op.pout / op.pin, 0), 1)),
      row("Breakdown torque", eng(peak.torque, "N·m"), `at slip ${pct(sMax)}`),
      row("Starting torque", eng(start.torque, "N·m"), `${eng(start.i1, "A")} starting current`),
    ],
    plots: [
      { kind: "line", title: "Torque against speed", x: rpm, series: [{ name: "Torque", y: slips.map((k) => at(k).torque) }], xUnit: "rpm", yUnit: "N·m" },
      { kind: "line", title: "Line current against speed", x: rpm, series: [{ name: "Current", y: slips.map((k) => at(k).i1) }], xUnit: "rpm", yUnit: "A", height: 160 },
    ],
  };
}

function dcMotor(v: Parameters<Tool["compute"]>[0]): Report {
  const [vs, ra, kt] = ["v", "ra", "kt"].map((k) => v.pos(k));
  const i0 = v.num("i0");
  const load = v.num("load");
  // Kt in N·m/A equals Ke in V·s/rad.
  const at = (t: number) => {
    const i = t / kt + i0;
    const w = (vs - i * ra) / kt;
    return { i, w, pout: t * w, eta: (t * w) / (vs * i) };
  };
  const stall = (vs / ra - i0) * kt;
  if (stall <= 0) throw new InputError("the no-load current is more than the stall current");
  const op = at(load);
  // Peak efficiency is at i = sqrt(i0 · i_stall).
  const best = at((Math.sqrt((i0 * vs) / ra) - i0) * kt);
  const t = linspace(0, stall, 200);
  return {
    rows: [
      row("Speed at the load", `${+(op.w * RPM).toFixed(1)} rpm`, load > stall ? "above stall torque" : undefined, load > stall),
      row("Current at the load", eng(op.i, "A")),
      row("Output power", eng(op.pout, "W"), `efficiency ${pct(Math.max(op.eta, 0), 1)}`),
      row("No-load speed", `${+(at(0).w * RPM).toFixed(1)} rpm`),
      row("Stall torque", eng(stall, "N·m"), `${eng(vs / ra, "A")} at stall`),
      row("Most power", eng(at(stall / 2).pout, "W"), "at half the stall torque"),
      ...(i0 > 0 ? [row("Best efficiency", pct(best.eta, 1), `at ${eng((best.i - i0) * kt, "N·m")}`)] : []),
    ],
    plots: [
      { kind: "line", title: "Speed against torque", x: t, series: [{ name: "Speed", y: t.map((k) => at(k).w * RPM) }], xUnit: "N·m", yUnit: "rpm", height: 180 },
      { kind: "line", title: "Efficiency against torque", x: t, series: [{ name: "η", y: t.map((k) => 100 * at(k).eta) }], xUnit: "N·m", yLabel: "%", height: 160 },
    ],
  };
}

export const transformer: Tool = {
  id: "transformer",
  name: "Transformer tests",
  group: "Machines",
  fields: [
    { key: "s", label: "Rating", value: "15 kVA", unit: "VA" },
    { key: "v1", label: "High-voltage side", value: "2300 V", unit: "V" },
    { key: "v2", label: "Low-voltage side", value: "230 V", unit: "V" },
    { key: "i_oc", label: "Open circuit: current (LV side, rated V)", value: "2.1 A", unit: "A" },
    { key: "p_oc", label: "Open circuit: power", value: "50 W", unit: "W" },
    { key: "v_sc", label: "Short circuit: voltage (HV side)", value: "47 V", unit: "V" },
    { key: "i_sc", label: "Short circuit: current", value: "6 A", unit: "A" },
    { key: "p_sc", label: "Short circuit: power", value: "160 W", unit: "W" },
    { key: "pf", label: "Load power factor", value: "0.8" },
    { key: "load", label: "Load, % of rating", value: "100" },
  ],
  compute(v): Report {
    const [s, v1, v2, ioc, poc, vsc, isc, psc] = ["s", "v1", "v2", "i_oc", "p_oc", "v_sc", "i_sc", "p_sc"].map((k) => v.pos(k));
    const pf = v.pos("pf");
    if (pf > 1) throw new InputError("pf must be between 0 and 1");
    if (poc > v2 * ioc || psc > vsc * isc) throw new InputError("a test shows more watts than volts × amps");
    const a = v1 / v2;
    // Shunt branch on the LV side, series branch on the HV side.
    const g = poc / v2 ** 2;
    const b = Math.sqrt((ioc / v2) ** 2 - g * g);
    const z = vsc / isc;
    const r = psc / isc ** 2;
    const x = Math.sqrt(z * z - r * r);
    const irated = s / v1;
    const pcu = irated ** 2 * r;
    const eta = (k: number) => (k * s * pf) / (k * s * pf + poc + k * k * pcu);
    const reg = (k: number, sign: number) => {
      const i = k * irated;
      const sin = sign * Math.sqrt(1 - pf * pf);
      const e = Math.hypot(v1 * pf + i * r, v1 * sin + i * x);
      return (e - v1) / v1;
    };
    const k = v.pos("load") / 100;
    const kBest = Math.sqrt(poc / pcu);
    const loads = linspace(0.02, 1.25, 120);
    return {
      rows: [
        row("Turns ratio", `${+a.toPrecision(5)} : 1`),
        row("Core loss resistance Rc", eng(1 / g, "Ω"), `LV side; ${eng(a * a / g, "Ω")} seen from HV`),
        row("Magnetising reactance Xm", eng(1 / b, "Ω"), `LV side; ${eng(a * a / b, "Ω")} seen from HV`),
        row("Series resistance Req", eng(r, "Ω"), `HV side; ${eng(r / a / a, "Ω")} seen from LV`),
        row("Series reactance Xeq", eng(x, "Ω"), `HV side; ${eng(x / a / a, "Ω")} seen from LV`),
        row("Impedance", pct((z * irated) / v1), "of rated voltage"),
        row("Regulation, lagging load", pct(reg(k, 1))),
        ...(pf < 1 ? [row("Regulation, leading load", pct(reg(k, -1)))] : []),
        row("Efficiency", pct(eta(k)), `core ${eng(poc, "W")}, copper ${eng(k * k * pcu, "W")}`),
        row("Best efficiency", pct(eta(kBest)), `at ${pct(kBest, 0)} load, where the two losses match`),
      ],
      plots: [{ kind: "line", title: "Efficiency against load", x: loads.map((l) => l * 100), series: [{ name: "η", y: loads.map((l) => 100 * eta(l)) }], xUnit: "%", yLabel: "%", height: 180 }],
    };
  },
};

/** Typical open-circuit voltage against state of charge, 0 → 1 of the usable range. */
const CHEMISTRY: Record<string, { v: number; max: number; min: number; ocv: number[] }> = {
  "li-ion": { v: 3.6, max: 4.2, min: 2.8, ocv: [2.8, 3.3, 3.45, 3.53, 3.59, 3.65, 3.73, 3.83, 3.93, 4.05, 4.2] },
  lifepo4: { v: 3.2, max: 3.65, min: 2.5, ocv: [2.5, 3.1, 3.2, 3.24, 3.27, 3.29, 3.3, 3.31, 3.33, 3.35, 3.5] },
  "lead-acid": { v: 2.0, max: 2.4, min: 1.75, ocv: [1.75, 1.93, 1.96, 1.98, 2.0, 2.02, 2.04, 2.06, 2.08, 2.1, 2.13] },
  nimh: { v: 1.2, max: 1.45, min: 1.0, ocv: [1.0, 1.15, 1.2, 1.22, 1.23, 1.24, 1.25, 1.27, 1.29, 1.32, 1.4] },
};

export const battery: Tool = {
  id: "battery",
  name: "Battery pack",
  group: "Machines",
  fields: [
    { key: "chemistry", label: "Chemistry", value: "li-ion", options: Object.keys(CHEMISTRY) },
    { key: "s", label: "Cells in series", value: "13" },
    { key: "p", label: "Cells in parallel", value: "4" },
    { key: "capacity", label: "Cell capacity", value: "2.6 Ah", unit: "Ah" },
    { key: "r", label: "Cell internal resistance", value: "40 mΩ", unit: "Ω" },
    { key: "i_max", label: "Cell maximum current", value: "8 A", unit: "A" },
    { key: "mass", label: "Cell mass, g", value: "48" },
    { key: "load", label: "Load power", value: "350 W", unit: "W" },
  ],
  compute(v): Report {
    const chem = CHEMISTRY[v.str("chemistry")];
    const [s, p] = [v.int("s", 1, 1000), v.int("p", 1, 1000)];
    const [cap, r, imax, load] = ["capacity", "r", "i_max", "load"].map((k) => v.pos(k));
    const rp = (r * s) / p;
    const vnom = chem.v * s;
    const ah = cap * p;
    const wh = vnom * ah;

    /** Cell open-circuit voltage at a state of charge. */
    const ocv = (soc: number) => {
      const k = Math.min(Math.max(soc, 0), 1) * 10;
      const i = Math.min(Math.floor(k), 9);
      return chem.ocv[i] + (chem.ocv[i + 1] - chem.ocv[i]) * (k - i);
    };
    // Constant-power discharge: V·I = P with V = E − I·R, in small steps of charge.
    const steps = 400;
    const curve: [number, number][] = [];
    let hours = 0;
    let used = 0;
    let energy = 0;
    let sag = false;
    for (let k = 0; k <= steps; k++) {
      const e = ocv(1 - k / steps) * s;
      const disc = e * e - 4 * rp * load;
      const i = disc < 0 ? NaN : (e - Math.sqrt(disc)) / (2 * rp);
      const vt = e - i * rp;
      if (!(vt >= chem.min * s)) {
        sag = k === 0;
        break;
      }
      curve.push([used, vt]);
      hours += ah / steps / i;
      energy += (vt * ah) / steps;
      used += ah / steps;
    }
    const iNow = load / vnom;
    const perCell = iNow / p;
    const x = linspace(0, ah, 200);
    const rate = (c: number) => x.map((q) => {
      const vt = (ocv(1 - q / ah) - c * cap * r) * s;
      return vt >= chem.min * s ? vt : NaN;
    });
    const kg = (v.num("mass") * s * p) / 1000;
    return {
      rows: [
        row("Pack", `${s}S${p}P`, `${s * p} cells${kg ? `, ${kg.toFixed(2)} kg of cells` : ""}`),
        row("Voltage", eng(vnom, "V"), `${eng(chem.min * s, "V")} empty to ${eng(chem.max * s, "V")} full`),
        row("Capacity", `${+ah.toPrecision(4)} Ah`),
        row("Energy", `${+wh.toPrecision(4)} Wh`, kg ? `${(wh / kg).toFixed(0)} Wh/kg, cells only` : undefined),
        row("Pack resistance", eng(rp, "Ω"), "cells only"),
        row("Maximum current", eng(imax * p, "A"), `${eng(imax * p * vnom, "W")} at nominal voltage`),
        row("Load current", eng(iNow, "A"), `${eng(perCell, "A")} per cell, ${(perCell / cap).toFixed(2)} C${perCell > imax ? ": above the cell limit" : ""}`, perCell > imax),
        sag
          ? row("Run time", "none", "the pack can't hold this load", true)
          : row("Run time", hours >= 1 ? `${hours.toFixed(2)} h` : `${(hours * 60).toFixed(1)} min`, `${energy.toFixed(0)} Wh delivered, ${eng((wh * wh === 0 ? 0 : load * load / vnom / vnom) * rp, "W")} of heat in the cells`),
      ],
      plots: [
        {
          kind: "line",
          title: "Pack voltage as it discharges",
          x,
          series: [0.2, 0.5, 1, 2].map((c) => ({ name: `${c} C`, y: rate(c) })),
          xUnit: "Ah",
          yUnit: "V",
        },
      ],
      notes: ["The voltage curve is a typical one for the chemistry. Use the cell's datasheet for real design work."],
    };
  },
};
