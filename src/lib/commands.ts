// Commands shown in the Ctrl+K palette. Each has a label, an optional
// shortcut hint and a `when` check so it only appears when it makes sense.

import { api, localToday } from "./api";
import { isPhone } from "./bridge";
import { app } from "./stores/app.svelte";
import { clip } from "./stores/clip.svelte";
import { sync } from "./stores/sync.svelte";
import { review } from "./stores/review.svelte";
import { vault } from "./stores/vault.svelte";
import { TOOLS } from "./tools/index";
import { deleteItem, moveItem, newFolder, newNotebook, renameItem, restoreDeleted } from "./stores/fileops";

export interface Command {
  id: string;
  label: string;
  keys?: string;
  when?: () => boolean;
  run: () => void | Promise<void>;
}

const hasVault = () => !!app.tree;
const hasNote = () => !!app.session;
const hasCell = () => !!app.session?.current;
const hasWorkspace = () => !!app.tree && !!app.activeWorkspace;

/** Monday of the week `weeksAgo` weeks back, and its ISO week number. */
function week(weeksAgo = 0): { monday: Date; number: number } {
  const d = new Date();
  d.setHours(0, 0, 0, 0);
  d.setDate(d.getDate() - ((d.getDay() + 6) % 7) - 7 * weeksAgo);
  // ISO weeks: week 1 is the one with 4 January in it; the year is the Thursday's.
  const thursday = new Date(d);
  thursday.setDate(d.getDate() + 3);
  const week1 = new Date(thursday.getFullYear(), 0, 4);
  week1.setDate(week1.getDate() - ((week1.getDay() + 6) % 7));
  const number = 1 + Math.round((d.getTime() - week1.getTime()) / (7 * 86400000));
  return { monday: d, number };
}

async function compileReport(weeksAgo: number) {
  const ws = app.activeWorkspace;
  if (!ws) return;
  try {
    await app.session?.flush();
    const folder = app.currentFolder();
    const r = await api.compileWeek(ws, localToday(week(weeksAgo).monday), folder?.startsWith(ws) ? folder : null);
    await app.refreshTree();
    await app.selectNotebook(r.path);
  } catch (e) {
    app.error = String(e);
  }
}

/** Export the daily logs of this week in the active workspace as one document. */
function exportWeek() {
  const ws = app.activeWorkspace;
  const { monday, number } = week(0);
  const from = localToday(monday);
  const sunday = new Date(monday);
  sunday.setDate(monday.getDate() + 6);
  const to = localToday(sunday);
  const paths = app.notes
    .filter((n) => n.workspace === ws && n.date && n.date >= from && n.date <= to)
    .sort((a, b) => (a.date ?? "").localeCompare(b.date ?? ""))
    .map((n) => n.path);
  if (!paths.length) {
    app.error = `No dated notebooks in ${ws} this week (daily logs need \`date:\` in their front matter).`;
    return;
  }
  app.exportReq = { paths, title: `Week ${String(number).padStart(2, "0")} — ${ws}` };
}

/** Every calculator by name, in the Quick tools window. */
const tools: Command[] = [
  ...TOOLS.map((t) => ({ id: `tool.${t.id}`, label: `Tool: ${t.name}`, run: () => void (app.quickTool = t.id) })),
  { id: "tool.numfmt", label: "Tool: Number formats (hex, fixed point, IEEE-754)", run: () => void (app.quickTool = "numfmt") },
];

