// Global app state.
//
// Svelte 5 note: `$state(...)` makes a value *reactive*: any component that reads
// it re-renders when it changes. Because this file ends in `.svelte.ts`, Svelte
// lets us use these "runes" outside a component and share one object everywhere.

import {
  api,
  type AppInfo,
  type KernelStatus,
  type NoteSummary,
  type Output,
  type Side,
  type Theme,
  type VaultTree,
} from "../api";
import { isPhone, listen, setHostTheme } from "../bridge";
import { NotebookSession } from "./session.svelte";
import { allFolderPaths } from "../tree";
import { slugify } from "../render/markdown";

export type RailView = "vault" | "search" | "tasks" | "review" | "graph" | "settings";
export type RightTab = "outline" | "backlinks" | "cards" | "properties";

export type Dialog =
  | { kind: "prompt"; title: string; label: string; value: string; ok: string; run: (v: string) => Promise<void> }
  /** `repeat` asks twice, for a new password. */
  | { kind: "password"; title: string; note: string; repeat?: boolean; ok: string; run: (v: string) => Promise<void> }
  | { kind: "confirm"; title: string; note: string; ok: string; run: () => Promise<void> }
  | { kind: "pick"; title: string; options: string[]; ok: string; run: (v: string) => Promise<void> };

export interface MenuItem {
  label: string;
  run: () => void | Promise<void>;
}
/** A passing message, with at most one thing to do about it. */
export interface Notice {
  text: string;
  action?: string;
  run?: () => void | Promise<void>;
}
export type Menu = { x: number; y: number; items: MenuItem[] };

class AppStore {
  info = $state<AppInfo | null>(null);
  tree = $state<VaultTree | null>(null);
  loading = $state(true);
  error = $state<string | null>(null);
  notice = $state<Notice | null>(null);

  railView = $state<RailView>("vault");
  /** The review bench fills the main area instead of the notebook. */
  benchOpen = $state(false);
  /** So does the graph of links. */
  graphOpen = $state(false);
  /** Earlier versions of the open notebook. */
  historyOpen = $state(false);
  sidebarOpen = $state(true);
  rightOpen = $state(false);
  rightTab = $state<RightTab>("outline");
  paletteOpen = $state(false);
  focusMode = $state(false);
  theme = $state<Theme>("light");
  toolbarSide = $state<Side>("top");
  toolbarHidden = $state(false);
  dialog = $state<Dialog | null>(null);
  menu = $state<Menu | null>(null);
  /** The "new notebook" template picker, open for this folder. */
  templateFolder = $state<string | null>(null);
  /** Quick tools window: the open tool's id. */
  quickTool = $state<string | null>(null);
  /** The export dialog, open for these notebooks. */
  exportReq = $state<{ paths: string[]; title?: string } | null>(null);

  /** The phone layout: one column, either a list or the open page. */
  narrow = $state(false);
  pageOpen = $state(false);

  activeWorkspace = $state<string | null>(null);
  expanded = $state<Set<string>>(new Set());
  selectedPath = $state<string | null>(null);
  session = $state<NotebookSession | null>(null);
  /** Show the live preview next to the editor of the active text cell. */
  split = $state(false);

  /** Search index state; `indexVersion` ticks whenever it changes. */
  indexReady = $state(false);
  indexVersion = $state(0);
  notes = $state<NoteSummary[]>([]);

  async init() {
    try {
      this.info = await api.getAppInfo();
      this.setTheme(this.info.theme, false);
      this.toolbarSide = this.info.toolbarSide;
      this.toolbarHidden = this.info.toolbarHidden;
      if (this.info.vaultPath) this.applyTree(await api.getVaultTree());
    } catch (e) {
      this.error = String(e);
    } finally {
      this.loading = false;
    }
    await listen("index-ready", () => this.onIndexChanged(true));
    await listen<string>("index-error", (why) => (this.error = `Search index: ${why}`));
    await listen<{ paths: string[]; tree: boolean }>("vault-changed", (change) => this.onVaultChanged(change));
    // Code cell output and kernel status, routed to the notebook they belong to.
    await listen<{ path: string; cellId: string; output: Output | null }>("cell-output", (p) => {
      if (this.session?.path === p.path) this.session.runs.onOutput(p.cellId, p.output);
    });
    await listen<KernelStatus>("kernel-status", (p) => {
      if (this.session?.path === p.path) this.session.runs.onKernel(p);
    });
    // The index may have finished before we started listening.
    this.onIndexChanged(false);
  }

