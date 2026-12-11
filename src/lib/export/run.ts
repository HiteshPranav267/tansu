// Export one notebook or a selection: collect → Typst or HTML → Rust builds
// it (Typst → PDF, pandoc → DOCX, inline images → HTML).

import { api, localToday, type ExportFormat } from "../api";
import { printColors } from "../render/diagrams";
import { collect, type ExportNote } from "./collect";
import { toHtml } from "./html";
import { toTypst, type DocInfo, type TypstStyle } from "./typst";

export interface ExportOptions {
  format: ExportFormat;
  style: TypstStyle;
  /** Show code cell sources (outputs are always shown). */
  code: boolean;
  /** Title for a selection of several notebooks. */
  title?: string;
}

function shortDate(iso: string): string {
  const d = new Date(`${iso}T00:00:00`);
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" });
}

function infoOf(notes: ExportNote[], title?: string): DocInfo {
  if (notes.length === 1) {
    const n = notes[0];
    return {
      title: n.title,
      subtitle: null,
      workspace: n.workspace,
      date: shortDate(n.date ?? localToday()),
      revision: `R${n.revision}`,
      kind: n.kind,
    };
  }
  const dates = notes.map((n) => n.date).filter((d): d is string => !!d).sort();
  const span = dates.length ? `${shortDate(dates[0])} – ${shortDate(dates[dates.length - 1])}` : shortDate(localToday());
  return {
    title: title ?? `${notes.length} notebooks`,
    subtitle: notes.map((n) => n.title).join(" · "),
    workspace: [...new Set(notes.map((n) => n.workspace))].join(", "),
    date: span,
    revision: "—",
    kind: "selection",
  };
}

export interface Built {
  id: string;
  /** Suggested file name, without extension. */
  name: string;
}

export async function buildExport(paths: string[], opts: ExportOptions): Promise<Built> {
  if (!paths.length) throw new Error("nothing to export");
  const ink = opts.format === "pdf" && opts.style === "blueprint" ? "#1F3A5F" : "#1C1C1C";
  const notes = await collect(paths, { code: opts.code, colors: printColors(ink) });
  const refs = await api.getReferences().catch(() => []);
  const info = infoOf(notes, opts.title);
  const job =
    opts.format === "pdf"
      ? toTypst(notes, info, opts.style, new Set(refs.map((r) => r.key)))
      : toHtml(notes, info, refs);
  const id = await api.exportBuild({ format: opts.format, ...job });
  return { id, name: info.title };
}
