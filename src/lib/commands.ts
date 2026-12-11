// Commands shown in the Ctrl+K palette. Each has a label, an optional
// shortcut hint and a `when` check so it only appears when it makes sense.

import { api } from "./api";
import { app } from "./stores/app.svelte";
import { moveItem, newFolder, newNotebook, renameItem } from "./stores/fileops";

export interface Command {
  id: string;
  label: string;
  keys?: string;
  when?: () => boolean;
  run: () => void | Promise<void>;
}

const hasVault = () => !!app.tree;
const hasNote = () => !!app.session;

export const commands: Command[] = [
  { id: "nb.new", label: "New notebook", keys: "Ctrl N", when: hasVault, run: () => newNotebook() },
  { id: "folder.new", label: "New folder", when: hasVault, run: () => newFolder() },
  { id: "ws.new", label: "New workspace", when: hasVault, run: () => newFolder(null) },
  { id: "nb.rename", label: "Rename notebook", when: hasNote, run: () => renameItem(app.session!.path) },
  { id: "nb.move", label: "Move notebook to…", when: hasNote, run: () => moveItem(app.session!.path) },
  { id: "run.all", label: "Run all cells", when: hasNote, run: () => app.session?.runs.runAll() },
  { id: "run.stop", label: "Stop running cells", when: hasNote, run: () => app.session?.runs.interrupt() },
  {
    id: "run.restart",
    label: "Restart kernels",
    when: () => !!app.session && Object.keys(app.session.runs.kernels).length > 0,
    run: async () => {
      for (const k of Object.keys(app.session!.runs.kernels)) await app.session!.runs.restart(k);
    },
  },
  { id: "nb.save", label: "Save now", keys: "Ctrl S", when: hasNote, run: () => app.session?.save() },
  {
    id: "panel.outline",
    label: "Show outline",
    when: hasNote,
    run: () => {
      app.rightTab = "outline";
      app.rightOpen = true;
    },
  },
  {
    id: "panel.backlinks",
    label: "Show backlinks",
    when: hasNote,
    run: () => {
      app.rightTab = "backlinks";
      app.rightOpen = true;
    },
  },
  { id: "panel.toggle", label: "Toggle right panel", keys: "Ctrl J", run: () => void (app.rightOpen = !app.rightOpen) },
  { id: "sidebar.toggle", label: "Toggle sidebar", keys: "Ctrl B", run: () => void (app.sidebarOpen = !app.sidebarOpen) },
  { id: "view.search", label: "Search vault", keys: "Ctrl Shift F", when: hasVault, run: () => app.showRail("search") },
  { id: "view.split", label: "Toggle split preview", keys: "Ctrl E", run: () => void (app.split = !app.split) },
  { id: "view.focus", label: "Toggle focus mode", keys: "Ctrl .", run: () => void (app.focusMode = !app.focusMode) },
  {
    id: "theme.toggle",
    label: "Switch theme (Washi / Blueprint)",
    run: () => app.setTheme(app.theme === "light" ? "dark" : "light"),
  },
  {
    id: "index.rebuild",
    label: "Rebuild search index",
    when: hasVault,
    run: async () => {
      app.indexReady = false;
      await api.rebuildIndex();
    },
  },
  { id: "vault.open", label: "Open vault…", keys: "Ctrl O", run: () => app.openVault() },
];
