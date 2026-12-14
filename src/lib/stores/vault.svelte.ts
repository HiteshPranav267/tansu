// History, passwords, Jupyter files and the graph: things done to the vault
// as a whole rather than to one open notebook.

import { api, type HistoryInfo } from "../api";
import type { LinkGraph } from "../graph/layout";
import { app } from "./app.svelte";

class VaultTools {
  history = $state<HistoryInfo | null>(null);
  /** What is running right now, for the buttons and the status bar. */
  busy = $state<string | null>(null);

  graph = $state.raw<LinkGraph | null>(null);
  /** Graph view filters. */
  hidden = $state<Set<string>>(new Set());
  linkedOnly = $state(false);

  async load() {
    this.history = app.tree ? await api.historyInfo().catch(() => null) : null;
  }

  async loadGraph() {
    this.graph = await api.linkGraph().catch(() => null);
  }

  private async work<T>(what: string, run: () => Promise<T>): Promise<T | undefined> {
    this.busy = what;
    try {
      return await run();
    } catch (e) {
      app.error = String(e);
    } finally {
      this.busy = null;
    }
  }

  async setHistory(on: boolean) {
    await app.session?.flush();
    this.history = (await this.work("history", () => api.setHistory(on))) ?? this.history;
  }

  async commit() {
    await app.session?.flush();
    this.history = (await this.work("history", () => api.commitHistory())) ?? this.history;
  }

  askHistory() {
    const h = this.history;
    if (!h?.existing) return this.setHistory(true);
    app.dialog = {
      kind: "confirm",
      title: "This vault is already a git repository",
      note: "Tansu will add its own commits to the branch that is checked out now, every ten minutes when something changed. Cell outputs are left out. It never pushes.",
      ok: "Use it",
      run: () => this.setHistory(true),
    };
  }

  /** Close the open notebook if it is inside `workspace`. */
  private async leave(workspace: string) {
    if (!app.session?.path.startsWith(`${workspace}/`)) return;
    await app.session.flush();
    app.session = null;
    app.selectedPath = null;
  }

  async lock(name: string) {
    const finish = async (password: string | null) => {
      await this.leave(name);
      this.busy = "lock";
      try {
        await api.lockWorkspace(name, password);
      } finally {
        this.busy = null;
        await app.refreshTree();
      }
    };
    if (app.tree?.protected.includes(name)) {
      // Unlocked since the app started: the key is still in memory.
      try {
        return await finish(null);
      } catch (e) {
        if (!String(e).includes("password is needed")) {
          app.error = String(e);
          return;
        }
      }
      app.dialog = {
        kind: "password",
        title: `Lock ${name}`,
        note: "The same password as before.",
        ok: "Lock",
        run: finish,
      };
      return;
    }
    app.dialog = {
      kind: "password",
      title: `Lock ${name} with a password`,
      note:
        `The folder ${name} is replaced by one encrypted file until you unlock it. ` +
        "If you forget the password, the notes are gone: nobody can recover them." +
        (this.history?.on ? " Versions already in the history stay readable there." : ""),
      repeat: true,
      ok: "Encrypt and lock",
      run: finish,
    };
  }

  /** Throws if the password is wrong, so the form can say so. */
  async unlock(name: string, password: string) {
    this.busy = "unlock";
    try {
      await api.unlockWorkspace(name, password);
    } finally {
      this.busy = null;
    }
    await app.refreshTree();
    app.activeWorkspace = name;
  }

  removePassword(name: string) {
    app.dialog = {
      kind: "password",
      title: `Remove the password of ${name}`,
      note: "The notes stay as normal files, and the encrypted copy is deleted.",
      ok: "Remove",
      run: async (password) => {
        await api.unprotectWorkspace(name, password);
        await app.refreshTree();
      },
    };
  }

  async importJupyter() {
    const folder = app.currentFolder();
    if (!folder) {
      app.error = "Create a workspace folder first.";
      return;
    }
    const made = await this.work("import", () => api.importIpynb(folder));
    if (!made?.length) return;
    await app.refreshTree();
    await app.selectNotebook(made[0]);
  }

  async exportJupyter(path: string) {
    await app.session?.flush();
    await this.work("export", () => api.exportIpynb(path));
  }
}

export const vault = new VaultTools();