const all: Command[] = [
  ...tools,
  { id: "nb.new", label: "New notebook", keys: "Ctrl N", when: hasVault, run: () => newNotebook() },
  { id: "folder.new", label: "New folder", when: hasVault, run: () => newFolder() },
  { id: "nb.export", label: "Export notebook… (PDF, HTML, DOCX)", keys: "Ctrl P", when: hasNote, run: () => void (app.exportReq = { paths: [app.session!.path] }) },
  { id: "nb.ipynb", label: "Export as Jupyter notebook…", when: hasNote, run: () => vault.exportJupyter(app.session!.path) },
  { id: "nb.import", label: "Import Jupyter notebooks…", when: hasWorkspace, run: () => vault.importJupyter() },
  { id: "nb.history", label: "Show earlier versions", when: hasNote, run: () => void (app.historyOpen = true) },
  { id: "history.commit", label: "Keep a version of the vault now", when: () => !!vault.history?.on, run: () => vault.commit() },
  {
    id: "ws.lock",
    label: "Lock this workspace with a password",
    when: () => !!app.tree?.workspaces.some((w) => w.name === app.activeWorkspace),
    run: () => vault.lock(app.activeWorkspace!),
  },
  { id: "view.graph", label: "Show graph of links", when: hasVault, run: () => app.showGraph() },
  { id: "week.export", label: "Export this week's daily logs…", when: hasWorkspace, run: exportWeek },
  { id: "week.compile", label: "Compile weekly report (this week)", when: hasWorkspace, run: () => compileReport(0) },
  { id: "week.compile.last", label: "Compile weekly report (last week)", when: hasWorkspace, run: () => compileReport(1) },
  { id: "view.tasks", label: "Show tasks", when: hasVault, run: () => app.showRail("tasks") },
  { id: "review.start", label: "Review due cards", when: hasVault, run: () => review.start() },
  {
    id: "review.note",
    label: "Review this notebook's cards",
    when: hasNote,
    run: () => review.start({ kind: "note", name: app.session!.path }),
  },
  {
    id: "view.bench",
    label: "Show review bench",
    when: hasVault,
    run: () => {
      review.tab = "bench";
      app.showBench();
    },
  },
  {
    id: "view.mistakes",
    label: "Show mistake log",
    when: hasVault,
    run: () => {
      review.tab = "mistakes";
      app.showBench();
    },
  },
  { id: "ws.new", label: "New workspace", when: hasVault, run: () => newFolder(null) },
  { id: "nb.rename", label: "Rename notebook", when: hasNote, run: () => renameItem(app.session!.path) },
  { id: "nb.move", label: "Move notebook to…", when: hasNote, run: () => moveItem(app.session!.path) },
  { id: "nb.delete", label: "Delete notebook…", when: hasNote, run: () => deleteItem(app.session!.path) },
  { id: "trash.restore", label: "Restore deleted…", when: hasVault, run: restoreDeleted },
  { id: "edit.undo", label: "Undo", keys: "Ctrl Z", when: () => !!app.session?.canUndo, run: () => app.session?.undo() },
  { id: "edit.redo", label: "Redo", keys: "Ctrl Y", when: () => !!app.session?.canRedo, run: () => app.session?.redo() },
  { id: "cell.copy", label: "Copy cell", when: hasCell, run: () => clip.put(app.session!.current!.cell) },
  {
    id: "cell.paste",
    label: "Paste cell",
    when: () => !!clip.cell && app.session?.format === "tansu",
    run: () => app.session?.addCopy(clip.cell!),
  },
  {
    id: "cell.duplicate",
    label: "Duplicate cell",
    keys: "Ctrl D",
    when: () => hasCell() && app.session?.format === "tansu",
    run: () => app.session?.addCopy(app.session.current!.cell),
  },
  { id: "cell.delete", label: "Delete cell", when: hasCell, run: () => app.session?.remove(app.session.current!.uid) },
  {
    id: "toolbar.toggle",
    label: "Show or hide the toolbar",
    run: () => app.setToolbar(app.toolbarHidden ? app.toolbarSide : null),
  },
  ...(["top", "bottom", "left", "right"] as const).map((side) => ({
    id: `toolbar.${side}`,
    label: `Toolbar: move to the ${side}`,
    run: () => app.setToolbar(side),
  })),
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
  { id: "sync.now", label: "Sync with the computer", when: () => !!sync.status?.computer, run: () => sync.sync() },
  { id: "vault.open", label: "Open vault…", keys: "Ctrl O", run: () => app.openVault() },
];

/** Needs programs, file dialogs or ports that only a computer has. */
const COMPUTER_ONLY = new Set([
  "nb.export", "nb.ipynb", "nb.import", "ws.lock", "week.export", "run.all", "run.stop", "run.restart",
  "sidebar.toggle", "view.focus", "vault.open", "toolbar.left", "toolbar.right",
]);

export const commands = isPhone ? all.filter((c) => !COMPUTER_ONLY.has(c.id)) : all;
