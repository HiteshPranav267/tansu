// Synthesis and timing reports (Vivado, Yosys, OpenSTA) → numbers and tables.

export interface TimingPath {
  slack: number;
  violated: boolean;
  from: string;
  to: string;
  group: string;
  /** "max" (setup) or "min" (hold). */
  type: string;
  delay: string;
  levels: string;
}

export interface ToolReport {
  tool: "Vivado" | "Yosys" | "OpenSTA" | null;
  /** Headline numbers; `bad` marks a failed constraint. */
  headline: { name: string; value: string; bad: boolean }[];
  paths: TimingPath[];
  tables: { title: string; header: string[]; rows: string[][] }[];
}

const num = (s: string | undefined) => (s === undefined ? NaN : Number(s.replace(/[^\d.eE+-]/g, "") || NaN));
const ns = (v: number) => `${v.toFixed(3)} ns`;

export function parseReport(text: string): ToolReport {
  const t = text.replace(/\r/g, "");
  const r: ToolReport = { tool: null, headline: [], paths: [], tables: [] };
  if (/Vivado|Slack \((MET|VIOLATED)\)|WNS\(ns\)|Slice LUTs|CLB LUTs/.test(t)) vivado(t, r);
  else if (/Startpoint:|^(wns|tns|worst slack)\b/m.test(t)) sta(t, r);
  else if (/Number of cells:|Printing statistics|^\s+\d+ cells$/m.test(t)) yosys(t, r);
  r.paths.sort((a, b) => a.slack - b.slack);
  return r;
}

