// Serial monitor text → numbers for the live plot and the saved CSV, plus the
// settings written in a `serial` cell.

/** Numeric fields of one line: `temp=24.5, hum: 60` by name, `1.2, 3.4` as ch1, ch2. */
export function fields(line: string): [string, number][] {
  const named = [...line.matchAll(/([A-Za-z_][\w.[\]-]*)\s*[:=]\s*([-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?)(?![\w.:])/g)];
  if (named.length) return named.map((m) => [m[1], Number(m[2])]);
  const parts = line.trim().split(/[\s,;]+/).filter(Boolean);
  if (!parts.length || parts.some((p) => !/^[-+]?(\d+\.?\d*|\.\d+)([eE][-+]?\d+)?$/.test(p))) return [];
  return parts.map((p, i) => [`ch${i + 1}`, Number(p)]);
}

export interface SerialLine {
  t: number;
  text: string;
}

/** A CSV of the capture: one column per field, or the raw text if there are none. */
export function captureCsv(lines: SerialLine[]): string {
  const rows = lines.map((l) => ({ t: l.t, f: new Map(fields(l.text)), text: l.text }));
  const names = [...new Set(rows.flatMap((r) => [...r.f.keys()]))];
  if (!names.length) {
    const quote = (s: string) => `"${s.replace(/"/g, '""')}"`;
    return ["time_s,text", ...rows.map((r) => `${r.t.toFixed(4)},${quote(r.text)}`)].join("\n") + "\n";
  }
  const body = rows.filter((r) => r.f.size).map((r) => [r.t.toFixed(4), ...names.map((n) => r.f.get(n) ?? "")].join(","));
  return [["time_s", ...names].join(","), ...body].join("\n") + "\n";
}

export interface SerialConfig {
  port: string;
  baud: number;
  /** Added to what you send. */
  ending: string;
}

const ENDINGS: Record<string, string> = { none: "", lf: "\n", cr: "\r", crlf: "\r\n" };

/** The cell's `key = value` lines. */
export function serialConfig(source: string): SerialConfig {
  const get = (key: string) =>
    source.match(new RegExp(`^[ \\t]*${key}[ \\t]*=([^#\\n]*)`, "im"))?.[1].trim().replace(/^["']|["']$/g, "") ?? "";
  const baud = Number(get("baud"));
  return {
    port: get("port"),
    baud: Number.isInteger(baud) && baud > 0 ? baud : 115200,
    ending: ENDINGS[get("ending").toLowerCase()] ?? "\n",
  };
}

/** Set `key = value` in the cell text, adding the line if it's missing. */
export function setConfig(source: string, key: string, value: string | number): string {
  const re = new RegExp(`^([ \\t]*${key}[ \\t]*=)[^#\\n]*?([ \\t]*(?:#.*)?)$`, "im");
  if (re.test(source)) return source.replace(re, (_m, a: string, b: string) => `${a.trimEnd()} ${value}${b}`);
  return `${source.trimEnd()}${source.trim() ? "\n" : ""}${key} = ${value}`;
}

export interface SizeRow {
  name: string;
  used: number;
  /** Bytes available, when the tool reports it. */
  of: number | null;
}

/** Memory use from a build log: PlatformIO's RAM/Flash bars, or GNU `size`. */
export function sizeReport(log: string): SizeRow[] {
  const pio = [...log.matchAll(/^(RAM|Flash):\s*\[[^\]]*\]\s*[\d.]+%\s*\(used (\d+) bytes from (\d+) bytes\)/gm)];
  if (pio.length) return pio.slice(-2).map((m) => ({ name: m[1], used: Number(m[2]), of: Number(m[3]) }));
  const gnu = log.match(/^\s*text\s+data\s+bss\s+dec\s+hex\s+filename\s*\n\s*(\d+)\s+(\d+)\s+(\d+)\s/m);
  if (!gnu) return [];
  const [text, data, bss] = gnu.slice(1, 4).map(Number);
  return [
    { name: "Flash (text + data)", used: text + data, of: null },
    { name: "RAM (data + bss)", used: data + bss, of: null },
  ];
}
