// One open notebook: its cells, edit state and autosave.
//
// Cells are edited here and sent to Rust on save; Rust turns them back into
// `notebook.md`, re-using the original text of any cell that didn't change.

import type { EditorView } from "@codemirror/view";
import { vaultUrl } from "../bridge";
import { randomId } from "../text";
import { api } from "../api";
import type { Cell, CellEntry, Document, FrontInfo, NotebookMeta, OpenedNotebook } from "../notebook/types";
import { newCellId, starterFor } from "../notebook/kinds";
import { copyOf, firstChange, isGlue, neighbour, tidy } from "../notebook/cells";
import { UndoStack } from "../notebook/undo";
import { Runs } from "./runs.svelte";
import { Params } from "./params.svelte";

export type SaveState = "saved" | "edited" | "saving" | "error";

const AUTOSAVE_MS = 800;

function uid(): string {
  return randomId();
}

export class NotebookSession {
  readonly path: string;
  readonly format: "tansu" | "markdown";
  private bom: boolean;
  private crlf: boolean;
  private hash: string;
  private bumped = false;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private saving_: Promise<void> | null = null;

  frontMatter = $state<string | null>(null);
  cells = $state<CellEntry[]>([]);
  front = $state<FrontInfo>({ title: null, tags: [], workspace: null, due: null });
  meta = $state<NotebookMeta | null>(null);

  saveState = $state<SaveState>("saved");
  savePulse = $state(0);
  conflict = $state(false);

  /** The cell being edited. */
  activeUid = $state<string | null>(null);
  /** The cell that the toolbar and the cell keys act on. It stays after leaving the editor. */
  selectedUid = $state<string | null>(null);
  /** Asks the page to scroll a cell into view. */
  reveal = $state<{ uid: string; n: number } | null>(null);
  focusRequest = $state<{ uid: string; at: "start" | "end"; n: number } | null>(null);
  cursor = $state<{ line: number; col: number } | null>(null);
  typingAt = $state(0);
  lastDeleted = $state<{ entry: CellEntry; index: number } | null>(null);

  private steps = new UndoStack<CellEntry[]>();
  canUndo = $state(false);
  canRedo = $state(false);

  /** Code cell runs, outputs and kernels for this notebook. */
  readonly runs: Runs;
  /** Interactive parameters (sliders) and their saved values. */
  readonly params: Params;

  /** The CodeMirror view that has focus, for inserting pasted/dropped files. */
  activeView: EditorView | null = null;

  constructor(
    opened: OpenedNotebook,
    readonly onError: (msg: string) => void,
  ) {
    this.path = opened.path;
    this.format = opened.format;
    this.bom = opened.doc.bom;
    this.crlf = opened.doc.crlf;
    this.hash = opened.hash;
    this.load(opened);
    this.runs = new Runs(this);
    this.params = new Params(this);
  }

  /** Shift+Enter / Ctrl+Enter in a code cell: run it, then maybe move on. */
  async runFrom(id: string, advance: boolean) {
    const entry = this.cells.find((c) => c.uid === id);
    if (entry?.cell.kind === "code") await this.runs.run(entry.cell.id);
    if (advance) this.exitFrom(id, "next");
  }

  private load(opened: OpenedNotebook) {
    this.frontMatter = opened.doc.frontMatter;
    this.cells = opened.doc.cells.map((cell) => ({ uid: uid(), cell }));
    this.front = opened.front;
    this.meta = opened.meta;
    this.hash = opened.hash;
    // Another text came from disk: the old steps don't lead to it.
    this.steps.clear();
    this.canUndo = this.canRedo = false;
    this.activeUid = this.selectedUid = this.lastDeleted = null;
    this.conflict = false;
    this.saveState = "saved";
  }

  /** Folder holding `assets/`, relative to the vault. */
  get base(): string {
    return this.format === "tansu" ? this.path : this.path.split("/").slice(0, -1).join("/");
  }

  get title(): string {
    const name = this.path.split("/").pop()?.replace(/\.tansu$|\.md$/i, "") ?? this.path;
    return this.front.title ?? this.meta?.title ?? name;
  }

