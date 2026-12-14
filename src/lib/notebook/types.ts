// Mirrors the Rust types in src-tauri/src/notebook/model.rs (JSON shape).

export interface RawFence {
  open: string;
  body: string;
  close: string;
}

export type Cell =
  | { kind: "text"; sep?: string | null; lead?: string | null; source: string; trail?: string | null }
  | {
      kind: "code";
      lang: string;
      id: string;
      attrs: [string, string][];
      source: string;
      raw?: RawFence | null;
    };

/** A cell on screen. `uid` is a stable key for the page only, never saved. */
export interface CellEntry {
  uid: string;
  cell: Cell;
}

export interface Document {
  bom: boolean;
  crlf: boolean;
  frontMatter: string | null;
  cells: Cell[];
}

export interface FrontInfo {
  title: string | null;
  tags: string[];
  workspace: string | null;
  due: string | null;
  /** `date:` of a daily log. */
  date?: string | null;
  /** `type:` (e.g. `part` for a component card). */
  kind?: string | null;
  /** `part: LM358`. */
  part?: string | null;
}

export interface NotebookMeta {
  id?: string;
  title?: string;
  created?: string;
  modified?: string;
  tags?: string[];
  revision?: number;
  /** Saved values of interactive parameters, by name (SI units). */
  params?: Record<string, number | string | boolean>;
  /** Template the notebook was made from (`daily-log`). */
  template?: string;
}

export interface OpenedNotebook {
  path: string;
  format: "tansu" | "markdown";
  doc: Document;
  front: FrontInfo;
  meta: NotebookMeta | null;
  hash: string;
}

export interface Saved {
  hash: string;
  meta: NotebookMeta | null;
  front: FrontInfo;
  written: boolean;
}

/** A commit of the vault's history that changed this notebook. */
export interface CommitInfo {
  id: string;
  at: string;
  message: string;
  path: string;
  added: number;
  removed: number;
}

export interface SnapshotInfo {
  id: string;
  at: string;
  bytes: number;
}
