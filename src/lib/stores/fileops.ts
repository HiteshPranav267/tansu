// New / rename / move / delete for notebooks and folders. Each opens a small
// dialog, then asks Rust to do the work. Deleting moves to the vault's trash.

import { api } from "../api";
import { app } from "./app.svelte";

/** A vault path without its ending, for messages. */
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
  // The picker offers "Blank" plus the templates (Weekly Report, Daily Log, ...).
  app.templateFolder = folder;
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

export function deleteItem(path: string) {
  const isNote = /\.tansu$|\.md$/i.test(path);
  app.dialog = {
    kind: "confirm",
    title: `Delete ${baseName(path)}?`,
    note: `${isNote ? "It moves" : "The folder and everything in it move"} to the vault's trash. "Restore deleted…" in Ctrl K or in Settings puts it back.`,
    ok: "Delete",
    run: async () => {
      const open = app.session?.path;
      const inside = !!open && (open === path || open.startsWith(`${path}/`));
      if (inside) {
        await app.session?.flush();
        app.session = null;
        app.selectedPath = null;
      }
      try {
        const item = await api.trashItem(path);
        app.notice = { text: `${baseName(path)} is in the trash.`, action: "Undo", run: () => restoreItem(item.id) };
      } catch (e) {
        if (inside && open) await app.selectNotebook(open); // nothing was deleted
        throw e;
      }
      await app.refreshTree();
    },
  };
}

async function restoreItem(id: string) {
  try {
    const path = await api.restoreItem(id);
    await app.refreshTree();
    app.notice = { text: `${path.replace(/\.tansu$|\.md$/i, "")} is back.` };
    if (/\.tansu$|\.md$/i.test(path)) await app.selectNotebook(path);
  } catch (e) {
    app.error = String(e);
  }
}

/** Pick something from the trash to put back. */
export async function restoreDeleted() {
  try {
    const items = await api.listTrash();
    if (!items.length) {
      app.notice = { text: "The trash is empty." };
      return;
    }
    const when = (iso: string) =>
      new Date(iso).toLocaleString("en-GB", { day: "2-digit", month: "short", hour: "2-digit", minute: "2-digit", second: "2-digit" });
    const byLabel = new Map(items.map((t) => [`${t.path.replace(/\.tansu$|\.md$/i, "")} · ${when(t.at)}`, t.id]));
    app.dialog = {
      kind: "pick",
      title: "Restore deleted",
      options: [...byLabel.keys()],
      ok: "Restore",
      run: (label) => restoreItem(byLabel.get(label)!),
    };
  } catch (e) {
    app.error = String(e);
  }
}
