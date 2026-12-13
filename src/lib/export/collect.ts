// Gather notebooks for export into a small format-neutral document: text
// cells stay Markdown, code cells carry their saved outputs, and builtin
// cells (diagrams, tables, calc, params) are turned into SVG / tables here.
// typst.ts and html.ts then write that document out.

import { api, type CellResult, type Output, type ParamValue } from "../api";
import type { Cell } from "../notebook/types";
import { collectDecls } from "../params";
import { formatSI } from "../si";
import { engineFor } from "../stores/runs.svelte";
import { parseCsv } from "../parsers/csv";
import { stripAnsi, applyCarriageReturns } from "../render/sanitize";
import { mermaidSvg, PRINT_LINES, wavedromSvg, type DiagramColors } from "../render/diagrams";
import { phasorSvg, plotSvg, registerSvg, type PlotColors } from "../render/plots";
import { mermaid as fsmDiagram, parseFsm } from "../digital/fsm";
import { parseNumCell, readings } from "../digital/numfmt";
import { hex, parseRegMap } from "../digital/regmap";
import { runTool, toolContext } from "../tools/context";
import { toolFor } from "../tools/index";
import { arrows, phasorRows } from "../tools/phasor-view";
import { evaluate } from "../tools/phasors";

export type Out =
  | { t: "text"; text: string; error?: boolean }
  | { t: "image"; rel: string } // a file of the notebook, `outputs/c-1-1.png`
  | { t: "svg"; svg: string } // drawn here (Mermaid, WaveDrom)
  | { t: "table"; header: string[]; rows: string[][] }
  | { t: "latex"; tex: string }
  | { t: "html"; html: string }
  | { t: "note"; text: string };

export type Block =
  | { t: "md"; src: string }
  | { t: "code"; lang: string; source: string; out: Out[]; builtin: boolean };

export interface ExportNote {
  path: string;
  title: string;
  workspace: string;
  date: string | null;
  revision: number;
  kind: string;
  /** Folder prefix of this notebook's files in the export (`n0`). */
  base: string;
  blocks: Block[];
  /** Parameter values as shown: name → "10 kΩ". */
  params: Map<string, string>;
}

export interface CollectOptions {
  /** Include the source of code cells (outputs are always included). */
  code: boolean;
  colors: DiagramColors;
}

const MAX_TEXT_LINES = 60;
const MAX_TABLE_ROWS = 40;
const IMAGE_EXT = /\.(png|jpe?g|gif|svg|webp)$/i;

function clip(text: string, max = MAX_TEXT_LINES): string {
  const lines = applyCarriageReturns(stripAnsi(text)).replace(/\n+$/, "").split("\n");
  if (lines.length <= max) return lines.join("\n");
  return [...lines.slice(0, max), `… ${lines.length - max} more lines`].join("\n");
}

function table(text: string): Out {
  const t = parseCsv(text, MAX_TABLE_ROWS + 1);
  const rows = t.rows.slice(0, MAX_TABLE_ROWS);
  if (t.rows.length > MAX_TABLE_ROWS) rows.push([`… more rows`]);
  return { t: "table", header: t.header, rows };
}

async function outputsOf(path: string, r: CellResult | undefined): Promise<Out[]> {
  if (!r) return [];
  const out: Out[] = [];
  for (const o of r.outputs as Output[]) {
    switch (o.type) {
      case "stream":
        if (o.text.trim()) out.push({ t: "text", text: clip(o.text), error: o.name === "stderr" });
        break;
      case "text":
        if (o.text.trim()) out.push({ t: "text", text: clip(o.text) });
        break;
      case "image":
        out.push({ t: "image", rel: o.path });
        break;
      case "latex":
        out.push({ t: "latex", tex: o.latex.replace(/^\$\$?|\$\$?$/g, "").trim() });
        break;
      case "html":
        out.push({ t: "html", html: o.html });
        break;
      case "error":
        out.push({ t: "text", text: clip(`${o.ename}: ${o.evalue}`), error: true });
        break;
      case "file":
        if (IMAGE_EXT.test(o.path)) out.push({ t: "image", rel: o.path });
        else if (o.kind === "csv" || o.kind === "table") {
          const text = await api.readAssetText(path, o.path, 256 * 1024).catch(() => "");
          if (text) out.push(table(text));
        } else out.push({ t: "note", text: `${o.kind.toUpperCase()} · ${o.path.split("/").pop()}` });
        break;
    }
  }
  return out;
}

/** Saved parameter values, falling back to the declared defaults. */
function paramList(cells: Cell[], saved: Record<string, number | string | boolean>): ParamValue[] {
  return collectDecls(cells as { kind: string; lang?: string; source: string }[]).map((d) => {
    const v = saved[d.name];
    return { name: d.name, value: v !== undefined && typeof v === typeof d.default ? v : d.default, unit: d.unit };
  });
}

function showParam(p: ParamValue): string {
  return typeof p.value === "number" ? formatSI(p.value, p.unit ?? null) : String(p.value);
}

/** A calculator's results: values, tables, plots. Generated code stays in the notebook. */
async function toolOut(lang: string, source: string, path: string, params: ParamValue[], c: PlotColors): Promise<Out[]> {
  const tool = toolFor(lang);
  if (!tool) return [];
  const r = await runTool(tool, source, toolContext(path, params));
  const out: Out[] = [];
  if (r.rows?.length) out.push({ t: "table", header: [tool.name, "", ""], rows: r.rows.map((x) => [x.name, x.value, x.note ?? ""]) });
  for (const t of r.tables ?? []) out.push({ t: "table", header: t.header, rows: t.rows });
  for (const p of r.plots ?? []) out.push({ t: "note", text: p.title }, { t: "svg", svg: plotSvg(p, c) });
  for (const n of r.notes ?? []) out.push({ t: "note", text: n });
  return out;
}

