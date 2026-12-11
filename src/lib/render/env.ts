// Shared state while rendering one notebook: counters run across all text
// cells, so equation (3) in cell 5 follows equation (2) in cell 2.

export interface RenderEnv {
  [key: string | symbol]: unknown; // markdown-it passes env around as a loose object
  eq: number;
  fig: number;
  callouts: Record<string, number>;
  /** Turn `assets/x.png` into a URL the webview can load. */
  resolveAsset: (src: string) => string;
  /** Exporting: maths as MathML, links as real hrefs. */
  mathml?: boolean;
}

/** markdown-it hands rules a loose `env`; we always pass a RenderEnv in. */
export function asEnv(env: unknown): RenderEnv {
  return env as RenderEnv;
}

export function freshCounters(): Pick<RenderEnv, "eq" | "fig" | "callouts"> {
  return { eq: 0, fig: 0, callouts: {} };
}

export function escapeHtml(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}
