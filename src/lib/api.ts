// Typed wrappers around the Rust commands in src-tauri/src/commands/.
// The frontend never touches the disk itself; it always asks Rust.

import { invoke } from "@tauri-apps/api/core";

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

export interface NotebookMeta {
  id?: string;
  title?: string;
  created?: string;
  modified?: string;
  tags?: string[];
  revision?: number;
}

export interface NotebookSource {
  path: string;
  source: string;
  meta: NotebookMeta | null;
}

export const api = {
  getAppInfo: () => invoke<AppInfo>("get_app_info"),
  setTheme: (theme: Theme) => invoke<void>("set_theme", { theme }),
  getVaultTree: () => invoke<VaultTree>("get_vault_tree"),
  pickVault: () => invoke<VaultTree | null>("pick_vault"),
  closeVault: () => invoke<void>("close_vault"),
  readNotebookSource: (path: string) => invoke<NotebookSource>("read_notebook_source", { path }),
};
