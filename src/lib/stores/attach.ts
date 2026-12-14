// Pasted and dropped files: copied into the notebook's `assets/`, then linked.

import { api } from "../api";
import { insertAtCursor } from "../editor/create";
import { assetMarkdown } from "../notebook/kinds";
import type { NotebookSession } from "./session.svelte";

export async function addPastedFiles(session: NotebookSession, files: File[]) {
  try {
    const links: string[] = [];
    for (const f of files) {
      const ext = f.type.split("/")[1]?.replace("jpeg", "jpg").replace("svg+xml", "svg") ?? "bin";
      const stamp = new Date().toISOString().slice(0, 19).replace(/[-:]/g, "").replace("T", "-");
      const name = f.name && f.name !== "image.png" ? f.name : `pasted-${stamp}.${ext}`;
      const rel = await api.saveAssetBytes(session.path, name, new Uint8Array(await f.arrayBuffer()));
      links.push(assetMarkdown(rel));
    }
    insertLinks(session, links);
  } catch (e) {
    session.onError(String(e));
  }
}

export async function addDroppedPaths(session: NotebookSession, paths: string[]) {
  try {
    const rels = await api.importAssetFiles(session.path, paths);
    insertLinks(session, rels.map(assetMarkdown));
  } catch (e) {
    session.onError(String(e));
  }
}

function insertLinks(session: NotebookSession, links: string[]) {
  if (links.length === 0) return;
  const text = links.join("\n");
  const active = session.cells.find((c) => c.uid === session.activeUid);
  if (session.activeView && active?.cell.kind === "text") insertAtCursor(session.activeView, text);
  // No text cell being edited: add the links in a new text cell at the end.
  else session.insert(session.cells.length, "", text);
}
