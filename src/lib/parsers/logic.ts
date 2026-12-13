// Logic analyser captures → the same shape as a VCD dump, so they use the
// waveform viewer. Reads sigrok / PulseView sessions (`.sr`, a zip file) and
// CSV exports (Saleae "Time [s],Channel 0,…" or any time + 0/1 columns).

import type { Vcd, VcdSignal } from "../api";
import { parseCsv } from "./csv";

/** List and unpack the files of a zip. Enough for `.sr`: no encryption, no zip64. */
export async function unzip(bytes: Uint8Array): Promise<Map<string, Uint8Array>> {
  const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let end = bytes.length - 22;
  while (end >= 0 && v.getUint32(end, true) !== 0x06054b50) end--;
  if (end < 0) throw new Error("not a zip file");
  const out = new Map<string, Uint8Array>();
  let o = v.getUint32(end + 16, true);
  for (let k = v.getUint16(end + 10, true); k > 0; k--) {
    if (v.getUint32(o, true) !== 0x02014b50) throw new Error("the zip directory is damaged");
    const method = v.getUint16(o + 10, true);
    const size = v.getUint32(o + 20, true);
    const [nameLen, extra, comment] = [28, 30, 32].map((d) => v.getUint16(o + d, true));
    const local = v.getUint32(o + 42, true);
    const name = new TextDecoder().decode(bytes.subarray(o + 46, o + 46 + nameLen));
    const start = local + 30 + v.getUint16(local + 26, true) + v.getUint16(local + 28, true);
    const raw = bytes.slice(start, start + size);
    if (method === 0) out.set(name, raw);
    else if (method === 8) {
      const stream = new Blob([raw]).stream().pipeThrough(new DecompressionStream("deflate-raw"));
      out.set(name, new Uint8Array(await new Response(stream).arrayBuffer()));
    } else throw new Error(`${name} uses an unsupported zip method`);
    o += 46 + nameLen + extra + comment;
  }
  return out;
}

/** "24 MHz" → 24e6 */
function hertz(s: string): number {
  const m = s.trim().match(/^([\d.]+)\s*([kMG]?)(?:Hz)?$/i);
  if (!m) return NaN;
  return Number(m[1]) * ({ k: 1e3, m: 1e6, g: 1e9 }[m[2].toLowerCase()] ?? 1);
}

const MAX_CHANGES = 2_000_000;

export async function parseSigrok(bytes: Uint8Array): Promise<Vcd> {
  const files = await unzip(bytes);
  const meta = files.get("metadata");
  if (!meta) throw new Error("not a sigrok session: no metadata file");
  const info = new Map<string, string>();
  for (const line of new TextDecoder().decode(meta).split(/\r?\n/)) {
    const eq = line.indexOf("=");
    if (eq > 0 && !info.has(line.slice(0, eq).trim())) info.set(line.slice(0, eq).trim(), line.slice(eq + 1).trim());
  }
  const rate = hertz(info.get("samplerate") ?? "");
  if (!(rate > 0)) throw new Error("the session has no sample rate");
  const base = info.get("capturefile") ?? "logic-1";
  const unit = Number(info.get("unitsize") ?? 1);
  // Long captures are cut into logic-1-1, logic-1-2, …
  const chunks = [...files.keys()]
    .filter((n) => n === base || n.startsWith(`${base}-`))
    .sort((a, b) => a.localeCompare(b, undefined, { numeric: true }))
    .map((n) => files.get(n)!);
  if (!chunks.length) throw new Error("the session has no logic data");

  const probes: { bit: number; signal: VcdSignal; last: number }[] = [];
  for (const [key, name] of info) {
    const m = key.match(/^probe(\d+)$/);
    if (m) probes.push({ bit: Number(m[1]) - 1, last: -1, signal: { name, width: 1, kind: "wire", changes: [] } });
  }
  probes.sort((a, b) => a.bit - b.bit);

  // Whole picoseconds keep every usual sample rate exact enough.
  const ps = 1e12 / rate;
  let index = 0;
  let total = 0;
  let truncated = false;
  outer: for (const c of chunks) {
    for (let o = 0; o + unit <= c.length; o += unit, index++) {
      for (const p of probes) {
        const b = (c[o + (p.bit >> 3)] >> (p.bit & 7)) & 1;
        if (b === p.last) continue;
        p.last = b;
        p.signal.changes.push([Math.round(index * ps), b ? "1" : "0"]);
        if (++total >= MAX_CHANGES) {
          truncated = true;
          break outer;
        }
      }
    }
  }
  return { timescale: "1ps", end: Math.round(index * ps), signals: probes.map((p) => p.signal), truncated };
}

export function parseLogicCsv(text: string): Vcd {
  const t = parseCsv(text.replace(/^﻿/, "").replace(/^;.*\r?\n/gm, ""), 500_000);
  if (t.header.length < 2 || !t.rows.length) throw new Error("expected a time column and one column per channel");
  const time = t.rows.map((r) => Number(r[0]));
  if (time.some((v) => !Number.isFinite(v))) throw new Error("the first column must be the time in seconds");
  const t0 = time[0];
  const signals: VcdSignal[] = t.header.slice(1).map((h, c) => {
    const changes: [number, string][] = [];
    t.rows.forEach((r, i) => {
      const raw = (r[c + 1] ?? "").trim();
      const v = raw === "1" || /^(high|true)$/i.test(raw) ? "1" : raw === "0" || /^(low|false)$/i.test(raw) ? "0" : "x";
      if (changes[changes.length - 1]?.[1] !== v) changes.push([Math.round((time[i] - t0) * 1e12), v]);
    });
    return { name: h || `D${c}`, width: 1, kind: "wire", changes };
  });
  return { timescale: "1ps", end: Math.round((time[time.length - 1] - t0) * 1e12), signals, truncated: false };
}
