// Undo and redo for a whole notebook: typing, and adding, deleting, moving or
// changing cells, in one timeline. Each step keeps the state from before it.

/** Typing without a longer pause than this is undone in one go. */
const PAUSE_MS = 600;
const MAX_STEPS = 300;

export class UndoStack<T> {
  private past: T[] = [];
  private future: T[] = [];
  private lastKey: string | null = null;
  private lastAt = 0;

  get canUndo(): boolean {
    return this.past.length > 0;
  }
  get canRedo(): boolean {
    return this.future.length > 0;
  }

  /**
   * Call this just before a change. Changes with the same `key` in quick
   * succession are one step; `null` is always a step of its own.
   */
  record(before: () => T, key: string | null, now: number) {
    const same = key !== null && key === this.lastKey && now - this.lastAt < PAUSE_MS;
    this.lastKey = key;
    this.lastAt = now;
    this.future = [];
    if (same) return;
    this.past.push(before());
    if (this.past.length > MAX_STEPS) this.past.shift();
  }

  undo(current: () => T): T | null {
    return this.step(this.past, this.future, current);
  }
  redo(current: () => T): T | null {
    return this.step(this.future, this.past, current);
  }

  private step(from: T[], to: T[], current: () => T): T | null {
    const state = from.pop();
    if (state === undefined) return null;
    to.push(current());
    this.lastKey = null; // typing after an undo is a new step
    return state;
  }

  /** Whatever comes next is a step of its own. */
  split() {
    this.lastKey = null;
  }

  clear() {
    this.past = [];
    this.future = [];
    this.lastKey = null;
  }
}

/** The smallest single replacement that turns `a` into `b`. */
export function textChange(a: string, b: string): { from: number; to: number; insert: string } {
  let from = 0;
  const short = Math.min(a.length, b.length);
  while (from < short && a[from] === b[from]) from++;
  let end = 0;
  while (end < short - from && a[a.length - 1 - end] === b[b.length - 1 - end]) end++;
  return { from, to: a.length - end, insert: b.slice(from, b.length - end) };
}
