// Markdown (as markdown-it tokens, with Tansu's plugins) → Typst markup.
// Structure is written with Typst functions (#list, #heading, #raw, ...)
// rather than markup shorthands, so user text can never be misread as markup.

import type { Token } from "markdown-it";
import { md } from "../render/markdown";
import { parseWikiTarget, EMBED_KINDS } from "../render/links";
import { latexToTypst } from "./latex-typst";

export interface TypstCtx {
  /** Image src in a note → path in the export folder (null: leave it out). */
  asset: (src: string) => string | null;
  /** Parameter values for {{R}} and {{R = slider(…)}}: name → "10 kΩ". */
  params: Map<string, string>;
  /** Keys in references.bib. */
  refs: Set<string>;
  /** Keys cited so far (decides whether a bibliography is added). */
  cited: Set<string>;
  callouts: Record<string, number>;
}

/** A Typst string literal. */
export function str(s: string): string {
  return `"${s.replace(/\\/g, "\\\\").replace(/"/g, '\\"').replace(/\r/g, "").replace(/\n/g, "\\n").replace(/\t/g, "\\t")}"`;
}

/** Plain text in Typst markup: every markup character escaped. */
export function esc(s: string): string {
  return s.replace(/[\\#*_`$<>@[\]~/=+\-]/g, (c) => `\\${c}`);
}

export function mathOf(tex: string, block: boolean, numbered = true): string {
  const body = latexToTypst(tex.replace(/\\(nonumber|notag)\b/g, ""));
  if (!block) return `$${body}$`;
  return numbered ? `$ ${body} $` : `#math.equation(block: true, numbering: none, $ ${body} $)`;
}

function dueText(iso: string): string {
  const d = new Date(`${iso}T00:00:00`);
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleDateString("en-GB", { day: "2-digit", month: "short" });
}

function inline(tokens: Token[], ctx: TypstCtx): string {
  let out = "";
  for (const t of tokens) {
    switch (t.type) {
      case "text":
        out += esc(t.content);
        break;
      case "softbreak":
        out += " ";
        break;
      case "hardbreak":
        out += " \\\n";
        break;
      case "strong_open":
        out += "#strong[";
        break;
      case "em_open":
        out += "#emph[";
        break;
      case "s_open":
        out += "#strike[";
        break;
      case "strong_close":
      case "em_close":
      case "s_close":
      case "link_close":
        out += "];"; // `;` ends the expression, so a following "." stays text
        break;
      case "code_inline":
        out += `#raw(${str(t.content)});`;
        break;
      case "link_open":
        out += `#link(${str(String(t.attrGet("href") ?? ""))})[`;
        break;
      case "image": {
        const path = ctx.asset(String(t.attrGet("src") ?? ""));
        out += path ? `#box(image(${str(path)}, height: 1.4em));` : esc(t.content);
        break;
      }
      case "math_inline":
        out += mathOf(t.content, false);
        break;
      case "wikilink": {
        const inner = t.content;
        const colon = inner.indexOf(":");
        const kind = colon > 0 ? inner.slice(0, colon).toLowerCase() : "";
        if (EMBED_KINDS.includes(kind)) {
          const name = inner.slice(colon + 1).split("#")[0].split("/").pop() ?? "";
          out += `#text(fill: muted)[\\[${esc(kind.toUpperCase())}: ${esc(name)}\\]];`;
        } else out += `#emph[${esc(parseWikiTarget(inner).label)}];`;
        break;
      }
      case "param_inline":
      case "libref": {
        const v = ctx.params.get(t.content);
        out += v !== undefined ? esc(t.type === "param_inline" ? `${t.content} = ${v}` : v) : `#raw(${str(t.content)});`;
        break;
      }
      case "due":
        out += `#text(fill: amber, size: 0.85em)[DUE ${esc(dueText(t.content).toUpperCase())}];`;
        break;
      case "cite": {
        const keys = t.content.split(",");
        for (const [i, k] of keys.entries()) {
          if (ctx.refs.has(k)) {
            ctx.cited.add(k);
            out += `#cite(label(${str(k)}));`;
          } else out += `\\[${esc(k)}?\\]`;
          if (i < keys.length - 1) out += " ";
        }
        break;
      }
      case "html_inline":
        if (t.content.includes('class="task-box"')) out += t.content.includes("checked") ? "☑ " : "☐ ";
        break;
    }
  }
  return out;
}

/** The image of a paragraph that holds only an image (it becomes a figure). */
function loneImage(t: Token | undefined): Token | null {
  const kids = (t?.children ?? []).filter((k) => !(k.type === "text" && !k.content.trim()) && k.type !== "softbreak");
  return kids.length === 1 && kids[0].type === "image" ? kids[0] : null;
}

function columnsOf(tokens: Token[], i: number): number {
  let n = 0;
  for (let j = i + 1; j < tokens.length && tokens[j].type !== "tr_close"; j++) {
    if (tokens[j].type === "th_open" || tokens[j].type === "td_open") n++;
  }
  return Math.max(1, n);
}

function blocks(tokens: Token[], ctx: TypstCtx): string {
  let out = "";
  for (let i = 0; i < tokens.length; i++) {
    const t = tokens[i];
    switch (t.type) {
      case "heading_open": {
        const level = Number(t.tag.slice(1));
        out += `#heading(level: ${level})[${inline(tokens[i + 1].children ?? [], ctx)}]\n\n`;
        i += 2;
        break;
      }
      case "paragraph_open": {
        const img = loneImage(tokens[i + 1]);
        const path = img && ctx.asset(String(img.attrGet("src") ?? ""));
        if (img && path) {
          const caption = img.content ? `[${esc(img.content)}]` : "none";
          out += img.content
            ? `#figure(image(${str(path)}, width: 75%), caption: ${caption})\n\n`
            : `#align(center, image(${str(path)}, width: 75%))\n\n`;
          i += 2;
        }
        break;
      }
      case "paragraph_close":
        out += t.hidden ? "" : "\n\n";
        break;
      case "inline":
        out += inline(t.children ?? [], ctx);
        break;
      case "bullet_list_open":
        out += "#list(\n";
        break;
      case "ordered_list_open":
        out += `#enum(start: ${Number(t.attrGet("start") ?? 1)},\n`;
        break;
      case "bullet_list_close":
      case "ordered_list_close":
        out += ")\n\n";
        break;
      case "list_item_open":
        out += "[";
        break;
      case "list_item_close":
        out = out.replace(/\s+$/, "") + "],\n";
        break;
      case "blockquote_open": {
        const meta = t.meta as { callout?: string; title?: string } | null;
        if (meta?.callout) {
          const type = meta.callout;
          ctx.callouts[type] = (ctx.callouts[type] ?? 0) + 1;
          const tag = `${type.toUpperCase()}-${ctx.callouts[type]}`;
          const title = meta.title ? `[${inline(md.parseInline(meta.title, {})[0]?.children ?? [], ctx)}]` : "none";
          out += `#callout(${str(type)}, ${str(tag)}, ${title})[\n`;
        } else out += "#quote(block: true)[\n";
        break;
      }
      case "blockquote_close":
        out = out.replace(/\s+$/, "") + "\n]\n\n";
        break;
      case "fence":
      case "code_block": {
        const lang = t.info.trim().split(/\s+/)[0] ?? "";
        out += `#raw(block: true, lang: ${lang ? str(lang) : "none"}, ${str(t.content.replace(/\n$/, ""))})\n\n`;
        break;
      }
      case "math_block": {
        out += `${mathOf(t.content, true, !/\\(nonumber|notag)\b/.test(t.content))}\n\n`;
        break;
      }
      case "hr":
        out += "#line(length: 100%, stroke: 0.5pt + hair)\n\n";
        break;
      case "table_open":
        out += `#table(columns: ${columnsOf(tokens, i)},\n`;
        break;
      case "table_close":
        out += ")\n\n";
        break;
      case "th_open":
      case "td_open":
        out += "[";
        break;
      case "th_close":
      case "td_close":
        out += "],";
        break;
      case "tr_close":
        out += "\n";
        break;
      case "html_block":
        // Only Tansu's own flashcard markup can be here (raw HTML is off).
        if (t.content.startsWith('<div class="flashcard">')) out += "#flashcard([";
        else if (t.content.includes('fc-row answer')) out += "], [";
        else if (t.content.startsWith("</div></div></div>")) out += "])\n\n";
        break;
    }
  }
  return out;
}

/** Typst markup for one text cell. */
export function markdownToTypst(src: string, ctx: TypstCtx): string {
  return blocks(md.parse(src, { eq: 0, fig: 0, callouts: {}, resolveAsset: (s: string) => s }), ctx);
}
