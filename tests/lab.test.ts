import { test } from "node:test";
import assert from "node:assert/strict";
import zlib from "node:zlib";
import { indexAt, measure, parseScope } from "../src/lib/parsers/scope.ts";
import { parseLogicCsv, parseSigrok } from "../src/lib/parsers/logic.ts";
import { captureCsv, fields, serialConfig, setConfig, sizeReport } from "../src/lib/parsers/telemetry.ts";

const near = (a: number, b: number, tol = 1e-9) => assert.ok(Math.abs(a - b) <= tol, `${a} ≈ ${b}`);

test("Rigol CSV: sample numbers become seconds", () => {
  const c = parseScope("X,CH1,CH2,Start,Increment,\nSequence,Volt,Volt,-3.0e-03,1.0e-06\n0,1.5,0.1,,\n1,1.6,0.2,,\n2,1.7,0.3,,\n");
  near(c.t[0], -3e-3);
  near(c.t[2], -3e-3 + 2e-6);
  assert.deepEqual(c.traces.map((t) => [t.name, t.unit]), [["CH1", "V"], ["CH2", "V"]]);
  assert.equal(c.traces[1].y[2], 0.3);
});

test("Siglent, Keysight, Tektronix and plain CSV", () => {
  const sig = parseScope("Record Length,Analog:2\nSample Interval,Analog:1e-6\nSource,CH1\nSecond,Volt\n-0.001,2.5\n-0.0009,2.6\n");
  assert.equal(sig.traces[0].name, "CH1");
  near(sig.t[0], -0.001);
  const key = parseScope("x-axis,1\nsecond,Volt\n0,1\n1e-3,2\n");
  assert.equal(key.traces[0].unit, "V");
  const tek = parseScope("Record Length,2500,,-0.5,0.02,\nSample Interval,4e-4,,-0.4,0.04,\nTrigger Point,1250,,-0.3,0.06,\n,,,-0.2,0.08,\n");
  assert.deepEqual([...tek.t], [-0.5, -0.4, -0.3, -0.2]);
  assert.equal(tek.traces[0].y[2], 0.06);
  const ms = parseScope("Time (ms);Motor current (A)\n0;0,5\n1;0,7\n");
  near(ms.t[1], 1e-3);
  assert.deepEqual([ms.traces[0].name, ms.traces[0].unit, ms.traces[0].y[1]], ["Motor current", "A", 0.7]);
  assert.throws(() => parseScope("hello\nworld"));
});

test("scope measurements of a noisy 1 kHz sine", () => {
  const n = 5000;
  const t = Float64Array.from({ length: n }, (_, i) => i * 1e-6);
  const y = t.map((x, i) => 2 * Math.sin(2 * Math.PI * 1000 * x + 0.5) + 1 + (i % 2 ? 0.02 : -0.02));
  const m = measure(t, y);
  near(m.freq!, 1000, 2);
  near(m.vpp, 4.04, 0.01);
  near(m.mean, 1, 0.01);
  near(m.rms, Math.sqrt(3), 0.01);
  assert.equal(measure(t, t.map(() => 1)).freq, null);
  assert.equal(indexAt([0, 1, 2, 3], 1.5), 1);
});

/** A zip with the given files, deflated. */
function zip(files: Record<string, Uint8Array>): Uint8Array {
  const local: Buffer[] = [];
  const dir: Buffer[] = [];
  let offset = 0;
  for (const [name, data] of Object.entries(files)) {
    const body = zlib.deflateRawSync(data);
    const n = Buffer.from(name);
    const h = Buffer.alloc(30);
    h.writeUInt32LE(0x04034b50, 0);
    h.writeUInt16LE(8, 8);
    h.writeUInt32LE(body.length, 18);
    h.writeUInt16LE(n.length, 26);
    const d = Buffer.alloc(46);
    d.writeUInt32LE(0x02014b50, 0);
    d.writeUInt16LE(8, 10);
    d.writeUInt32LE(body.length, 20);
    d.writeUInt16LE(n.length, 28);
    d.writeUInt32LE(offset, 42);
    local.push(h, n, body);
    dir.push(d, n);
    offset += 30 + n.length + body.length;
  }
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(Object.keys(files).length, 10);
  end.writeUInt32LE(offset, 16);
  return new Uint8Array(Buffer.concat([...local, ...dir, end]));
}