  private async onIndexChanged(force: boolean) {
    try {
      this.notes = await api.listNotes();
      this.indexReady = true;
      this.indexVersion++;
    } catch {
      if (force) this.indexReady = false; // still building
    }
  }

  private async onVaultChanged(change: { paths: string[]; tree: boolean }) {
    if (change.tree) await this.refreshTree();
    if (this.session && change.paths.includes(this.session.path)) await this.session.checkDisk();
    await this.onIndexChanged(false);
  }

  /** Reload the tree but keep what's open and expanded. */
  async refreshTree() {
    if (!this.info?.vaultPath) return;
    try {
      const tree = await api.getVaultTree();
      const before = this.tree ? new Set(this.tree.workspaces.flatMap((w) => allFolderPaths(w.children))) : new Set();
      const next = new Set(this.expanded);
      for (const f of tree.workspaces.flatMap((w) => allFolderPaths(w.children))) if (!before.has(f)) next.add(f);
      this.tree = tree;
      this.expanded = next;
      const active = this.activeWorkspace ?? "";
      if (!tree.workspaces.some((w) => w.name === active) && !tree.locked.includes(active)) {
        this.activeWorkspace = tree.workspaces[0]?.name ?? null;
      }
    } catch (e) {
      this.error = String(e);
    }
  }

  async openVault() {
    try {
      await this.session?.flush();
      const tree = await api.pickVault();
      if (tree) {
        this.applyTree(tree);
        this.info = await api.getAppInfo();
        this.railView = "vault";
        this.indexReady = false;
        this.notes = [];
      }
    } catch (e) {
      this.error = String(e);
    }
  }

  async closeVault() {
    await this.session?.flush();
    await api.closeVault();
    this.tree = null;
    this.benchOpen = false;
    this.graphOpen = false;
    this.session = null;
    this.selectedPath = null;
    this.notes = [];
    this.indexReady = false;
    this.info = await api.getAppInfo();
  }

  private applyTree(tree: VaultTree) {
    this.tree = tree;
    this.error = null;
    this.selectedPath = null;
    this.session = null;
    const names = tree.workspaces.map((w) => w.name);
    if (!this.activeWorkspace || !names.includes(this.activeWorkspace)) {
      this.activeWorkspace = names[0] ?? null;
    }
    this.expanded = new Set(tree.workspaces.flatMap((w) => allFolderPaths(w.children)));
  }

  toggleFolder(path: string) {
    // A Set is replaced, not mutated, so Svelte notices the change.
    const next = new Set(this.expanded);
    if (next.has(path)) next.delete(path);
    else next.add(path);
    this.expanded = next;
  }

  async selectNotebook(path: string, heading?: string | null) {
    this.benchOpen = false;
    this.graphOpen = false;
    if (this.session?.path !== path) {
      try {
        await this.session?.flush();
      } catch (e) {
        this.error = String(e);
        return; // keep the current notebook open rather than lose edits
      }
      this.selectedPath = path;
      this.activeWorkspace = path.split("/")[0];
      try {
        const opened = await api.openNotebook(path);
        this.session = new NotebookSession(opened, (msg) => (this.error = msg));
        this.error = null;
      } catch (e) {
        this.session = null;
        this.error = String(e);
        return;
      }
    }
    this.pageOpen = true;
    if (this.narrow) this.rightOpen = false;
    if (heading) this.scrollToHeading(heading);
  }

