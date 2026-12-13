// Register maps as indented text:
//
//   name  = UART
//   width = 32
//   base  = 0x40000000
//
//   CTRL    0x00  RW        Control
//     EN      0     RW  0     Enable
//     MODE    2:1   RW  0b01  Mode
//   STATUS  0x04  RO        Status
//
// Register: NAME offset [access] [text]. Field (indented): NAME bits [access] [reset] [text].

import { parseInteger } from "./numfmt";

export interface Field {
  name: string;
  hi: number;
  lo: number;
  access: string;
  reset: bigint;
  text: string;
}
export interface Register {
  name: string;
  offset: number;
  access: string;
  text: string;
  fields: Field[];
}
export interface RegMap {
  name: string;
  width: number;
  base: bigint;
  registers: Register[];
  problems: string[];
}

export const ACCESS: Record<string, string> = {
  RW: "read and write", RO: "read only", WO: "write only", W1C: "write 1 to clear", W1S: "write 1 to set", RC: "cleared by reading",
};
const IDENT = /^[A-Za-z_]\w*$/;

export function parseRegMap(source: string): RegMap {
  const map: RegMap = { name: "REGS", width: 32, base: 0n, registers: [], problems: [] };
  const bad = (line: number, what: string) => map.problems.push(`line ${line + 1}: ${what}`);
  source.split("\n").forEach((raw, n) => {
    const line = raw.replace(/(^|\s)#.*$/, "").trimEnd();
    if (!line.trim()) return;
    const set = line.match(/^\s*(name|width|base)\s*=\s*(\S+)\s*$/i);
    if (set) {
      const key = set[1].toLowerCase();
      if (key === "name") IDENT.test(set[2]) ? (map.name = set[2]) : bad(n, `"${set[2]}" can't be used as a name in code`);
      else {
        const v = parseInteger(set[2]);
        if (!v || v.value < 0n) bad(n, `can't read ${key} "${set[2]}"`);
        else if (key === "base") map.base = v.value;
        else if ([8, 16, 32, 64].includes(Number(v.value))) map.width = Number(v.value);
        else bad(n, "width must be 8, 16, 32 or 64");
      }
      return;
    }
    const words = line.trim().split(/\s+/);
    const name = words.shift()!;
    if (!IDENT.test(name)) return bad(n, `"${name}" can't be used as a name in code`);
    const isAccess = (w?: string) => !!w && w.toUpperCase() in ACCESS;
    if (!/^\s/.test(line)) {
      const off = parseInteger(words.shift() ?? "");
      if (!off || off.value < 0n) return bad(n, `${name} needs an offset, such as 0x04`);
      const access = isAccess(words[0]) ? words.shift()!.toUpperCase() : "RW";
      map.registers.push({ name, offset: Number(off.value), access, text: words.join(" "), fields: [] });
      return;
    }
    const reg = map.registers.at(-1);
    if (!reg) return bad(n, `field ${name} has no register above it`);
    const bits = (words.shift() ?? "").replace(/[[\]]/g, "").match(/^(\d+)(?::(\d+))?$/);
    if (!bits) return bad(n, `${name} needs its bits, such as 3 or 7:4`);
    const [a, b] = [Number(bits[1]), Number(bits[2] ?? bits[1])];
    const access = isAccess(words[0]) ? words.shift()!.toUpperCase() : reg.access;
    const given = words.length ? parseInteger(words[0]) : null;
    if (given) words.shift();
    const f: Field = { name, hi: Math.max(a, b), lo: Math.min(a, b), access, reset: given?.value ?? 0n, text: words.join(" ") };
    if (f.hi >= map.width) return bad(n, `${name} reaches bit ${f.hi}, but registers are ${map.width} bits wide`);
    const clash = reg.fields.find((g) => g.lo <= f.hi && f.lo <= g.hi);
    if (clash) return bad(n, `${name} overlaps ${clash.name}`);
    if (reg.fields.some((g) => g.name === name)) return bad(n, `${reg.name} already has a field ${name}`);
    if (f.reset < 0n || f.reset >> BigInt(f.hi - f.lo + 1)) return bad(n, `the reset value of ${name} doesn't fit in ${f.hi - f.lo + 1} bits`);
    reg.fields.push(f);
  });
  for (const [i, r] of map.registers.entries()) {
    r.fields.sort((a, b) => b.hi - a.hi);
    if (r.offset % (map.width / 8)) map.problems.push(`${r.name}: offset ${hex(r.offset)} isn't aligned to ${map.width / 8} bytes`);
    const twin = map.registers.slice(0, i).find((q) => q.offset === r.offset || q.name === r.name);
    if (twin) map.problems.push(`${r.name} and ${twin.name} share ${twin.name === r.name ? "a name" : `offset ${hex(r.offset)}`}`);
  }
  return map;
}

export const hex = (v: number | bigint, digits = 2) => `0x${v.toString(16).toUpperCase().padStart(digits, "0")}`;
export const resetOf = (r: Register): bigint => r.fields.reduce((s, f) => s | (f.reset << BigInt(f.lo)), 0n);
const maskOf = (f: Field): bigint => ((1n << BigInt(f.hi - f.lo + 1)) - 1n) << BigInt(f.lo);

/** Fields and the gaps between them, from the top bit down. */
export function layout(r: Register, width: number): { field: Field | null; hi: number; lo: number }[] {
  const out: { field: Field | null; hi: number; lo: number }[] = [];
  let at = width - 1;
  for (const f of r.fields) {
    if (f.hi < at) out.push({ field: null, hi: at, lo: f.hi + 1 });
    out.push({ field: f, hi: f.hi, lo: f.lo });
    at = f.lo - 1;
  }
  if (at >= 0) out.push({ field: null, hi: at, lo: 0 });
  return out;
}

export function cHeader(m: RegMap): string {
  const N = m.name.toUpperCase();
  const digits = m.width / 4;
  const suffix = m.width === 64 ? "ULL" : "UL";
  const type = `uint${m.width}_t`;
  const out = [`/* ${m.name} register map */`, `#ifndef ${N}_REGS_H`, `#define ${N}_REGS_H`, "", "#include <stdint.h>", "", `#define ${N}_BASE ${hex(m.base, 8)}${m.base >> 32n ? "ULL" : "UL"}`, ""];
  for (const r of m.registers) {
    const R = `${N}_${r.name.toUpperCase()}`;
    out.push(`/* ${r.name}: ${r.text || ACCESS[r.access]} */`);
    out.push(`#define ${R}_OFFSET ${hex(r.offset)}u`);
    out.push(`#define ${R} (*(volatile ${type} *)(uintptr_t)(${N}_BASE + ${R}_OFFSET))`);
    out.push(`#define ${R}_RESET ${hex(resetOf(r), digits)}${suffix}`);
    for (const f of [...r.fields].reverse()) {
      const F = `${R}_${f.name.toUpperCase()}`;
      out.push(`#define ${F}_Pos ${f.lo}u`);
      out.push(`#define ${F}_Msk ${hex(maskOf(f), digits)}${suffix}${f.text ? ` /* ${f.text.replace(/\*\//g, "")} (${f.access}) */` : ""}`);
    }
    out.push("");
  }
  out.push(`#endif /* ${N}_REGS_H */`, "");
  return out.join("\n");
}

export function svPackage(m: RegMap): string {
  const n = m.name.toLowerCase();
  const digits = m.width / 4;
  const top = Math.max(...m.registers.map((r) => r.offset), 1);
  const aw = Math.max(Math.ceil(Math.log2(top + 1)), 1);
  const out = [`// ${m.name} register map`, `package ${n}_regs_pkg;`, "", `  localparam int DATA_W = ${m.width};`, `  localparam int ADDR_W = ${aw};`, ""];
  for (const r of m.registers) {
    const R = r.name.toUpperCase();
    out.push(`  // ${r.name}: ${r.text || ACCESS[r.access]}`);
    out.push(`  localparam logic [ADDR_W-1:0] ${R}_OFFSET = ${aw}'h${r.offset.toString(16).toUpperCase()};`);
    out.push(`  localparam logic [DATA_W-1:0] ${R}_RESET = ${m.width}'h${resetOf(r).toString(16).toUpperCase().padStart(digits, "0")};`);
    out.push("  typedef struct packed {");
    for (const s of layout(r, m.width)) {
      const w = s.hi - s.lo + 1;
      const dim = w > 1 ? `[${w - 1}:0] ` : "";
      out.push(`    logic ${dim}${s.field ? s.field.name.toLowerCase() : `rsvd_${s.lo}`}; // ${s.hi === s.lo ? s.hi : `${s.hi}:${s.lo}`}${s.field ? ` ${s.field.access}${s.field.text ? ` ${s.field.text}` : ""}` : ""}`);
    }
    out.push(`  } ${r.name.toLowerCase()}_t;`, "");
  }
  out.push("endpackage", "");
  return out.join("\n");
}

export function markdown(m: RegMap): string {
  const cell = (t: string) => t.replace(/\|/g, "\\|");
  const out = [`# ${m.name} registers`, "", `Base address \`${hex(m.base, 8)}\`, ${m.width}-bit registers.`, "", "| Offset | Register | Access | Reset | Description |", "|---|---|---|---|---|"];
  for (const r of m.registers) out.push(`| \`${hex(r.offset)}\` | ${r.name} | ${r.access} | \`${hex(resetOf(r), m.width / 4)}\` | ${cell(r.text)} |`);
  for (const r of m.registers) {
    out.push("", `## ${r.name} (\`${hex(r.offset)}\`)`, "");
    if (r.text) out.push(r.text, "");
    if (!r.fields.length) continue;
    out.push("| Bits | Field | Access | Reset | Description |", "|---|---|---|---|---|");
    for (const f of r.fields) out.push(`| ${f.hi === f.lo ? f.hi : `${f.hi}:${f.lo}`} | ${f.name} | ${f.access} | \`${hex(f.reset, 1)}\` | ${cell(f.text)} |`);
  }
  return out.join("\n") + "\n";
}
