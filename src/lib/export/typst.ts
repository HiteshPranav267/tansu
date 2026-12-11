// The export document → a Typst project (main.typ + figure files + the
// notebook files it uses). Rust adds tansu.typ (the styles) and compiles it.

import type { ExportJob } from "../api";
import type { ExportNote, Out } from "./collect";
import { esc, markdownToTypst, mathOf, str, type TypstCtx } from "./md-typst";

export type TypstStyle = "blueprint" | "clean";

export interface DocInfo {
  title: string;
  subtitle: string | null;
  workspace: string;
  date: string;
  revision: string;
  kind: string;
}

/** Collects the files a document needs while it is being written. */
export class Bundle {
  files: { path: string; text: string }[] = [];
  assets: { notebook: string; rel: string; as: string }[] = [];
  private seen = new Map<string, string>();

  /** `assets/x.png` of a notebook → its path in the export (`n0/assets/x.png`). */
  asset(note: ExportNote, rel: string): string | null {
    if (!rel || /^[a-z]+:/i.test(rel) || rel.includes("..")) return null;
    const clean = decodeURI(rel.replace(/^\.\//, "").split("#")[0]);
    const as = `${note.base}/${clean}`;
    if (!this.seen.has(as)) {
      this.seen.set(as, as);
      this.assets.push({ notebook: note.path, rel: clean, as });
    }
    return as;
  }

  file(path: string, text: string): string {
    this.files.push({ path, text });
    return path;
  }
}

function outTypst(o: Out, note: ExportNote, b: Bundle, k: number): string {
  switch (o.t) {
    case "text": {
      const raw = `#raw(block: true, ${str(o.text)})`;
      return o.error ? `#text(fill: red)[${raw}]` : raw;
    }
    case "image": {
      const p = b.asset(note, o.rel);
      return p ? `#align(center, image(${str(p)}, width: 85%))` : "";
    }
    case "svg": {
      const p = b.file(`${note.base}/diagram-${k}.svg`, o.svg);
      return `#align(center, image(${str(p)}, width: 75%))`;
    }
    case "table": {
      const n = Math.max(o.header.length, ...o.rows.map((r) => r.length), 1);
      const cell = (c: string) => `[${esc(c)}]`;
      const pad = (r: string[]) => [...r, ...Array(n - r.length).fill("")].map(cell).join(", ");
      return `#table(columns: ${n},\n${[o.header, ...o.rows].map(pad).join(",\n")})`;
    }
    case "latex":
      return mathOf(o.tex, true, false);
    case "html":
      return `#text(fill: muted, size: 8pt)[HTML output — see the HTML export]`;
    case "note":
      return `#text(fill: muted, size: 8pt)[${esc(o.text)}]`;
  }
}

export function toTypst(
  notes: ExportNote[],
  info: DocInfo,
  style: TypstStyle,
  refs: Set<string>,
): Pick<ExportJob, "files" | "assets" | "bib"> {
  const b = new Bundle();
  const cited = new Set<string>();
  const parts: string[] = [
    "// Written by Tansu. Compile with: typst compile main.typ",
    '#import "tansu.typ": *',
    `#show: tansu.with(title: ${str(info.title)}, subtitle: ${info.subtitle ? str(info.subtitle) : "none"}, ` +
      `workspace: ${str(info.workspace)}, date: ${str(info.date)}, revision: ${str(info.revision)}, ` +
      `kind: ${str(info.kind)}, style: ${str(style)})`,
    "",
  ];
  const many = notes.length > 1;
  let k = 0;
  for (const note of notes) {
    if (many) parts.push(`#notebook-break(${str(note.title)}, ${str(note.workspace)})\n`);
    const ctx: TypstCtx = {
      asset: (src) => b.asset(note, src),
      params: note.params,
      refs,
      cited,
      callouts: {},
    };
    for (const block of note.blocks) {
      if (block.t === "md") {
        parts.push(markdownToTypst(block.src, ctx));
        continue;
      }
      if (block.source.trim()) {
        const raw = `#raw(block: true, lang: ${str(block.lang)}, ${str(block.source.replace(/\n$/, ""))})`;
        parts.push(`#code-cell(${str(block.lang.toUpperCase())})[${raw}]\n`);
      }
      const outs = block.out.map((o) => outTypst(o, note, b, k++)).filter(Boolean);
      if (outs.length) {
        // Builtin results (diagrams, tables) are content; others are cell output.
        parts.push(block.builtin && !block.source.trim() ? `${outs.join("\n\n")}\n` : `#cell-output[\n${outs.join("\n\n")}\n]\n`);
      }
    }
  }
  if (cited.size) parts.push('\n#bibliography("refs.bib", title: [References], style: "ieee")');
  b.file("main.typ", parts.join("\n") + "\n");
  return { files: b.files, assets: b.assets, bib: cited.size > 0 };
}
