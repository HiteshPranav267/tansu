// Cell types the "+" picker offers, and the short tags shown in the gutter.

import { starter } from "../tools/core";
import { TOOLS, toolFor } from "../tools/index";

export interface CellKind {
  lang: string; // "" = text cell
  label: string;
  tag: string;
  /** Heading in the picker. */
  group: string;
}

const BASIC: Omit<CellKind, "group">[] = [
  { lang: "", label: "Text", tag: "TXT" },
  { lang: "python", label: "Python", tag: "PY" },
  { lang: "systemverilog", label: "SystemVerilog", tag: "SV" },
  { lang: "verilog", label: "Verilog", tag: "V" },
  { lang: "cpp", label: "C++", tag: "C++" },
  { lang: "rust", label: "Rust", tag: "RS" },
  { lang: "octave", label: "Octave", tag: "OCT" },
  { lang: "shell", label: "Shell", tag: "SH" },
  { lang: "powershell", label: "PowerShell", tag: "PS" },
  { lang: "tcl", label: "TCL", tag: "TCL" },
  { lang: "mermaid", label: "Mermaid", tag: "MMD" },
  { lang: "wavedrom", label: "WaveDrom", tag: "WAVE" },
  { lang: "table", label: "Table (CSV)", tag: "TBL" },
  { lang: "calc", label: "Calculator", tag: "CALC" },
  { lang: "param", label: "Parameters", tag: "PAR" },
  { lang: "plot", label: "Plot preset", tag: "PLOT" },
  { lang: "sympy", label: "SymPy", tag: "SYM" },
  { lang: "spice", label: "SPICE", tag: "SPC" },
  { lang: "serial", label: "Serial monitor", tag: "SER" },
  { lang: "firmware", label: "Build & flash", tag: "FW" },
];

const MORE: CellKind[] = [
  { lang: "regmap", label: "Register map", tag: "REG", group: "Digital" },
  { lang: "fsm", label: "State machine", tag: "FSM", group: "Digital" },
  { lang: "numfmt", label: "Number formats", tag: "NUM", group: "Digital" },
  { lang: "netlist", label: "Netlist schematic", tag: "NET", group: "Digital" },
  { lang: "phasor", label: "Phasors", tag: "PHA", group: "Power" },
  { lang: "loadflow", label: "Load flow", tag: "FLOW", group: "Power" },
  { lang: "scpi", label: "Instrument (SCPI)", tag: "SCPI", group: "Lab" },
  ...TOOLS.map((t) => ({ lang: t.id, label: t.name, tag: t.id.slice(0, 4).toUpperCase(), group: t.group })),
];

export const CELL_KINDS: CellKind[] = [...BASIC.map((k) => ({ ...k, group: "" })), ...MORE];

const STARTERS: Record<string, string> = {
  regmap: "name  = UART\nwidth = 32\nbase  = 0x40000000\n\nCTRL    0x00  RW        Control\n  EN      0     RW  0     Enable\n  MODE    2:1   RW  0b01  Mode\nSTATUS  0x04  RO        Status\n  DONE    0     W1C       Done flag",
  fsm: "name    = arbiter\ninputs  = req, done\noutputs = busy\nreset   = IDLE\n\nIDLE : busy = 0\nRUN  : busy = 1\nIDLE -> RUN  : req\nRUN  -> IDLE : done",
  numfmt: "value = 0x3F80\nwidth = 16\nfrac  = 8",
  phasor: "V = 230 V ∠ 0\nZ = 3 + j4 Ω\nI = V / Z\nS = V * conj(I)",
  netlist: "module top (input clk, input [3:0] d, output reg [3:0] q);\n  always @(posedge clk) q <= q + d;\nendmodule",
  loadflow: 'grid = pp.create_bus(net, vn_kv=110, name="Grid")\nload = pp.create_bus(net, vn_kv=20, name="Load")\npp.create_ext_grid(net, grid, vm_pu=1.02)\npp.create_transformer(net, grid, load, std_type="25 MVA 110/20 kV")\npp.create_load(net, load, p_mw=10, q_mvar=3)',
  scpi: "# Run this once to list what is connected, then add: resource = USB0::…\n*IDN?",
};

/** The text a new cell of this kind starts with. */
export function starterFor(lang: string): string {
  const tool = toolFor(lang);
  return tool ? starter(tool) : (STARTERS[lang] ?? "");
}

export function tagFor(lang: string): string {
  const k = CELL_KINDS.find((k) => k.lang === lang.toLowerCase());
  return k ? k.tag : lang.slice(0, 5).toUpperCase();
}

/** A fresh cell id like `c-7f3a`, unique among `taken`. */
export function newCellId(taken: Set<string>): string {
  for (;;) {
    const n = crypto.getRandomValues(new Uint16Array(1))[0];
    const id = `c-${n.toString(16).padStart(4, "0")}`;
    if (!taken.has(id)) return id;
  }
}

const EMBED_BY_EXT: Record<string, string> = {
  sr: "logic", kicad_sch: "kicad", kicad_pcb: "kicad", stl: "3d", step: "3d", stp: "3d",
  pcap: "pcap", pcapng: "pcap", raw: "spice", asc: "ltspice", rpt: "report",
};

/** Markdown to insert for an asset, by file type. */
export function assetMarkdown(rel: string): string {
  const name = rel.split("/").pop() ?? rel;
  const ext = name.split(".").pop()?.toLowerCase() ?? "";
  if (["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp"].includes(ext)) {
    const alt = name.replace(/\.[^.]+$/, "").replace(/[-_]+/g, " ");
    return `![${alt}](${encodeURI(rel)})`;
  }
  if (["pdf", "csv", "vcd", "log"].includes(ext)) return `[[${ext}:${rel}]]`;
  const kind = EMBED_BY_EXT[ext] ?? (/^s\d+p$/.test(ext) ? "sparam" : null);
  if (kind) return `[[${kind}:${rel}]]`;
  return `[${name}](${encodeURI(rel)})`;
}
