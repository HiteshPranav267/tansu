// Running code cells for one notebook: a queue (Run All runs in order),
// live output while a cell runs, saved results, and kernel status.

import { api, type CellResult, type EngineChoice, type KernelStatus, type Output } from "../api";
import type { NotebookSession } from "./session.svelte";

// Which engine handles a fence. Asked once per language, then remembered.
const choices = new Map<string, Promise<EngineChoice | null>>();

export function engineFor(lang: string): Promise<EngineChoice | null> {
  const key = lang.toLowerCase();
  let p = choices.get(key);
  if (!p) {
    p = api.engineFor(key).catch(() => null);
    choices.set(key, p);
  }
  return p;
}

/** Forget cached choices (after installing a tool and pressing Test). */
export function forgetEngines() {
  choices.clear();
}

export class Runs {
  /** Last finished result per cell id (also loaded from outputs/ on open). */
  results = $state<Record<string, CellResult>>({});
  /** Output arriving while a cell runs. */
  live = $state<Record<string, Output[]>>({});
  running = $state<string | null>(null);
  queue = $state<string[]>([]);
  /** Kernel status per engine id, e.g. { python: {state: "idle", label: "python 3.14"} }. */
  kernels = $state<Record<string, KernelStatus>>({});

  private runningEngine: string | null = null;

  constructor(private session: NotebookSession) {
    if (session.format !== "tansu") return;
    api.loadOutputs(session.path).then((r) => (this.results = r)).catch(() => {});
    api
      .notebookKernels(session.path)
      .then((ks) => (this.kernels = Object.fromEntries(ks.map((k) => [k.engine, k]))))
      .catch(() => {});
  }

  private codeCell(cellId: string) {
    const e = this.session.cells.find((c) => c.cell.kind === "code" && c.cell.id === cellId);
    return e?.cell.kind === "code" ? e.cell : null;
  }

  /** Queue a cell. Returns false if its language has no engine. */
  async run(cellId: string): Promise<boolean> {
    const cell = this.codeCell(cellId);
    if (!cell || this.session.format !== "tansu") return false;
    const choice = await engineFor(cell.lang);
    if (!choice || choice.kind === "builtin") return false; // drawn in the app, nothing to run
    if (this.running !== cellId && !this.queue.includes(cellId)) this.queue = [...this.queue, cellId];
    void this.pump();
    return true;
  }

  async runAll() {
    for (const e of this.session.cells) {
      if (e.cell.kind !== "code") continue;
      const choice = await engineFor(e.cell.lang);
      if (choice && choice.kind !== "builtin") {
        if (!this.queue.includes(e.cell.id)) this.queue = [...this.queue, e.cell.id];
      }
    }
    void this.pump();
  }

  /** Run queued cells one at a time. Run All stops at the first error. */
  private async pump() {
    if (this.running) return;
    while (this.queue.length) {
      const [id, ...rest] = this.queue;
      // Mark it running before any await, so it is never "neither queued nor running".
      this.running = id;
      this.queue = rest;
      const cell = this.codeCell(id);
      if (!cell) {
        this.running = null;
        continue;
      }
      const choice = await engineFor(cell.lang);
      this.runningEngine = choice?.kernelId ?? choice?.id ?? null;
      this.live = { ...this.live, [id]: [] };
      let result: CellResult;
      try {
        result = await api.runCell(this.session.path, id, cell.lang, cell.source, cell.attrs, this.session.params.list());
      } catch (e) {
        result = {
          cellId: id,
          engine: choice?.id ?? "",
          executedAt: new Date().toISOString(),
          durationMs: 0,
          status: "error",
          outputs: [{ type: "error", ename: "Error", evalue: String(e), traceback: [] }],
        };
      }
      this.results = { ...this.results, [id]: result };
      const { [id]: _done, ...others } = this.live;
      this.live = others;
      this.running = null;
      this.runningEngine = null;
      // Run All stops at the first failure; a missing tool just skips its cell.
      if (result.status !== "ok" && result.status !== "missing") this.queue = [];
    }
  }

  /** Stop the running cell and drop the queue. */
  async interrupt() {
    this.queue = [];
    if (this.running) await api.interruptCell(this.session.path, this.running, this.runningEngine);
  }

  async restart(engine: string) {
    this.queue = [];
    if (this.running) await this.interrupt();
    await api.restartKernel(this.session.path, engine);
  }

  async clear(cellId: string) {
    await api.clearOutput(this.session.path, cellId);
    const { [cellId]: _gone, ...rest } = this.results;
    this.results = rest;
  }

  /** From the `cell-output` event. `null` means "clear what's there". */
  onOutput(cellId: string, o: Output | null) {
    const cur = this.live[cellId] ?? [];
    if (!o) {
      this.live = { ...this.live, [cellId]: [] };
      return;
    }
    const last = cur[cur.length - 1];
    const next =
      o.type === "stream" && last?.type === "stream" && last.name === o.name
        ? [...cur.slice(0, -1), { ...last, text: last.text + o.text }]
        : [...cur, o];
    this.live = { ...this.live, [cellId]: next };
  }

  onKernel(k: KernelStatus) {
    if (k.state === "off") {
      const { [k.engine]: _off, ...rest } = this.kernels;
      this.kernels = rest;
    } else this.kernels = { ...this.kernels, [k.engine]: k };
  }
}
