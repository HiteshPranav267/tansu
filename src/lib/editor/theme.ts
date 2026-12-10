// Editor look: every colour comes from CSS variables in tokens.css, so the
// editor follows the Washi / Blueprint theme automatically.

import { EditorView } from "@codemirror/view";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { tags as t } from "@lezer/highlight";

export const editorTheme = EditorView.theme({
  "&": {
    color: "var(--ink)",
    backgroundColor: "transparent",
    fontSize: "14px",
  },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": {
    fontFamily: "var(--font-code)",
    lineHeight: "1.6",
    // No ligatures: in Verilog `<=` must never be drawn as ≤.
    fontVariantLigatures: "none",
  },
  ".cm-content": { caretColor: "var(--accent)", padding: "10px 0" },
  ".cm-line": { padding: "0 14px" },
  ".cm-cursor, .cm-dropCursor": { borderLeftColor: "var(--accent)", borderLeftWidth: "1.5px" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection": {
    backgroundColor: "var(--accent-soft) !important",
  },
  ".cm-activeLine": { backgroundColor: "transparent" },
  ".cm-gutters": { display: "none" },
  ".cm-matchingBracket": { outline: "1px solid var(--hairline-strong)", backgroundColor: "transparent" },
  ".cm-placeholder": { color: "var(--text-muted)", fontStyle: "italic" },
});

/** Prose editing: text cells use the body font, not mono. */
export const proseTheme = EditorView.theme({
  ".cm-scroller": { fontFamily: "var(--font-body)", fontSize: "15px", lineHeight: "1.7" },
});

export const highlightStyle = syntaxHighlighting(
  HighlightStyle.define([
    { tag: [t.keyword, t.controlKeyword, t.moduleKeyword, t.definitionKeyword], color: "var(--syn-keyword)" },
    { tag: [t.string, t.special(t.string), t.regexp], color: "var(--syn-string)" },
    { tag: [t.comment, t.lineComment, t.blockComment], color: "var(--syn-comment)", fontStyle: "italic" },
    { tag: [t.number, t.bool, t.null, t.atom], color: "var(--syn-number)" },
    { tag: [t.typeName, t.className, t.namespace, t.standard(t.name)], color: "var(--syn-type)" },
    { tag: [t.function(t.variableName), t.function(t.propertyName), t.macroName], color: "var(--syn-function)" },
    { tag: [t.operator, t.punctuation, t.bracket], color: "var(--syn-operator)" },
    { tag: [t.meta, t.processingInstruction, t.annotation], color: "var(--syn-meta)" },
    { tag: t.heading, fontWeight: "600", color: "var(--ink)" },
    { tag: [t.heading1, t.heading2], fontWeight: "600" },
    { tag: t.strong, fontWeight: "600" },
    { tag: t.emphasis, fontStyle: "italic" },
    { tag: [t.link, t.url], color: "var(--syn-link)" },
    { tag: t.quote, color: "var(--text-muted)" },
    { tag: t.monospace, fontFamily: "var(--font-code)", color: "var(--syn-string)" },
  ]),
);
