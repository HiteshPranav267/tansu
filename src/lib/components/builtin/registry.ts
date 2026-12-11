// Renderers for engines of kind "builtin" (drawn in the app, nothing to run).
// Keyed by engine id from the manifest.

import type { Component } from "svelte";
import Mermaid from "./Mermaid.svelte";
import WaveDrom from "./WaveDrom.svelte";
import InlineTable from "./InlineTable.svelte";

export const builtins: Record<string, Component<{ source: string }>> = {
  mermaid: Mermaid,
  wavedrom: WaveDrom,
  table: InlineTable,
};
