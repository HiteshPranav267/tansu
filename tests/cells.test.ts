import { test } from "node:test";
import assert from "node:assert/strict";
import { EditorState } from "@codemirror/state";
import { UndoStack, textChange } from "../src/lib/notebook/undo.ts";
import { copyOf, firstChange, isGlue, neighbour, tidy } from "../src/lib/notebook/cells.ts";
import { formatChange, type Format } from "../src/lib/editor/format.ts";
import type { CellEntry } from "../src/lib/notebook/types.ts";

const text = (uid: string, source = uid, sep: string | null = null): CellEntry => ({
  uid,
  cell: { kind: "text", source, sep, lead: "\n", trail: "\n" },
});
const code = (uid: string, source = uid): CellEntry => ({
  uid,
  cell: { kind: "code", lang: "python", id: `c-${uid}`, attrs: [["top", "x"]], source, raw: { open: "", body: "", close: "" } },
});
const none = () => false;
const ids = (cells: CellEntry[]) => cells.map((c) => c.uid).join(" ");

test("undo walks back through changes and redo forward again", () => {
  const s = new UndoStack<string>();
  let doc = "";
  const set = (next: string, key: string | null, at: number) => {
    s.record(() => doc, key, at);
    doc = next;
  };
  set("a", "type:1", 0);
  set("ab", "type:1", 100);
  set("abc", "type:1", 2000); // after a pause: a new step
  set("abc!", "type:2", 2100); // in another cell: a new step
  set("", null, 2200);
  const seen: string[] = [];
  for (let x = s.undo(() => doc); x !== null; x = s.undo(() => doc)) seen.push((doc = x));
  assert.deepEqual(seen, ["abc!", "abc", "ab", ""]);
  assert.equal(s.canUndo, false);
  doc = s.redo(() => doc)!;
  doc = s.redo(() => doc)!;
  assert.equal(doc, "abc");
  set("abcd", "type:1", 2300); // typing after an undo drops what was undone
  assert.equal(s.canRedo, false);
  assert.equal(s.undo(() => doc), "abc");
});

test("a text change touches only what differs", () => {
  for (const [a, b] of [["abc", "abXc"], ["aaa", "aa"], ["", "x"], ["x", ""], ["same", "same"], ["abab", "ab"]]) {
    const c = textChange(a, b);
    assert.equal(a.slice(0, c.from) + c.insert + a.slice(c.to), b);
  }
  assert.deepEqual(textChange("one two", "one 2 two"), { from: 4, to: 4, insert: "2 " });
});

test("blank lines between fences are skipped, and dropped next to text", () => {
  const cells = [text("T"), code("A"), text("g", ""), code("B")];
  assert.equal(isGlue(cells, 2, none), true);
  assert.equal(isGlue(cells, 2, (u) => u === "g"), false); // an empty cell the user made
  assert.equal(neighbour(cells, 1, 1, none), 3);
  assert.equal(neighbour(cells, 3, -1, none), 1);
  assert.equal(neighbour(cells, 0, -1, none), -1);
  // A moved below B: the blank would sit next to T and show up as an empty cell.
  assert.equal(ids(tidy([cells[0], cells[2], cells[3], cells[1]], none)), "T B A");
  // B deleted between two blanks: one of them is enough.
  assert.equal(ids(tidy([code("A"), text("g", ""), text("h", ""), code("C")], none)), "A h C");
  // `+++` only makes sense after another text cell.
  const moved = tidy([code("A"), text("U", "u", "+++\n")], none);
  assert.equal(moved[1].cell.kind === "text" && moved[1].cell.sep, null);
});

test("a copied cell gets its own id and forgets its old fence", () => {
  const c = copyOf(code("A").cell, () => "c-new");
  assert.deepEqual(c, { kind: "code", lang: "python", id: "c-new", attrs: [["top", "x"]], source: "A", raw: null });
});

test("undo knows which cell to show", () => {
  const [a, b, c] = [text("a"), code("b"), text("c")];
  const uid = (from: CellEntry[], to: CellEntry[]) => firstChange(from, to)?.uid ?? null;
  assert.equal(uid([a, c], [a, b, c]), "b"); // came back
  assert.equal(uid([a, b, c], [a, text("b2"), c]), "b2");
  assert.equal(uid([a, b, c], [a, code("b", "new"), c]), "b");
  assert.equal(uid([a, b, c], [b, a, c]), "b"); // moved
  assert.equal(uid([a, b, c], [a, c]), "c"); // gone: the one in its place
  assert.equal(uid([a, b], [a]), "a");
  assert.equal(uid([a], []), null);
  assert.equal(uid([a, b], [a, b]), null);
});

/** `|` marks the selection's ends. */
function apply(format: Format, marked: string): string {
  const from = marked.indexOf("|");
  const to = marked.lastIndexOf("|");
  const doc = marked.replaceAll("|", "");
  const state = EditorState.create({ doc, selection: { anchor: from, head: to === from ? from : to - 1 } });
  const next = state.update(formatChange(state, format)).state;
  const { from: f, to: t } = next.selection.main;
  const out = next.doc.toString();
  return f === t ? `${out.slice(0, f)}|${out.slice(f)}` : `${out.slice(0, f)}|${out.slice(f, t)}|${out.slice(t)}`;
}

test("text buttons put marks on and take them off", () => {
  const both = (f: Format, off: string, on: string) => {
    assert.equal(apply(f, off), on);
    assert.equal(apply(f, on), off);
  };
  both("bold", "a |gain| b", "a **|gain|** b");
  both("italic", "a |gain| b", "a *|gain|* b");
  both("math", "|x|", "$|x|$");
  both("link", "|", "[[|]]");
  // Italic inside bold adds to it instead of breaking it.
  both("italic", "**|x|**", "***|x|***");
  both("list", "|one\ntwo|", "- |one\n- two|");
  both("task", "  item|", "  - [ ] item|");
  assert.equal(apply("task", "- item|"), "- [ ] item|");
  assert.equal(apply("list", "- [x] item|"), "- item|");
  assert.equal(apply("list", "|"), "- |");
  let line = "Title|";
  const seen = [1, 2, 3, 4].map(() => (line = apply("heading", line)));
  assert.deepEqual(seen, ["# Title|", "## Title|", "### Title|", "Title|"]);
});
