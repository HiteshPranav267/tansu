// Typed wrappers around the Rust commands in src-tauri/src/commands/.
// The frontend never touches the disk itself; it always asks Rust.

import { invoke, sendBytes } from "./bridge";
import type { LinkGraph } from "./graph/layout";
import type { CommitInfo, Document, OpenedNotebook, Saved, SnapshotInfo } from "./notebook/types";

export type Theme = "light" | "dark";
/** The edge of the notebook that the toolbar sits on. */
export type Side = "top" | "bottom" | "left" | "right";

export interface AppInfo {
  version: string;
  isDev: boolean;
  vaultPath: string | null;
  theme: Theme;
  toolbarSide: Side;
  toolbarHidden: boolean;
  /** The close button ends the app instead of hiding it. */
  quitOnClose: boolean;
}

/** A deleted notebook or folder that can be put back. */
export interface TrashItem {
  id: string;
  path: string;
  at: string;
}

export type NotebookFormat = "tansu" | "markdown";

export type TreeNode =
  | { kind: "folder"; name: string; path: string; children: TreeNode[] }
  | { kind: "notebook"; name: string; path: string; format: NotebookFormat };

export interface Workspace {
  name: string;
  path: string;
  children: TreeNode[];
}

export interface VaultTree {
  root: string;
  name: string;
  workspaces: Workspace[];
  /** Workspaces locked with a password right now. */
  locked: string[];
  /** Every workspace with a password, locked or not. */
  protected: string[];
}

/** Version history of the vault (a local git repository). */
export interface HistoryInfo {
  git: string | null;
  on: boolean;
  /** The vault already has a repository that Tansu didn't turn on. */
  existing: boolean;
  last: string | null;
  commits: number;
}

export interface SearchHit {
  path: string;
  title: string;
  workspace: string;
  snippet: string; // HTML, matches wrapped in <b>, text already escaped
  score: number;
}

export interface Heading {
  level: number;
  text: string;
  slug: string;
}

export interface NoteSummary {
  path: string;
  name: string;
  title: string;
  workspace: string;
  tags: string[];
  headings: Heading[];
  date: string | null;
  template: string | null;
}

export interface Backlink {
  path: string;
  title: string;
  context: string;
}

// ---- Engines (SPEC 4a) ----

export type EngineKind = "subprocess" | "jupyter" | "builtin";

/** One piece of cell output; `type` picks the renderer. */
export type Output =
  | { type: "stream"; name: "stdout" | "stderr" | string; text: string }
  | { type: "text"; text: string }
  | { type: "image"; path: string; mime: string }
  | { type: "html"; html: string }
  | { type: "latex"; latex: string }
  | { type: "error"; ename: string; evalue: string; traceback: string[] }
  | { type: "file"; kind: string; path: string };

export interface CellResult {
  cellId: string;
  engine: string;
  executedAt: string;
  durationMs: number;
  status: "ok" | "error" | "timeout" | "interrupted" | "missing";
  executionCount?: number;
  commands?: string[];
  outputs: Output[];
}

export interface EngineChoice {
  id: string;
  name: string;
  kind: EngineKind;
  found: boolean;
  installHint: string | null;
  commands: string[];
  alternatives: string[];
  /** Text output is shown in the log viewer. */
  log: boolean;
  /** Engine whose kernel runs this one (`python` for sympy/plot cells). */
  kernelId: string;
  /** Only runs on a click, never because a parameter changed. */
  manual: boolean;
}

/** A notebook parameter sent with a run: value in SI, unit like "Ω". */
export interface ParamValue {
  name: string;
  value: number | string | boolean;
  unit?: string | null;
}

export interface CalcLine {
  line: number;
  name: string | null;
  value: string | null;
  error: string | null;
}

export interface LibEntry {
  key: string;
  kind: "constant" | "formula";
  name: string | null;
  description: string | null;
  sourceText: string;
  value: string | null;
  args: string[];
  error: string | null;
  origin: "builtin" | "vault";
}

export interface RawVar {
  name: string;
  kind: string;
  re: number[];
  im: number[] | null;
}

export interface RawPlot {
  title: string;
  name: string;
  complex: boolean;
  points: number;
  vars: RawVar[];
}

// ---- Lab: serial, S-parameters, packet captures ----

export interface PortInfo {
  name: string;
  description: string;
}

export interface SerialEvent {
  path: string;
  cellId: string;
  lines: { t: number; text: string }[];
  closed: boolean;
  error: string | null;
}

export interface Touchstone {
  ports: number;
  z0: number;
  parameter: string;
  freq: number[];
  params: { name: string; re: number[]; im: number[] }[];
}

