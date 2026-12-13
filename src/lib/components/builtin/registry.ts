// Renderers for engines of kind "builtin" (drawn in the app, nothing to run).
// Keyed by engine id from the manifest.

import type { Component } from "svelte";
import Mermaid from "./Mermaid.svelte";
import WaveDrom from "./WaveDrom.svelte";
import InlineTable from "./InlineTable.svelte";
import CalcCell from "./CalcCell.svelte";
import ParamCell from "./ParamCell.svelte";
import SerialCell from "./SerialCell.svelte";
import LogView from "../viewers/LogView.svelte";
import type { NotebookSession } from "../../stores/session.svelte";

export interface BuiltinProps {
  source: string;
  /** The notebook, for builtins that read parameters (calc, param). */
  session?: NotebookSession;
  /** The cell's id in the notebook. */
  id?: string;
}

export const builtins: Record<string, Component<BuiltinProps>> = {
  mermaid: Mermaid,
  wavedrom: WaveDrom,
  table: InlineTable,
  calc: CalcCell,
  param: ParamCell,
  serial: SerialCell,
  log: LogView as unknown as Component<BuiltinProps>,
};
