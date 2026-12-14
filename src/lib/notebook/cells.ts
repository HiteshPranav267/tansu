// Arranging the cells of a notebook. No app state here, so it can be tested.

import type { Cell, CellEntry } from "./types";

/**
 * Blank lines between two code fences load as an empty text cell (kept so the
 * file round-trips exactly). The view hides those; `keep` names empty cells
 * that the user made.
 */
export function isGlue(cells: CellEntry[], i: number, keep: (uid: string) => boolean): boolean {
  const e = cells[i];
  if (!e || e.cell.kind !== "text" || e.cell.source.trim() || e.cell.sep || keep(e.uid)) return false;
  return cells[i - 1]?.cell.kind === "code" || cells[i + 1]?.cell.kind === "code";
}

/** The nearest cell the user can see, going up (-1) or down (1) from `i`; -1 if none. */
export function neighbour(cells: CellEntry[], i: number, dir: -1 | 1, keep: (uid: string) => boolean): number {
  for (let j = i + dir; j >= 0 && j < cells.length; j += dir) if (!isGlue(cells, j, keep)) return j;
  return -1;
}

/**
 * After cells moved, a text cell's stored `+++` line or the blank lines between
 * two fences may no longer fit. Drop what no longer applies; Rust fills in defaults.
 */
export function tidy(cells: CellEntry[], keep: (uid: string) => boolean): CellEntry[] {
  const out: CellEntry[] = [];
  const isText = (e?: CellEntry) => e?.cell.kind === "text";
  cells.forEach((e, i) => {
    if (e.cell.kind === "text") {
      const blank = !e.cell.source.trim() && !e.cell.sep && !keep(e.uid);
      // Left between a text cell and something else, it would turn into a visible empty cell.
      if (blank && (isText(out[out.length - 1]) || isText(cells[i + 1]))) return;
      if (e.cell.sep && !isText(out[out.length - 1])) e.cell.sep = null;
    }
    out.push(e);
  });
  return out;
}

/** The same content as a new cell, without the spacing of its old place. */
export function copyOf(cell: Cell, newId: () => string): Cell {
  if (cell.kind === "text") return { kind: "text", sep: null, lead: null, source: cell.source, trail: null };
  return { ...cell, id: newId(), attrs: cell.attrs.map(([k, v]) => [k, v]), raw: null };
}

/** The first cell that `to` has and `from` has not, or has differently. */
export function firstChange(from: CellEntry[], to: CellEntry[]): CellEntry | null {
  const before = new Map(from.map((e, i) => [e.uid, i]));
  const order = to.filter((e) => before.has(e.uid));
  for (const e of to) {
    const i = before.get(e.uid);
    if (i === undefined) return e;
    const was = from[i].cell;
    if (was.kind !== e.cell.kind || was.source !== e.cell.source) return e;
    if (was.kind === "code" && e.cell.kind === "code" && was.lang !== e.cell.lang) return e;
  }
  // Same cells in another order, or one fewer: the first one out of place.
  const left = from.filter((e) => to.some((t) => t.uid === e.uid));
  const at = order.findIndex((e, i) => left[i].uid !== e.uid);
  if (at >= 0) return order[at];
  const gone = from.findIndex((e, i) => to[i]?.uid !== e.uid);
  return gone < 0 ? null : (to[Math.min(gone, to.length - 1)] ?? null);
}