export interface Packet {
  n: number;
  t: number;
  src: string;
  dst: string;
  proto: string;
  len: number;
  info: string;
}

export interface Detection {
  found: boolean;
  version: string | null;
  error: string | null;
}

export interface EngineInfo {
  id: string;
  name: string;
  fences: string[];
  kind: EngineKind;
  installHint: string | null;
  source: "builtin" | "vault";
  priority: number;
  detection: Detection | null;
}

export interface KernelStatus {
  path: string;
  engine: string;
  state: "starting" | "idle" | "busy" | "dead" | "off";
  label: string;
}

export interface VcdSignal {
  name: string;
  width: number;
  kind: string;
  changes: [number, string][];
}

export interface Vcd {
  timescale: string;
  end: number;
  signals: VcdSignal[];
  truncated: boolean;
}

// ---- Work: tasks, templates, weekly reports, references, parts ----

export interface TaskItem {
  path: string;
  title: string;
  workspace: string;
  /** 0-based line in the notebook's file. */
  line: number;
  done: boolean;
  text: string;
  due: string | null;
  section: string | null;
}

export interface TemplateInfo {
  id: string;
  name: string;
  description: string;
  /** "builtin", "vault", or the workspace name. */
  origin: string;
  defaultName: string;
  /** Headings of the template, for the thumbnail. */
  outline: string[];
}

export interface Reference {
  key: string;
  kind: string;
  fields: Record<string, string>;
}

export interface PartCard {
  path: string;
  title: string;
  image: string | null;
  summary: string | null;
  specs: string[][];
  datasheet: string | null;
}

// ---- Review: flashcards, traps, the bench ----

export interface CardItem {
  /** Unique across the vault. */
  id: string;
  path: string;
  title: string;
  workspace: string;
  tags: string[];
  /** Identifies the card within its notebook. */
  key: string;
  line: number;
  question: string;
  answer: string;
  section: string | null;
  /** Null until the first review. */
  due: string | null;
  isDue: boolean;
  /** Times answered "Again". */
  wrong: number;
  mistake: string | null;
  /** Days until the next review for Again, Hard, Good, Easy. */
  intervals: [number, number, number, number];
}

export interface TrapItem {
  path: string;
  title: string;
  workspace: string;
  trap: { line: number; title: string; text: string; tags: string[]; section: string | null };
}

export interface DayCount {
  day: string;
  count: number;
}

export interface ReviewOverview {
  cards: CardItem[];
  traps: TrapItem[];
  stale: { path: string; title: string; workspace: string; days: number }[];
  /** First day of the 12-week heatmap (a Monday). */
  from: string;
  activity: DayCount[];
}

// ---- Export ----

export type ExportFormat = "pdf" | "html" | "docx";

export interface ExportJob {
  format: ExportFormat;
  /** Text files written into the job folder (main.typ, index.html, figures). */
  files: { path: string; text: string }[];
  /** Notebook files copied in: `<notebook>/<rel>` → `<as>`. */
  assets: { notebook: string; rel: string; as: string }[];
  /** Copy the vault's references.bib in as refs.bib. */
  bib: boolean;
}

export interface ExportTools {
  typst: string | null;
  pandoc: string | null;
}

// ---- Phone sync ----

/** Asked on the phone. */
export interface SyncStatus {
  /** Name and address. */
  computer: [string, string] | null;
  lastSync: string | null;
  /** Files changed on the phone since then. */
  unsynced: number;
}

export interface SyncReport {
  pulled: number;
  pushed: number;
  deleted: number;
  /** New paths of notebooks kept twice. */
  kept: string[];
  problems: string[];
  /** Nothing was done: ask about deleting this many files first. */
  wouldDelete: number | null;
}

/** Asked on the computer. */
export interface PhoneSync {
  on: boolean;
  address: string | null;
  phones: { id: string; name: string; vault: string; paired: string; lastSync: string | null }[];
}

