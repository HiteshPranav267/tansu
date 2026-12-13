// State machines as text → a diagram and Verilog.
//
//   name     = arbiter
//   encoding = onehot            (or binary)
//   inputs   = req, done, mode[1:0]
//   outputs  = busy, grant[1:0]
//   reset    = IDLE
//
//   IDLE : busy = 0              outputs of a state (Moore)
//   RUN  : busy = 1, grant = 2
//   IDLE -> RUN  : req           condition in Verilog; none = always
//   RUN  -> IDLE : done / grant = 0   outputs while leaving (Mealy)
//
// Transitions from one state are tried from top to bottom.

export interface Signal {
  name: string;
  width: number;
}
export interface Transition {
  from: string;
  to: string;
  when: string;
  out: [string, string][];
}
export interface Fsm {
  name: string;
  encoding: "onehot" | "binary";
  inputs: Signal[];
  outputs: Signal[];
  reset: string;
  states: { name: string; out: [string, string][] }[];
  transitions: Transition[];
  problems: string[];
  warnings: string[];
}

const IDENT = /^[A-Za-z_]\w*$/;

function signals(text: string, bad: (w: string) => void): Signal[] {
  const out: Signal[] = [];
  for (const t of text.split(",").map((s) => s.trim()).filter(Boolean)) {
    const m = t.match(/^([A-Za-z_]\w*)(?:\s*\[(\d+):0\])?$/);
    if (!m) bad(`can't read the signal "${t}": write name or name[3:0]`);
    else out.push({ name: m[1], width: m[2] ? Number(m[2]) + 1 : 1 });
  }
  return out;
}