async function builtinOut(id: string, lang: string, source: string, path: string, params: ParamValue[], colors: DiagramColors): Promise<Out[]> {
  const c: PlotColors = { ...colors, ...PRINT_LINES };
  try {
    switch (id) {
      case "mermaid":
        return [{ t: "svg", svg: await mermaidSvg(source, colors, false) }];
      case "wavedrom":
        return [{ t: "svg", svg: wavedromSvg(source, colors) }];
      case "table":
        return [table(source)];
      case "calc": {
        const lines = await api.calcEval(source, params);
        const src = source.split("\n");
        const rows = lines
          .filter((l) => l.value !== null || l.error)
          .map((l) => [src[l.line]?.trim() ?? "", l.error ? `error: ${l.error}` : (l.value ?? "")]);
        return rows.length ? [{ t: "table", header: ["Expression", "Value"], rows }] : [];
      }
      case "param": {
        const names = new Set(collectDecls([{ kind: "code", lang: "param", source }]).map((d) => d.name));
        const rows = params.filter((p) => names.has(p.name)).map((p) => [p.name, showParam(p)]);
        return [{ t: "table", header: ["Parameter", "Value"], rows }];
      }
      case "tools":
        return await toolOut(lang, source, path, params, c);
      case "phasor": {
        const lines = evaluate(source, toolContext(null, params).param);
        const a = arrows(lines);
        const rows = phasorRows(source, lines).map((r) => (r.error ? [r.name, `error: ${r.error}`, ""] : [r.name, r.polar, r.rect]));
        return [{ t: "table", header: ["Phasor", "Polar", "Rectangular"], rows }, ...(a.length ? [{ t: "svg" as const, svg: phasorSvg(a, c) }] : [])];
      }
      case "numfmt":
        return [{ t: "table", header: ["Reading", "Value"], rows: readings(parseNumCell(source)).map((r) => [r.name, r.value]) }];
      case "regmap": {
        const map = parseRegMap(source);
        return map.registers.flatMap((r): Out[] => [
          { t: "note", text: `${hex(r.offset)} ${r.name} (${r.access}) ${r.text}`.trim() },
          { t: "svg", svg: registerSvg(r, map.width, c) },
          ...(r.fields.length
            ? [{ t: "table" as const, header: ["Bits", "Field", "Access", "Reset", "Description"], rows: r.fields.map((f) => [f.hi === f.lo ? `${f.hi}` : `${f.hi}:${f.lo}`, f.name, f.access, hex(f.reset, 1), f.text]) }]
            : []),
        ]);
      }
      case "fsm": {
        const f = parseFsm(source);
        return [...f.problems.map((p): Out => ({ t: "text", text: p, error: true })), { t: "svg", svg: await mermaidSvg(fsmDiagram(f), colors, false) }];
      }
      case "log":
        return [{ t: "text", text: clip(source) }];
    }
  } catch (e) {
    return [{ t: "text", text: String((e as Error)?.message ?? e), error: true }];
  }
  return [];
}

/** The title block already shows the title: drop a first `# Title` that repeats it. */
function dropTitleHeading(blocks: Block[], title: string) {
  const first = blocks[0];
  if (first?.t !== "md") return;
  const m = first.src.match(/^\s*#[ \t]+(.+?)[ \t]*#*[ \t]*(\r?\n|$)/);
  if (!m || m[1].trim().toLowerCase() !== title.trim().toLowerCase()) return;
  first.src = first.src.slice(m[0].length);
  if (!first.src.trim()) blocks.shift();
}

/** Read notebooks and build the export document. */
export async function collect(paths: string[], opts: CollectOptions): Promise<ExportNote[]> {
  const notes: ExportNote[] = [];
  for (const [i, path] of paths.entries()) {
    const nb = await api.openNotebook(path);
    const results = await api.loadOutputs(path).catch(() => ({}) as Record<string, CellResult>);
    const params = paramList(nb.doc.cells, nb.meta?.params ?? {});
    const blocks: Block[] = [];
    for (const c of nb.doc.cells) {
      if (c.kind === "text") {
        if (c.source.trim()) blocks.push({ t: "md", src: c.source });
        continue;
      }
      const choice = await engineFor(c.lang);
      if (choice?.kind === "builtin") {
        // Diagrams and tables are the content itself: never show their source.
        const out = await builtinOut(choice.id, c.lang, c.source, path, params, opts.colors);
        const showSource = opts.code && ["calc", "param"].includes(choice.id) && out.length === 0;
        blocks.push({ t: "code", lang: c.lang, source: showSource ? c.source : "", out, builtin: true });
      } else {
        const out = await outputsOf(path, results[c.id]);
        if (!opts.code && out.length === 0) continue;
        blocks.push({ t: "code", lang: c.lang, source: opts.code ? c.source : "", out, builtin: false });
      }
    }
    const name = path.split("/").pop()?.replace(/\.(tansu|md)$/i, "") ?? path;
    const title = nb.front.title ?? nb.meta?.title ?? name;
    dropTitleHeading(blocks, title);
    notes.push({
      path,
      title,
      workspace: nb.front.workspace ?? path.split("/")[0],
      date: nb.front.date ?? nb.meta?.modified?.slice(0, 10) ?? null,
      revision: nb.meta?.revision ?? 0,
      kind: nb.front.kind ?? "notebook",
      base: `n${i}`,
      blocks,
      params: new Map(params.map((p) => [p.name, showParam(p)])),
    });
  }
  return notes;
}
