// The text buttons of the toolbar: Markdown marks around the selection, or at
// the start of its lines. Pressing a button again takes the marks off.

import { EditorSelection, type EditorState, type TransactionSpec } from "@codemirror/state";

export type Format = "bold" | "italic" | "code" | "math" | "link" | "heading" | "list" | "task";

const AROUND: Partial<Record<Format, [string, string]>> = {
  bold: ["**", "**"],
  italic: ["*", "*"],
  code: ["`", "`"],
  math: ["$", "$"],
  link: ["[[", "]]"],
};

function around(state: EditorState, open: string, close: string): TransactionSpec {
  return state.changeByRange((r) => {
    const { from, to } = r;
    const doc = state.doc;
    // A lone `*` next to another one belongs to bold, not italic.
    const char = open[0];
    const lone = (at: number) => open.length > 1 || doc.sliceString(at, at + 1) !== char;
    const on =
      doc.sliceString(from - open.length, from) === open &&
      doc.sliceString(to, to + close.length) === close &&
      from >= open.length &&
      (lone(from - open.length - 1) || doc.sliceString(from - 3, from) === "***") &&
      (lone(to + close.length) || doc.sliceString(to, to + 3) === "***");
    if (on) {
      return {
        changes: [
          { from: from - open.length, to: from },
          { from: to, to: to + close.length },
        ],
        range: EditorSelection.range(from - open.length, to - open.length),
      };
    }
    return {
      changes: [
        { from, insert: open },
        { from: to, insert: close },
      ],
      range: EditorSelection.range(from + open.length, to + open.length),
    };
  });
}

const BULLET = /^(\s*)[-*+] (?!\[[ xX]\] )/;
const TASK = /^(\s*)[-*+] \[[ xX]\] /;

/** The new start of a line. `off`: every line has the mark already. */
function start(format: Format, line: string, off: boolean): string {
  if (format === "heading") {
    const level = /^(#{1,6}) /.exec(line)?.[1].length ?? 0;
    const text = line.replace(/^#{1,6} /, "");
    return level >= 3 ? text : `${"#".repeat(level + 1)} ${text}`;
  }
  const plain = line.replace(TASK, "$1").replace(BULLET, "$1");
  if (off) return plain;
  return plain.replace(/^\s*/, (space) => `${space}${format === "task" ? "- [ ] " : "- "}`);
}

function lines(state: EditorState, format: Format): TransactionSpec {
  const { from, to } = state.selection.main;
  const all = [];
  for (let n = state.doc.lineAt(from).number; n <= state.doc.lineAt(to).number; n++) all.push(state.doc.line(n));
  // Blank lines between others stay blank; on its own, one gets the mark.
  const picked = all.length > 1 ? all.filter((l) => l.text.trim()) : all;
  const mark = format === "task" ? TASK : BULLET;
  const off = format !== "heading" && picked.every((l) => mark.test(l.text));
  const changes = state.changes(
    picked.map((l) => {
      const next = start(format, l.text, off);
      // Replace only the part that differs, so the cursor keeps its place.
      let same = 0;
      while (same < Math.min(l.length, next.length) && l.text[l.length - 1 - same] === next[next.length - 1 - same]) same++;
      return { from: l.from, to: l.to - same, insert: next.slice(0, next.length - same) };
    }),
  );
  return { changes, selection: state.selection.map(changes, 1) };
}

export function formatChange(state: EditorState, format: Format): TransactionSpec {
  const marks = AROUND[format];
  return marks ? around(state, ...marks) : lines(state, format);
}