  resolveAsset = (src: string): string => {
    let clean = src;
    try {
      clean = decodeURI(src);
    } catch {
      /* keep as is */
    }
    clean = clean.replace(/^\.\//, "");
    const rel = this.base ? `${this.base}/${clean}` : clean;
    return vaultUrl(rel);
  };

  // ---- editing -------------------------------------------------------------

  /** Changes with the same `step` in quick succession are undone together. */
  setSource(id: string, text: string, step: string | null = `type:${id}`) {
    const e = this.cells.find((c) => c.uid === id);
    if (!e || e.cell.source === text) return;
    this.record(step);
    e.cell.source = text;
    this.typingAt = Date.now();
    this.changed();
  }

  /** Tick or untick `- [ ]` on a given line of a text cell. */
  toggleTask(id: string, line: number) {
    const e = this.cells.find((c) => c.uid === id);
    if (!e || line < 0) return;
    const lines = e.cell.source.split("\n");
    const l = lines[line];
    if (l === undefined) return;
    lines[line] = l.replace(/\[([ xX])\]/, (_m, c: string) => (c === " " ? "[x]" : "[ ]"));
    this.setSource(id, lines.join("\n"), null);
  }

  private takenIds(): Set<string> {
    return new Set(this.cells.flatMap((c) => (c.cell.kind === "code" ? [c.cell.id] : [])));
  }

  private makeCell(lang: string, source = ""): Cell {
    return lang
      ? { kind: "code", lang, id: newCellId(this.takenIds()), attrs: [], source, raw: null }
      : { kind: "text", sep: null, lead: null, source, trail: null };
  }

  /** Cells added in this session (never hidden as glue, even when empty). */
  private added = new Set<string>();

  private keep = (id: string) => this.added.has(id) || this.activeUid === id;

  /** A hidden blank between two code cells; see `notebook/cells.ts`. */
  isGlue(index: number): boolean {
    return isGlue(this.cells, index, this.keep);
  }

  /** Call before every change, so it can be undone. */
  private record(key: string | null = null) {
    this.steps.record(this.capture, key, Date.now());
    this.canUndo = true;
    this.canRedo = false;
  }
  private capture = () => $state.snapshot(this.cells) as CellEntry[];

  /** Make one change to the active editor that is undone on its own. */
  asOneStep(change: () => void) {
    this.steps.split();
    change();
    this.steps.split();
  }

  undo() {
    this.show(this.steps.undo(this.capture));
  }
  redo() {
    this.show(this.steps.redo(this.capture));
  }

  /** Put an earlier (or later) state on the page and go to what changed. */
  private show(cells: CellEntry[] | null) {
    if (!cells) return;
    const changed = firstChange(this.cells, cells);
    this.cells = cells;
    this.canUndo = this.steps.canUndo;
    this.canRedo = this.steps.canRedo;
    this.lastDeleted = null;
    if (changed && changed.uid !== this.activeUid) this.select(changed.uid);
    else if (!changed && !cells.length) this.select(null);
    this.changed();
  }

  insert(index: number, lang: string, source = starterFor(lang)): string {
    const id = this.place(index, this.makeCell(lang, source));
    this.activate(id, "start");
    return id;
  }

  private place(index: number, cell: Cell): string {
    this.record();
    const entry = { uid: uid(), cell };
    this.added.add(entry.uid);
    this.cells.splice(index, 0, entry);
    this.settle();
    return entry.uid;
  }

  /** The cell being edited, or else the selected one. */
  get current(): CellEntry | null {
    const id = this.activeUid ?? this.selectedUid;
    return this.cells.find((c) => c.uid === id) ?? null;
  }

  /** Where the toolbar adds cells: after the current one, or at the end. */
  get insertAt(): number {
    const i = this.cells.findIndex((c) => c.uid === this.current?.uid);
    return i < 0 ? this.cells.length : i + 1;
  }

  /** Add a copy of `cell` after the current one. A plain Markdown file is a single cell. */
  addCopy(cell: Cell) {
    if (this.format !== "tansu") return;
    this.select(this.place(this.insertAt, copyOf(cell, () => newCellId(this.takenIds()))));
  }

  remove(id: string) {
    const index = this.cells.findIndex((c) => c.uid === id);
    if (index < 0) return;
    this.record();
    const near = this.near(index, 1) ?? this.near(index, -1);
    const [entry] = this.cells.splice(index, 1);
    this.lastDeleted = { entry: $state.snapshot(entry) as CellEntry, index };
    this.settle();
    if (!this.current) this.select(near);
  }

  /** The uid of the next visible cell above (-1) or below (1). */
  private near(index: number, dir: -1 | 1): string | null {
    return this.cells[neighbour(this.cells, index, dir, this.keep)]?.uid ?? null;
  }

  undoRemove() {
    const d = this.lastDeleted;
    if (!d) return;
    this.record();
    this.cells.splice(Math.min(d.index, this.cells.length), 0, d.entry);
    this.lastDeleted = null;
    this.settle();
    this.select(d.entry.uid);
  }

  move(id: string, delta: -1 | 1) {
    const i = this.cells.findIndex((c) => c.uid === id);
    const j = i < 0 ? -1 : neighbour(this.cells, i, delta, this.keep);
    if (j < 0) return;
    this.record();
    const [entry] = this.cells.splice(i, 1);
    this.cells.splice(j, 0, entry);
    this.settle();
    this.scrollTo(id);
  }

  changeType(id: string, lang: string) {
    const e = this.cells.find((c) => c.uid === id);
    if (!e) return;
    const c = e.cell;
    if (lang === (c.kind === "code" ? c.lang : "")) return;
    this.record();
    if (lang && c.kind === "code") c.lang = lang;
    else e.cell = this.makeCell(lang, c.source);
    this.settle();
  }

  /** After the order or the kind of cells changed. */
  private settle() {
    this.cells = tidy(this.cells, this.keep);
    this.changed();
  }

  // ---- focus ---------------------------------------------------------------

  activate(id: string | null, at: "start" | "end" = "end") {
    if (!id) return this.leaveEditor();
    this.focused(id);
    this.focusRequest = { uid: id, at, n: (this.focusRequest?.n ?? 0) + 1 };
  }

  /** An editor got the focus. */
  focused(id: string) {
    this.activeUid = this.selectedUid = id;
  }

  private leaveEditor() {
    // Code cells keep their editor on the page: without this it would go on taking keys.
    this.activeView?.contentDOM.blur();
    this.activeUid = this.activeView = this.cursor = null;
  }

  /** Mark a cell without editing it; `null` for none. */
  select(id: string | null) {
    this.leaveEditor();
    this.selectedUid = id;
    if (id) this.scrollTo(id);
  }

  /** Select the next visible cell up or down. */
  selectNext(dir: -1 | 1) {
    const i = this.cells.findIndex((c) => c.uid === this.selectedUid);
    const id = i < 0 ? null : this.near(i, dir);
    if (id) this.select(id);
  }

  private scrollTo(id: string) {
    this.reveal = { uid: id, n: (this.reveal?.n ?? 0) + 1 };
  }

  exitFrom(id: string, dir: "up" | "down" | "next" | "blur") {
    const i = this.cells.findIndex((c) => c.uid === id);
    if (dir === "blur") return this.activate(null);
    if (dir === "up") {
      if (i > 0) this.activate(this.cells[i - 1].uid, "end");
      return;
    }
    if (i + 1 < this.cells.length) this.activate(this.cells[i + 1].uid, "start");
    else if (dir === "next") this.insert(this.cells.length, "");
  }

  // ---- saving --------------------------------------------------------------

  private changed() {
    this.saveState = "edited";
    if (this.timer) clearTimeout(this.timer);
    this.timer = setTimeout(() => void this.save(), AUTOSAVE_MS);
  }

  toDocument(): Document {
    return {
      bom: this.bom,
      crlf: this.crlf,
      frontMatter: this.frontMatter,
      cells: $state.snapshot(this.cells).map((e) => e.cell) as Cell[],
    };
  }

  /** Save now (waits for a save already in flight first). */
  async save(forceSnapshot = false): Promise<void> {
    if (this.timer) {
      clearTimeout(this.timer);
      this.timer = null;
    }
    if (this.saving_) await this.saving_;
    if (this.saveState === "saved" || this.conflict) return;
    this.saving_ = this.doSave(forceSnapshot);
    try {
      await this.saving_;
    } finally {
      this.saving_ = null;
    }
  }

  private async doSave(forceSnapshot: boolean) {
    this.saveState = "saving";
    const editedDuringSave = () => this.timer !== null;
    try {
      const saved = await api.saveNotebook(this.path, this.toDocument(), this.hash, !this.bumped, forceSnapshot);
      this.hash = saved.hash;
      this.front = saved.front;
      if (saved.meta) this.meta = saved.meta;
      if (saved.written) {
        this.bumped = true;
        this.savePulse++;
      }
      if (!editedDuringSave()) this.saveState = "saved";
    } catch (e) {
      const msg = String(e);
      if (msg.startsWith("changed on disk")) this.conflict = true;
      else this.onError(`Could not save: ${msg}`);
      this.saveState = "error";
    }
  }

  /** Flush pending edits, e.g. before switching notebooks or closing. */
  async flush() {
    if (this.saveState !== "saved") await this.save();
  }

  /** The file changed on disk (watcher): reload if we have no unsaved edits. */
  async checkDisk() {
    try {
      const disk = await api.openNotebook(this.path);
      if (disk.hash === this.hash) return; // our own save
      if (this.saveState === "saved") this.load(disk);
      else this.conflict = true;
    } catch (e) {
      this.onError(`This notebook was moved or deleted outside Tansu. ${String(e)}`);
    }
  }

  /** Conflict: throw away local edits and load the disk version. */
  async reloadFromDisk() {
    this.load(await api.openNotebook(this.path));
  }

  /** Conflict: keep local edits; the disk version goes into a snapshot first. */
  async keepMine() {
    const disk = await api.openNotebook(this.path);
    this.hash = disk.hash;
    this.conflict = false;
    this.saveState = "edited";
    await this.save(true);
  }

  async restore(id: string, at: string | null = null) {
    await this.flush();
    this.load(await api.restoreVersion(this.path, id, at));
    this.savePulse++;
  }
}