export function parseFsm(source: string): Fsm {
  const f: Fsm = { name: "fsm", encoding: "binary", inputs: [], outputs: [], reset: "", states: [], transitions: [], problems: [], warnings: [] };
  const state = (name: string) => {
    let s = f.states.find((s) => s.name === name);
    if (!s) f.states.push((s = { name, out: [] }));
    return s;
  };
  source.split("\n").forEach((raw, n) => {
    const line = raw.replace(/(^|\s)(#|\/\/).*$/, "").trim();
    if (!line) return;
    const bad = (what: string) => f.problems.push(`line ${n + 1}: ${what}`);
    const assigns = (text: string): [string, string][] =>
      text.split(",").map((s) => s.trim()).filter(Boolean).flatMap((a): [string, string][] => {
        const m = a.match(/^([A-Za-z_]\w*)(?:\s*=\s*([\w']+))?$/);
        if (!m) return bad(`can't read the output "${a}"`), [];
        return [[m[1], m[2] ?? "1"]];
      });
    const set = line.match(/^(name|encoding|inputs|outputs|reset|type)\s*=\s*(.*)$/i);
    if (set) {
      const [key, v] = [set[1].toLowerCase(), set[2].trim()];
      if (key === "inputs") f.inputs = signals(v, bad);
      else if (key === "outputs") f.outputs = signals(v, bad);
      else if (key === "encoding") {
        const e = v.toLowerCase().replace("-", "");
        if (e === "onehot" || e === "binary") f.encoding = e;
        else bad("encoding is onehot or binary");
      } else if (key !== "type") {
        if (!IDENT.test(v)) bad(`"${v}" can't be used as a name in Verilog`);
        else if (key === "name") f.name = v;
        else f.reset = v;
      }
      return;
    }
    const t = line.match(/^(\w+)\s*-+>\s*(\w+)\s*(?::\s*(.*))?$/);
    if (t) {
      if (!IDENT.test(t[1]) || !IDENT.test(t[2])) return bad("state names need to start with a letter");
      state(t[1]);
      state(t[2]);
      // The Mealy part follows a single "/" that has spaces around it.
      const [when, ...out] = (t[3] ?? "").split(/\s\/\s|^\/\s/);
      f.transitions.push({ from: t[1], to: t[2], when: when.trim(), out: assigns(out.join(" ")) });
      return;
    }
    const s = line.match(/^([A-Za-z_]\w*)\s*(?::\s*(.*))?$/);
    if (!s) return bad(`can't read "${line}"`);
    state(s[1]).out.push(...assigns(s[2] ?? ""));
  });

  if (!f.states.length) {
    f.problems.push("no states yet: write A -> B : condition");
    return f;
  }
  if (!f.reset) f.reset = f.states[0].name;
  if (!f.states.some((s) => s.name === f.reset)) f.problems.push(`the reset state ${f.reset} isn't defined`);
  const known = new Set(f.inputs.map((s) => s.name));
  const driven = new Map(f.outputs.map((s) => [s.name, s]));
  for (const s of f.states) if (known.has(s.name) || driven.has(s.name)) f.problems.push(`${s.name} is both a state and a signal`);
  for (const o of [...f.states.flatMap((s) => s.out), ...f.transitions.flatMap((t) => t.out)])
    if (!driven.has(o[0])) f.problems.push(`${o[0]} is set but isn't in outputs`);
  for (const t of f.transitions) {
    const names = t.when.replace(/\d*'s?[bhdo][0-9a-f_xz]+/gi, " ").match(/[A-Za-z_]\w*/g) ?? [];
    for (const id of names) if (!known.has(id)) f.problems.push(`${t.from} -> ${t.to} uses ${id}, which isn't in inputs`);
    if (/[;`]/.test(t.when)) f.problems.push(`${t.from} -> ${t.to}: a condition is one Verilog expression`);
  }
  f.problems = [...new Set(f.problems)];

  const seen = new Set([f.reset]);
  for (const s of seen) for (const t of f.transitions) if (t.from === s) seen.add(t.to);
  for (const s of f.states) {
    if (!seen.has(s.name)) f.warnings.push(`${s.name} can't be reached from ${f.reset}`);
    const out = f.transitions.filter((t) => t.from === s.name);
    if (!out.length) f.warnings.push(`nothing leaves ${s.name}`);
    const always = out.findIndex((t) => !t.when);
    if (always >= 0 && always < out.length - 1) f.warnings.push(`${s.name}: transitions after the unconditional one never happen`);
  }
  return f;
}

export const isMealy = (f: Fsm) => f.transitions.some((t) => t.out.length > 0);

export function mermaid(f: Fsm): string {
  // Mermaid reads ; and # specially, and : ends a name.
  const safe = (t: string) => t.replace(/#/g, "♯").replace(/;/g, ",").replace(/:/g, "∶");
  const outs = (o: [string, string][]) => o.map(([k, v]) => `${k}=${v}`).join(", ");
  const lines = ["stateDiagram-v2", "  direction LR", `  [*] --> ${f.reset}`];
  for (const s of f.states) lines.push(s.out.length ? `  ${s.name} : ${s.name}\n  ${s.name} : ${safe(outs(s.out))}` : `  ${s.name}`);
  for (const t of f.transitions) {
    const label = [t.when || (t.out.length ? "1" : ""), outs(t.out)].filter(Boolean).join(" / ");
    lines.push(`  ${t.from} --> ${t.to}${label ? ` : ${safe(label)}` : ""}`);
  }
  return lines.join("\n");
}

export function verilog(f: Fsm): string {
  const n = f.states.length;
  const w = f.encoding === "onehot" ? n : Math.max(Math.ceil(Math.log2(n)), 1);
  const dim = (k: number) => (k > 1 ? `[${k - 1}:0] ` : "");
  const code = (i: number) => (f.encoding === "onehot" ? `${w}'b${"1".padEnd(i + 1, "0").padStart(w, "0")}` : `${w}'d${i}`);
  const pad = Math.max(...f.states.map((s) => s.name.length));
  const sized = ([k, v]: [string, string]) => {
    const width = f.outputs.find((o) => o.name === k)?.width ?? 1;
    return /^\d+$/.test(v) ? `${k} = ${width}'d${v};` : `${k} = ${v};`;
  };
  const ports = [
    "input  wire clk",
    "input  wire rst_n",
    ...f.inputs.map((s) => `input  wire ${dim(s.width)}${s.name}`),
    ...f.outputs.map((s) => `output reg  ${dim(s.width)}${s.name}`),
  ];
  const next = (s: string): string[] => {
    const out = f.transitions.filter((t) => t.from === s);
    const lines: string[] = [];
    let open = false;
    for (const t of out) {
      const body = [`next = ${t.to};`, ...t.out.map(sized)];
      const block = (indent: string) => (body.length > 1 ? ["begin", ...body.map((b) => `${indent}  ${b}`), `${indent}end`] : [body[0]]).join("\n");
      if (!t.when) {
        if (open) lines.push(`        else ${block("        ")}`);
        else lines.push(...body.map((b) => `        ${b}`));
        break;
      }
      lines.push(`        ${open ? "else " : ""}if (${t.when}) ${block("        ")}`);
      open = true;
    }
    return lines;
  };
  return [
    `// ${f.name}: ${isMealy(f) ? "Mealy" : "Moore"} machine, ${f.encoding === "onehot" ? "one-hot" : "binary"} encoding`,
    `module ${f.name} (`,
    ports.map((p) => `  ${p}`).join(",\n"),
    ");",
    "",
    ...f.states.map((s, i) => `  localparam [${w - 1}:0] ${s.name.padEnd(pad)} = ${code(i)};`),
    "",
    `  reg [${w - 1}:0] state, next;`,
    "",
    "  always @(posedge clk or negedge rst_n)",
    `    if (!rst_n) state <= ${f.reset};`,
    "    else        state <= next;",
    "",
    "  always @* begin",
    "    next = state;",
    ...f.outputs.map((o) => `    ${o.name} = ${o.width}'d0;`),
    "    case (state)",
    ...f.states.flatMap((s) => [`      ${s.name}: begin`, ...s.out.map((o) => `        ${sized(o)}`), ...next(s.name), "      end"]),
    `      default: next = ${f.reset};`,
    "    endcase",
    "  end",
    "",
    "endmodule",
    "",
  ].join("\n");
}