test("sigrok session: zip, several chunks, probe names", async () => {
  const meta = "[global]\nsigrok version=0.5\n[device 1]\ncapturefile=logic-1\ntotal probes=2\nsamplerate=1 MHz\nprobe1=SCL\nprobe2=SDA\nunitsize=1\n";
  const v = await parseSigrok(
    zip({ version: Buffer.from("2"), metadata: Buffer.from(meta), "logic-1-2": Uint8Array.of(0, 1), "logic-1-1": Uint8Array.of(3, 3, 2) }),
  );
  assert.deepEqual(v.signals.map((s) => s.name), ["SCL", "SDA"]);
  assert.deepEqual(v.signals[0].changes, [[0, "1"], [2e6, "0"], [4e6, "1"]]);
  assert.deepEqual(v.signals[1].changes, [[0, "1"], [3e6, "0"]]);
  assert.equal(v.end, 5e6);
  await assert.rejects(parseSigrok(new Uint8Array(40)));
});

test("Saleae CSV", () => {
  const v = parseLogicCsv("Time [s],Channel 0,Channel 1\n0.0,0,1\n0.000001,1,1\n0.000002,0,0\n");
  assert.deepEqual(v.signals[0].changes, [[0, "0"], [1e6, "1"], [2e6, "0"]]);
  assert.equal(v.signals[1].changes.length, 2);
});

test("serial fields, settings and capture file", () => {
  assert.deepEqual(fields("temp=24.5, hum: 60 rh=-1e-3"), [["temp", 24.5], ["hum", 60], ["rh", -1e-3]]);
  assert.deepEqual(fields("1.5, -2\t3"), [["ch1", 1.5], ["ch2", -2], ["ch3", 3]]);
  assert.deepEqual(fields("boot ok"), []);
  assert.deepEqual(fields("time 12:30"), []);
  assert.deepEqual(serialConfig("port = COM5 # board\nbaud=9600\nending = crlf"), { port: "COM5", baud: 9600, ending: "\r\n" });
  assert.equal(serialConfig("").baud, 115200);
  assert.equal(serialConfig("port =\nbaud = 9600").port, "");
  assert.equal(setConfig("port =\nbaud = 9600", "port", "COM7"), "port = COM7\nbaud = 9600");
  assert.equal(setConfig("port = COM5 # board\nbaud = 9600", "port", "COM7"), "port = COM7 # board\nbaud = 9600");
  assert.equal(setConfig("baud = 9600", "port", "COM7"), "baud = 9600\nport = COM7");
  assert.equal(captureCsv([{ t: 0, text: "a=1 b=2" }, { t: 0.5, text: "boot" }, { t: 1, text: "b=3" }]), "time_s,a,b\n0.0000,1,2\n1.0000,,3\n");
  assert.equal(captureCsv([{ t: 0, text: 'say "hi"' }]), 'time_s,text\n0.0000,"say ""hi"""\n');
});

test("size report", () => {
  const pio = "RAM:   [=         ]   5.1% (used 104 bytes from 2048 bytes)\nFlash: [==        ]  18.2% (used 5870 bytes from 32256 bytes)\n";
  assert.deepEqual(sizeReport(pio)[1], { name: "Flash", used: 5870, of: 32256 });
  assert.equal(sizeReport("   text\t   data\t    bss\t    dec\t    hex\tfilename\n    120\t      4\t      8\t    132\t     84\tcell.o\n")[0].used, 124);
  assert.deepEqual(sizeReport("nothing"), []);
});
