// Keys for the selected cell, when no text is being edited: Esc leaves the
// editor, then the arrows walk through the cells and these act on one.

import { app } from "../../stores/app.svelte";
import { clip } from "../../stores/clip.svelte";
import { review } from "../../stores/review.svelte";
import type { NotebookSession } from "../../stores/session.svelte";

const FIELD = "input, textarea, select, [contenteditable='true']";

/** Something else is using the keyboard: a window, a menu or a text field. */
function busy(e: Event): boolean {
  if (e.defaultPrevented || app.windowOpen || app.paletteOpen || app.menu || review.session) return true;
  if (app.narrow && !app.pageOpen) return true;
  return !!(e.target as Element | null)?.closest?.(FIELD);
}

/** The focus is in the notebook or nowhere, not on a row of the sidebar. */
function onPage(e: Event): boolean {
  const t = e.target as Element | null;
  return !t?.closest || t === document.body || !!t.closest(".desk");
}

export const cellKeys = {
  down(s: NotebookSession, e: KeyboardEvent) {
    if (busy(e)) return;
    const ctrl = e.ctrlKey || e.metaKey;
    const k = e.key.toLowerCase();
    if (ctrl && !e.altKey && (k === "z" || (k === "y" && !e.shiftKey))) {
      if (k === "y" || e.shiftKey) s.redo();
      else s.undo();
      e.preventDefault();
      return;
    }
    const cell = s.current;
    if (!cell || !onPage(e)) return;
    const onButton = !!(e.target as Element).closest?.("button, a, summary");
    if (ctrl && k === "d" && !e.shiftKey && !e.altKey) s.addCopy(cell.cell);
    else if (e.key === "Enter" && !onButton && !e.altKey) {
      if (ctrl || e.shiftKey) void s.runFrom(cell.uid, e.shiftKey);
      else s.activate(cell.uid);
    } else if (ctrl || e.shiftKey) return;
    else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      const dir = e.key === "ArrowUp" ? -1 : 1;
      if (e.altKey) s.move(cell.uid, dir);
      else s.selectNext(dir);
    } else if (e.altKey) return;
    else if (e.key === "Delete") s.remove(cell.uid);
    else if (e.key === "Escape") s.select(null);
    else return;
    e.preventDefault();
  },

  copy(s: NotebookSession, e: ClipboardEvent, cut = false) {
    const cell = s.current;
    // Marked text on the page is copied as usual.
    if (busy(e) || !cell || !onPage(e) || !document.getSelection()?.isCollapsed) return;
    clip.put(cell.cell, false);
    e.clipboardData?.setData("text/plain", cell.cell.source);
    e.preventDefault();
    if (cut) s.remove(cell.uid);
  },

  /** A copied cell comes back as it was; any other text becomes a text cell. */
  paste(s: NotebookSession, e: ClipboardEvent) {
    if (busy(e) || !onPage(e) || !s.current || s.format !== "tansu") return;
    const text = e.clipboardData?.getData("text/plain") ?? "";
    const cell = clip.matching(text);
    if (cell) s.addCopy(cell);
    else if (text.trim()) s.addCopy({ kind: "text", source: text.replace(/\r\n/g, "\n").trimEnd() });
    else return;
    e.preventDefault();
  },
};
