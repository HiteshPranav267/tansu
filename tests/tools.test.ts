import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { activeFields, parseCell, quantity, starter, Values, type Report } from "../src/lib/tools/core.ts";
import { TOOLS, toolFor } from "../src/lib/tools/index.ts";
import { evaluate, degrees, magnitude } from "../src/lib/tools/phasors.ts";
import { roots } from "../src/lib/tools/filter.ts";
import { ber, constellation } from "../src/lib/tools/comms.ts";
import { eseries, microstripZ, nearest, readBands, writeBands, convertUnits } from "../src/lib/tools/quick.ts";
import { bjt } from "../src/lib/tools/devices.ts";
import { decodeFloat, encodeFloat, fixedText, parseNumCell, readings, withBits } from "../src/lib/digital/numfmt.ts";
import { cHeader, markdown, parseRegMap, svPackage } from "../src/lib/digital/regmap.ts";
import { parseFsm, verilog } from "../src/lib/digital/fsm.ts";
import { decodeAsc, parseAsc, place, schematicSvg } from "../src/lib/parsers/ltspice.ts";
import { plotSvg } from "../src/lib/render/plots.ts";
import { parseReport } from "../src/lib/parsers/report.ts";

const near = (a: number, b: number, rel = 0.01) => assert.ok(Math.abs(a - b) <= rel * Math.abs(b) + 1e-12, `${a} ≈ ${b}`);

/** Run a tool on cell text, the way a cell does. */
async function run(id: string, text = ""): Promise<Report> {
  const tool = toolFor(id)!;
  const { raw, problems } = parseCell(text, tool.fields);
  assert.deepEqual(problems, []);
  return tool.compute(new Values(tool.fields, raw), {});
}
const cell = (r: Report, name: string) => r.rows!.find((x) => x.name.startsWith(name)) ?? assert.fail(`no row "${name}"`);
const first = (s: string) => quantity(s.match(/^−?[\d.e+-]+\s*[a-zµA-ZΩ·]*/)![0].replace(/[A-Za-zΩ·]+$/, (u) => (/^[kMGmµnp]/.test(u) && u.length > 1 ? u[0] : "")))!;

const has = (cmd: string) => spawnSync(cmd, ["--version"]).error === undefined;

test("every tool runs on its own defaults, and on its starter text", async () => {
  for (const t of TOOLS) {
    if (t.id === "antenna") continue;
    for (const f of [t.fields.find((f) => f.options)]) {
      for (const choice of f?.options ?? [""]) {
        const raw = new Map(f ? [[f.key, choice]] : []);
        if (t.id === "converter" && choice === "boost") raw.set("vout", "24 V");
        const { raw: again, problems } = parseCell(starter(t, raw), t.fields);
        assert.deepEqual(problems, [], t.id);
        const r = await t.compute(new Values(t.fields, again), {});
        assert.ok(r.rows?.length || r.tables?.length, `${t.id} ${choice}`);
        for (const row of r.rows ?? []) assert.ok(!/NaN|undefined|Infinity/.test(row.value + (row.note ?? "")), `${t.id} ${choice}: ${row.name} = ${row.value} ${row.note}`);
      }
    }
  }
});

