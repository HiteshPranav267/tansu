// Classify lines of tool logs: Vivado, gcc/clang, iverilog, Verilator,
// ngspice, LaTeX, Python tracebacks. One rule set covers them all, so a
// log doesn't need to say which tool wrote it.

export type Level = "error" | "critical" | "warning" | "info" | "plain";

const RULES: [Level, RegExp][] = [
  ["critical", /^\s*CRITICAL WARNING\b/i],
  [
    "error",
    /^\s*(ERROR|FATAL)\b|^\s*%(Error|Fatal)\b|:\d*:?\d*:?\s*(fatal )?error\b|^Error\b|^! |^\s*\w*(Error|Exception): |^Traceback \(most recent/i,
  ],
  [
    "warning",
    /^\s*WARNING\b|^\s*%Warning\b|:\d*:?\d*:?\s*warning\b|^\s*(LaTeX|Package \S+|Class \S+) Warning\b|^(Overfull|Underfull) \\|^Warning\b/i,
  ],
  ["info", /^\s*(INFO|NOTE)\b|^\s*%Info\b|:\s*note\b/i],
];

export function levelOf(line: string): Level {
  for (const [level, re] of RULES) if (re.test(line)) return level;
  return "plain";
}

export interface LogLine {
  n: number;
  text: string;
  level: Level;
}

export function classify(text: string, max = 20000): { lines: LogLine[]; truncated: boolean } {
  const all = text.replace(/\r\n/g, "\n").replace(/\n$/, "").split("\n");
  return {
    lines: all.slice(0, max).map((t, i) => ({ n: i + 1, text: t, level: levelOf(t) })),
    truncated: all.length > max,
  };
}
