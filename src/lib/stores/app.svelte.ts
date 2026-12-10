// Global app state.
//
// Svelte 5 note: `$state(...)` makes a value *reactive*: any component that reads
// it re-renders when it changes. Because this file ends in `.svelte.ts`, Svelte
// lets us use these "runes" outside a component and share one object everywhere.

import { api, type AppInfo, type Theme, type VaultTree } from "../api";
import { NotebookSession } from "./session.svelte";
import { allFolderPaths, allNotebooks } from "../tree";
import { slugify } from "../render/markdown";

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
  session = $state<NotebookSession | null>(null);
  /** Show the live preview next to the editor of the active text cell. */
  split = $state(false);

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
    await this.session?.flush();
    await api.closeVault();
    this.tree = null;
    this.session = null;
    this.selectedPath = null;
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

  async selectNotebook(path: string) {
    if (this.session?.path === path) return;
    try {
      await this.session?.flush();
    } catch (e) {
      this.error = String(e);
      return; // keep the current notebook open rather than lose edits
    }
    this.selectedPath = path;
    try {
      const opened = await api.openNotebook(path);
      this.session = new NotebookSession(opened, (msg) => (this.error = msg));
      this.error = null;
    } catch (e) {
      this.session = null;
      this.error = String(e);
    }
  }

  /**
   * Open the notebook a `[[link]]` points at. Matches, in order: full vault path,
   * a path ending with the target, or the notebook name. Prefers the current workspace.
   */
  async followLink(target: string, from: string) {
    if (!this.tree) return;
    const [ref, heading] = target.split("#", 2);
    const want = ref.trim().toLowerCase();
    const strip = (p: string) => p.replace(/\.tansu$|\.md$/i, "").toLowerCase();
    const all = allNotebooks(this.tree);
    const ws = from.split("/")[0];
    const hits = all.filter((n) => {
      const p = strip(n.path);
      return p === want || p.endsWith(`/${want}`) || n.name.toLowerCase() === want;
    });
    hits.sort((a, b) => Number(b.path.startsWith(`${ws}/`)) - Number(a.path.startsWith(`${ws}/`)));
    const hit = hits[0];
    if (!hit) {
      this.error = `No notebook called "${ref}" in this vault.`;
      return;
    }
    this.activeWorkspace = hit.path.split("/")[0];
    await this.selectNotebook(hit.path);
    if (heading) {
      requestAnimationFrame(() =>
        document.getElementById(slugify(heading))?.scrollIntoView({ block: "start", behavior: "smooth" }),
      );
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
