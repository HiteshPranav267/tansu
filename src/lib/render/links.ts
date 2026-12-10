// Inline extras:
//   [[Week 02 Report]]  [[MSc/DSP/Lecture 05#Z-transform|lecture]]  → notebook link
//   [[pdf:assets/x.pdf#page=4]]  [[csv:…]]  [[vcd:…]]  [[log:…]] …   → embed chip
//   @due(2027-02-14)                                                → due chip

import type { MarkdownIt, StateInline } from "markdown-it";
import { escapeHtml } from "./env";

export const EMBED_KINDS = [
  "pdf", "csv", "vcd", "log", "sparam", "scope", "logic", "kicad", "3d", "pcap", "report", "ltspice", "part",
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
  md.inline.ruler.before("text", "due", dueChip);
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

  md.renderer.rules.due = (tokens, i) => {
    const { text, overdue } = dueLabel(tokens[i].content);
    return `<span class="due${overdue ? " overdue" : ""}" title="Due ${escapeHtml(tokens[i].content)}">DUE ${escapeHtml(text)}</span>`;
  };
}
