// Mermaid and WaveDrom drawn to SVG text with given colours. The app passes
// the theme palette; export passes print colours (and plain-SVG labels,
// because Typst and Word can't draw Mermaid's HTML labels).

import wavedrom from "wavedrom";
import { randomId } from "../text";
import { parseRelaxedJson } from "../parsers/relaxed-json";

export interface DiagramColors {
  paper: string;
  surface: string;
  inset: string;
  ink: string;
  muted: string;
  accent: string;
  accentSoft: string;
  fontBody: string;
  fontCode: string;
}

/** Print versions of the line colours, in the same order as the themes'. */
export const PRINT_LINES = { hairline: "#E5DED6", hairlineStrong: "#B8AEA2", series: ["#BC002D", "#3B4A8C", "#5B7A4A", "#B7791F", "#8A4F7D"] };

/** Light-paper colours for PDF / HTML / DOCX. */
export function printColors(ink = "#1C1C1C"): DiagramColors {
  return {
    paper: "#FFFFFF",
    surface: "#FFFFFF",
    inset: "#F3F0EA",
    ink,
    muted: "#6E6862",
    accent: "#BC002D",
    accentSoft: "#FBE9EC",
    fontBody: "IBM Plex Sans, Arial, sans-serif",
    fontCode: "JetBrains Mono, Consolas, monospace",
  };
}

// Mermaid has one global configuration; remember which one is loaded.
let mermaidKey = "";
let seq = 0;

export async function mermaidSvg(src: string, c: DiagramColors, htmlLabels = true): Promise<string> {
  // Mermaid is large, so it is loaded the first time a diagram is drawn.
  const { default: mermaid } = await import("mermaid");
  const key = JSON.stringify([c, htmlLabels]);
  if (key !== mermaidKey) {
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: "strict",
      theme: "base",
      fontFamily: c.fontBody,
      htmlLabels,
      flowchart: { htmlLabels },
      themeVariables: {
        background: c.surface,
        primaryColor: c.surface,
        primaryBorderColor: c.ink,
        primaryTextColor: c.ink,
        secondaryColor: c.inset,
        tertiaryColor: c.paper,
        lineColor: c.ink,
        textColor: c.ink,
        noteBkgColor: c.accentSoft,
        noteBorderColor: c.accent,
        fontSize: "14px",
      },
    });
    mermaidKey = key;
  }
  const id = `mmd-${randomId().slice(0, 8)}-${seq++}`;
  try {
    return (await mermaid.render(id, src)).svg;
  } catch (e) {
    document.getElementById(`d${id}`)?.remove(); // Mermaid leaves a temp node on errors
    throw new Error(String((e as Error)?.message ?? e).split("\n").slice(0, 3).join("\n"));
  }
}

let waveIndex = Math.floor(Math.random() * 1e6); // unique SVG ids per diagram

/** WaveDrom with its black/white/pastel skin swapped for the given colours. */
export function wavedromSvg(src: string, c: DiagramColors): string {
  const json = parseRelaxedJson(src);
  const raw: string = wavedrom.onml.stringify(wavedrom.renderAny(waveIndex++, json, wavedrom.waveSkin));
  const map: Record<string, string> = {
    "#000": c.ink,
    "#fff": c.surface,
    "#0041c4": c.accent,
    "#ffffb4": c.accentSoft,
    "#ffe0b9": c.inset,
    "#b9e0ff": c.inset,
    "#ccfdfe": c.inset,
    "#cdfdc5": c.inset,
    "#f0c1fb": c.inset,
    "#f5c2c0": c.accentSoft,
    "#aaa": c.muted,
    "#888": c.muted,
  };
  return raw
    .replace(/#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{3})\b/g, (m) => map[m.toLowerCase()] ?? m)
    .replace(/(fill|stroke)(:|=")(white|black)\b/g, (_m, prop, sep, word) => `${prop}${sep}${word === "white" ? c.surface : c.ink}`)
    .replace(/font-family:[^;}"]+/g, `font-family:${c.fontCode}`);
}
