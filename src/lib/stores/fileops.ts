// New / rename / move for notebooks and folders. Each opens a small dialog,
// then asks Rust to do the work. Nothing here deletes files.

import { api } from "../api";
import { app } from "./app.svelte";

function baseName(path: string): string {
  return (path.split("/").pop() ?? path).replace(/\.tansu$|\.md$/i, "");
}

/** After a rename/move, re-point the open notebook if it lived under `from`. */
async function repoint(from: string, to: string) {
  await app.refreshTree();
  const s = app.session;
  if (!s) return;
  let next: string | null = null;
  if (s.path === from) next = to;
  else if (s.path.startsWith(`${from}/`)) next = to + s.path.slice(from.length);
  if (next) {
    app.session = null;
    await app.selectNotebook(next);
  }
}

export function newNotebook(folder: string | null = app.currentFolder()) {
  if (!folder) {
    app.error = "Create a workspace folder first.";
    return;
  }
  app.dialog = {
    kind: "prompt",
    title: `New notebook in ${folder}`,
    label: "Name",
    value: "",
    ok: "Create",
    run: async (name) => {
      const path = await api.createNotebook(folder, name);
      await app.refreshTree();
      await app.selectNotebook(path);
    },
  };
}

export function newFolder(parent: string | null = app.activeWorkspace) {
  app.dialog = {
    kind: "prompt",
    title: parent ? `New folder in ${parent}` : "New workspace",
    label: "Name",
    value: "",
    ok: "Create",
    run: async (name) => {
      await api.createFolder(parent ?? "", name);
      await app.refreshTree();
    },
  };
}

export function renameItem(path: string) {
  app.dialog = {
    kind: "prompt",
    title: `Rename ${baseName(path)}`,
    label: "New name",
    value: baseName(path),
    ok: "Rename",
    run: async (name) => {
      if (app.session && (app.session.path === path || app.session.path.startsWith(`${path}/`))) {
        await app.session.flush();
      }
      const to = await api.renameItem(path, name);
      await repoint(path, to);
    },
  };
}

export async function moveItem(path: string) {
  const folders = (await api.listFolders()).filter((f) => f !== path && !f.startsWith(`${path}/`));
  app.dialog = {
    kind: "pick",
    title: `Move ${baseName(path)} to…`,
    options: folders,
    ok: "Move",
    run: async (dest) => {
      if (app.session && (app.session.path === path || app.session.path.startsWith(`${path}/`))) {
        await app.session.flush();
      }
      const to = await api.moveItem(path, dest);
      await repoint(path, to);
    },
  };
}