export const api = {
  getAppInfo: () => invoke<AppInfo>("get_app_info"),
  setTheme: (theme: Theme) => invoke<void>("set_theme", { theme }),
  setToolbar: (side: Side, hidden: boolean) => invoke<void>("set_toolbar", { side, hidden }),
  /** Hides the window among the hidden icons, or quits; see `quitOnClose`. */
  closeWindow: () => invoke<void>("close_window"),
  quit: () => invoke<void>("quit"),
  setQuitOnClose: (on: boolean) => invoke<void>("set_quit_on_close", { on }),
  getVaultTree: () => invoke<VaultTree>("get_vault_tree"),
  pickVault: () => invoke<VaultTree | null>("pick_vault"),
  closeVault: () => invoke<void>("close_vault"),

  openNotebook: (path: string) => invoke<OpenedNotebook>("open_notebook", { path }),
  saveNotebook: (path: string, doc: Document, expectedHash: string, bumpRevision: boolean, forceSnapshot = false) =>
    invoke<Saved>("save_notebook", { path, doc, expectedHash, bumpRevision, forceSnapshot }),
  listVersions: (path: string) =>
    invoke<{ snapshots: SnapshotInfo[]; commits: CommitInfo[] }>("list_versions", { path }),
  /** `at` is the file's path in a commit; null for an autosave snapshot. */
  readVersion: (path: string, id: string, at: string | null) => invoke<string>("read_version", { path, id, at }),
  restoreVersion: (path: string, id: string, at: string | null) =>
    invoke<OpenedNotebook>("restore_version", { path, id, at }),

  historyInfo: () => invoke<HistoryInfo>("history_info"),
  setHistory: (on: boolean) => invoke<HistoryInfo>("set_history", { on }),
  commitHistory: () => invoke<HistoryInfo>("commit_history"),
  /** Without a password this only works if it was unlocked since the app started. */
  lockWorkspace: (name: string, password: string | null) => invoke<void>("lock_workspace", { name, password }),
  unlockWorkspace: (name: string, password: string) => invoke<void>("unlock_workspace", { name, password }),
  unprotectWorkspace: (name: string, password: string) => invoke<void>("unprotect_workspace", { name, password }),

  /** Pick `.ipynb` files and copy them into `folder`. Returns the new paths. */
  importIpynb: (folder: string) => invoke<string[]>("import_ipynb", { folder }),
  exportIpynb: (path: string) => invoke<string | null>("export_ipynb", { path }),

  saveAssetBytes: (notebook: string, filename: string, bytes: Uint8Array) =>
    sendBytes(notebook, filename, bytes),
  /** Write generated code to `outputs/`, replacing an earlier version. Returns its path. */
  saveGenerated: (notebook: string, filename: string, text: string) =>
    invoke<string>("save_generated", { notebook, filename, text }),
  importAssetFiles: (notebook: string, files: string[]) =>
    invoke<string[]>("import_asset_files", { notebook, files }),

  search: (query: string, tag: string | null = null, limit = 30) =>
    invoke<SearchHit[]>("search", { query, tag, limit }),
  listNotes: () => invoke<NoteSummary[]>("list_notes"),
  backlinks: (path: string) => invoke<Backlink[]>("backlinks", { path }),
  resolveLink: (target: string, from: string) => invoke<string | null>("resolve_link", { target, from }),
  linkGraph: () => invoke<LinkGraph>("link_graph"),
  listTags: () => invoke<[string, number][]>("list_tags"),
  rebuildIndex: () => invoke<void>("rebuild_index"),

  createNotebook: (folder: string, name: string) => invoke<string>("create_notebook", { folder, name }),
  createFolder: (parent: string, name: string) => invoke<string>("create_folder", { parent, name }),
  renameItem: (path: string, newName: string) => invoke<string>("rename_item", { path, newName }),
  moveItem: (path: string, destFolder: string) => invoke<string>("move_item", { path, destFolder }),
  listFolders: () => invoke<string[]>("list_folders"),
  /** Moves to the vault's trash; `restoreItem` puts it back and returns its path. */
  trashItem: (path: string) => invoke<TrashItem>("trash_item", { path }),
  listTrash: () => invoke<TrashItem[]>("list_trash"),
  restoreItem: (id: string) => invoke<string>("restore_item", { id }),

  /** `refresh` looks for the tools again instead of using the remembered answers. */
  listEngines: (refresh = false) =>
    invoke<{ engines: EngineInfo[]; problems: string[] }>("list_engines", { refresh }),
  testEngine: (id: string) => invoke<Detection>("test_engine", { id }),
  engineFor: (lang: string) => invoke<EngineChoice | null>("engine_for", { lang }),
  runCell: (
    path: string,
    cellId: string,
    lang: string,
    source: string,
    attrs: [string, string][],
    params: ParamValue[] = [],
  ) => invoke<CellResult>("run_cell", { path, cellId, lang, source, attrs, params }),
  interruptCell: (path: string, cellId: string, engine: string | null) =>
    invoke<void>("interrupt_cell", { path, cellId, engine }),
  restartKernel: (path: string, engine: string) => invoke<boolean>("restart_kernel", { path, engine }),
  notebookKernels: (path: string) => invoke<KernelStatus[]>("notebook_kernels", { path }),
  loadOutputs: (path: string) => invoke<Record<string, CellResult>>("load_outputs", { path }),
  clearOutput: (path: string, cellId: string) => invoke<void>("clear_output", { path, cellId }),

  /** Data files next to a notebook; `rel` like `assets/run1.csv` or `outputs/c-1-1.vcd`. */
  readVcd: (notebook: string, rel: string) => invoke<Vcd>("read_vcd", { notebook, rel }),
  readAssetText: (notebook: string, rel: string, maxBytes?: number) =>
    invoke<string>("read_asset_text", { notebook, rel, maxBytes }),
  readSpiceRaw: (notebook: string, rel: string) => invoke<RawPlot[]>("read_spice_raw", { notebook, rel }),

  readTouchstone: (notebook: string, rel: string) => invoke<Touchstone>("read_touchstone", { notebook, rel }),
  readPcap: (notebook: string, rel: string) => invoke<{ packets: Packet[]; total: number }>("read_pcap", { notebook, rel }),
  readPcapPacket: (notebook: string, rel: string, n: number) =>
    invoke<number[]>("read_pcap_packet", { notebook, rel, n }),
  readAssetBytes: (notebook: string, rel: string) => invoke<ArrayBuffer>("read_asset_bytes", { notebook, rel }),
  /** A file drawn by a tool (KiCad, Gmsh). `run: false` returns the last saved result. */
  convertAsset: (notebook: string, rel: string, engine: string, run: boolean) =>
    invoke<CellResult | null>("convert_asset", { notebook, rel, engine, run }),

  serialPorts: () => invoke<PortInfo[]>("serial_ports"),
  serialOpen: (path: string, cellId: string, port: string, baud: number) =>
    invoke<void>("serial_open", { path, cellId, port, baud }),
  serialClose: (path: string, cellId: string) => invoke<void>("serial_close", { path, cellId }),
  serialWrite: (path: string, cellId: string, text: string) => invoke<void>("serial_write", { path, cellId, text }),

  calcEval: (source: string, params: ParamValue[]) => invoke<CalcLine[]>("calc_eval", { source, params }),
  getLibrary: () => invoke<{ entries: LibEntry[]; problems: string[] }>("get_library"),
  setParams: (path: string, values: Record<string, number | string | boolean>) =>
    invoke<unknown>("set_params", { path, values }),

  listTasks: () => invoke<TaskItem[]>("list_tasks"),
  setTaskDone: (path: string, line: number, done: boolean) => invoke<void>("set_task_done", { path, line, done }),
  listTemplates: (workspace: string | null, today: string) =>
    invoke<TemplateInfo[]>("list_templates", { workspace, today }),
  createFromTemplate: (folder: string, name: string, template: string, today: string) =>
    invoke<string>("create_from_template", { folder, name, template, today }),
  compileWeek: (workspace: string, day: string, folder: string | null = null) =>
    invoke<{ path: string; days: number }>("compile_week", { workspace, day, folder }),
  getReferences: () => invoke<Reference[]>("get_references"),
  partCard: (name: string) => invoke<PartCard | null>("part_card", { name }),

  reviewOverview: (today: string) => invoke<ReviewOverview>("review_overview", { today }),
  gradeCard: (path: string, key: string, grade: number, today: string) =>
    invoke<CardItem>("grade_card", { path, key, grade, today }),
  tagMistake: (path: string, key: string, kind: string, today: string) =>
    invoke<void>("tag_mistake", { path, key, kind, today }),

  syncStatus: () => invoke<SyncStatus>("sync_status"),
  pairComputer: (address: string, code: string, phone: string) =>
    invoke<SyncStatus>("pair_computer", { address, code, phone }),
  setComputerAddress: (address: string) => invoke<SyncStatus>("set_computer_address", { address }),
  unpairComputer: () => invoke<SyncStatus>("unpair_computer"),
  syncNow: (sure: boolean) => invoke<SyncReport>("sync_now", { sure }),

  phoneSync: () => invoke<PhoneSync>("phone_sync"),
  setPhoneSync: (on: boolean) => invoke<PhoneSync>("set_phone_sync", { on }),
  pairingCode: () => invoke<string>("pairing_code"),
  forgetPhone: (id: string) => invoke<PhoneSync>("forget_phone", { id }),

  exportTools: () => invoke<ExportTools>("export_tools"),
  /** Build an export; returns a job id. */
  exportBuild: (job: ExportJob) => invoke<string>("export_build", { job }),
  /** The built file's bytes (raw, not JSON). */
  exportBytes: (id: string) => invoke<ArrayBuffer>("export_bytes", { id }),
  /** Save dialog, then copy the built file there. Null if cancelled. */
  exportSave: (id: string, name: string) => invoke<string | null>("export_save", { id, name }),
};

/** Today's local date as YYYY-MM-DD (Rust has no time zone database). */
export function localToday(d = new Date()): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}
