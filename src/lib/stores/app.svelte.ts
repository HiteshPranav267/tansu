// Global app state.
//
// Svelte 5 note: `$state(...)` makes a value *reactive*: any component that reads
// it re-renders when it changes. Because this file ends in `.svelte.ts`, Svelte
// lets us use these "runes" outside a component and share one object everywhere.

import { api, type AppInfo, type NotebookSource, type Theme, type VaultTree } from "../api";
import { allFolderPaths } from "../tree";

export type RailView = "vault" | "search" | "tasks" | "review" | "graph" | "settings";

class AppStore {
  info = $state<AppInfo | null>(null);
  tree = $state<VaultTree | null>(null);
  loading = $state(true);
  error = $state<string | null>(null);

  railView = $state<RailView>("vault");
  sidebarOpen = $state(true);
  theme = $state<Theme>("light");

  activeWorkspace = $state<string | null>(null);
  expanded = $state<Set<string>>(new Set());
  selectedPath = $state<string | null>(null);
  notebook = $state<NotebookSource | null>(null);

  async init() {
    try {
      this.info = await api.getAppInfo();
      this.setTheme(this.info.theme, false);
      if (this.info.vaultPath) await this.loadTree();
    } catch (e) {
      this.error = String(e);
    } finally {
      this.loading = false;
    }
  }

  async loadTree() {
    this.applyTree(await api.getVaultTree());
  }

  async openVault() {
    try {
      const tree = await api.pickVault();
      if (tree) {
        this.applyTree(tree);
        this.info = await api.getAppInfo();
        this.railView = "vault";
      }
    } catch (e) {
      this.error = String(e);
    }
  }

  async closeVault() {
    await api.closeVault();
    this.tree = null;
    this.notebook = null;
    this.selectedPath = null;
    this.info = await api.getAppInfo();
  }

  private applyTree(tree: VaultTree) {
    this.tree = tree;
    this.error = null;
    this.selectedPath = null;
    this.notebook = null;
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

  async selectNotebook(path: string) {
    this.selectedPath = path;
    try {
      this.notebook = await api.readNotebookSource(path);
      this.error = null;
    } catch (e) {
      this.notebook = null;
      this.error = String(e);
    }
  }

  setTheme(theme: Theme, persist = true) {
    this.theme = theme;
    document.documentElement.dataset.theme = theme;
    if (persist) api.setTheme(theme).catch((e) => (this.error = String(e)));
  }

  showRail(view: RailView) {
    if (this.railView === view && this.sidebarOpen) this.sidebarOpen = false;
    else {
      this.railView = view;
      this.sidebarOpen = true;
    }
  }
}

export const app = new AppStore();
