// Interactive parameters of one notebook: declarations come from the cells,
// values are saved in meta.json. Changing one re-runs (after ~200 ms) the
// cells that use it and have run before, so plots follow the slider.

import { api, type ParamValue } from "../api";
import { collectDecls, usesName, type ParamDecl, type ParamVal } from "../params";
import { engineFor } from "./runs.svelte";
import type { NotebookSession } from "./session.svelte";

const RERUN_MS = 200;
const SAVE_MS = 500;

export class Params {
  /** Values the user set; a missing name means "the declared default". */
  values = $state<Record<string, ParamVal>>({});
  // `$derived.by` re-computes when the cells change (and only when read).
  decls = $derived.by<ParamDecl[]>(() =>
    collectDecls(this.session.cells.map((e) => e.cell as { kind: string; lang?: string; source: string })),
  );

  private pending = new Set<string>();
  private rerunTimer: ReturnType<typeof setTimeout> | null = null;
  private saveTimer: ReturnType<typeof setTimeout> | null = null;

  constructor(private session: NotebookSession) {
    this.values = { ...(session.meta?.params ?? {}) };
  }

  decl(name: string): ParamDecl | undefined {
    return this.decls.find((d) => d.name === name);
  }

  value(name: string): ParamVal | undefined {
    const d = this.decl(name);
    if (!d) return undefined;
    const v = this.values[name];
    return v === undefined || typeof v !== typeof d.default ? d.default : v;
  }

  /** What run_cell and calc receive: SI value plus unit. */
  list(): ParamValue[] {
    return this.decls.map((d) => ({ name: d.name, value: this.value(d.name) ?? d.default, unit: d.unit }));
  }

  get changed(): boolean {
    return this.decls.some((d) => this.values[d.name] !== undefined && this.values[d.name] !== d.default);
  }

  set(name: string, v: ParamVal) {
    if (this.values[name] === v) return;
    this.values = { ...this.values, [name]: v };
    this.save();
    this.rerun([name]);
  }

  /** "Reset to defaults": forget every saved value. */
  reset() {
    const names = Object.keys(this.values);
    this.values = {};
    this.save();
    this.rerun(names);
  }

  private save() {
    if (this.session.format !== "tansu") return;
    if (this.saveTimer) clearTimeout(this.saveTimer);
    this.saveTimer = setTimeout(() => {
      api.setParams(this.session.path, $state.snapshot(this.values)).catch(() => {});
    }, SAVE_MS);
  }

  private rerun(names: string[]) {
    for (const n of names) this.pending.add(n);
    if (this.rerunTimer) clearTimeout(this.rerunTimer);
    this.rerunTimer = setTimeout(() => void this.flush(), RERUN_MS);
  }

  private async flush() {
    const names = [...this.pending];
    this.pending.clear();
    const runs = this.session.runs;
    for (const e of this.session.cells) {
      const c = e.cell;
      if (c.kind !== "code" || !runs.results[c.id]) continue;
      if (!names.some((n) => usesName(c.source, n))) continue;
      const choice = await engineFor(c.lang);
      if (choice && choice.kind !== "builtin" && choice.found && !choice.manual) void runs.run(c.id);
    }
  }
}
