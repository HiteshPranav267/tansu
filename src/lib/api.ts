// Typed wrappers around the Rust commands in src-tauri/src/commands/.
// The frontend never touches the disk itself; it always asks Rust.

import { invoke } from "@tauri-apps/api/core";
import type { Document, OpenedNotebook, Saved, SnapshotInfo } from "./notebook/types";

export type Theme = "light" | "dark";

export interface AppInfo {
  version: string;
  isDev: boolean;
  vaultPath: string | null;
  theme: Theme;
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
}

export const api = {
  getAppInfo: () => invoke<AppInfo>("get_app_info"),
  setTheme: (theme: Theme) => invoke<void>("set_theme", { theme }),
  getVaultTree: () => invoke<VaultTree>("get_vault_tree"),
  pickVault: () => invoke<VaultTree | null>("pick_vault"),
  closeVault: () => invoke<void>("close_vault"),

  openNotebook: (path: string) => invoke<OpenedNotebook>("open_notebook", { path }),
  saveNotebook: (path: string, doc: Document, expectedHash: string, bumpRevision: boolean, forceSnapshot = false) =>
    invoke<Saved>("save_notebook", { path, doc, expectedHash, bumpRevision, forceSnapshot }),
  listSnapshots: (path: string) => invoke<SnapshotInfo[]>("list_snapshots", { path }),
  readSnapshot: (path: string, id: string) => invoke<string>("read_snapshot", { path, id }),
  restoreSnapshot: (path: string, id: string) => invoke<OpenedNotebook>("restore_snapshot", { path, id }),

  /** Send raw bytes (no JSON encoding) with the names in headers. */
  saveAssetBytes: (notebook: string, filename: string, bytes: Uint8Array) =>
    invoke<string>("save_asset_bytes", bytes, {
      headers: { "x-notebook": encodeURIComponent(notebook), "x-filename": encodeURIComponent(filename) },
    }),
  importAssetFiles: (notebook: string, files: string[]) =>
    invoke<string[]>("import_asset_files", { notebook, files }),
};
