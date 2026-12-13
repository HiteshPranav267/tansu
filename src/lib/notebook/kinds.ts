// Cell types the "+" picker offers, and the short tags shown in the gutter.

export interface CellKind {
  lang: string; // "" = text cell
  label: string;
  tag: string;
}

export const CELL_KINDS: CellKind[] = [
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
  pcap: "pcap", pcapng: "pcap", raw: "spice",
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
