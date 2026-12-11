// Read theme colours from the CSS variables in tokens.css, for drawing code
// (canvas, Mermaid, WaveDrom) that can't use CSS directly.

export function cssVar(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

export function palette() {
  return {
    paper: cssVar("--paper"),
    surface: cssVar("--surface"),
    inset: cssVar("--surface-inset"),
    ink: cssVar("--ink"),
    muted: cssVar("--text-muted"),
    hairline: cssVar("--hairline"),
    hairlineStrong: cssVar("--hairline-strong"),
    grid: cssVar("--grid") || cssVar("--hairline"),
    accent: cssVar("--accent"),
    accentSoft: cssVar("--accent-soft"),
    warning: cssVar("--warning"),
    success: cssVar("--success"),
    series: [1, 2, 3, 4, 5].map((i) => cssVar(`--subject-${i}`)),
    fontUi: cssVar("--font-ui"),
    fontBody: cssVar("--font-body"),
    fontCode: cssVar("--font-code"),
  };
}
