// Power electronics and power systems: switching converters, per-unit.

import { abs, div, mul, type C } from "../dsp/complex";
import { eng, InputError, linspace, pct, row, type Report, type Tool } from "./core";
import { parseComplex } from "./phasors";

const isFly = (get: (k: string) => string) => get("type") === "flyback";

export const converter: Tool = {
  id: "converter",
  name: "DC-DC converter",
  group: "Power",
  fields: [
    { key: "type", label: "Topology", value: "buck", options: ["buck", "boost", "buck-boost", "flyback"] },
    { key: "vin", label: "Input voltage", value: "12 V", unit: "V" },
    { key: "vout", label: "Output voltage (size only)", value: "5 V", unit: "V" },
    { key: "iout", label: "Load current", value: "2 A", unit: "A" },
    { key: "fsw", label: "Switching frequency", value: "500 kHz", unit: "Hz" },
    { key: "n", label: "Turns ratio Np / Ns", value: "2", when: isFly },
    { key: "ripple_i", label: "Inductor ripple, % of its average", value: "30" },
    { key: "ripple_v", label: "Output ripple, % of Vout", value: "1" },
    { key: "vd", label: "Diode drop (0 for an ideal switch)", value: "0.5 V", unit: "V" },
    { key: "rds_on", label: "MOSFET on-resistance", value: "20 mΩ", unit: "Ω" },
    { key: "dcr", label: "Inductor resistance", value: "20 mΩ", unit: "Ω" },
    { key: "t_sw", label: "Rise + fall time", value: "30 ns", unit: "s" },
  ],
  compute(v): Report {
    const type = v.str("type");
    const [vin, vout, iout, f] = ["vin", "vout", "iout", "fsw"].map((k) => v.pos(k));
    const vd = v.num("vd");
    const n = type === "flyback" ? v.pos("n") : 1;
    const r = v.pos("ripple_i") / 100;
    const dv = (v.pos("ripple_v") / 100) * vout;
    const vo = vout + vd;
    if (type === "buck" && vout >= vin) throw new InputError("a buck converter needs vout below vin");
    if (type === "boost" && vout <= vin) throw new InputError("a boost converter needs vout above vin");

    // Volt-second balance, with the diode drop included.
    const refl = n * vo; // output seen from the primary
    const d = type === "buck" ? vo / (vin + vd) : type === "boost" ? 1 - vin / vo : refl / (vin + refl);
    const il = type === "buck" ? iout : iout / (n * (1 - d));
    const di = r * il;
    const vOn = type === "buck" ? vin - vout : vin;
    const l = (vOn * d) / (f * di);
    const c = type === "buck" ? di / (8 * f * dv) : (iout * d) / (f * dv);
    const vSwitch = type === "buck" ? vin + vd : type === "boost" ? vo : vin + refl;

    /** Losses at a load current, with the chosen inductor. */
    const losses = (io: number) => {
      const avg = type === "buck" ? io : io / (n * (1 - d));
      const rms2 = avg * avg + (di * di) / 12;
      const fet = rms2 * d * v.num("rds_on");
      const sw = 0.5 * vSwitch * avg * v.num("t_sw") * f;
      const diode = vd * (type === "buck" ? io * (1 - d) : io);
      // In a flyback the winding only carries this current while the switch is on.
      const copper = rms2 * v.num("dcr") * (type === "flyback" ? d : 1);
      return { fet, sw, diode, copper, total: fet + sw + diode + copper };
    };
    const loss = losses(iout);
    const pout = vout * iout;
    const eta = (io: number) => (vout * io) / (vout * io + losses(io).total);

    const period = 1 / f;
    const t = [0, d, 1, 1 + d, 2].map((k) => k * period);
    const [lo, hi] = [il - di / 2, il + di / 2];
    const io = linspace(iout * 0.05, iout * 1.25, 60);
    const coil = type === "flyback" ? "Magnetising inductance (primary)" : "Inductance";
    return {
      rows: [
        row("Duty cycle", pct(d), d > 0.85 ? "very high: hard to control" : undefined, d > 0.85),
        row(coil, eng(l, "H"), `for ${eng(di, "A")} of ripple`),
        row("Inductor current", eng(il, "A"), `average; peak ${eng(hi, "A")}`),
        row("Output capacitor, at least", eng(c, "F"), `for ${eng(dv, "V")} of ripple, ignoring ESR`),
        row("Goes discontinuous below", eng((iout * r) / 2, "A"), "load current"),
        row("Switch voltage", eng(vSwitch, "V"), "before any ringing"),
        ...(type === "flyback" ? [row("Diode reverse voltage", eng(vout + vin / n, "V"))] : []),
        ...(type === "buck-boost" ? [row("Output polarity", "inverted")] : []),
        row("MOSFET conduction loss", eng(loss.fet, "W")),
        row("MOSFET switching loss", eng(loss.sw, "W"), "0.5 · V · I · t · f"),
        row("Diode loss", eng(loss.diode, "W")),
        row("Winding loss", eng(loss.copper, "W")),
        row("Efficiency, estimated", pct(pout / (pout + loss.total), 1), `${eng(pout, "W")} out`),
      ],
      plots: [
        {
          kind: "line",
          title: "Inductor current",
          x: t,
          series: [{ name: "iL", y: [lo, hi, lo, hi, lo] }],
          xUnit: "s",
          yUnit: "A",
          height: 170,
        },
        {
          kind: "line",
          title: "Estimated efficiency",
          x: io,
          series: [{ name: "η", y: io.map((i) => 100 * eta(i)) }],
          xUnit: "A",
          yLabel: "%",
          height: 170,
        },
      ],
      notes: ["First-cut values for continuous conduction. Core loss, gate drive and ESR are not included."],
    };
  },
};

