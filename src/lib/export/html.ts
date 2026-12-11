// The export document → one self-contained HTML page (Rust inlines the
// images). The same page, with images as files, is what pandoc turns into
// DOCX, so it uses plain elements Word understands: tables, MathML, <pre>.

import type { ExportJob, Reference } from "../api";
import { renderForExport } from "../render/markdown";
import { escapeHtml } from "../render/env";
import { highlight } from "../render/highlight";
import { tex } from "../render/math";
import { sanitizeHtml, sanitizeSvg } from "../render/sanitize";
import type { ExportNote, Out } from "./collect";
import { Bundle, type DocInfo } from "./typst";
import css from "./export.css?raw";

/** "A. Author and B. Author, Title. Publisher, 2010." from BibTeX fields. */
export function formatRef(r: Reference): string {
  const f = r.fields;
  const authors = (f.author ?? f.editor ?? "")
    .split(/\s+and\s+/)
    .map((a) => a.trim())
    .filter(Boolean)
    .map((a) => (a.includes(",") ? a.split(",").reverse().map((s) => s.trim()).join(" ") : a));
  const who = authors.length > 2 ? `${authors[0]} et al.` : authors.join(" and ");
  const where = [f.journal ?? f.booktitle, f.publisher, f.volume && `vol. ${f.volume}`, f.pages && `pp. ${f.pages}`]
    .filter(Boolean)
    .join(", ");
  const parts = [escapeHtml(who), f.title ? `<i>${escapeHtml(f.title)}</i>` : "", escapeHtml(where), escapeHtml(f.year ?? "")];
  return parts.filter(Boolean).join(", ") + ".";
}

function outHtml(o: Out, note: ExportNote, b: Bundle): string {
  switch (o.t) {
    case "text":
      return `<pre class="${o.error ? "err" : ""}">${escapeHtml(o.text)}</pre>`;
    case "image": {
      const p = b.asset(note, o.rel);
      return p ? `<img src="${escapeHtml(p)}" alt="">` : "";
    }
    case "svg":
      return `<div class="diagram">${sanitizeSvg(o.svg)}</div>`;
    case "table": {
      const row = (r: string[], tag: string) => `<tr>${r.map((c) => `<${tag}>${escapeHtml(c)}</${tag}>`).join("")}</tr>`;
      return `<table><thead>${row(o.header, "th")}</thead><tbody>${o.rows.map((r) => row(r, "td")).join("")}</tbody></table>`;
    }
    case "latex":
      return `<div class="eq"><div class="eq-body">${tex(o.tex, true, true)}</div></div>`;
    case "html":
      return sanitizeHtml(o.html);
    case "note":
      return `<p class="out-note">${escapeHtml(o.text)}</p>`;
  }
}

/** Make app-only markup static: real links, values for parameters, numbered citations. */
function finish(html: string, params: Map<string, string>, cite: (key: string) => string): string {
  return html
    .replace(/href="#" data-href="([^"]*)"/g, 'href="$1"')
    .replace(/<a class="wikilink" href="#"([^>]*)>([\s\S]*?)<\/a>/g, '<span class="wikilink">$2</span>')
    .replace(/<input type="checkbox" class="task-box"/g, '<input type="checkbox" disabled class="task-box"')
    .replace(/<span class="param-inline" data-param="([^"]*)">[^<]*<\/span>/g, (_m, n: string) =>
      `<b>${escapeHtml(n)}</b> = ${escapeHtml(params.get(n) ?? "?")}`)
    .replace(/<span class="libref" data-key="([^"]*)">[^<]*<\/span>/g, (_m, k: string) =>
      params.has(k) ? escapeHtml(params.get(k) ?? "") : `<code>${escapeHtml(k)}</code>`)
    .replace(/<span class="cite" data-keys="([^"]*)">[\s\S]*?\]<\/span>/g, (_m, keys: string) =>
      `[${keys.split(",").map(cite).join(", ")}]`);
}

export function toHtml(
  notes: ExportNote[],
  info: DocInfo,
  refs: Reference[],
): Pick<ExportJob, "files" | "assets" | "bib"> {
  const b = new Bundle();
  const byKey = new Map(refs.map((r) => [r.key, r]));
  const order: string[] = [];
  const cite = (k: string) => {
    if (!byKey.has(k)) return `${escapeHtml(k)}?`;
    if (!order.includes(k)) order.push(k);
    return String(order.indexOf(k) + 1);
  };

  const body: string[] = [];
  const cell = (label: string, value: string) => `<td><span class="lbl">${label}</span>${escapeHtml(value)}</td>`;
  body.push(
    `<header class="title-block"><span class="lbl kicker">Tansu · ${escapeHtml(info.kind)}</span>` +
      `<h1>${escapeHtml(info.title)}</h1>${info.subtitle ? `<p class="sub">${escapeHtml(info.subtitle)}</p>` : ""}` +
      `<table><tr>${cell("Workspace", info.workspace)}${cell("Date", info.date)}${cell("Revision", info.revision)}</tr></table>` +
      `<div class="rule"></div></header>`,
  );
  const many = notes.length > 1;
  for (const note of notes) {
    if (many) {
      body.push(`<section class="note-head"><span class="lbl">${escapeHtml(note.workspace)}</span><h1>${escapeHtml(note.title)}</h1></section>`);
    }
    const p = note.params;
    const texts = note.blocks.flatMap((bl) => (bl.t === "md" ? [bl.src] : []));
    const rendered = renderForExport(texts, (src) => b.asset(note, src) ?? src);
    let ti = 0;
    for (const bl of note.blocks) {
      if (bl.t === "md") {
        body.push(finish(rendered[ti++], p, cite));
        continue;
      }
      const parts: string[] = [];
      if (bl.source.trim()) {
        parts.push(`<pre class="code-block"><span class="cell-lang">${escapeHtml(bl.lang.toUpperCase())}</span><code>${highlight(bl.source.replace(/\n$/, ""), bl.lang)}</code></pre>`);
      }
      const outs = bl.out.map((o) => outHtml(o, note, b)).filter(Boolean);
      if (outs.length) {
        parts.push(bl.builtin && !bl.source.trim() ? outs.join("\n") : `<div class="cell-out">${outs.join("\n")}</div>`);
      }
      if (parts.length) body.push(`<div class="cell">${parts.join("\n")}</div>`);
    }
  }
  if (order.length) {
    const items = order.map((k) => `<li>${formatRef(byKey.get(k) as Reference)}</li>`).join("");
    body.push(`<h2>References</h2><ol class="bib">${items}</ol>`);
  }
  body.push(`<footer>${escapeHtml(info.title)} · Tansu</footer>`);

  const page = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="generator" content="Tansu">
<title>${escapeHtml(info.title)}</title>
<style>${css}</style>
</head>
<body><main>
${body.join("\n")}
</main></body>
</html>
`;
  b.file("index.html", page);
  return { files: b.files, assets: b.assets, bib: false };
}
