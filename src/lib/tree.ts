// Small helpers for walking the vault tree.

import type { TreeNode, VaultTree, Workspace } from "./api";

export function countNotebooks(nodes: TreeNode[]): number {
  let n = 0;
  for (const node of nodes) {
    n += node.kind === "notebook" ? 1 : countNotebooks(node.children);
  }
  return n;
}

export function vaultNotebookCount(tree: VaultTree): number {
  return tree.workspaces.reduce((sum, ws) => sum + countNotebooks(ws.children), 0);
}

/** Every folder path, so the tree can start fully expanded. */
export function allFolderPaths(nodes: TreeNode[], out: string[] = []): string[] {
  for (const node of nodes) {
    if (node.kind === "folder") {
      out.push(node.path);
      allFolderPaths(node.children, out);
    }
  }
  return out;
}

/** Find a notebook node and its 1-based position among the notebooks of its folder. */
export function findNotebook(
  ws: Workspace | undefined,
  path: string,
): { name: string; sheet: number } | null {
  if (!ws) return null;
  const walk = (nodes: TreeNode[]): { name: string; sheet: number } | null => {
    const notebooks = nodes.filter((n) => n.kind === "notebook");
    const i = notebooks.findIndex((n) => n.path === path);
    if (i >= 0) return { name: notebooks[i].name, sheet: i + 1 };
    for (const n of nodes) {
      if (n.kind === "folder") {
        const hit = walk(n.children);
        if (hit) return hit;
      }
    }
    return null;
  };
  return walk(ws.children);
}

/** A stable subject colour (1–5) for a folder name, so "DSP" is always the same colour. */
export function subjectColour(name: string): number {
  let h = 0;
  for (const ch of name) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return (h % 5) + 1;
}

/** Every notebook in the vault, flattened. */
export function allNotebooks(tree: VaultTree): { name: string; path: string }[] {
  const out: { name: string; path: string }[] = [];
  const walk = (nodes: TreeNode[]) => {
    for (const n of nodes) {
      if (n.kind === "notebook") out.push({ name: n.name, path: n.path });
      else walk(n.children);
    }
  };
  for (const ws of tree.workspaces) walk(ws.children);
  return out;
}