export const perunit: Tool = {
  id: "perunit",
  name: "Per-unit",
  group: "Power",
  fields: [
    { key: "s_base", label: "Three-phase base power", value: "100 MVA", unit: "VA" },
    { key: "v_base", label: "Line voltage base", value: "132 kV", unit: "V" },
    { key: "z", label: "An impedance in ohms (or x + jy)", value: "", optional: true },
    { key: "z_pu", label: "…or in per unit on the old base", value: "", optional: true },
    { key: "s_old", label: "Old base power", value: "", unit: "VA", optional: true },
    { key: "v_old", label: "Old base voltage", value: "", unit: "V", optional: true },
    { key: "p", label: "A three-phase power", value: "", unit: "VA", optional: true },
    { key: "v", label: "A line voltage", value: "", unit: "V", optional: true },
    { key: "i", label: "A line current", value: "", unit: "A", optional: true },
  ],
  compute(v): Report {
    const [s, vb] = [v.pos("s_base"), v.pos("v_base")];
    const zb = (vb * vb) / s;
    const ib = s / (Math.sqrt(3) * vb);
    const rows = [
      row("Base impedance", eng(zb, "Ω"), "V² / S"),
      row("Base current", eng(ib, "A"), "S / (√3 · V)"),
      row("Base admittance", eng(1 / zb, "S")),
    ];
    const show = (z: C, unit: string) => {
      const im = z[1] ? ` ${z[1] < 0 ? "−" : "+"} j${+Math.abs(z[1]).toPrecision(5)}` : "";
      return `${+z[0].toPrecision(5)}${im} ${unit}`;
    };
    if (v.has("z")) {
      const z = parseComplex(v.str("z"));
      rows.push(row("Z", show(div(z, [zb, 0]), "pu"), `|Z| = ${+(abs(z) / zb).toPrecision(5)} pu`));
    }
    if (v.has("z_pu")) {
      const z = parseComplex(v.str("z_pu"));
      const [so, vo] = [v.has("s_old") ? v.pos("s_old") : s, v.has("v_old") ? v.pos("v_old") : vb];
      const k = (s / so) * (vo / vb) ** 2;
      const now = mul(z, [k, 0]);
      rows.push(row("Z on the new base", show(now, "pu"), `× ${+k.toPrecision(5)}`));
      rows.push(row("Z in ohms", show(mul(now, [zb, 0]), "Ω"), "seen at this voltage level"));
    }
    if (v.has("p")) rows.push(row("Power", `${+(v.num("p") / s).toPrecision(5)} pu`));
    if (v.has("v")) rows.push(row("Voltage", `${+(v.num("v") / vb).toPrecision(5)} pu`));
    if (v.has("i")) rows.push(row("Current", `${+(v.num("i") / ib).toPrecision(5)} pu`));
    return { rows };
  },
};
