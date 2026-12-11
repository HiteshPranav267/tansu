// Inline extras:
//   [[Week 02 Report]]  [[MSc/DSP/Lecture 05#Z-transform|lecture]]  → notebook link
//   [[pdf:assets/x.pdf#page=4]]  [[csv:…]]  [[vcd:…]]  [[log:…]] …   → embed chip
//   @due(2027-02-14)                                                → due chip
//   [@weste2010]  [@weste2010; @kahng2011]                          → citation (references.bib)

import type { MarkdownIt, StateInline } from "markdown-it";
import { escapeHtml } from "./env";

export const EMBED_KINDS = [
  "pdf", "csv", "vcd", "log", "spice", "sparam", "scope", "logic", "kicad", "3d", "pcap", "report", "ltspice", "part",
];

function wikilink(state: StateInline, silent: boolean): boolean {
  const src = state.src;
  const start = state.pos;
  if (src.slice(start, start + 2) !== "[[") return false;
  const end = src.indexOf("]]", start + 2);
  if (end < 0) return false;
  const inner = src.slice(start + 2, end);
  if (!inner.trim() || inner.includes("\n")) return false;
  if (!silent) {
    const token = state.push("wikilink", "", 0);
    token.content = inner;
  }
  state.pos = end + 2;
  return true;
}

// [@key] or [@a; @b]: keys of entries in the vault's references.bib.
const CITE = /^\[(@[\w:.-]+(?:\s*;\s*@[\w:.-]+)*)\]/;

function citation(state: StateInline, silent: boolean): boolean {
  if (state.src.charCodeAt(state.pos) !== 0x5b /* [ */) return false;
  const m = state.src.slice(state.pos).match(CITE);
  if (!m) return false;
  if (!silent) {
    const token = state.push("cite", "", 0);
    token.content = m[1].split(";").map((k) => k.trim().slice(1)).join(",");
  }
  state.pos += m[0].length;
  return true;
}

// {{R = slider(1k, 100k, 10k, log)}} → inline parameter control;
// {{q}} → library constant / formula (hover card) or a parameter's value.
function mustache(state: StateInline, silent: boolean): boolean {
  const src = state.src;
  const start = state.pos;
  if (src.slice(start, start + 2) !== "{{") return false;
  const end = src.indexOf("}}", start + 2);
  if (end < 0) return false;
  const inner = src.slice(start + 2, end).trim();
  const decl = inner.match(/^([A-Za-z_][A-Za-z0-9_]*)\s*=/);
  const ref = /^[A-Za-z_][A-Za-z0-9_]*$/.test(inner);
  if (!decl && !ref) return false;
  if (!silent) {
    const token = state.push(decl ? "param_inline" : "libref", "", 0);
    token.content = decl ? decl[1] : inner;
  }
  state.pos = end + 2;
  return true;
}

function dueChip(state: StateInline, silent: boolean): boolean {
  const m = state.src.slice(state.pos).match(/^@due\((\d{4}-\d{2}-\d{2})\)/);
  if (!m) return false;
  if (!silent) {
    const token = state.push("due", "", 0);
    token.content = m[1];
  }
  state.pos += m[0].length;
  return true;
}

export function parseWikiTarget(inner: string): { target: string; heading: string | null; label: string } {
  const [ref, alias] = inner.split("|", 2);
  const [target, heading] = ref.split("#", 2);
  return { target: target.trim(), heading: heading?.trim() || null, label: (alias ?? ref).trim() };
}

function dueLabel(iso: string): { text: string; overdue: boolean } {
  const d = new Date(`${iso}T00:00:00`);
  const today = new Date();
  today.setHours(0, 0, 0, 0);
  const text = d
    .toLocaleDateString("en-GB", { day: "2-digit", month: "short" })
    .toUpperCase();
  return { text, overdue: d < today };
}

export function linksPlugin(md: MarkdownIt) {
  md.inline.ruler.before("link", "wikilink", wikilink);
  md.inline.ruler.before("link", "cite", citation);
  md.inline.ruler.before("text", "due", dueChip);
  md.inline.ruler.before("text", "mustache", mustache);
  md.renderer.rules.wikilink = (tokens, i) => {
    const inner = tokens[i].content;
    const colon = inner.indexOf(":");
    const kind = colon > 0 ? inner.slice(0, colon).toLowerCase() : "";
    if (EMBED_KINDS.includes(kind)) {
      const src = inner.slice(colon + 1).trim();
      const name = src.split("#")[0].split("/").pop() ?? src;
      return `<span class="embed-chip" data-kind="${escapeHtml(kind)}" data-src="${escapeHtml(src)}"><span class="embed-kind">${escapeHtml(kind.toUpperCase())}</span>${escapeHtml(name)}</span>`;
    }
    const { target, heading, label } = parseWikiTarget(inner);
    const h = heading ? ` data-heading="${escapeHtml(heading)}"` : "";
    return `<a class="wikilink" href="#" data-target="${escapeHtml(target)}"${h}>${escapeHtml(label)}</a>`;
  };

  md.renderer.rules.param_inline = (tokens, i) =>
    `<span class="param-inline" data-param="${escapeHtml(tokens[i].content)}">${escapeHtml(tokens[i].content)}</span>`;
  md.renderer.rules.libref = (tokens, i) =>
    `<span class="libref" data-key="${escapeHtml(tokens[i].content)}">${escapeHtml(tokens[i].content)}</span>`;

  md.renderer.rules.cite = (tokens, i) => {
    const keys = tokens[i].content.split(",");
    const label = keys.map((k) => `<span class="cite-key">${escapeHtml(k)}</span>`).join("; ");
    return `<span class="cite" data-keys="${escapeHtml(keys.join(","))}">[${label}]</span>`;
  };

  md.renderer.rules.due = (tokens, i) => {
    const { text, overdue } = dueLabel(tokens[i].content);
    return `<span class="due${overdue ? " overdue" : ""}" title="Due ${escapeHtml(tokens[i].content)}">DUE ${escapeHtml(text)}</span>`;
  };
}