function vivado(t: string, r: ToolReport) {
  r.tool = "Vivado";
  const lines = t.split("\n");

  // | WNS(ns)  TNS(ns) … | over a dashed line, values below.
  const at = lines.findIndex((l) => /WNS\(ns\)/.test(l) && /TNS\(ns\)/.test(l));
  if (at >= 0) {
    const names = lines[at].trim().split(/\s{2,}/);
    const values = (lines.slice(at + 1).find((l) => /\d/.test(l)) ?? "").trim().split(/\s+/);
    const label: Record<string, string> = {
      "WNS(ns)": "Worst setup slack", "TNS(ns)": "Total negative slack", "WHS(ns)": "Worst hold slack", "THS(ns)": "Total hold slack",
      "TNS Failing Endpoints": "Failing setup endpoints", "THS Failing Endpoints": "Failing hold endpoints", "WPWS(ns)": "Worst pulse width slack",
    };
    names.forEach((n, i) => {
      const v = num(values[i]);
      if (!label[n] || Number.isNaN(v)) return;
      const count = n.includes("Endpoints");
      r.headline.push({ name: label[n], value: count ? String(v) : ns(v), bad: count ? v > 0 : v < 0 });
    });
  }

  for (const part of t.split(/^Slack(?=\s*(?:\((?:MET|VIOLATED)\))?\s*:)/m).slice(1)) {
    const slack = num(part.match(/:\s*(-?[\d.]+)ns/)?.[1]);
    if (Number.isNaN(slack)) continue;
    const get = (key: string) => part.match(new RegExp(`^\\s*${key}:\\s+(.+)$`, "m"))?.[1].trim() ?? "";
    r.paths.push({
      slack,
      violated: slack < 0,
      from: get("Source"),
      to: get("Destination"),
      group: get("Path Group"),
      type: /min/i.test(get("Path Type")) ? "hold" : "setup",
      // "10.301ns  (logic 4.200ns (40.8%)  route …)" → "10.301 ns, 41 % logic"
      delay: get("Data Path Delay").replace(/^([\d.]+)ns.*?\(logic [^(]*\(([\d.]+)%.*$/, (_, d, p) => `${d} ns, ${Math.round(p)} % logic`),
      levels: get("Logic Levels").split(/\s/)[0],
    });
  }

  // Utilisation: +---+ rulers around | a | b | rows, titled by the line above.
  let title = "";
  for (let i = 0; i < lines.length; i++) {
    const head = lines[i].match(/^\s*(\d+(?:\.\d+)*\.?\s+[A-Z].*)$/);
    if (head) title = head[1].trim();
    if (!/^\+[-+]+\+\s*$/.test(lines[i]) || !/^\|/.test(lines[i + 1] ?? "")) continue;
    const cells = (l: string) => l.split("|").slice(1, -1).map((c) => c.trim());
    const header = cells(lines[i + 1]);
    const rows: string[][] = [];
    let j = i + 3;
    for (; /^\|/.test(lines[j] ?? ""); j++) rows.push(cells(lines[j]));
    if (header.some((h) => /^(Used|Util%|Available)$/.test(h)) && rows.length) r.tables.push({ title: title.replace(/^[\d.]+\s+/, ""), header, rows });
    i = j;
  }
  const used = r.tables.flatMap((x) => x.rows.map((row) => ({ row, h: x.header })));
  for (const want of ["Slice LUTs", "CLB LUTs", "Slice Registers", "CLB Registers", "Block RAM Tile", "DSPs"]) {
    const hit = used.find((u) => u.row[0].replace(/\*$/, "") === want);
    if (!hit) continue;
    const [u, p] = [hit.row[hit.h.indexOf("Used")], hit.row[hit.h.indexOf("Util%")]];
    if (u) r.headline.push({ name: want, value: p ? `${u} (${p} %)` : u, bad: num(p) > 100 });
  }
}

function sta(t: string, r: ToolReport) {
  r.tool = "OpenSTA";
  for (const part of t.split(/^Startpoint:/m).slice(1)) {
    const s = part.match(/^\s*(-?[\d.]+)\s+slack \((MET|VIOLATED)\)/m) ?? part.match(/slack \((?:MET|VIOLATED)\)\s+(-?[\d.]+)/);
    if (!s) continue;
    const slack = num(s[1]);
    r.paths.push({
      slack,
      violated: slack < 0,
      from: part.split("\n")[0].trim().split(/\s/)[0],
      to: part.match(/^Endpoint:\s*(\S+)/m)?.[1] ?? "",
      group: part.match(/^Path Group:\s*(.+)$/m)?.[1].trim() ?? "",
      type: /^Path Type:\s*min/m.test(part) ? "hold" : "setup",
      delay: part.match(/^\s*(-?[\d.]+)\s+data arrival time/m)?.[1] ?? "",
      levels: "",
    });
  }
  for (const [key, name] of [["wns", "Worst negative slack"], ["tns", "Total negative slack"], ["worst slack", "Worst slack"]]) {
    const m = t.match(new RegExp(`^${key}(?:\\s+(?:max|min))?\\s+(-?[\\d.]+)`, "m"));
    if (m) r.headline.push({ name, value: m[1], bad: num(m[1]) < 0 });
  }
  if (!r.headline.length && r.paths.length) {
    const worst = Math.min(...r.paths.map((p) => p.slack));
    r.headline.push({ name: "Worst slack shown", value: String(worst), bad: worst < 0 });
  }
}

function yosys(t: string, r: ToolReport) {
  r.tool = "Yosys";
  // The last `stat` of a run is the final netlist.
  const all = [...t.matchAll(/^=== (.+?) ===$/gm)];
  const pick = all.filter((m) => m[1] === "design hierarchy").at(-1) ?? all.at(-1);
  const body = t.slice(pick?.index ?? 0).split(/\n(?=\d+\. |=== )/)[0];
  const get = (re: RegExp) => body.match(re)?.[1];
  const add = (name: string, v: string | undefined) => v && r.headline.push({ name, value: v, bad: false });
  add("Module", pick?.[1]);
  // Old: "Number of cells:  23". New: "       23 cells".
  add("Cells", get(/Number of cells:\s+(\d+)/) ?? get(/^\s+(\d+)(?:\s+[\d.E+-]+)? cells$/m));
  add("Wires", get(/Number of wires:\s+(\d+)/) ?? get(/^\s+(\d+)(?:\s+-)? wires$/m));
  add("Memories", get(/Number of memories:\s+([1-9]\d*)/) ?? get(/^\s+([1-9]\d*)(?:\s+-)? memories$/m));
  add("Chip area", get(/Chip area for (?:top )?module .*?:\s+([\d.]+)/));
  const rows: string[][] = [];
  const after = body.slice(Math.max(body.search(/Number of cells:|^\s+\d+(?:\s+[\d.E+-]+)? cells$/m), 0));
  for (const line of after.split("\n").slice(1)) {
    const old = line.match(/^\s+([$\\\w]\S*)\s+(\d+)\s*$/);
    const now = line.match(/^\s+(\d+)(?:\s+[\d.E+-]+)?\s+([$\\\w]\S*)\s*$/);
    if (old && !/^\d+$/.test(old[1])) rows.push([old[1], old[2]]);
    else if (now && !/^(wires|bits|public|ports|submodules)$/.test(now[2])) rows.push([now[2], now[1]]);
  }
  rows.sort((a, b) => Number(b[1]) - Number(a[1]));
  if (rows.length) r.tables.push({ title: "Cells by type", header: ["Cell", "Count"], rows });
}