test("cell text: units, parameters, mistakes", () => {
  assert.equal(quantity("4.7 kΩ", "Ω"), 4700);
  assert.equal(quantity("20m", "Ω"), 0.02);
  assert.equal(quantity("0.2 mm", "m"), 0.0002);
  assert.equal(quantity("100 MVA", "VA"), 1e8);
  assert.equal(quantity("5 V", "A"), null);
  const t = toolFor("trace")!;
  assert.match(parseCell("curent = 2 A", t.fields).problems[0], /isn't used here/);
  const v = new Values(t.fields, new Map([["current", "Imax"]]), { param: (n) => (n === "Imax" ? 3 : undefined) });
  assert.equal(v.num("current"), 3);
  assert.ok(!activeFields(toolFor("converter")!, new Map()).some((f) => f.key === "n"));
});

test("induction motor matches Chapman's worked example", async () => {
  // 460 V, 25 hp, 60 Hz, 4 poles, slip 2.2 %: 18.88 A at 0.833, 62.8 N·m induced, 56.9 N·m load, 83.7 %.
  const r = await run("motor", "v = 460 V\nf = 60 Hz\nr1 = 0.641\nx1 = 1.106\nr2 = 0.332\nx2 = 0.464\nxm = 26.3\np_rot = 1100\nslip = 2.2");
  near(first(cell(r, "Line current").value), 18.88);
  assert.match(cell(r, "Line current").note!, /0\.83/);
  near(first(cell(r, "Shaft torque").value), 56.9, 0.02);
  near(parseFloat(cell(r, "Efficiency").value), 83.7);
  near(parseFloat(cell(r, "Speed").value), 1760, 0.001);
});

test("transformer matches Chapman's worked example", async () => {
  const r = await run("transformer", "s = 15 kVA");
  near(first(cell(r, "Core loss").value), 1050, 0.015);
  near(first(cell(r, "Magnetising").value), 110);
  near(first(cell(r, "Series resistance").value), 4.45);
  near(first(cell(r, "Series reactance").value), 6.45);
  near(parseFloat(cell(r, "Regulation, lagging").value), 2.1, 0.02);
  near(parseFloat(cell(r, "Efficiency").value), 98.03, 0.001);
});

test("converters: ideal duty cycles and ripple", async () => {
  const ideal = "vd = 0\nrds_on = 1u\ndcr = 1u\n";
  near(parseFloat(cell(await run("converter", `${ideal}vin = 12\nvout = 3`), "Duty").value), 25);
  near(parseFloat(cell(await run("converter", `${ideal}type = boost\nvin = 5\nvout = 20`), "Duty").value), 75);
  near(parseFloat(cell(await run("converter", `${ideal}type = buck-boost\nvin = 12\nvout = 12`), "Duty").value), 50);
  near(parseFloat(cell(await run("converter", `${ideal}type = flyback\nn = 2\nvin = 24\nvout = 12`), "Duty").value), 50);
  // L = (12 − 3)·0.25 / (500 kHz · 0.6 A)
  near(first(cell(await run("converter", `${ideal}vin = 12\nvout = 3\niout = 2`), "Inductance").value), 7.5e-6);
  await assert.rejects(() => run("converter", "vout = 15"), /below vin/);
});

test("per unit: base values and a change of base", async () => {
  const r = await run("perunit", "s_base = 100 MVA\nv_base = 230 kV\nz = 52.9 + j529\nz_pu = j0.1\ns_old = 50 MVA");
  near(first(cell(r, "Base impedance").value), 529);
  near(first(cell(r, "Base current").value), 251);
  assert.match(cell(r, "Z").value, /^0\.1 \+ j1 pu/);
  assert.match(cell(r, "Z on the new base").value, /j0\.2 pu/);
});

test("phasors: arithmetic, units, three-phase and sequence components", () => {
  const all = evaluate("V = 230 V ∠ 0\nZ = 3 + j4 Ω\nI = V / Z\nS = V * conj(I)\nj2.5\n10 @ -90\nline(V)\nnope + 1");
  const by = (n: string) => all.find((p) => p.name === n)!.value!;
  near(magnitude(by("I")), 46);
  near(degrees(by("I")), -53.1301, 1e-5);
  assert.equal(by("I").unit, "A");
  assert.equal(by("S").unit, "VA");
  near(by("S").z[0], 230 * 46 * 0.6);
  assert.deepEqual(all[4].value!.z, [0, 2.5]);
  near(degrees(all[5].value!), -90);
  near(magnitude(all[6].value!), 230 * Math.sqrt(3));
  assert.match(all[7].error!, /isn't defined/);
  const s = evaluate("V = balanced(100 V)\ns = seq(V_a, V_b, V_c)\nu = seq(100 V, 0 V, 0 V)");
  const m = (n: string) => magnitude(s.find((p) => p.name === n)!.value!);
  assert.ok(m("s_0") < 1e-9 && m("s_2") < 1e-9);
  near(m("s_1"), 100);
  for (const k of ["u_0", "u_1", "u_2"]) near(m(k), 100 / 3);
  assert.equal(evaluate("V = 5 V + 2 A")[0].error, "can't add V and A");
});

test("battery pack", async () => {
  const r = await run("battery", "s = 10\np = 2\ncapacity = 3 Ah\nr = 20m\nload = 36 W");
  assert.equal(cell(r, "Capacity").value, "6 Ah");
  assert.equal(cell(r, "Energy").value, "216 Wh");
  near(first(cell(r, "Pack resistance").value), 0.1);
  near(parseFloat(cell(r, "Run time").value), 6, 0.05);
  assert.equal(cell(await run("battery", "s = 1\np = 1\nload = 5 kW"), "Run time").warn, true);
});

test("filter: corner, root finder, fixed point, exports", async () => {
  const r = await run("filter", "design = butterworth\norder = 4\nf1 = 5 kHz");
  near(first(cell(r, "−3 dB").value), 5000, 0.001);
  assert.equal(r.files!.length, 3);
  const z = roots([1, -6, 11, -6]).map((p) => p[0]).sort();
  [1, 2, 3].forEach((v, i) => near(z[i], v, 1e-9));
  near(first(cell(await run("filter", "design = fir-equiripple\ntaps = 61"), "Delay").note!.replace(/,.*/, "")), 30 / 48000);
  await assert.rejects(() => run("filter", "f1 = 30 kHz"), /below half/);
  // A narrow, high-order filter loses accuracy in 8 bits, and says so.
  const low = await run("filter", "order = 8\nf1 = 300 Hz\nbits = 8");
  assert.equal(cell(low, "Fixed").warn, true);
});

test("comms: unit energy, Gray coding, known BER points", async () => {
  for (const m of ["bpsk", "qpsk", "8psk", "16qam", "64qam"]) {
    const c = constellation(m);
    near(c.reduce((s, p) => s + p[0] ** 2 + p[1] ** 2, 0) / c.length, 1, 1e-9);
    const d = (a: number, b: number) => Math.hypot(c[a][0] - c[b][0], c[a][1] - c[b][1]);
    let min = Infinity;
    for (let a = 1; a < c.length; a++) min = Math.min(min, d(0, a));
    c.forEach((_, a) => c.forEach((_, b) => {
      if (a < b && d(a, b) < min * 1.001) assert.equal((a ^ b).toString(2).replace(/0/g, "").length, 1, `${m} ${a} ${b}`);
    }));
  }
  near(ber("qpsk", 10 ** 0.959), 1e-5, 0.03);
  near(parseFloat(cell(await run("comms", "type = ber\nmod = qpsk"), "QPSK").value), 9.59, 0.002);
});

test("antenna: half-wave dipole and broadside array", async () => {
  const d = await run("antenna", "length = 0.5");
  near(parseFloat(cell(d, "Directivity").value), 2.15);
  near(parseFloat(cell(d, "Half-power").value), 78);
  const a = await run("antenna", "type = array\nn = 10\nspacing = 0.5");
  near(parseFloat(cell(a, "Directivity").value), 10, 0.01);
  near(parseFloat(cell(a, "Half-power").value), 10.2, 0.02);
});

test("devices", async () => {
  // 0.5·200µ·10·(1 V)² = 1 mA
  near(first(cell(await run("device", "type = nmos\nlambda = 0\nvgs = 1.5\nvds = 2"), "At VGS").value), 1e-3);
  near(bjt(10e-6, 2, 1e-15, 100, 1, 1e9, 0.02585), 1e-3, 0.001);
  assert.ok(bjt(10e-6, 0, 1e-15, 100, 1, 80, 0.02585) <= 0);
  const pn = await run("device", "type = pn\nna = 1e17\nnd = 1e17");
  near(first(cell(pn, "Built-in").value), 0.833, 0.01);
  near(first(cell(pn, "Depletion").value), 147e-9, 0.02);
});

test("quick tools", async () => {
  near(first(cell(await run("trace"), "Width, outer").value), 30.8 * 25.4e-6, 0.02);
  near(microstripZ(1, 1, 0, 1).z, 126.5, 0.005);
  near(first(cell(await run("microstrip", "w = 0.38 mm"), "Impedance").value), 49, 0.05);
  const w = await run("wire", "awg = 22");
  near(parseFloat(cell(w, "Diameter").value), 0.644, 0.002);
  near(parseFloat(cell(w, "Resistance").value), 53, 0.01);
  assert.equal(eseries("e96").length, 96);
  assert.deepEqual([nearest(4800, "e12").best, nearest(4800, "e24").best, nearest(4800, "e96").best], [4700, 4700, 4750]);
  assert.deepEqual([nearest(9.6, "e24").below, nearest(9.6, "e24").above], [9.1, 10]);
  assert.deepEqual(readBands("yellow violet red gold"), { value: 4700, tol: 5 });
  assert.deepEqual(writeBands(4990, 1), ["yellow", "white", "white", "brown", "brown"]);
  assert.deepEqual(writeBands(0.47, 5), ["yellow", "violet", "silver", "gold"]);
  const d = await run("divider", "vin = 12\nvout = 3.3\nseries = e24");
  assert.ok(Math.abs(parseFloat(d.tables![0].rows[0][3])) < 0.5);
  const u = (x: number, from: string, to: string) => convertUnits(x, from).all.find(([n]) => n === to)![1];
  near(u(1, "in", "mm"), 25.4, 1e-9);
  near(u(100, "°C", "°F"), 212, 1e-9);
  near(u(20, "dBm", "mW"), 100, 1e-9);
  near(u(1, "kWh", "MJ"), 3.6, 1e-9);
});

test("number formats", () => {
  assert.equal(encodeFloat(0.1, "single"), 0x3dcccccdn);
  assert.equal(encodeFloat(1 / 3, "half"), 0x3555n);
  assert.equal(encodeFloat(65520, "half"), 0x7c00n); // rounds up to infinity
  assert.equal(encodeFloat(5.960464477539063e-8, "half"), 1n); // smallest subnormal
  assert.equal(encodeFloat(-0, "single"), 0x80000000n);
  const f32 = new Float32Array(1);
  const u32 = new Uint32Array(f32.buffer);
  for (let i = 0; i < 20000; i++) {
    const x = (Math.random() - 0.5) * 10 ** (Math.random() * 90 - 48);
    f32[0] = x;
    assert.equal(encodeFloat(x, "single"), BigInt(u32[0]), String(x));
    assert.equal(decodeFloat(BigInt(u32[0]), "single"), f32[0]);
  }
  for (let i = 0n; i < 0x7c00n; i += 7n) assert.equal(encodeFloat(decodeFloat(i, "half"), "half"), i);
  const c = parseNumCell("value = -3.25 as q8.8");
  assert.equal(c.bits, 0xfcc0n);
  assert.equal(fixedText(c.bits, 16, 8), "−3.25");
  assert.equal(parseNumCell("16'hBEEF").width, 16);
  assert.equal(parseNumCell("value = -1\nwidth = 12").bits, 0xfffn);
  assert.throws(() => parseNumCell("value = 300\nwidth = 8"), /needs 9 bits/);
  const r = Object.fromEntries(readings(parseNumCell("0x40490FDB")).map((x) => [x.name, x.value]));
  assert.equal(r["IEEE single"], "3.14159274");
  assert.equal(parseNumCell(withBits("value = 5\nwidth = 8", parseNumCell("value = 5\nwidth = 8"), 7n)).bits, 7n);
});

const REGS = `name = UART
base = 0x40000000
CTRL    0x00  RW        Control
  EN      0     RW  0     Enable
  MODE    2:1   RW  0b01  Mode
  DIV     31:16 RW  0x1B  Baud divider
STATUS  0x04  RO        Status
  DONE    0     W1C       Done flag
`;

test("register map: parsing, mistakes, generated code", () => {
  const m = parseRegMap(REGS);
  assert.deepEqual(m.problems, []);
  assert.deepEqual(m.registers.map((r) => [r.name, r.offset, r.fields.length]), [["CTRL", 0, 3], ["STATUS", 4, 1]]);
  assert.match(cHeader(m), /UART_CTRL_RESET 0x001B0002UL/);
  assert.match(cHeader(m), /UART_CTRL_MODE_Msk 0x00000006UL/);
  assert.match(markdown(m), /\| 2:1 \| MODE \| RW \| `0x1` \| Mode \|/);
  const bad = parseRegMap("CTRL 0x1\n  A 3:0\n  B 3\n  C 40\n  D 5:4 RW 9").problems;
  assert.match(bad.join("\n"), /overlaps A[\s\S]*bit 40[\s\S]*doesn't fit[\s\S]*aligned/);
});

const FSM = `name = arbiter
inputs = req, done
outputs = busy, grant[1:0]
IDLE : busy = 0
RUN  : busy = 1, grant = 2
IDLE -> RUN  : req && !done
RUN  -> IDLE : done / grant = 3
`;

test("state machine: checks", () => {
  const f = parseFsm(FSM);
  assert.deepEqual([f.problems, f.warnings], [[], []]);
  assert.match(parseFsm("inputs = a\nA -> B : b").problems[0], /uses b, which isn't in inputs/);
  assert.match(parseFsm("A -> B\nC -> A").warnings.join(), /nothing leaves B.*C can't be reached/);
});

test("generated Verilog and C build, and the machine behaves", { skip: !has("g++") || spawnSync("iverilog", ["-V"]).error !== undefined }, () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "tansu-"));
  try {
    const file = (n: string, t: string) => (fs.writeFileSync(path.join(dir, n), t), path.join(dir, n));
    for (const enc of ["onehot", "binary"]) {
      const v = file("fsm.v", verilog(parseFsm(`encoding = ${enc}\n${FSM}`)));
      const tb = file("tb.v", `module tb; reg clk=0, rst_n=0, req=0, done=0; wire busy; wire [1:0] grant;
        arbiter u(.clk(clk),.rst_n(rst_n),.req(req),.done(done),.busy(busy),.grant(grant)); always #5 clk=~clk;
        initial begin #12 rst_n=1; $write("%b%d ", busy, grant); req=1; @(posedge clk) #1 req=0; $write("%b%d ", busy, grant);
        done=1; #1 $write("%b%d ", busy, grant); @(posedge clk) #1 $write("%b%d", busy, grant); $finish(0); end endmodule`);
      const out = path.join(dir, "t.vvp");
      execFileSync("iverilog", ["-Wall", "-o", out, v, tb]);
      assert.equal(execFileSync("vvp", [out], { encoding: "utf8" }).split(/\r?\n/)[0].replace(/\s*tb\.v.*/, "").trim(), "00 12 13 00", enc);
    }
    const m = parseRegMap(REGS);
    const pkg = file("p.sv", svPackage(m));
    const use = file("u.sv", `module u; import uart_regs_pkg::*; ctrl_t c; initial begin c = CTRL_RESET; $display("%0d %0d %0d", c.en, c.mode, c.div); end endmodule`);
    execFileSync("iverilog", ["-g2012", "-o", path.join(dir, "p.vvp"), pkg, use]);
    assert.equal(execFileSync("vvp", [path.join(dir, "p.vvp")], { encoding: "utf8" }).trim(), "0 1 27");
    file("uart.h", cHeader(m));
    const c = file("c.cpp", `#include "uart.h"\nstatic_assert((UART_CTRL_RESET & UART_CTRL_MODE_Msk) >> UART_CTRL_MODE_Pos == 1, "");\nint main() { return UART_STATUS_OFFSET - 4; }`);
    execFileSync("g++", ["-Wall", "-Werror", "-c", c, "-o", path.join(dir, "c.o")]);
  } finally {
    fs.rmSync(dir, { recursive: true });
  }
});

test("reports: Vivado, OpenSTA, Yosys", () => {
  const v = parseReport(`| Tool Version : Vivado v.2023.1
    WNS(ns)      TNS(ns)  TNS Failing Endpoints  TNS Total Endpoints      WHS(ns)      THS(ns)  THS Failing Endpoints  THS Total Endpoints
    -------      -------  ---------------------  -------------------      -------      -------  ---------------------  -------------------
     -0.412       -3.207                     12                 4021        0.034        0.000                      0                 4021

Slack (VIOLATED) :        -0.412ns  (required time - arrival time)
  Source:                 u_core/a_reg[3]/C
  Destination:            u_core/sum_reg[31]/D
  Path Group:             clk
  Path Type:              Setup (Max at Slow Process Corner)
  Data Path Delay:        10.301ns  (logic 4.2ns (40.8%)  route 6.101ns (59.2%))
  Logic Levels:           11  (CARRY4=8 LUT3=3)
Slack (MET) :             0.034ns  (arrival time - required time)
  Source:                 x/C
  Destination:            y/D
  Path Type:              Hold (Min at Fast Process Corner)

1. Slice Logic
--------------
+-------------------------+------+-------+-----------+-------+
|        Site Type        | Used | Fixed | Available | Util% |
+-------------------------+------+-------+-----------+-------+
| Slice LUTs              | 1234 |     0 |     63400 |  1.95 |
| Slice Registers         |  980 |     0 |    126800 |  0.77 |
+-------------------------+------+-------+-----------+-------+
`);
  assert.equal(v.tool, "Vivado");
  assert.deepEqual(v.headline[0], { name: "Worst setup slack", value: "-0.412 ns", bad: true });
  assert.equal(v.headline.find((h) => h.name === "Failing setup endpoints")!.value, "12");
  assert.deepEqual([v.paths.length, v.paths[0].levels, v.paths[0].violated, v.paths[1].type], [2, "11", true, "hold"]);
  assert.equal(v.tables[0].title, "Slice Logic");
  assert.equal(v.headline.find((h) => h.name === "Slice LUTs")!.value, "1234 (1.95 %)");

  const s = parseReport(`Startpoint: r2 (rising edge-triggered flip-flop clocked by clk)
Endpoint: r3 (rising edge-triggered flip-flop clocked by clk)
Path Group: clk
Path Type: max

  Delay    Time   Description
---------------------------------------------------------
           0.55   data arrival time
           0.40   data required time
---------------------------------------------------------
          -0.15   slack (VIOLATED)

wns max -0.15
tns max -0.15
`);
  assert.deepEqual([s.tool, s.paths[0].from, s.paths[0].to, s.paths[0].slack, s.paths[0].delay], ["OpenSTA", "r2", "r3", -0.15, "0.55"]);
  assert.equal(s.headline[0].bad, true);

  const old = parseReport("2. Printing statistics.\n\n=== counter ===\n\n   Number of wires:                 11\n   Number of cells:                 14\n     $_DFF_P_                        8\n     $_XOR_                          6\n");
  assert.deepEqual(old.tables[0].rows, [["$_DFF_P_", "8"], ["$_XOR_", "6"]]);
  const now = parseReport("=== counter ===\n\n        +----------Local Count, excluding submodules.\n        | \n       11 wires\n       14 cells\n        8   $_DFF_P_\n        6   $_XOR_\n");
  assert.equal(now.headline.find((h) => h.name === "Cells")!.value, "14");
  assert.deepEqual(now.tables[0].rows, [["$_DFF_P_", "8"], ["$_XOR_", "6"]]);
});

test("LTspice schematic: encodings, symbols, rotation", () => {
  const text = "Version 4\r\nSHEET 1 880 680\r\nWIRE 96 80 0 80\r\nWIRE 224 80 176 80\r\nFLAG 224 80 out\r\nFLAG 0 176 0\r\nSYMBOL voltage 0 64 R0\r\nSYMATTR InstName V1\r\nSYMATTR Value AC 1\r\nSYMBOL res 192 64 R90\r\nSYMATTR InstName R1\r\nSYMATTR Value 10k\r\nSYMBOL Opamps\\\\LT1001 400 200 R0\r\nSYMATTR InstName U1\r\nTEXT 0 220 Left 2 !.ac dec 100 1 1Meg\r\n";
  const wide = new Uint8Array(new Uint16Array([...text].map((c) => c.charCodeAt(0))).buffer);
  assert.equal(decodeAsc(wide), text);
  assert.equal(decodeAsc(new Uint8Array([0x34, 0x37, 0xb5])), "47µ"); // Windows-1252
  const s = parseAsc(text);
  assert.deepEqual(s.symbols.map((x) => [x.kind, x.name, x.value, x.rot]), [["voltage", "V1", "AC 1", 0], ["res", "R1", "10k", 90], ["lt1001", "U1", "", 0]]);
  // The resistor's pins (16,16) and (16,96) land on the wires at y = 80.
  assert.deepEqual([place(s.symbols[1], [16, 16]), place(s.symbols[1], [16, 96])], [[176, 80], [96, 80]]);
  const svg = schematicSvg(s, "black", "grey", "red");
  assert.ok(!svg.includes("NaN") && svg.includes(">10k<") && svg.includes(">lt1001<"));
});

test("plots are valid SVG without stray numbers", async () => {
  const c = { paper: "", surface: "white", inset: "", ink: "black", muted: "grey", accent: "red", accentSoft: "", fontBody: "", fontCode: "mono", hairline: "#ddd", hairlineStrong: "#aaa", series: ["red", "blue", "green"] };
  for (const [id, text] of [["filter", ""], ["comms", "type = eye"], ["comms", "type = ber"], ["antenna", ""], ["device", "type = pn\nbias = 0.4"], ["device", "type = npn"]]) {
    for (const p of (await run(id, text)).plots!) {
      const svg = plotSvg(p, c);
      assert.ok(!/NaN|Infinity|undefined/.test(svg), `${id} ${p.title}`);
    }
  }
});