  /** Back to the list (phone layout). False when there is nowhere to go. */
  back(): boolean {
    if (this.dialog || this.menu || this.paletteOpen || this.quickTool || this.historyOpen || this.templateFolder !== null) {
      this.dialog = this.menu = this.quickTool = this.templateFolder = null;
      this.paletteOpen = this.historyOpen = false;
      return true;
    }
    if (this.narrow && this.rightOpen) {
      this.rightOpen = false;
      return true;
    }
    if (!this.narrow || !this.pageOpen) return false;
    void this.session?.flush().catch((e) => (this.error = String(e)));
    if (this.benchOpen || this.graphOpen) this.railView = "vault";
    this.benchOpen = this.graphOpen = this.pageOpen = false;
    return true;
  }

  /** The phone app keeps one column on narrow screens; tablets get the rail. */
  watchWidth() {
    if (!isPhone) return;
    const narrow = matchMedia("(max-width: 860px)");
    const apply = () => {
      this.narrow = narrow.matches;
      document.documentElement.classList.toggle("narrow", narrow.matches);
    };
    document.documentElement.classList.add("phone");
    narrow.addEventListener("change", apply);
    apply();
  }

  scrollToHeading(heading: string) {
    const id = slugify(heading);
    if (this.narrow) this.rightOpen = false; // the outline covers the page there
    // Wait two frames so a freshly opened notebook has rendered.
    requestAnimationFrame(() =>
      requestAnimationFrame(() => document.getElementById(id)?.scrollIntoView({ block: "start", behavior: "smooth" })),
    );
  }

  /** Open the notebook a `[[link]]` points at (resolved by Rust, same rules as backlinks). */
  async followLink(target: string, from: string, heading: string | null = null) {
    try {
      const path = await api.resolveLink(target, from);
      if (!path) {
        this.error = `No notebook called "${target}" in this vault.`;
        return;
      }
      await this.selectNotebook(path, heading);
    } catch (e) {
      this.error = String(e);
    }
  }

  setTheme(theme: Theme, persist = true) {
    this.theme = theme;
    document.documentElement.dataset.theme = theme;
    setHostTheme(theme);
    if (persist) api.setTheme(theme).catch((e) => (this.error = String(e)));
  }

  setToolbar(side: Side | null) {
    if (side) this.toolbarSide = side;
    this.toolbarHidden = side === null;
    api.setToolbar(this.toolbarSide, this.toolbarHidden).catch((e) => (this.error = String(e)));
  }

  async setQuitOnClose(on: boolean) {
    try {
      await api.setQuitOnClose(on);
      if (this.info) this.info.quitOnClose = on;
    } catch (e) {
      this.error = String(e);
    }
  }

  /** A window is open over the notebook, so its keys must not act. */
  get windowOpen(): boolean {
    return !!(this.dialog || this.templateFolder || this.exportReq || this.historyOpen || this.quickTool);
  }

  showRail(view: RailView) {
    const bench = view === "review";
    const graph = view === "graph";
    this.pageOpen = bench || graph;
    if (!this.narrow && this.railView === view && this.sidebarOpen && this.benchOpen === bench && this.graphOpen === graph)
      this.sidebarOpen = false;
    else {
      this.railView = view;
      this.sidebarOpen = true;
      this.benchOpen = bench;
      this.graphOpen = graph;
    }
  }

  /** Unlike the rail icon, this never closes anything. */
  showBench() {
    this.pageOpen = true;
    this.railView = "review";
    this.benchOpen = true;
    this.graphOpen = false;
  }

  showGraph() {
    this.pageOpen = true;
    this.railView = "graph";
    this.graphOpen = true;
    this.benchOpen = false;
  }

  /** The folder new notebooks go into: the open notebook's folder, else the workspace. */
  currentFolder(): string | null {
    if (this.session) {
      const parts = this.session.path.split("/");
      return parts.slice(0, -1).join("/") || null;
    }
    return this.activeWorkspace;
  }
}

export const app = new AppStore();
