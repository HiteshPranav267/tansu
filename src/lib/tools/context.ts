// Runs a calculator on a cell's text, with the notebook's parameters, the
// unit calculator and its files within reach. Used by cells and by exports.

import { api, type ParamValue } from "../api";
import { parseCell, Values, type Report, type Tool, type ToolContext } from "./core";
import { parseSI } from "../si";

export function toolContext(notebook: string | null, params: ParamValue[]): ToolContext {
  return {
    param: (name) => {
      const v = params.find((p) => p.name === name)?.value;
      return typeof v === "boolean" ? undefined : v;
    },
    calc: async (lines) => {
      const out: (number | null)[] = lines.map(() => null);
      for (const r of await api.calcEval(lines.join("\n"), params)) {
        if (r.value !== null && !r.error) out[r.line] = parseSI(r.value)?.value ?? (Number(r.value) || null);
        if (r.value === "0") out[r.line] = 0;
      }
      return out;
    },
    read: notebook ? (rel) => api.readAssetText(notebook, rel, 4 * 1024 * 1024) : undefined,
  };
}

/** Throws the first mistake in the text, or the tool's own complaint. */
export async function runTool(tool: Tool, source: string, ctx: ToolContext): Promise<Report> {
  const { raw, problems } = parseCell(source, tool.fields);
  if (problems.length) throw new Error(problems.join("\n"));
  return tool.compute(new Values(tool.fields, raw, ctx), ctx);
}
