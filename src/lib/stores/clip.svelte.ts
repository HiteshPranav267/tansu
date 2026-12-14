// The cell that was last cut or copied. It also goes to the system clipboard
// as plain text, so it can be pasted into other programs.

import { copyText } from "../bridge";
import type { Cell } from "../notebook/types";

class CellClip {
  cell = $state.raw<Cell | null>(null);

  /** Remember a cell; `toSystem` is off when a copy event already did that part. */
  put(cell: Cell, toSystem = true) {
    this.cell = $state.snapshot(cell) as Cell; // later edits must not change the copy
    // The clipboard can be busy or refused; pasting inside Tansu still works.
    if (toSystem) copyText(cell.source).catch(() => {});
  }

  /** The cell, if this clipboard text is still the one it put there. */
  matching(text: string): Cell | null {
    return this.cell && this.cell.source === text.replace(/\r\n/g, "\n") ? this.cell : null;
  }
}

export const clip = new CellClip();
