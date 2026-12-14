// One open notebook: its cells, edit state and autosave.
//
// Cells are edited here and sent to Rust on save; Rust turns them back into
// `notebook.md`, re-using the original text of any cell that didn't change.

import type { EditorView } from "@codemirror/view";
import { convertFileSrc } from "@tauri-apps/api/core";
import { api } from "../api";
import type { Cell, Document, FrontInfo, NotebookMeta, OpenedNotebook } from "../notebook/types";
import { assetMarkdown, newCellId, starterFor } from "../notebook/kinds";
import { insertAtCursor } from "../editor/create";
import { Runs } from "./runs.svelte";
import { Params } from "./params.svelte";

export interface CellEntry {
  uid: string; // stable key for the UI only, never saved
  cell: Cell;
}

export type SaveState = "saved" | "edited" | "saving" | "error";

const AUTOSAVE_MS = 800;

function uid(): string {
  return crypto.randomUUID();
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

  activeUid = $state<string | null>(null);
  focusRequest = $state<{ uid: string; at: "start" | "end"; n: number } | null>(null);
  cursor = $state<{ line: number; col: number } | null>(null);
  typingAt = $state(0);
  lastDeleted = $state<{ entry: CellEntry; index: number } | null>(null);

  /** Code cell runs, outputs and kernels for this notebook. */
  readonly runs: Runs;
  /** Interactive parameters (sliders) and their saved values. */
  readonly params: Params;

  /** The CodeMirror view that has focus, for inserting pasted/dropped files. */
  activeView: EditorView | null = null;

  constructor(
    opened: OpenedNotebook,
    private onError: (msg: string) => void,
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
    return convertFileSrc(rel, "vault");
  };

  // ---- editing -------------------------------------------------------------

  setSource(id: string, text: string) {
    const e = this.cells.find((c) => c.uid === id);
    if (!e || e.cell.source === text) return;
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
    this.setSource(id, lines.join("\n"));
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

  /** Blank lines between two code fences load as an empty text cell (kept so
   *  the file round-trips exactly). The view hides those. */
  isGlue(index: number): boolean {
    const e = this.cells[index];
    if (!e || e.cell.kind !== "text" || e.cell.source.trim() || e.cell.sep) return false;
    if (this.added.has(e.uid) || this.activeUid === e.uid) return false;
    const prev = this.cells[index - 1]?.cell.kind;
    const next = this.cells[index + 1]?.cell.kind;
    return prev === "code" || next === "code";
  }

  insert(index: number, lang: string, source = starterFor(lang)): string {
    const entry = { uid: uid(), cell: this.makeCell(lang, source) };
    this.added.add(entry.uid);
    this.cells.splice(index, 0, entry);
    this.fixTextGlue();
    this.changed();
    this.activate(entry.uid, "start");
    return entry.uid;
  }

  remove(id: string) {
    const index = this.cells.findIndex((c) => c.uid === id);
    if (index < 0) return;
    const [entry] = this.cells.splice(index, 1);
    this.lastDeleted = { entry: $state.snapshot(entry) as CellEntry, index };
    if (this.activeUid === id) this.activeUid = null;
    this.fixTextGlue();
    this.changed();
  }

  undoRemove() {
    const d = this.lastDeleted;
    if (!d) return;
    this.cells.splice(Math.min(d.index, this.cells.length), 0, d.entry);
    this.lastDeleted = null;
    this.fixTextGlue();
    this.changed();
  }

  move(id: string, delta: -1 | 1) {
    const i = this.cells.findIndex((c) => c.uid === id);
    const j = i + delta;
    if (i < 0 || j < 0 || j >= this.cells.length) return;
    const [entry] = this.cells.splice(i, 1);
    this.cells.splice(j, 0, entry);
    this.fixTextGlue();
    this.changed();
  }

  changeType(id: string, lang: string) {
    const e = this.cells.find((c) => c.uid === id);
    if (!e) return;
    const c = e.cell;
    if (lang && c.kind === "code") {
      c.lang = lang;
    } else if (!lang && c.kind === "text") {
      return;
    } else {
      e.cell = this.makeCell(lang, c.source);
    }
    this.fixTextGlue();
    this.changed();
  }

  /**
   * After cells move, a text cell's stored `+++` line or blank-line padding may no
   * longer fit its new neighbours. Drop what no longer applies; Rust fills in defaults.
   */
  private fixTextGlue() {
    this.cells.forEach((e, i) => {
      if (e.cell.kind !== "text") return;
      const prevIsText = this.cells[i - 1]?.cell.kind === "text";
      if (!prevIsText && e.cell.sep) e.cell.sep = null;
    });
  }

  // ---- focus ---------------------------------------------------------------

  activate(id: string | null, at: "start" | "end" = "end") {
    this.activeUid = id;
    if (id) this.focusRequest = { uid: id, at, n: (this.focusRequest?.n ?? 0) + 1 };
    else {
      this.activeView = null;
      this.cursor = null;
    }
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

  // ---- files ---------------------------------------------------------------

  async addPastedFiles(files: File[]) {
    try {
      const links: string[] = [];
      for (const f of files) {
        const ext = f.type.split("/")[1]?.replace("jpeg", "jpg").replace("svg+xml", "svg") ?? "bin";
        const stamp = new Date().toISOString().slice(0, 19).replace(/[-:]/g, "").replace("T", "-");
        const name = f.name && f.name !== "image.png" ? f.name : `pasted-${stamp}.${ext}`;
        const rel = await api.saveAssetBytes(this.path, name, new Uint8Array(await f.arrayBuffer()));
        links.push(assetMarkdown(rel));
      }
      this.insertLinks(links);
    } catch (e) {
      this.onError(String(e));
    }
  }

  async addDroppedPaths(paths: string[]) {
    try {
      const rels = await api.importAssetFiles(this.path, paths);
      this.insertLinks(rels.map(assetMarkdown));
    } catch (e) {
      this.onError(String(e));
    }
  }

  private insertLinks(links: string[]) {
    if (links.length === 0) return;
    const text = links.join("\n");
    const active = this.cells.find((c) => c.uid === this.activeUid);
    if (this.activeView && active?.cell.kind === "text") {
      insertAtCursor(this.activeView, text);
      return;
    }
    // No text cell being edited: add the links in a new text cell at the end.
    const id = this.insert(this.cells.length, "");
    this.setSource(id, text);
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
